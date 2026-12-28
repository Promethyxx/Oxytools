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

pub(super) fn chemin_temporaire(input: &Path, extension: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "oxytools_tmp_{}_{}_{}.{extension}",
        std::process::id(),
        COMPTEUR_TEMP.fetch_add(1, Ordering::Relaxed),
        input.file_stem().unwrap_or_default().to_string_lossy()
    ))
}

/// Converts a non-PDF file to a temporary PDF (pure Rust)
pub(super) fn vers_pdf_temp(input: &Path) -> Result<PathBuf, String> {
    let tmp = chemin_temporaire(input, "pdf");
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

fn nombre_pdf(doc: &Document, objet: &Object) -> Option<f64> {
    match objet {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r),
        Object::Reference(id) => doc
            .get_object(*id)
            .ok()
            .filter(|o| !matches!(o, Object::Reference(_)))
            .and_then(|o| nombre_pdf(doc, o)),
        _ => None,
    }
}

fn boite_pdf(doc: &Document, page_id: ObjectId, cle: &[u8]) -> Option<[f64; 4]> {
    let objet = attribut_herite(doc, page_id, cle)?;
    let objet = match objet {
        Object::Reference(id) => doc.get_object(id).ok()?.clone(),
        autre => autre,
    };
    let Object::Array(arr) = objet else {
        return None;
    };
    if arr.len() != 4 {
        return None;
    }
    let vals: Vec<f64> = arr.iter().filter_map(|o| nombre_pdf(doc, o)).collect();
    if vals.len() != 4 {
        return None;
    }
    Some([
        vals[0].min(vals[2]),
        vals[1].min(vals[3]),
        vals[0].max(vals[2]),
        vals[1].max(vals[3]),
    ])
}

pub(super) fn obtenir_mediabox(doc: &Document, page_id: ObjectId) -> Option<[f64; 4]> {
    boite_pdf(doc, page_id, b"MediaBox")
}

/// Visible page size and the matrix mapping displayed coordinates
/// (origin at the bottom-left of the displayed page) to user space
pub(super) struct GeometriePage {
    pub largeur: f64,
    pub hauteur: f64,
    pub matrice: [f64; 6],
}

pub(super) fn geometrie_page(doc: &Document, page_id: ObjectId) -> GeometriePage {
    let media = obtenir_mediabox(doc, page_id).unwrap_or([0.0, 0.0, 595.0, 842.0]);
    let [x0, y0, x1, y1] = match boite_pdf(doc, page_id, b"CropBox") {
        Some(c) => {
            let r = [
                c[0].max(media[0]),
                c[1].max(media[1]),
                c[2].min(media[2]),
                c[3].min(media[3]),
            ];
            if r[2] > r[0] && r[3] > r[1] { r } else { media }
        }
        None => media,
    };
    let w = x1 - x0;
    let h = y1 - y0;
    let rotation = match attribut_herite(doc, page_id, b"Rotate") {
        Some(Object::Integer(r)) => r.rem_euclid(360) / 90 * 90,
        _ => 0,
    };
    match rotation {
        90 => GeometriePage {
            largeur: h,
            hauteur: w,
            matrice: [0.0, 1.0, -1.0, 0.0, x0 + w, y0],
        },
        180 => GeometriePage {
            largeur: w,
            hauteur: h,
            matrice: [-1.0, 0.0, 0.0, -1.0, x1, y1],
        },
        270 => GeometriePage {
            largeur: h,
            hauteur: w,
            matrice: [0.0, -1.0, 1.0, 0.0, x0, y1],
        },
        _ => GeometriePage {
            largeur: w,
            hauteur: h,
            matrice: [1.0, 0.0, 0.0, 1.0, x0, y0],
        },
    }
}

/// A rectangle given in displayed-page coordinates, expressed in user space
pub(super) fn rect_utilisateur(matrice: &[f64; 6], x: f64, y: f64, l: f64, h: f64) -> [f64; 4] {
    let point = |x: f64, y: f64| {
        (
            matrice[0] * x + matrice[2] * y + matrice[4],
            matrice[1] * x + matrice[3] * y + matrice[5],
        )
    };
    let (x0, y0) = point(x, y);
    let (x1, y1) = point(x + l, y + h);
    [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]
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

/// Helper: adds an overlay (content + font + optional graphic state) to a page.
/// The overlay is drawn in displayed-page coordinates; the original content is
/// isolated in q/Q so that it cannot alter the overlay's graphics state.
pub(super) fn ajouter_overlay_page(
    doc: &mut Document,
    page_id: ObjectId,
    content_bytes: Vec<u8>,
    font_name: &str,
    font_id: ObjectId,
    extra_gs: Option<(&str, ObjectId)>,
    matrice: [f64; 6],
) -> Result<(), String> {
    let mut overlay = format!(
        "q\n{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} cm\n",
        matrice[0], matrice[1], matrice[2], matrice[3], matrice[4], matrice[5]
    )
    .into_bytes();
    overlay.extend_from_slice(&content_bytes);
    overlay.extend_from_slice(b"\nQ\n");
    let stream_id = doc.add_object(Stream::new(dictionary! {}, overlay));
    let ouvrir_id = doc.add_object(Stream::new(dictionary! {}, b"q\n".to_vec()));
    let fermer_id = doc.add_object(Stream::new(dictionary! {}, b"\nQ\n".to_vec()));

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

        let mut contents = vec![Object::Reference(ouvrir_id)];
        match dict.get(b"Contents") {
            Ok(Object::Array(arr)) => contents.extend(arr.iter().cloned()),
            Ok(Object::Reference(ref_id)) => match doc.get_object(*ref_id) {
                Ok(Object::Array(arr)) => contents.extend(arr.iter().cloned()),
                _ => contents.push(Object::Reference(*ref_id)),
            },
            _ => {}
        }
        contents.push(Object::Reference(fermer_id));
        contents.push(Object::Reference(stream_id));

        (res, res_ref, Object::Array(contents))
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
