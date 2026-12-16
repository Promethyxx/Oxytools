use std::fs;
use std::io::{Seek, Write};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

// ════════════════════════════════════════════════════════════════════════
//  ZIP — via crate `zip`
// ════════════════════════════════════════════════════════════════════════

fn compresser_zip(input: &Path, output: &Path, niveau: u32) -> Result<(), String> {
    let file = fs::File::create(output).map_err(|e| format!("Zip creation error: {}", e))?;
    let mut zip_writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(niveau as i64));

    if input.is_dir() {
        ajouter_dossier_zip(&mut zip_writer, input, input, options)?;
    } else {
        let name = input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        zip_writer
            .start_file(&name, options)
            .map_err(|e| format!("Zip start_file error: {}", e))?;
        let data = fs::read(input).map_err(|e| format!("Read error: {}", e))?;
        zip_writer
            .write_all(&data)
            .map_err(|e| format!("Zip write error: {}", e))?;
    }

    zip_writer
        .finish()
        .map_err(|e| format!("Zip finalization error: {}", e))?;
    Ok(())
}

fn ajouter_dossier_zip<W: Write + Seek>(
    zip_writer: &mut zip::ZipWriter<W>,
    base: &Path,
    current: &Path,
    options: zip::write::SimpleFileOptions,
) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| format!("Folder read error: {}", e))? {
        let entry = entry.map_err(|e| format!("Entry error: {}", e))?;
        let path = entry.path();
        let relative = path.strip_prefix(base).unwrap_or(&path);
        let name = relative.to_string_lossy().replace('\\', "/");

        if path.is_dir() {
            zip_writer
                .add_directory(format!("{}/", name), options)
                .map_err(|e| format!("Zip add_directory error: {}", e))?;
            ajouter_dossier_zip(zip_writer, base, &path, options)?;
        } else {
            zip_writer
                .start_file(&name, options)
                .map_err(|e| format!("Zip start_file error: {}", e))?;
            let data = fs::read(&path).map_err(|e| format!("Read error: {}", e))?;
            zip_writer
                .write_all(&data)
                .map_err(|e| format!("Write error: {}", e))?;
        }
    }
    Ok(())
}

fn extraire_zip(input: &Path, destination: &Path) -> Result<(), String> {
    let file = fs::File::open(input).map_err(|e| format!("Zip open error: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Zip read error: {}", e))?;
    archive
        .extract(destination)
        .map_err(|e| format!("Zip extraction error: {}", e))?;
    Ok(())
}

// ════════════════════════════════════════════════════════════════════════
//  7Z — via crate `sevenz-rust2`
// ════════════════════════════════════════════════════════════════════════

fn compresser_7z(input: &Path, output: &Path, _niveau: u32) -> Result<(), String> {
    sevenz_rust2::compress_to_path(input, output)
        .map_err(|e| format!("7z compression error: {}", e))
}

