use super::*;
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

static COMPTEUR_TEMP: AtomicU64 = AtomicU64::new(0);

// ════════════════════════════════════════════════════════════════════════
//  HELPERS — intermediate conversion for PDF operations
// ════════════════════════════════════════════════════════════════════════

pub(super) fn est_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// Converts a non-PDF file to a temporary PDF (pure Rust)
pub(super) fn vers_pdf_temp(input: &Path) -> Result<PathBuf, String> {
    let tmp = std::env::temp_dir().join(format!(
        "oxytools_tmp_{}_{}_{}.pdf",
        std::process::id(),
        COMPTEUR_TEMP.fetch_add(1, Ordering::Relaxed),
        input.file_stem().unwrap_or_default().to_string_lossy()
    ));
    crate::log_info(&format!("vers_pdf_temp | {:?} -> {}", input, tmp.display()));
    if convertir(input, &tmp) {
        Ok(tmp)
    } else {
        Err(format!(
            "Conversion to temporary PDF failed for {}",
            input.display()
        ))
    }
}

/// Converts a temporary PDF back to the original format
pub(super) fn depuis_pdf_temp(pdf_path: &Path, output: &Path) -> Result<(), String> {
    let fmt_out = detecter_format_sortie(output);
    if fmt_out.is_none() || matches!(fmt_out, Some(FormatSortie::Pdf)) {
        std::fs::copy(pdf_path, output).map_err(|e| {
            format!(
                "Copy error {} → {}: {}",
                pdf_path.display(),
                output.display(),
                e
            )
        })?;
        return Ok(());
    }
    if convertir(pdf_path, output) {
        Ok(())
    } else {
        Err(format!(
            "Conversion back from PDF failed for {}",
            output.display()
        ))
    }
}

pub(super) fn nettoyer_temp(path: &Path) {
    let _ = std::fs::remove_file(path);
}

pub(super) fn appliquer_operation_doc<F>(
    input: &Path,
    output: &Path,
    op_pdf: F,
) -> Result<(), String>
where
    F: FnOnce(&Path, &Path) -> Result<(), String>,
{
    if est_pdf(input) {
        crate::log_info(&format!(
            "appliquer_operation_doc | PDF direct | {:?} -> {}",
            input,
            output.display()
        ));
        return op_pdf(input, output);
    }
    crate::log_info(&format!(
        "appliquer_operation_doc | non-PDF, intermediate conversion | {:?}",
        input
    ));
    let pdf_in = vers_pdf_temp(input)?;
    let stem = pdf_in
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let pdf_out = pdf_in.with_file_name(format!("{}_out.pdf", stem));
    let result = op_pdf(&pdf_in, &pdf_out);
    nettoyer_temp(&pdf_in);
    if result.is_err() {
        nettoyer_temp(&pdf_out);
        return result;
    }
    let reconvert = depuis_pdf_temp(&pdf_out, output);
    nettoyer_temp(&pdf_out);
    reconvert
}

// ════════════════════════════════════════════════════════════════════════
//  INTERNAL PDF HELPERS
// ════════════════════════════════════════════════════════════════════════

pub(super) fn obtenir_pages_ordonnees(doc: &Document) -> Vec<ObjectId> {
    let pages = doc.get_pages();
    let mut page_list: Vec<(u32, ObjectId)> = pages.into_iter().collect();
    page_list.sort_by_key(|(num, _)| *num);
    page_list.into_iter().map(|(_, id)| id).collect()
}

pub(super) fn obtenir_mediabox(doc: &Document, page_id: ObjectId) -> Option<[f64; 4]> {
    let page_dict = doc.get_dictionary(page_id).ok()?;

    let mediabox_obj = if let Ok(mb) = page_dict.get(b"MediaBox") {
        mb.clone()
    } else if let Ok(Object::Reference(parent_id)) = page_dict.get(b"Parent") {
        let parent_dict = doc.get_dictionary(*parent_id).ok()?;
        parent_dict.get(b"MediaBox").ok()?.clone()
    } else {
        return None;
    };

    if let Object::Array(ref arr) = mediabox_obj
        && arr.len() == 4
    {
        let vals: Vec<f64> = arr
            .iter()
            .filter_map(|o| match o {
                Object::Integer(i) => Some(*i as f64),
                Object::Real(r) => Some(*r),
                _ => None,
            })
            .collect();
        if vals.len() == 4 {
            return Some([vals[0], vals[1], vals[2], vals[3]]);
        }
    }
    None
}

/// Looks a page attribute up in the page tree, from the page up to the root
pub(super) fn attribut_herite(doc: &Document, page_id: ObjectId, cle: &[u8]) -> Option<Object> {
    let mut courant = page_id;
    for _ in 0..64 {
        let dict = doc.get_dictionary(courant).ok()?;
        if let Ok(valeur) = dict.get(cle) {
            return Some(valeur.clone());
        }
        courant = dict.get(b"Parent").ok()?.as_reference().ok()?;
    }
    None
}

/// The page dictionary with its inheritable attributes written on it
pub(super) fn page_aplatie(doc: &Document, page_id: ObjectId) -> Option<lopdf::Dictionary> {
    let mut dict = doc.get_dictionary(page_id).ok()?.clone();
    for cle in [&b"MediaBox"[..], b"CropBox", b"Rotate", b"Resources"] {
        if !dict.has(cle)
            && let Some(valeur) = attribut_herite(doc, page_id, cle)
        {
            dict.set(cle, valeur);
        }
    }
    Some(dict)
}

