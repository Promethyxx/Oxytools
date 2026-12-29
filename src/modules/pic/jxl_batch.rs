use super::*;

/// Source extensions for JXL conversion
pub(super) fn est_source_jxl(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "png" | "webp")
}

/// Converts an image file to lossless JXL (in place, next to the source file).
/// Skips if the .jxl already exists. (oxyj.ps1)
pub fn convertir_jxl_lossless(input: &Path, stem: &str) -> Result<(), String> {
    let out = input.with_file_name(format!("{stem}.jxl"));
    if out.exists() {
        return Ok(()); // already converted
    }

    crate::log_info(&format!(
        "pic::convertir_jxl_lossless | {:?} -> {:?}",
        input, out
    ));

    let img = charger(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    encoder_jxl(&img, &out).map_err(|e| format!("{e} for {:?}", input))
}

/// Converts to JXL into a separate "{folder} jxl" folder.
/// Tries direct encoding first, then falls back to pixel mode. (oxyjf.ps1)
pub fn convertir_jxl_dossier(input: &Path, stem: &str) -> Result<(), String> {
    let parent = input.parent().ok_or("No parent folder")?;
    let dir_name = parent
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    // Do not process files already inside a " jxl" folder
    if dir_name.ends_with(" jxl") {
        return Ok(());
    }

    let jxl_dir = parent
        .parent()
        .unwrap_or(parent)
        .join(format!("{} jxl", dir_name));

    if !jxl_dir.exists() {
        std::fs::create_dir_all(&jxl_dir)
            .map_err(|e| format!("Could not create {:?}: {}", jxl_dir, e))?;
    }

    let out = jxl_dir.join(format!("{}.jxl", stem));

    if out.exists() {
        return Ok(());
    }

    crate::log_info(&format!(
        "pic::convertir_jxl_dossier | {:?} -> {:?}",
        input, out
    ));

    let img = charger(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    encoder_jxl(&img, &out).map_err(|e| format!("{e} for {:?}", input))
}

/// Converts to JXL through a PNG pivot (for problematic files). (oxyjp.ps1)
/// Decodes the image with the image crate (equivalent of System.Drawing in the PS1),
/// saves a temporary PNG, then encodes to JXL.
pub fn convertir_jxl_pivot(input: &Path, stem: &str) -> Result<(), String> {
    let parent = input.parent().ok_or("No parent folder")?;
    let out = parent.join(format!("{}_pivot.jxl", stem));

    if out.exists() {
        return Ok(());
    }

    crate::log_info(&format!(
        "pic::convertir_jxl_pivot | {:?} -> {:?}",
        input, out
    ));

    // Load with the image crate (equivalent of System.Drawing.Bitmap)
    let img = charger(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    // Save as temporary PNG (clean pivot format)
    let temp_png = std::env::temp_dir().join(format!("oxytools_pivot_{}.png", stem));
    img.save(&temp_png)
        .map_err(|e| format!("Could not save pivot PNG: {}", e))?;

    // Reopen the clean PNG and encode to JXL
    let clean_img =
        image::open(&temp_png).map_err(|e| format!("Could not reopen pivot PNG: {}", e))?;

    let result = encoder_jxl(&clean_img, &out).map_err(|e| format!("{e} for {:?}", input));

    // Cleanup
    let _ = std::fs::remove_file(&temp_png);
    result
}

/// Recursively collects image files (jpg, png, webp) in a folder.
pub fn collecter_sources_jxl(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut result = Vec::new();
    collecter_sources_jxl_inner(dir, &mut result);
    result
}

pub(super) fn collecter_sources_jxl_inner(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // Skip " jxl" folders already created
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                if !name.ends_with(" jxl") {
                    collecter_sources_jxl_inner(&path, out);
                }
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str())
                && est_source_jxl(&ext.to_lowercase())
            {
                out.push(path);
            }
        }
    }
}

// ════════════════════════════════════════════════════════════════════════
//  IMAGE WATERMARK — semi-transparent diagonal text
// ════════════════════════════════════════════════════════════════════════