fn extraire_7z(input: &Path, destination: &Path) -> Result<(), String> {
    sevenz_rust2::decompress_file(input, destination)
        .map_err(|e| format!("7z extraction error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  TAR.GZ — via crates `tar` + `flate2`
// ════════════════════════════════════════════════════════════════════════

fn compresser_tar(input: &Path, output: &Path, niveau: u32) -> Result<(), String> {
    let file = fs::File::create(output).map_err(|e| format!("tar.gz creation error: {}", e))?;
    let encoder = flate2::write::GzEncoder::new(file, flate2::Compression::new(niveau));
    let mut archive = tar::Builder::new(encoder);

    if input.is_dir() {
        let dir_name = input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        archive
            .append_dir_all(&dir_name, input)
            .map_err(|e| format!("Tar folder append error: {}", e))?;
    } else {
        let name = input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let mut f = fs::File::open(input).map_err(|e| format!("Read error: {}", e))?;
        archive
            .append_file(&name, &mut f)
            .map_err(|e| format!("Tar file append error: {}", e))?;
    }

    archive
        .finish()
        .map_err(|e| format!("Tar finalization error: {}", e))?;
    Ok(())
}

fn extraire_tar(input: &Path, destination: &Path) -> Result<(), String> {
    let file = fs::File::open(input).map_err(|e| format!("tar.gz open error: {}", e))?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(destination)
        .map_err(|e| format!("Tar extraction error: {}", e))?;
    Ok(())
}

// ════════════════════════════════════════════════════════════════════════
//  PUBLIC API, same signatures as the previous module
// ════════════════════════════════════════════════════════════════════════

/// Compression: creates an archive (7z, zip, tar)
pub fn compresser(input: &Path, output: &Path, format_archive: &str, niveau: u32) -> bool {
    crate::log_info(&format!(
        "archive::compresser | format={} | level={} | {:?} -> {} | is_dir={}",
        format_archive,
        niveau,
        input,
        output.display(),
        input.is_dir()
    ));
    if input.is_dir() {
        // Count the files to anticipate the duration
        let nb = std::fs::read_dir(input).map(|d| d.count()).unwrap_or(0);
        crate::log_info(&format!(
            "archive::compresser | folder with ~{} entries",
            nb
        ));
    } else {
        let taille = std::fs::metadata(input).map(|m| m.len()).unwrap_or(0);
        crate::log_info(&format!(
            "archive::compresser | file size={} bytes ({:.1} MB)",
            taille,
            taille as f64 / 1_048_576.0
        ));
    }
    let result = match format_archive.to_lowercase().as_str() {
        "zip" => compresser_zip(input, output, niveau),
        "7z" => compresser_7z(input, output, niveau),
        "tar" | "tar.gz" | "tgz" => compresser_tar(input, output, niveau),
        _ => Err(format!("Unsupported archive format: {}", format_archive)),
    };
    match &result {
        Ok(()) => crate::log_info(&format!("archive::compresser OK | {}", output.display())),
        Err(e) => crate::log_error(&format!(
            "archive::compresser FAILED | format={} | {:?} | reason={}",
            format_archive, input, e
        )),
    }
    result.is_ok()
}

/// Extraction: decompresses an archive
pub fn extraire(input: &Path, destination: &Path) -> bool {
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let taille = std::fs::metadata(input).map(|m| m.len()).unwrap_or(0);
    crate::log_info(&format!(
        "archive::extraire | ext={} | size={:.1} MB || {:?} -> {}",
        ext,
        taille as f64 / 1_048_576.0,
        input,
        destination.display()
    ));

    let result = match ext.as_str() {
        "zip" => extraire_zip(input, destination),
        "7z" => extraire_7z(input, destination),
        "gz" | "tgz" => extraire_tar(input, destination),
        "tar" => {
            // uncompressed tar
            fs::File::open(input)
                .map_err(|e| e.to_string())
                .and_then(|f| {
                    let mut archive = tar::Archive::new(f);
                    archive
                        .unpack(destination)
                        .map_err(|e| format!("Tar extraction error: {}", e))
                })
        }
        _ => Err(format!("Unrecognized archive format: .{}", ext)),
    };
    if let Err(e) = &result {
        crate::log_error(&format!(
            "archive::extraire FAILED | ext={} | {:?} | reason={}",
            ext, input, e
        ));
    } else {
        crate::log_info(&format!("archive::extraire OK | {:?}", input));
    }
    result.is_ok()
}

// ════════════════════════════════════════════════════════════════════════
//  ZIP with exclusions (for backup)
// ════════════════════════════════════════════════════════════════════════

fn doit_exclure(relative: &str, exclusions: &[&str]) -> bool {
    let normalized = relative.replace('\\', "/");
    for excl in exclusions {
        let pat = excl.trim_start_matches('/').trim_end_matches('/');
        // Match a full path segment
        if normalized == pat
            || normalized.starts_with(&format!("{}/", pat))
            || normalized.contains(&format!("/{}/", pat))
            || normalized.ends_with(&format!("/{}", pat))
        {
            return true;
        }
    }
    false
}

fn compresser_zip_exclusions(
    input: &Path,
    output: &Path,
    niveau: u32,
    exclusions: &[&str],
) -> Result<(), String> {
    let file = fs::File::create(output).map_err(|e| format!("Zip creation error: {}", e))?;
    let mut zip_writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(niveau as i64));

    if input.is_dir() {
        ajouter_dossier_zip_exclusions(&mut zip_writer, input, input, options, exclusions)?;
    } else {
        let name = input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if !doit_exclure(&name, exclusions) {
            zip_writer
                .start_file(&name, options)
                .map_err(|e| format!("Zip start_file error: {}", e))?;
            let data = fs::read(input).map_err(|e| format!("Read error: {}", e))?;
            zip_writer
                .write_all(&data)
                .map_err(|e| format!("Zip write error: {}", e))?;
        }
    }

    zip_writer
        .finish()
        .map_err(|e| format!("Zip finalization error: {}", e))?;
    Ok(())
}

fn ajouter_dossier_zip_exclusions<W: Write + Seek>(
    zip_writer: &mut zip::ZipWriter<W>,
    base: &Path,
    current: &Path,
    options: zip::write::SimpleFileOptions,
    exclusions: &[&str],
) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| format!("Folder read error: {}", e))? {
        let entry = entry.map_err(|e| format!("Entry error: {}", e))?;
        let path = entry.path();
        let relative = path.strip_prefix(base).unwrap_or(&path);
        let name = relative.to_string_lossy().replace('\\', "/");

        if doit_exclure(&name, exclusions) {
            continue;
        }

        if path.is_dir() {
            zip_writer
                .add_directory(format!("{}/", name), options)
                .map_err(|e| format!("Zip add_directory error: {}", e))?;
            ajouter_dossier_zip_exclusions(zip_writer, base, &path, options, exclusions)?;
        } else {
            zip_writer
                .start_file(&name, options)
                .map_err(|e| format!("Zip start_file error: {}", e))?;
            let data = fs::read(&path).map_err(|e| format!("Read error: {}", e))?;
            zip_writer
                .write_all(&data)
                .map_err(|e| format!("Write error: {}", e))?;
        }
    }
    Ok(())
}

