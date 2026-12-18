use super::*;
use std::collections::HashSet;

// ════════════════════════════════════════════════════════════════════════
//  PDF SPLIT
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_split_interne(input: &Path, output_dir: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("Could not create the folder: {}", e))?;

    let doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;
    let pages = obtenir_pages_ordonnees(&doc);

    if pages.is_empty() {
        return Err("The PDF contains no pages".into());
    }

    crate::log_info(&format!(
        "pdf_split_interne | {:?} | {} pages -> {}",
        input,
        pages.len(),
        output_dir.display()
    ));

    let base_name = input.file_stem().unwrap_or_default().to_string_lossy();
    let toutes_les_pages: HashSet<ObjectId> = pages.iter().copied().collect();
    let mut fichiers = Vec::new();

    for (i, &page_id) in pages.iter().enumerate() {
        let mut page =
            page_aplatie(&doc, page_id).ok_or_else(|| format!("Page {} not found", i + 1))?;
        page.remove(b"Parent");

        let objets = objets_accessibles(&doc, &page, &toutes_les_pages);

        let mut new_doc = Document::with_version(&doc.version);
        let pages_id = new_doc.new_object_id();
        let new_page_id = new_doc.new_object_id();
        let mut table: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
        for &old_id in &objets {
            table.insert(old_id, new_doc.new_object_id());
        }

        for &old_id in &objets {
            if let (Ok(obj), Some(&new_id)) = (doc.get_object(old_id), table.get(&old_id)) {
                let mut copie = obj.clone();
                remapper_references(&mut copie, &table);
                new_doc.objects.insert(new_id, copie);
            }
        }

        let mut page_objet = Object::Dictionary(page);
        remapper_references(&mut page_objet, &table);
        if let Object::Dictionary(dict) = &mut page_objet {
            dict.set("Parent", Object::Reference(pages_id));
        }
        new_doc.objects.insert(new_page_id, page_objet);

        new_doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![Object::Reference(new_page_id)],
                "Count" => Object::Integer(1),
            }),
        );

        let catalog_id = new_doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        new_doc.trailer.set("Root", catalog_id);
        new_doc.compress();

        let output_path = output_dir.join(format!("{}_page_{:04}.pdf", base_name, i + 1));
        sauvegarder(&mut new_doc, &output_path)?;
        fichiers.push(output_path.to_string_lossy().to_string());
    }

    Ok(fichiers)
}

/// Split: works on PDF and other formats (converts to PDF first)
pub fn pdf_split(input: &Path, output_dir: &Path) -> Result<Vec<String>, String> {
    if est_pdf(input) {
        return pdf_split_interne(input, output_dir);
    }
    // Non-PDF: convert first
    let pdf_tmp = vers_pdf_temp(input)?;
    let result = pdf_split_interne(&pdf_tmp, output_dir);
    nettoyer_temp(&pdf_tmp);
    result
}

// ════════════════════════════════════════════════════════════════════════
//  PDF MERGE
// ════════════════════════════════════════════════════════════════════════

struct SourceFusion {
    nom: String,
    premiere_page: Option<ObjectId>,
    premier: Option<ObjectId>,
    dernier: Option<ObjectId>,
    compte: i64,
}

fn titre_pdf(nom: &str) -> Object {
    let mut octets = vec![0xFE, 0xFF];
    for unite in nom.encode_utf16() {
        octets.extend_from_slice(&unite.to_be_bytes());
    }
    Object::String(octets, lopdf::StringFormat::Hexadecimal)
}

fn construire_signets(merged: &mut Document, sources: &[SourceFusion]) -> Option<ObjectId> {
    if sources.iter().all(|s| s.premier.is_none()) {
        return None;
    }
    let racine_id = merged.new_object_id();
    let entrees: Vec<ObjectId> = sources.iter().map(|_| merged.new_object_id()).collect();
    let mut total = entrees.len() as i64;

    for (i, source) in sources.iter().enumerate() {
        let mut dict = dictionary! {
            "Title" => titre_pdf(&source.nom),
            "Parent" => Object::Reference(racine_id),
        };
        if let Some(page) = source.premiere_page {
            dict.set(
                "Dest",
                vec![Object::Reference(page), Object::Name(b"Fit".to_vec())],
            );
        }
        if i > 0 {
            dict.set("Prev", Object::Reference(entrees[i - 1]));
        }
        if i + 1 < entrees.len() {
            dict.set("Next", Object::Reference(entrees[i + 1]));
        }
        if let (Some(premier), Some(dernier)) = (source.premier, source.dernier) {
            dict.set("First", Object::Reference(premier));
            dict.set("Last", Object::Reference(dernier));
            if source.compte != 0 {
                dict.set("Count", source.compte);
            }
            total += source.compte.max(0);

            let mut courant = Some(premier);
            let mut garde = 0u32;
            while let Some(id) = courant {
                garde += 1;
                if garde > 1_000_000 {
                    break;
                }
                courant = match merged.objects.get_mut(&id) {
                    Some(Object::Dictionary(enfant)) => {
                        enfant.set("Parent", Object::Reference(entrees[i]));
                        enfant.get(b"Next").ok().and_then(|o| o.as_reference().ok())
                    }
                    _ => None,
                };
            }
        }
        merged.objects.insert(entrees[i], Object::Dictionary(dict));
    }

    merged.objects.insert(
        racine_id,
        Object::Dictionary(dictionary! {
            "Type" => "Outlines",
            "First" => Object::Reference(entrees[0]),
            "Last" => Object::Reference(entrees[entrees.len() - 1]),
            "Count" => total,
        }),
    );
    Some(racine_id)
}

