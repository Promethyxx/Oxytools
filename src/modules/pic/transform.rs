use super::*;

/// Simple rotation (90, 180, 270)
pub fn pivoter(input: &Path, output: &Path, angle: u32) -> Result<(), String> {
    crate::log_info(&format!(
        "pic::pivoter | angle={} | {:?} -> {}",
        angle,
        input,
        output.display()
    ));
    if !matches!(angle, 90 | 180 | 270) {
        crate::log_warn(&format!(
            "pic::pivoter invalid angle {} for {:?}, image unchanged",
            angle, input
        ));
    }
    let res = transformer(input, output, QUALITE_RETOUCHE, |img| {
        Ok(match angle {
            90 => img.rotate90(),
            180 => img.rotate180(),
            270 => img.rotate270(),
            _ => img,
        })
    });
    journaliser("pivoter", input, res)
}

/// Image cropping, coordinates as a percentage of the image
/// x, y = top-left corner (0-100)
/// width, height = crop dimensions (0-100)
pub fn recadrer(
    input: &Path,
    output: &Path,
    x_pct: u32,
    y_pct: u32,
    width_pct: u32,
    height_pct: u32,
) -> Result<(), String> {
    crate::log_info(&format!(
        "pic::recadrer | x={}% y={}% w={}% h={}% | {:?} -> {}",
        x_pct,
        y_pct,
        width_pct,
        height_pct,
        input,
        output.display()
    ));
    let res = transformer(input, output, QUALITE_RETOUCHE, |img| {
        let (img_w, img_h) = (img.width(), img.height());

        // Convert percentages to pixels
        let x = (img_w * x_pct) / 100;
        let y = (img_h * y_pct) / 100;
        let width = (img_w * width_pct) / 100;
        let height = (img_h * height_pct) / 100;

        // Check bounds
        if x + width > img_w || y + height > img_h {
            return Err(format!(
                "crop out of bounds | image={img_w}x{img_h} | crop x={x} y={y} w={width} h={height}"
            ));
        }
        Ok(img.crop_imm(x, y, width, height))
    });
    journaliser("recadrer", input, res)
}

/// Target dimensions; a zero side follows the aspect ratio of the image
pub(super) fn dimensions_cibles(img: &DynamicImage, width: u32, height: u32) -> (u32, u32) {
    let proportion = |cote: u32, de: u32, vers: u32| {
        let valeur = (u64::from(cote) * u64::from(vers) + u64::from(de) / 2) / u64::from(de.max(1));
        u32::try_from(valeur).unwrap_or(u32::MAX).max(1)
    };
    match (width, height) {
        (0, 0) => (img.width(), img.height()),
        (w, 0) => (w, proportion(img.height(), img.width(), w)),
        (0, h) => (proportion(img.width(), img.height(), h), h),
        (w, h) => (w, h),
    }
}

/// Resizes to a specific width/height in pixels; 0 keeps the aspect ratio
pub fn redimensionner_pixels(
    input: &Path,
    output: &Path,
    target_width: u32,
    target_height: u32,
) -> Result<(), String> {
    crate::log_info(&format!(
        "pic::redimensionner_pixels | {}x{} | {:?} -> {}",
        target_width,
        target_height,
        input,
        output.display()
    ));
    let res = redimensionner(input, output, target_width, target_height, QUALITE_RETOUCHE);
    journaliser("redimensionner_pixels", input, res)
}

/// Resizes then saves with the given quality (1-10)
pub fn convertir_redimensionne(
    input: &Path,
    output: &Path,
    width: u32,
    height: u32,
    qualite: u32,
) -> Result<(), String> {
    let res = redimensionner(input, output, width, height, pourcent_qualite(qualite));
    journaliser("convertir_redimensionne", input, res)
}

pub(super) fn redimensionner(
    input: &Path,
    output: &Path,
    width: u32,
    height: u32,
    qualite: u8,
) -> Result<(), String> {
    transformer(input, output, qualite, |img| {
        let (w, h) = dimensions_cibles(&img, width, height);
        Ok(img.resize_exact(w, h, FilterType::Lanczos3))
    })
}

