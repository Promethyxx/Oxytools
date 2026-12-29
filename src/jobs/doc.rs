use super::*;

pub(super) fn run(batch: &Batch, job: &Job) -> Result<(), String> {
    let fichiers_produits = &batch.fichiers_produits;
    let doc_action = &batch.doc_action;
    let pdf_angle = batch.pdf_angle;
    let pdf_pages = &batch.pdf_pages;
    let pdf_merge_list = &batch.pdf_merge_list;
    let pdf_crop_x = batch.pdf_crop_x;
    let pdf_crop_y = batch.pdf_crop_y;
    let pdf_crop_w = batch.pdf_crop_w;
    let pdf_crop_h = batch.pdf_crop_h;
    let pdf_num_debut = batch.pdf_num_debut;
    let pdf_num_position = &batch.pdf_num_position;
    let pdf_num_taille = batch.pdf_num_taille;
    let pdf_compress_niveau = batch.pdf_compress_niveau;
    let pdf_compress_images = batch.pdf_compress_images;
    let pdf_owner_pass = &batch.pdf_owner_pass;
    let pdf_user_pass = &batch.pdf_user_pass;
    let pdf_allow_print = batch.pdf_allow_print;
    let pdf_allow_copy = batch.pdf_allow_copy;
    let pdf_unlock_pass = &batch.pdf_unlock_pass;
    let pdf_wm_texte = &batch.pdf_wm_texte;
    let pdf_wm_taille = batch.pdf_wm_taille;
    let pdf_wm_opacite = batch.pdf_wm_opacite;
    let pdf_nouvel_ordre = &batch.pdf_nouvel_ordre;
    let pdf_annot_texte = &batch.pdf_annot_texte;
    let pdf_annot_x = batch.pdf_annot_x;
    let pdf_annot_y = batch.pdf_annot_y;
    let pdf_annot_w = batch.pdf_annot_w;
    let pdf_annot_h = batch.pdf_annot_h;
    let pdf_sign_nom = &batch.pdf_sign_nom;
    let pdf_sign_position = &batch.pdf_sign_position;
    let pdf_sign_taille = batch.pdf_sign_taille;
    let input = job.input;
    let output = job.output;
    let stem = job.stem;

    log_info(&format!("Doc: action={} | {:?}", doc_action, input));
    match doc_action.as_str() {
        "Convert" => {
            let format_entree = modules::doc::detecter_format_entree(input);
            let format_sortie = modules::doc::detecter_format_sortie(output);
            log_info(&format!(
                "Doc Convert: input={:?} output={:?}",
                format_entree, format_sortie
            ));
            if modules::doc::convertir_avec_formats(input, output, format_entree, format_sortie) {
                Ok(())
            } else {
                Err(format!(
                    "Convert_avec_formats failed | input={:?} output={:?} | file={:?}",
                    format_entree, format_sortie, input
                ))
            }
        }
        "pdf_split" => match input.parent() {
            None => Err(format!(
                "pdf_split: file has no parent folder | {:?}",
                input
            )),
            Some(parent) => {
                let output_dir = parent.join(format!("{stem}_pages"));
                std::fs::create_dir_all(&output_dir).ok();
                log_info(&format!("Doc pdf_split: output_dir={:?}", output_dir));
                modules::doc::pdf_split(input, &output_dir)
                    .map(|_| ())
                    .map_err(|e| format!("pdf_split failed: {}", e))
            }
        },
        // The first file of the list merges them all.
        "pdf_merge" if pdf_merge_list.first().map(PathBuf::as_path) != Some(input) => Ok(()),
        "pdf_merge" => {
            match input.parent() {
                None => Err(format!(
                    "pdf_merge: file has no parent folder | {:?}",
                    input
                )),
                Some(parent) => {
                    let paths: Vec<&Path> = pdf_merge_list.iter().map(|p| p.as_path()).collect();
                    let output_merge = parent.join("merged_oxytools.pdf");
                    log_info(&format!(
                        "Doc pdf_merge: {} files -> {:?}",
                        paths.len(),
                        output_merge
                    ));
                    let resultat = modules::doc::pdf_merge(&paths, &output_merge)
                        .map_err(|e| format!("pdf_merge failed: {}", e));
                    if resultat.is_ok() {
                        // Merge combines several files into one, so the queue must
                        // switch to this result, otherwise any following operation
                        // (delete pages, etc.) would wrongly run on the original
                        // files instead of the merged one.
                        *fichiers_produits.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(vec![output_merge.clone()]);
                    }
                    resultat
                }
            }
        }
        "pdf_rotate" => utils::parse_pages_spec(pdf_pages).and_then(|pages_opt| {
            log_info(&format!(
                "Doc pdf_rotate: angle={} pages={:?}",
                pdf_angle, pages_opt
            ));
            modules::doc::pdf_rotate(input, output, pdf_angle, pages_opt.as_deref())
                .map_err(|e| format!("pdf_rotate failed: {}", e))
        }),
        "pdf_compress" => {
            log_info(&format!(
                "Doc pdf_compress: level={} images={} | {:?}",
                pdf_compress_niveau, pdf_compress_images, input
            ));
            if pdf_compress_images {
                modules::doc::pdf_compresser_images(input, output, pdf_compress_niveau)
            } else {
                modules::doc::pdf_compresser(input, output, pdf_compress_niveau)
            }
            .map(|_| ())
            .map_err(|e| format!("pdf_compress failed: {}", e))
        }
        "pdf_crop" => utils::parse_pages_spec(pdf_pages).and_then(|pages_opt| {
            log_info(&format!(
                "Doc pdf_crop: x={} y={} w={} h={} pages={:?}",
                pdf_crop_x, pdf_crop_y, pdf_crop_w, pdf_crop_h, pages_opt
            ));
            modules::doc::pdf_crop(
                input,
                output,
                pdf_crop_x,
                pdf_crop_y,
                pdf_crop_w,
                pdf_crop_h,
                pages_opt.as_deref(),
            )
            .map_err(|e| format!("pdf_crop failed: {}", e))
        }),
        "pdf_organize" => utils::parse_pages_spec(pdf_nouvel_ordre).and_then(|pages| {
            let ordre = pages.unwrap_or_default();
            log_info(&format!("Doc pdf_organize: order={:?}", ordre));
            if ordre.is_empty() {
                Err("pdf_organize: empty or invalid order".to_string())
            } else {
                modules::doc::pdf_organiser(input, output, &ordre)
                    .map_err(|e| format!("pdf_organize failed: {}", e))
            }
        }),
        "pdf_delete_pages" => utils::parse_pages_spec(pdf_pages).and_then(|pages| {
            let pages_a_sup = pages.unwrap_or_default();
            log_info(&format!("Doc pdf_delete_pages: pages={:?}", pages_a_sup));
            if pages_a_sup.is_empty() {
                Err("pdf_delete_pages: empty or invalid page list".to_string())
            } else {
                modules::doc::pdf_supprimer_pages(input, output, &pages_a_sup)
                    .map_err(|e| format!("pdf_delete_pages failed: {}", e))
            }
        }),
        "pdf_numbers" => {
            let position = match pdf_num_position.as_str() {
                "BasGauche" => modules::doc::PositionNumero::BasGauche,
                "BasDroite" => modules::doc::PositionNumero::BasDroite,
                "HautCentre" => modules::doc::PositionNumero::HautCentre,
                "HautGauche" => modules::doc::PositionNumero::HautGauche,
                "HautDroite" => modules::doc::PositionNumero::HautDroite,
                _ => modules::doc::PositionNumero::BasCentre,
            };
            log_info(&format!(
                "Doc pdf_numbers: start={} position={} size={}",
                pdf_num_debut, pdf_num_position, pdf_num_taille
            ));
            modules::doc::pdf_numeroter(input, output, pdf_num_debut, position, pdf_num_taille)
                .map_err(|e| format!("pdf_number_pages failed: {}", e))
        }
        "pdf_protect" => {
            log_info(&format!(
                "Doc pdf_protect: print={} copy={}",
                pdf_allow_print, pdf_allow_copy
            ));
            modules::doc::pdf_proteger(
                input,
                output,
                pdf_owner_pass,
                pdf_user_pass,
                pdf_allow_print,
                pdf_allow_copy,
            )
            .map_err(|e| format!("pdf_protect failed: {}", e))
        }
        "pdf_unlock" => {
            log_info("Doc pdf_unlock");
            modules::doc::pdf_dechiffrer(input, output, pdf_unlock_pass)
                .map_err(|e| format!("pdf_unlock failed: {}", e))
        }
        "pdf_repair" => {
            log_info(&format!("Doc pdf_repair: {:?}", input));
            modules::doc::pdf_reparer(input, output)
                .map_err(|e| format!("pdf_repair failed: {}", e))
        }
        "pdf_watermark" => utils::parse_pages_spec(pdf_pages).and_then(|pages_opt| {
            log_info(&format!(
                "Doc pdf_watermark: text='{}' size={} opacity={}",
                pdf_wm_texte, pdf_wm_taille, pdf_wm_opacite
            ));
            modules::doc::pdf_watermark(
                input,
                output,
                pdf_wm_texte,
                pdf_wm_taille,
                pdf_wm_opacite,
                pages_opt.as_deref(),
            )
            .map_err(|e| format!("pdf_watermark failed: {}", e))
        }),
        "pdf_annotate" => utils::parse_pages_spec(pdf_pages).and_then(|pages_opt| {
            log_info(&format!(
                "Doc pdf_annotate: text='{}' x={} y={} w={} h={}",
                pdf_annot_texte, pdf_annot_x, pdf_annot_y, pdf_annot_w, pdf_annot_h
            ));
            modules::doc::pdf_annoter(
                input,
                output,
                pdf_annot_texte,
                modules::doc::RectPct {
                    x: pdf_annot_x,
                    y: pdf_annot_y,
                    largeur: pdf_annot_w,
                    hauteur: pdf_annot_h,
                },
                pages_opt.as_deref(),
            )
            .map_err(|e| format!("pdf_annotate failed: {}", e))
        }),
        "pdf_sign" => utils::parse_pages_spec(pdf_pages).and_then(|pages_opt| {
            let sign_pos = match pdf_sign_position.as_str() {
                "BasGauche" => modules::doc::PositionNumero::BasGauche,
                "BasDroite" => modules::doc::PositionNumero::BasDroite,
                "HautCentre" => modules::doc::PositionNumero::HautCentre,
                "HautGauche" => modules::doc::PositionNumero::HautGauche,
                "HautDroite" => modules::doc::PositionNumero::HautDroite,
                _ => modules::doc::PositionNumero::BasDroite,
            };
            log_info(&format!(
                "Doc pdf_sign: name='{}' position={} size={}",
                pdf_sign_nom, pdf_sign_position, pdf_sign_taille
            ));
            modules::doc::pdf_signer(
                input,
                output,
                pdf_sign_nom,
                sign_pos,
                pdf_sign_taille,
                pages_opt.as_deref(),
            )
            .map_err(|e| format!("pdf_sign failed: {}", e))
        }),
        autre => {
            log_warn(&format!(
                "Doc: unknown action '{}', fallback Convert()",
                autre
            ));
            if modules::doc::convertir(input, output) {
                Ok(())
            } else {
                Err(format!("Convert() fallback failed for {:?}", input))
            }
        }
    }
}
