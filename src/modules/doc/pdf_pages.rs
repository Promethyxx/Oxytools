use super::*;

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
    let mut fichiers = Vec::new();

    for (i, &page_id) in pages.iter().enumerate() {
        let mut new_doc = Document::with_version(&doc.version);

        let mut objets = vec![page_id];
        if let Ok(page_obj) = doc.get_object(page_id) {
            collecter_references(&doc, page_obj, &mut objets);
        }

        let mut id_map: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
        for &old_id in &objets {
            if !id_map.contains_key(&old_id)
                && let Ok(obj) = doc.get_object(old_id)
            {
                let new_id = new_doc.add_object(obj.clone());
                id_map.insert(old_id, new_id);
            }
        }

        let new_page_id = id_map.get(&page_id).copied().unwrap_or(page_id);
        let pages_id = new_doc.new_object_id();

        if let Ok(Object::Dictionary(dict)) = new_doc.get_object_mut(new_page_id) {
            dict.set("Parent", Object::Reference(pages_id));
        }

        let pages_dict = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(new_page_id)],
            "Count" => Object::Integer(1),
        };
        new_doc
            .objects
            .insert(pages_id, Object::Dictionary(pages_dict));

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

    // Convert non-PDF files to temporary PDF
    let mut documents: Vec<Document> = Vec::new();
    let mut temps: Vec<PathBuf> = Vec::new();
    for path in inputs {
        if est_pdf(path) {
            documents.push(
                Document::load(path)
                    .map_err(|e| format!("Load error {}: {}", path.display(), e))?,
            );
        } else {
            let tmp = vers_pdf_temp(path)?;
            documents.push(
                Document::load(&tmp)
                    .map_err(|e| format!("Temp load error {}: {}", tmp.display(), e))?,
            );
            temps.push(tmp);
        }
    }

    let mut max_id = 1;
    let mut documents_pages = BTreeMap::new();
    let mut documents_objects = BTreeMap::new();
    let mut merged = Document::with_version("1.5");

    for mut doc in documents {
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        for object_id in doc.get_pages().into_values() {
            match doc.get_object(object_id) {
                Ok(object) => {
                    documents_pages.insert(object_id, object.to_owned());
                }
                Err(e) => {
                    for t in &temps {
                        nettoyer_temp(t);
                    }
                    return Err(format!("Page object error: {}", e));
                }
            }
        }
        documents_objects.extend(doc.objects);
    }

    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;

    for (object_id, object) in documents_objects.iter() {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                catalog_object = Some((
                    catalog_object.map_or(*object_id, |(id, _)| id),
                    object.clone(),
                ));
            }
            b"Pages" => {
                if let Ok(dict) = object.as_dict() {
                    let mut dict = dict.clone();
                    if let Some((_, ref old)) = pages_object
                        && let Ok(old_dict) = old.as_dict()
                    {
                        dict.extend(old_dict);
                    }
                    pages_object = Some((
                        pages_object.map_or(*object_id, |(id, _)| id),
                        Object::Dictionary(dict),
                    ));
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                merged.objects.insert(*object_id, object.clone());
            }
        }
    }

    let pages_obj = pages_object.ok_or("Pages node not found")?;
    let catalog_obj = catalog_object.ok_or("Catalog not found")?;

    for (object_id, object) in documents_pages.iter() {
        if let Ok(dict) = object.as_dict() {
            let mut dict = dict.clone();
            dict.set("Parent", pages_obj.0);
            merged.objects.insert(*object_id, Object::Dictionary(dict));
        }
    }

    if let Ok(dict) = pages_obj.1.as_dict() {
        let mut dict = dict.clone();
        dict.set("Count", documents_pages.len() as u32);
        dict.set(
            "Kids",
            documents_pages
                .keys()
                .map(|id| Object::Reference(*id))
                .collect::<Vec<_>>(),
        );
        merged.objects.insert(pages_obj.0, Object::Dictionary(dict));
    }

    if let Ok(dict) = catalog_obj.1.as_dict() {
        let mut dict = dict.clone();
        dict.set("Pages", pages_obj.0);
        dict.remove(b"Outlines");
        merged
            .objects
            .insert(catalog_obj.0, Object::Dictionary(dict));
    }

    merged.trailer.set("Root", catalog_obj.0);
    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();
    merged.compress();

    let result = sauvegarder(&mut merged, output);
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
) -> Result<u64, String> {
    let taille_avant = std::fs::metadata(input).map(|m| m.len()).unwrap_or(0);

    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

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

pub fn pdf_compresser(input: &Path, output: &Path, niveau: u32) -> Result<u64, String> {
    crate::log_info(&format!(
        "pdf_compresser | level={} | {:?} -> {}",
        niveau,
        input,
        output.display()
    ));
    if est_pdf(input) {
        let result = pdf_compresser_interne(input, output, niveau);
        if let Ok(bytes_gagnés) = &result {
            crate::log_info(&format!("pdf_compresser OK | {} bytes saved", bytes_gagnés));
        }
        return result;
    }
    let pdf_tmp = vers_pdf_temp(input)?;
    let result = pdf_compresser_interne(&pdf_tmp, output, niveau);
    nettoyer_temp(&pdf_tmp);
    result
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
        let mediabox = obtenir_mediabox(&doc, page_id).unwrap_or([0.0, 0.0, 595.0, 842.0]);
        let largeur = mediabox[2] - mediabox[0];
        let hauteur = mediabox[3] - mediabox[1];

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

        ajouter_overlay_page(&mut doc, page_id, content_bytes, "Fnum", font_id, None)?;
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