fn fusionner(inputs: &[&Path], output: &Path, temps: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut documents: Vec<(String, Document)> = Vec::new();
    for path in inputs {
        let nom = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let source = if est_pdf(path) {
            path.to_path_buf()
        } else {
            let tmp = vers_pdf_temp(path)?;
            temps.push(tmp.clone());
            tmp
        };
        let doc =
            Document::load(&source).map_err(|e| format!("Load error {}: {}", path.display(), e))?;
        documents.push((nom, doc));
    }

    let mut merged = Document::with_version("1.5");
    let mut max_id = 1;
    let mut pages: Vec<(ObjectId, lopdf::Dictionary)> = Vec::new();
    let mut sources: Vec<SourceFusion> = Vec::new();
    let mut catalogue_base: Option<lopdf::Dictionary> = None;

    for (nom, mut doc) in documents {
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        let ids_pages = obtenir_pages_ordonnees(&doc);
        for &id in &ids_pages {
            let dict = page_aplatie(&doc, id)
                .ok_or_else(|| format!("Page object error: {} {}", id.0, id.1))?;
            pages.push((id, dict));
        }

        let mut source = SourceFusion {
            nom,
            premiere_page: ids_pages.first().copied(),
            premier: None,
            dernier: None,
            compte: 0,
        };
        if let Ok(catalogue) = doc.catalog() {
            if let Ok(racine_id) = catalogue.get(b"Outlines").and_then(Object::as_reference)
                && let Ok(racine) = doc.get_dictionary(racine_id)
            {
                source.premier = racine.get(b"First").and_then(Object::as_reference).ok();
                source.dernier = racine.get(b"Last").and_then(Object::as_reference).ok();
                source.compte = racine.get(b"Count").and_then(Object::as_i64).unwrap_or(0);
            }
            if catalogue_base.is_none() {
                catalogue_base = Some(catalogue.clone());
            }
        }
        sources.push(source);

        for (id, objet) in doc.objects {
            if matches!(
                objet.type_name().unwrap_or(b""),
                b"Catalog" | b"Pages" | b"Page" | b"Outlines"
            ) {
                continue;
            }
            merged.objects.insert(id, objet);
        }
    }

    if pages.is_empty() {
        return Err("No pages to merge".into());
    }

    merged.max_id = merged
        .objects
        .keys()
        .map(|k| k.0)
        .chain(pages.iter().map(|(id, _)| id.0))
        .max()
        .unwrap_or(0);

    let pages_id = merged.new_object_id();
    let signets = construire_signets(&mut merged, &sources);

    let kids: Vec<Object> = pages.iter().map(|(id, _)| Object::Reference(*id)).collect();
    let total_pages = pages.len() as i64;
    for (id, mut dict) in pages {
        dict.set("Parent", Object::Reference(pages_id));
        merged.objects.insert(id, Object::Dictionary(dict));
    }
    merged.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => total_pages,
        }),
    );

    let mut catalogue = dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    };
    if let Some(base) = &catalogue_base {
        for cle in [
            "Lang",
            "ViewerPreferences",
            "PageLayout",
            "PageMode",
            "AcroForm",
        ] {
            if let Ok(valeur) = base.get(cle.as_bytes()) {
                catalogue.set(cle, valeur.clone());
            }
        }
    }
    if let Some(racine) = signets {
        catalogue.set("Outlines", Object::Reference(racine));
    }
    let catalog_id = merged.add_object(catalogue);
    merged.trailer.set("Root", catalog_id);

    merged.prune_objects();
    merged.renumber_objects();
    merged.compress();

    sauvegarder(&mut merged, output)
}

