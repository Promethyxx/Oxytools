use super::*;

pub(super) fn run(batch: &Batch, job: &Job, ico_written: &mut Vec<PathBuf>) -> Result<(), String> {
    let fmt = &batch.fmt;
    let ratio = batch.ratio;
    let img_action = &batch.img_action;
    let jxl_mode = &batch.jxl_mode;
    let angle = batch.angle;
    let crop_x = batch.crop_x;
    let crop_y = batch.crop_y;
    let crop_w = batch.crop_w;
    let crop_h = batch.crop_h;
    let resize_w = batch.resize_w;
    let resize_h = batch.resize_h;
    let resize_kb = batch.resize_kb;
    let img_wm_texte = &batch.img_wm_texte;
    let img_wm_taille = batch.img_wm_taille;
    let img_wm_opacite = batch.img_wm_opacite;
    let img_meme_top = &batch.img_meme_top;
    let img_meme_bottom = &batch.img_meme_bottom;
    let img_upscale_factor = batch.img_upscale_factor;
    let ico_sizes = &batch.ico_sizes;
    let convert_resize_w = batch.convert_resize_w;
    let convert_resize_h = batch.convert_resize_h;
    let input = job.input;
    let output = job.output;
    let stem = job.stem;
    let image = job.image;

    log_info(&format!(
        "Image: action={} fmt={} ratio={} | {:?}",
        img_action, fmt, ratio, input
    ));
    let done = match img_action.as_str() {
        "Convert" => {
            // If JXL format, dispatch according to jxl_mode
            if fmt.to_uppercase() == "JXL" {
                match jxl_mode.as_str() {
                    "folder" => modules::pic::convertir_jxl_dossier(input, stem),
                    "pivot" => modules::pic::convertir_jxl_pivot(input, stem),
                    _ => modules::pic::convertir_jxl_lossless(input, stem),
                }
            } else if fmt.to_uppercase() == "ICO" {
                // ICO: one file per size
                log_info(&format!("Image ICO: sizes={:?}", ico_sizes));
                match input.parent() {
                    None => Err(format!("ICO: file has no parent folder | {:?}", input)),
                    Some(parent) => {
                        let mut failed = Vec::new();
                        for &(w, h) in ico_sizes {
                            let wanted = parent.join(format!("{stem}_{w}x{h}.ico"));
                            let ico_out = match modules::archive::reserver(&wanted, false) {
                                Ok(path) => path,
                                Err(e) => {
                                    log_error(&e);
                                    failed.push(format!("{w}x{h}: {e}"));
                                    continue;
                                }
                            };
                            log_info(&format!("ICO entry: {}x{} -> {:?}", w, h, ico_out));
                            match modules::pic::generer_ico_multi(input, &ico_out, &[(w, h)]) {
                                Ok(()) => ico_written.push(ico_out),
                                Err(e) => {
                                    let _ = std::fs::remove_file(&ico_out);
                                    failed.push(format!("{w}x{h}: {e}"));
                                }
                            }
                        }
                        if failed.is_empty() {
                            Ok(())
                        } else {
                            Err(format!("ICO: {}", failed.join(", ")))
                        }
                    }
                }
            } else if convert_resize_w > 0 || convert_resize_h > 0 {
                // Resize while converting
                log_info(&format!(
                    "Image Convert+resize: {}x{} fmt={}",
                    convert_resize_w, convert_resize_h, fmt
                ));
                modules::pic::convertir_redimensionne(
                    input,
                    output,
                    convert_resize_w,
                    convert_resize_h,
                    ratio,
                )
            } else {
                modules::pic::compresser(input, output, ratio)
            }
        }
        "resize" => {
            log_info(&format!(
                "Image resize: w={} h={} kb={}",
                resize_w, resize_h, resize_kb
            ));
            if resize_w > 0 || resize_h > 0 {
                if resize_kb > 0 {
                    // Lossless step before the size search; GIF and the
                    // other lossless formats keep their own
                    let ext = match modules::pic::format_conserve(output) {
                        e if matches!(e.as_str(), "jpg" | "jpeg" | "webp") => "png".to_string(),
                        e => e,
                    };
                    let mut temp_name = output.as_os_str().to_os_string();
                    temp_name.push(format!("_temp.{ext}"));
                    let temp = PathBuf::from(temp_name);
                    let done =
                        modules::pic::redimensionner_pixels(input, &temp, resize_w, resize_h)
                            .and_then(|()| {
                                modules::pic::redimensionner_poids(&temp, output, resize_kb)
                            });
                    let _ = std::fs::remove_file(&temp);
                    done
                } else {
                    modules::pic::redimensionner_pixels(input, output, resize_w, resize_h)
                }
            } else if resize_kb > 0 {
                modules::pic::redimensionner_poids(input, output, resize_kb)
            } else {
                log_warn("Image resize: no size given, converting only");
                modules::pic::convertir(input, output)
            }
        }
        "rotate" => {
            log_info(&format!("Image rotate: angle={}", angle));
            modules::pic::pivoter(input, output, angle)
        }
        "crop" => {
            log_info(&format!(
                "Image crop: x={} y={} w={} h={}",
                crop_x, crop_y, crop_w, crop_h
            ));
            modules::pic::recadrer(input, output, crop_x, crop_y, crop_w, crop_h)
        }
        "watermark" => {
            log_info(&format!(
                "Image watermark: text='{}' size={} opacity={}",
                img_wm_texte, img_wm_taille, img_wm_opacite
            ));
            modules::pic::watermark(input, output, img_wm_texte, img_wm_taille, img_wm_opacite)
        }
        "meme" => {
            log_info(&format!(
                "Image meme: top='{}' bottom='{}'",
                img_meme_top, img_meme_bottom
            ));
            modules::pic::meme(input, output, img_meme_top, img_meme_bottom)
        }
        "upscale" => {
            log_info(&format!("Image upscale: factor={}x", img_upscale_factor));
            modules::pic::upscale(input, output, img_upscale_factor)
        }
        "exif" => modules::pic::supprimer_exif(input, output),
        "html_to_image" => {
            log_info(&format!("Image html_to_image: {:?} -> {:?}", input, output));
            modules::pic::html_to_image(input, output, 1024)
        }
        autre => {
            log_warn(&format!(
                "Image: unknown action '{}', fallback compresser",
                autre
            ));
            modules::pic::compresser(input, output, ratio)
        }
    };
    done.inspect_err(|_| {
        if image {
            let _ = std::fs::remove_file(output);
        }
    })
}
