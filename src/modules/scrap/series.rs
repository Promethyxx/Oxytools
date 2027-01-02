use super::*;

/// Parses a file name and returns (cleaned_title, season_number)
/// Supports S01E01, s01e01, 01x01, 1x01
/// Returns None if no series pattern is detected.
pub fn extract_series_info(filename: &str) -> Option<(String, u32)> {
    if let Some(caps) = RE_SERIES.captures(filename) {
        let raw_title = caps.get(1)?.as_str();
        let season_num: u32 = if let Some(s) = caps.get(2) {
            s.as_str().parse().unwrap_or(1)
        } else if let Some(s) = caps.get(3) {
            s.as_str().parse().unwrap_or(1)
        } else {
            1
        };
        // Clean the title: replace . _ - with spaces, trim
        let title = raw_title
            .replace(['.', '_', '-'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        Some((title, season_num))
    } else {
        None
    }
}

/// Collects the unique season numbers found in a list of files.
/// If `paths` contains a folder, scans it recursively.
pub fn collect_season_numbers(paths: &[PathBuf]) -> BTreeSet<u32> {
    let mut seasons = BTreeSet::new();
    for path in paths {
        if crate::utils::is_loop(path) {
            continue;
        }
        if path.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                let subpaths: Vec<PathBuf> =
                    entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
                seasons.extend(collect_season_numbers(&subpaths));
            }
        } else {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            if let Some((_, n)) = extract_series_info(&stem) {
                seasons.insert(n);
            }
        }
    }
    seasons
}

/// Recursively scans a folder and returns all files.
pub(super) fn walk_dir(dir: &PathBuf) -> Vec<PathBuf> {
    let mut result = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if crate::utils::is_loop(&path) {
                continue;
            }
            if path.is_dir() {
                result.extend(walk_dir(&path));
            } else {
                result.push(path);
            }
        }
    }
    result
}

/// Detects whether a list of files/folders is a series.
/// Returns (cleaned_title, seasons_present) or None if no series pattern.
pub fn detect_series(paths: &[PathBuf]) -> Option<(String, BTreeSet<u32>)> {
    // Flatten: folders → all their files recursively
    let mut all_files: Vec<PathBuf> = Vec::new();
    for path in paths {
        if path.is_dir() {
            all_files.extend(walk_dir(path));
        } else {
            all_files.push(path.clone());
        }
    }

    // Find the first matching file and collect all seasons
    let mut title_found: Option<String> = None;
    let mut seasons = BTreeSet::new();
    for file in &all_files {
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        if let Some((title, season_num)) = extract_series_info(&stem) {
            if title_found.is_none() {
                title_found = Some(title);
            }
            seasons.insert(season_num);
        }
    }

    if let Some(title) = title_found
        && !seasons.is_empty()
    {
        return Some((title, seasons));
    }
    None
}
