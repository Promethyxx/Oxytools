use super::*;

pub(super) fn doit_exclure(relative: &str, exclusions: &[&str]) -> bool {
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

// ════════════════════════════════════════════════════════════════════════
//  BACKUP — dated archive with exclusions (replaces oxyz.ps1)
// ════════════════════════════════════════════════════════════════════════

/// Creates a dated zip (Backup_YYYYMMDD_HHMMSS.zip) of the source folder in dest_dir.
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

    let now = jiff::ZonedDateTime::now()
        .strftime("%Y%m%d_%H%M%S")
        .to_string();
    let zip_path = reserver(&dest_dir.join(format!("Backup_{}.zip", now)), false)?;
    let zip_str = zip_path.to_string_lossy().to_string();

    crate::log_info(&format!(
        "archive::backup_zip | {:?} -> {} | exclusions={:?}",
        source, zip_str, exclusions
    ));

    // The backup never includes itself nor the earlier backups stored in the source.
    let root = fs::canonicalize(source).map_err(|e| format!("Source error: {}", e))?;
    let backups = fs::canonicalize(dest_dir).map_err(|e| format!("Destination error: {}", e))?;
    let exclude = |path: &Path, name: &str| {
        let is_backup = || {
            let file = file_name_of(path);
            file.starts_with("Backup_") && file.ends_with(".zip")
        };
        doit_exclure(name, exclusions)
            || (backups == root && path.parent() == Some(root.as_path()) && is_backup())
            || (backups != root && path == backups)
    };
    let mut bytes = 0;
    parcourir(&root, &root, &exclude, &mut |path, _, is_dir| {
        if !is_dir {
            bytes += progress::size_of(path);
        }
        Ok(())
    })?;
    progress::expect(bytes);
    if let Err(e) = compresser_zip(std::slice::from_ref(&root), &zip_path, 9, None, &exclude) {
        liberer(&zip_path);
        return Err(e);
    }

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
        if progress::cancelled() {
            break;
        }
        if !path.is_dir() {
            continue;
        }

        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let output = match reserver(&parent.join(format!("{}.{}", name, format_archive)), false) {
            Ok(output) => output,
            Err(e) => {
                erreurs.push(format!("{name} → {e}"));
                continue;
            }
        };

        crate::log_info(&format!(
            "archive::compresser_multi | {} -> {}",
            name,
            output.display()
        ));

        match compresser(&path, &output, format_archive, niveau) {
            Ok(()) => ok += 1,
            Err(e) => {
                liberer(&output);
                erreurs.push(format!("{name} → {e}"));
            }
        }
    }

    crate::log_info(&format!(
        "archive::compresser_multi DONE | ok={} err={}",
        ok,
        erreurs.len()
    ));

    (ok, erreurs)
}