/// Objects reachable from `racine`, never following a reference listed in `exclus`
pub(super) fn objets_accessibles<'a>(
    doc: &'a Document,
    racine: &'a lopdf::Dictionary,
    exclus: &HashSet<ObjectId>,
) -> Vec<ObjectId> {
    let mut vus: HashSet<ObjectId> = HashSet::new();
    let mut ordre = Vec::new();
    let mut pile: Vec<&'a Object> = racine.iter().map(|(_, v)| v).collect();
    while let Some(objet) = pile.pop() {
        match objet {
            Object::Reference(id) => {
                if exclus.contains(id) || !vus.insert(*id) {
                    continue;
                }
                if let Ok(cible) = doc.get_object(*id) {
                    ordre.push(*id);
                    pile.push(cible);
                }
            }
            Object::Array(a) => pile.extend(a.iter()),
            Object::Dictionary(d) => pile.extend(d.iter().map(|(_, v)| v)),
            Object::Stream(s) => pile.extend(s.dict.iter().map(|(_, v)| v)),
            _ => {}
        }
    }
    ordre
}

/// Rewrites every reference through `table`; a reference with no entry becomes null
pub(super) fn remapper_references(objet: &mut Object, table: &BTreeMap<ObjectId, ObjectId>) {
    match objet {
        Object::Reference(id) => {
            let nouveau = table
                .get(id)
                .map_or(Object::Null, |n| Object::Reference(*n));
            *objet = nouveau;
        }
        Object::Array(a) => a.iter_mut().for_each(|o| remapper_references(o, table)),
        Object::Dictionary(d) => d
            .iter_mut()
            .for_each(|(_, v)| remapper_references(v, table)),
        Object::Stream(s) => s
            .dict
            .iter_mut()
            .for_each(|(_, v)| remapper_references(v, table)),
        _ => {}
    }
}

/// Helper: adds an overlay (content + font + optional graphic state) to a page
pub(super) fn ajouter_overlay_page(
    doc: &mut Document,
    page_id: ObjectId,
    content_bytes: Vec<u8>,
    font_name: &str,
    font_id: ObjectId,
    extra_gs: Option<(&str, ObjectId)>,
) -> Result<(), String> {
    let stream_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));

    // Phase 1: read resources and contents (immutable borrow via get_object)
    let (res_dict, font_ref_id, existing_contents) = {
        let page_obj = doc
            .get_object(page_id)
            .map_err(|e| format!("Page not found: {}", e))?;
        let dict = match page_obj {
            Object::Dictionary(d) => d,
            _ => return Err("The page object is not a dictionary".into()),
        };

        let source_res = dict
            .get(b"Resources")
            .ok()
            .cloned()
            .or_else(|| attribut_herite(doc, page_id, b"Resources"));
        let res = match &source_res {
            Some(Object::Dictionary(r)) => r.clone(),
            _ => lopdf::Dictionary::default(),
        };
        let res_ref = match &source_res {
            Some(Object::Reference(id)) => Some(*id),
            _ => None,
        };

        let contents = match dict.get(b"Contents") {
            Ok(Object::Array(arr)) => {
                let mut arr = arr.clone();
                arr.push(Object::Reference(stream_id));
                Object::Array(arr)
            }
            Ok(Object::Reference(ref_id)) => Object::Array(vec![
                Object::Reference(*ref_id),
                Object::Reference(stream_id),
            ]),
            _ => Object::Reference(stream_id),
        };

        (res, res_ref, contents)
    };

    // Resolve Resources if it was a reference
    let mut resources = if let Some(ref_id) = font_ref_id {
        doc.get_dictionary(ref_id).cloned().unwrap_or(res_dict)
    } else {
        res_dict
    };

    // Resolve Font
    let font_ref = match resources.get(b"Font") {
        Ok(Object::Reference(id)) => Some(*id),
        _ => None,
    };
    let mut fonts = match resources.get(b"Font") {
        Ok(Object::Dictionary(f)) => f.clone(),
        _ => lopdf::Dictionary::default(),
    };
    if let Some(fid) = font_ref {
        fonts = doc.get_dictionary(fid).cloned().unwrap_or(fonts);
    }
    fonts.set(font_name, Object::Reference(font_id));
    resources.set("Font", Object::Dictionary(fonts));

    // Resolve ExtGState if needed
    if let Some((gs_name, gs_id)) = extra_gs {
        let gs_ref = match resources.get(b"ExtGState") {
            Ok(Object::Reference(id)) => Some(*id),
            _ => None,
        };
        let mut ext_gstate = match resources.get(b"ExtGState") {
            Ok(Object::Dictionary(g)) => g.clone(),
            _ => lopdf::Dictionary::default(),
        };
        if let Some(gid) = gs_ref {
            ext_gstate = doc.get_dictionary(gid).cloned().unwrap_or(ext_gstate);
        }
        ext_gstate.set(gs_name, Object::Reference(gs_id));
        resources.set("ExtGState", Object::Dictionary(ext_gstate));
    }

    // Phase 2: write (mutable borrow)
    if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
        dict.set("Resources", Object::Dictionary(resources));
        dict.set("Contents", existing_contents);
    }

    Ok(())
}

/// Helper: doc.save() returns Result<File, _> in 0.38, mapped to Result<(), _>
pub(super) fn sauvegarder(doc: &mut Document, output: &Path) -> Result<(), String> {
    doc.save(output)
        .map(|_| ())
        .map_err(|e| format!("Save error: {}", e))
}