// ════════════════════════════════════════════════════════════════════════
//  BACKUP — dated archive with exclusions (replaces oxyz.ps1)
// ════════════════════════════════════════════════════════════════════════

/// Creates a dated zip (Backup_YYYYMMDD.zip) of the source folder in dest_dir.
/// Excludes .git, .github, target by default.
/// Returns the path of the created zip or an error.
pub fn backup_zip(source: &Path, dest_dir: &Path, exclusions: &[&str]) -> Result<String, String> {
    if !source.exists() {
        return Err(format!("Source not found: {}", source.display()));
    }

    if !dest_dir.exists() {
        fs::create_dir_all(dest_dir)
            .map_err(|e| format!("Could not create {}: {}", dest_dir.display(), e))?;
    }

    let today = jiff::ZonedDateTime::now().strftime("%Y%m%d").to_string();
    let zip_path = dest_dir.join(format!("Backup_{}.zip", today));
    let zip_str = zip_path.to_string_lossy().to_string();

    crate::log_info(&format!(
        "archive::backup_zip | {:?} -> {} | exclusions={:?}",
        source, zip_str, exclusions
    ));

    compresser_zip_exclusions(source, &zip_path, 9, exclusions)?;

    let taille = fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);
    crate::log_info(&format!(
        "archive::backup_zip OK | {} | {:.1} MB",
        zip_str,
        taille as f64 / 1_048_576.0
    ));

    Ok(zip_str)
}

// ════════════════════════════════════════════════════════════════════════
//  MULTI — compresses each subfolder into an archive (replaces oxyzm.ps1)
// ════════════════════════════════════════════════════════════════════════

/// For each direct subfolder of `parent`, creates an archive in the given format
/// in the same parent directory. Returns (successes, errors).
pub fn compresser_multi(parent: &Path, format_archive: &str, niveau: u32) -> (usize, Vec<String>) {
    let mut ok = 0usize;
    let mut erreurs: Vec<String> = Vec::new();

    crate::log_info(&format!(
        "archive::compresser_multi | {:?} | format={} | level={}",
        parent, format_archive, niveau
    ));

    let entries = match fs::read_dir(parent) {
        Ok(e) => e,
        Err(e) => {
            erreurs.push(format!("Could not read {}: {}", parent.display(), e));
            return (ok, erreurs);
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                erreurs.push(format!("Entry error: {}", e));
                continue;
            }
        };
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let output = parent.join(format!("{}.{}", name, format_archive));

        crate::log_info(&format!(
            "archive::compresser_multi | {} -> {}",
            name,
            output.display()
        ));

        if compresser(&path, &output, format_archive, niveau) {
            ok += 1;
        } else {
            erreurs.push(format!("{} → compression failed", name));
        }
    }

    crate::log_info(&format!(
        "archive::compresser_multi DONE | ok={} err={}",
        ok,
        erreurs.len()
    ));

    (ok, erreurs)
}

/// Conversion: changes the format through a temporary folder
pub fn convertir(input: &Path, output: &Path, format_cible: &str) -> bool {
    // One folder per conversion: several run in parallel.
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let work_dir = std::env::temp_dir().join(format!(
        "oxytools_archive_conv_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    // The tar format keeps this folder name as its root.
    let content_dir = work_dir.join(input.file_stem().unwrap_or_default());

    // 1. Extract, 2. Recompress
    let success =
        extraire(input, &content_dir) && compresser(&content_dir, output, format_cible, 6);
    // 3. Clean up
    if work_dir.exists()
        && let Err(e) = fs::remove_dir_all(&work_dir)
    {
        crate::log_warn(&format!("archive::convertir cleanup | {work_dir:?}: {e}"));
    }
    success
}