/// Resizes to reach a maximum file size (in KB)
/// Shrinks progressively until the target size is reached
pub fn redimensionner_poids(input: &Path, output: &Path, max_size_kb: u32) -> Result<(), String> {
    crate::log_info(&format!(
        "pic::redimensionner_poids | max={}KB | {:?} -> {}",
        max_size_kb,
        input,
        output.display()
    ));
    let max_size_bytes = max_size_kb as u64 * 1024;
    let taille_fichier = |path: &Path| std::fs::metadata(path).map(|m| m.len()).unwrap_or(u64::MAX);

    // Already small enough in the right format: nothing to re-encode
    if extension_de(input) == extension_de(output) && taille_fichier(input) <= max_size_bytes {
        return journaliser(
            "redimensionner_poids",
            input,
            std::fs::copy(input, output)
                .map(drop)
                .map_err(|e| e.to_string()),
        );
    }

    let img = match charger(input) {
        Ok(i) => i,
        Err(e) => {
            return journaliser(
                "redimensionner_poids",
                input,
                Err(format!("could not open the file: {e}")),
            );
        }
    };

    let (orig_w, orig_h) = (img.width(), img.height());
    let animation = match lire_animation(input, output) {
        Ok(a) => a,
        Err(e) => {
            return journaliser(
                "redimensionner_poids",
                input,
                Err(format!("could not read the file: {e}")),
            );
        }
    };
    let avec_perte =
        animation.is_none() && matches!(extension_de(output).as_str(), "jpg" | "jpeg" | "webp");
    let mut meta = metadonnees(input);
    // A large EXIF block would eat the whole budget
    meta.exif = meta.exif.filter(|e| (e.len() as u64) < max_size_bytes / 10);

    // Phase A (JPEG and WebP): lower the quality at unchanged dimensions
    // before touching the image size, which is usually enough
    // without ever visibly shrinking the image.
    if avec_perte {
        for qualite in (1..=10).rev() {
            if enregistrer(&img, output, pourcent_qualite(qualite), meta.clone()).is_ok() {
                let taille = taille_fichier(output);
                crate::log_info(&format!(
                    "pic::redimensionner_poids quality={} -> {}KB (target={}KB)",
                    qualite * 10,
                    taille / 1024,
                    max_size_kb
                ));
                if taille <= max_size_bytes {
                    return Ok(());
                }
            }
        }
    }

    // Phase B: progressive dimension reduction in 10% steps rather
    // than integer ratios (1/2, 1/3...) which compressed far more
    // than necessary. A lossy format was already tried at full size in phase A.
    let depart = if avec_perte { 9 } else { 10 };
    for pourcent in (1..=depart).rev().map(|p| p * 10) {
        let new_w = (orig_w * pourcent) / 100;
        let new_h = (orig_h * pourcent) / 100;

        if pourcent < 100 && (new_w < 10 || new_h < 10) {
            crate::log_warn(&format!(
                "pic::redimensionner_poids too small at {}% ({}x{}) for {:?}",
                pourcent, new_w, new_h, input
            ));
            break;
        }

        let reduire = |i: DynamicImage| {
            Ok(if pourcent == 100 {
                i
            } else {
                i.resize(new_w, new_h, FilterType::Lanczos3)
            })
        };
        // 60% quality, reasonable once resized
        let sauvegarde = match &animation {
            Some(images) => ecrire_animation(images.clone(), output, 60, meta.clone(), reduire),
            None => reduire(img.clone()).and_then(|i| enregistrer(&i, output, 60, meta.clone())),
        };

        if sauvegarde.is_ok() {
            let taille = taille_fichier(output);
            crate::log_info(&format!(
                "pic::redimensionner_poids {}% -> {}KB (target={}KB)",
                pourcent,
                taille / 1024,
                max_size_kb
            ));
            if taille <= max_size_bytes {
                return Ok(());
            }
        }
    }

    // Failure: do not leave an oversized output file while the job is
    // reported as failed, otherwise the caller believes no file was
    // produced while the last (too large) attempt remains on disk.
    let _ = std::fs::remove_file(output);
    journaliser(
        "redimensionner_poids",
        input,
        Err(format!("could not reach {max_size_kb} KB")),
    )
}

// === FUNCTIONS FOR SPECIAL FORMATS ===

/// Enlarges the image by an integer factor (2x, 3x, 4x).
/// Uses Lanczos3 for decent quality.
pub fn upscale(input: &Path, output: &Path, factor: u32) -> Result<(), String> {
    let factor = factor.clamp(2, 8);
    crate::log_info(&format!(
        "pic::upscale | factor={}x | {:?} -> {}",
        factor,
        input,
        output.display()
    ));
    let res = transformer(input, output, QUALITE_RETOUCHE, |img| {
        let (new_w, new_h) = (img.width() * factor, img.height() * factor);
        Ok(img.resize_exact(new_w, new_h, FilterType::Lanczos3))
    });
    journaliser("upscale", input, res)
}

// ════════════════════════════════════════════════════════════════════════
//  HTML TO IMAGE — converts an HTML file to a PNG image
// ════════════════════════════════════════════════════════════════════════