pub fn pdf_merge(inputs: &[&Path], output: &Path) -> Result<(), String> {
    if inputs.is_empty() {
        return Err("No files to merge".into());
    }
    crate::log_info(&format!(
        "pdf_merge | {} file(s) -> {}",
        inputs.len(),
        output.display()
    ));
    for (i, p) in inputs.iter().enumerate() {
        crate::log_info(&format!("  [{}] {:?}", i + 1, p));
    }

    let mut temps: Vec<PathBuf> = Vec::new();
    let result = fusionner(inputs, output, &mut temps);
    for t in &temps {
        nettoyer_temp(t);
    }
    result
}

// ════════════════════════════════════════════════════════════════════════
//  PDF ROTATE
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_rotate_interne(
    input: &Path,
    output: &Path,
    rotation: u16,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    if !matches!(rotation, 90 | 180 | 270) {
        return Err(format!(
            "Invalid rotation: {}. Use 90, 180 or 270.",
            rotation
        ));
    }

    let pages = obtenir_pages_ordonnees(&doc);
    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            let actuel = dict
                .get(b"Rotate")
                .ok()
                .and_then(|r| {
                    if let Object::Integer(i) = r {
                        Some(*i)
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            dict.set("Rotate", Object::Integer((actuel + rotation as i64) % 360));
        }
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_rotate(
    input: &Path,
    output: &Path,
    rotation: u16,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_rotate_interne(pdf_in, pdf_out, rotation, pages_cibles)
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF COMPRESS
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_compresser_interne(
    input: &Path,
    output: &Path,
    niveau: u32,
    images: bool,
) -> Result<u64, String> {
    let taille_avant = std::fs::metadata(input).map(|m| m.len()).unwrap_or(0);

    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    if images {
        let remplacees = reduire_images(&mut doc);
        crate::log_info(&format!(
            "pdf_compresser_interne | {} image(s) downsampled",
            remplacees
        ));
    }

    doc.delete_zero_length_streams();
    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();

    let options = SaveOptions::builder()
        .use_object_streams(true)
        .use_xref_streams(true)
        .compression_level(niveau.min(9))
        .build();

    let mut file =
        std::fs::File::create(output).map_err(|e| format!("File creation error: {}", e))?;
    doc.save_with_options(&mut file, options)
        .map_err(|e| format!("Save error: {}", e))?;

    let taille_apres = std::fs::metadata(output).map(|m| m.len()).unwrap_or(0);
    Ok(taille_avant.saturating_sub(taille_apres))
}

fn pdf_compresser_selon(
    input: &Path,
    output: &Path,
    niveau: u32,
    images: bool,
) -> Result<u64, String> {
    crate::log_info(&format!(
        "pdf_compresser | level={} images={} | {:?} -> {}",
        niveau,
        images,
        input,
        output.display()
    ));
    if est_pdf(input) {
        let result = pdf_compresser_interne(input, output, niveau, images);
        if let Ok(bytes_gagnés) = &result {
            crate::log_info(&format!("pdf_compresser OK | {} bytes saved", bytes_gagnés));
        }
        return result;
    }
    let pdf_tmp = vers_pdf_temp(input)?;
    let result = pdf_compresser_interne(&pdf_tmp, output, niveau, images);
    nettoyer_temp(&pdf_tmp);
    result
}

pub fn pdf_compresser(input: &Path, output: &Path, niveau: u32) -> Result<u64, String> {
    pdf_compresser_selon(input, output, niveau, false)
}

pub fn pdf_compresser_images(input: &Path, output: &Path, niveau: u32) -> Result<u64, String> {
    pdf_compresser_selon(input, output, niveau, true)
}

// ════════════════════════════════════════════════════════════════════════
//  PDF CROP
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_crop_interne(
    input: &Path,
    output: &Path,
    x_pct: f64,
    y_pct: f64,
    w_pct: f64,
    h_pct: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let pages = obtenir_pages_ordonnees(&doc);
    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        let [mb_x, mb_y, mb_w, mb_h] = obtenir_mediabox(&doc, page_id)
            .ok_or_else(|| format!("MediaBox not found on page {}", page_num))?;

        let largeur = mb_w - mb_x;
        let hauteur = mb_h - mb_y;

        let new_llx = mb_x + (largeur * x_pct / 100.0);
        let new_lly = mb_y + (hauteur * y_pct / 100.0);
        let new_urx = new_llx + (largeur * w_pct / 100.0);
        let new_ury = new_lly + (hauteur * h_pct / 100.0);

        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            dict.set(
                "CropBox",
                Object::Array(vec![
                    Object::Real(format!("{:.2}", new_llx).parse().unwrap_or(0.0)),
                    Object::Real(format!("{:.2}", new_lly).parse().unwrap_or(0.0)),
                    Object::Real(format!("{:.2}", new_urx).parse().unwrap_or(0.0)),
                    Object::Real(format!("{:.2}", new_ury).parse().unwrap_or(0.0)),
                ]),
            );
        }
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_crop(
    input: &Path,
    output: &Path,
    x_pct: f64,
    y_pct: f64,
    w_pct: f64,
    h_pct: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_crop_interne(pdf_in, pdf_out, x_pct, y_pct, w_pct, h_pct, pages_cibles)
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF ORGANIZE — reorders / deletes pages
// ════════════════════════════════════════════════════════════════════════

pub(super) fn pdf_organiser_interne(
    input: &Path,
    output: &Path,
    nouvel_ordre: &[u32],
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let pages = obtenir_pages_ordonnees(&doc);
    let total = pages.len() as u32;

    for &num in nouvel_ordre {
        if num == 0 || num > total {
            return Err(format!(
                "Invalid page: {}. The PDF has {} pages.",
                num, total
            ));
        }
    }

    let new_kids: Vec<Object> = nouvel_ordre
        .iter()
        .map(|&n| Object::Reference(pages[n as usize - 1]))
        .collect();
    let new_count = new_kids.len() as i64;

    let catalog = doc
        .catalog()
        .map_err(|e| format!("Catalog not found: {}", e))?;
    let pages_id = match catalog.get(b"Pages") {
        Ok(Object::Reference(id)) => *id,
        _ => return Err("Pages reference not found".into()),
    };

    if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(pages_id) {
        dict.set("Kids", Object::Array(new_kids));
        dict.set("Count", Object::Integer(new_count));
    }

    // Pages removed from Kids remain orphaned in the object table
    // (content streams, images, fonts) unless they are pruned,
    // otherwise the file keeps its original size despite fewer pages.
    doc.prune_objects();
    doc.renumber_objects();

    sauvegarder(&mut doc, output)
}

pub fn pdf_organiser(input: &Path, output: &Path, nouvel_ordre: &[u32]) -> Result<(), String> {
    let ordre = nouvel_ordre.to_vec();
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_organiser_interne(pdf_in, pdf_out, &ordre)
    })
}

pub fn pdf_supprimer_pages(
    input: &Path,
    output: &Path,
    pages_a_supprimer: &[u32],
) -> Result<(), String> {
    // The total page count is needed → load first
    let total = if est_pdf(input) {
        let doc = Document::load(input).map_err(|e| format!("Error: {}", e))?;
        doc.get_pages().len() as u32
    } else {
        let pdf_tmp = vers_pdf_temp(input)?;
        let doc = Document::load(&pdf_tmp).map_err(|e| format!("Error: {}", e))?;
        let total = doc.get_pages().len() as u32;
        nettoyer_temp(&pdf_tmp);
        total
    };

    let pages_a_garder: Vec<u32> = (1..=total)
        .filter(|n| !pages_a_supprimer.contains(n))
        .collect();

    if pages_a_garder.is_empty() {
        return Err("Cannot delete all pages".into());
    }

    pdf_organiser(input, output, &pages_a_garder)
}

// ════════════════════════════════════════════════════════════════════════
//  PDF PAGE NUMBERS
// ════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy)]
pub enum PositionNumero {
    BasCentre,
    BasGauche,
    BasDroite,
    HautCentre,
    HautGauche,
    HautDroite,
}

pub(super) fn pdf_numeroter_interne(
    input: &Path,
    output: &Path,
    debut: u32,
    position: PositionNumero,
    taille_police: f64,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let font_dict = dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    };
    let font_id = doc.add_object(font_dict);

    let pages = obtenir_pages_ordonnees(&doc);

    for (i, &page_id) in pages.iter().enumerate() {
        let numero = format!("{}", debut + i as u32);
        let geo = geometrie_page(&doc, page_id);
        let largeur = geo.largeur;
        let hauteur = geo.hauteur;

        let (x, y) = match position {
            PositionNumero::BasCentre => (largeur / 2.0 - 10.0, 30.0),
            PositionNumero::BasGauche => (40.0, 30.0),
            PositionNumero::BasDroite => (largeur - 60.0, 30.0),
            PositionNumero::HautCentre => (largeur / 2.0 - 10.0, hauteur - 30.0),
            PositionNumero::HautGauche => (40.0, hauteur - 30.0),
            PositionNumero::HautDroite => (largeur - 60.0, hauteur - 30.0),
        };

        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["Fnum".into(), taille_police.into()]),
                Operation::new("Td", vec![x.into(), y.into()]),
                Operation::new("Tj", vec![Object::string_literal(numero)]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Content encoding error: {}", e))?;

        ajouter_overlay_page(
            &mut doc,
            page_id,
            content_bytes,
            "Fnum",
            font_id,
            None,
            geo.matrice,
        )?;
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_numeroter(
    input: &Path,
    output: &Path,
    debut: u32,
    position: PositionNumero,
    taille_police: f64,
) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_numeroter_interne(pdf_in, pdf_out, debut, position, taille_police)
    })
}
