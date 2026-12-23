use crate::modules::binaries;
use crate::modules::scrap::extract_series_info;
use quick_xml::Reader;
use quick_xml::events::Event;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_XML_COUNT: AtomicUsize = AtomicUsize::new(0);

fn temp_xml_path() -> PathBuf {
    std::env::temp_dir().join(format!(
        "oxytools_tags_{}_{}.xml",
        std::process::id(),
        TEMP_XML_COUNT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// Reads an NFO file and returns a HashMap.
/// Duplicate tags (genre, tag, studio...) are joined with " / ".
pub fn lire_nfo(nfo_path: &Path) -> Result<HashMap<String, String>, String> {
    let file = File::open(nfo_path).map_err(|e| e.to_string())?;
    let mut reader = Reader::from_reader(BufReader::new(file));
    let mut buf = Vec::new();
    let mut data: HashMap<String, Vec<String>> = HashMap::new();
    let mut current_tag = String::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                // quick-xml 0.42+: QName is backed by &str.
                current_tag = e.name().into_inner().to_string();
            }
            Ok(Event::Text(e)) => {
                // BytesText is backed by &str (content still escaped);
                // decode() is gone, entities are resolved via unescape().
                let brut = e.into_inner();
                let text = match quick_xml::escape::unescape(&brut) {
                    Ok(u) => u,
                    Err(_) => brut,
                }
                .trim()
                .to_string();
                if !current_tag.is_empty() && !text.is_empty() {
                    data.entry(current_tag.clone()).or_default().push(text);
                }
            }
            Ok(Event::End(_)) => {
                current_tag.clear();
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("NFO read error: {}", e)),
            _ => {}
        }
        buf.clear();
    }
    // Join multiple values with " / "
    Ok(data.into_iter().map(|(k, v)| (k, v.join(" / "))).collect())
}
/// Creates the temporary XML file for mkvpropedit
fn creer_xml_tags(tags: &HashMap<String, String>) -> String {
    let mut xml = String::from(
        "<?xml version=\"1.0\"?>\n<Tags>\n  <Tag>\n    <Targets><TargetTypeValue>50</TargetTypeValue></Targets>\n",
    );
    for (cle, valeur) in tags {
        if !valeur.is_empty() {
            xml.push_str("    <Simple>\n");
            xml.push_str(&format!("      <Name>{}</Name>\n", cle.to_uppercase()));
            xml.push_str(&format!(
                "      <String>{}</String>\n",
                valeur
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;")
            ));
            xml.push_str("    </Simple>\n");
        }
    }
    xml.push_str("  </Tag>\n</Tags>");
    xml
}
/// Reads the existing Matroska tags of an MKV via ffprobe
fn lire_tags_mkv(mkv_path: &Path) -> HashMap<String, String> {
    let mut tags = HashMap::new();
    let output = binaries::silent_cmd(binaries::get_ffprobe())
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_entries",
            "format_tags",
        ])
        .arg(mkv_path)
        .output();
    if let Ok(out) = output {
        let json_str = String::from_utf8_lossy(&out.stdout);
        // Basic parsing of the "KEY": "VALUE" pairs in the tags block
        // Expected format: "format": { "tags": { "KEY": "VALUE", ... } }
        if let Some(tags_start) = json_str.find("\"tags\"") {
            let bloc = &json_str[tags_start..];
            if let Some(brace) = bloc.find('{') {
                let inner = &bloc[brace + 1..];
                if let Some(end) = inner.find('}') {
                    let content = &inner[..end];
                    // Extract each "key": "value" pair
                    let mut rest = content;
                    while let Some(q1) = rest.find('"') {
                        rest = &rest[q1 + 1..];
                        if let Some(q2) = rest.find('"') {
                            let key = rest[..q2].to_string();
                            rest = &rest[q2 + 1..];
                            // Look for the value after the ":"
                            if let Some(colon) = rest.find(':') {
                                rest = &rest[colon + 1..];
                                if let Some(v1) = rest.find('"') {
                                    rest = &rest[v1 + 1..];
                                    if let Some(v2) = rest.find('"') {
                                        let val = rest[..v2].to_string();
                                        tags.insert(key.to_uppercase(), val);
                                        rest = &rest[v2 + 1..];
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    tags
}

/// 1. Mark a video as watched (adds to existing tags, does not touch the NFO)
pub fn marquer_vu(mkv_path: &Path, _nfo_path: &Path, lang_id: &str) -> Result<(), String> {
    // Read the existing MKV tags via ffprobe
    let mut tags = lire_tags_mkv(mkv_path);

    // Increment playcount (cumulative)
    let pc = tags
        .get("PLAYCOUNT")
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
        + 1;
    tags.insert("PLAYCOUNT".to_string(), pc.to_string());
    tags.insert("WATCHED".to_string(), "true".to_string());
    let watched_label = if lang_id == "fr" { "VU" } else { "WATCHED" };
    tags.insert("KEYWORDS".to_string(), watched_label.to_string());

    // Reinject all tags (existing + watched) into the MKV
    let xml_content = creer_xml_tags(&tags);
    let temp_xml = temp_xml_path();
    std::fs::write(&temp_xml, xml_content).map_err(|e| e.to_string())?;
    let status = binaries::silent_cmd(binaries::get_mkvpropedit())
        .arg(mkv_path)
        .args(["--tags", &format!("global:{}", temp_xml.display())])
        .status()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&temp_xml);
    if status.success() {
        Ok(())
    } else {
        Err("Failed to mark as watched".into())
    }
}
/// 2. Direct modification
pub fn modifier_tag(mkv_path: &Path, tag: &str, valeur: &str) -> Result<(), String> {
    let status = binaries::silent_cmd(binaries::get_mkvpropedit())
        .arg(mkv_path)
        .args(["--edit", "info", "--set", &format!("{}={}", tag, valeur)])
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Tag modification failed".into())
    }
}
/// 3. Full injection from NFO
///    For a series, looks for seasonXX.nfo in the parent folder.
///    For a movie, looks for the NFO with the same name as the file.
pub fn appliquer_tags(mkv_path: &Path, nfo_path: &Path) -> Result<(), String> {
    // Resolve the right NFO depending on movie or series
    let resolved_nfo = resolve_nfo(mkv_path).unwrap_or_else(|| nfo_path.to_path_buf());
    let mut tags = lire_nfo(&resolved_nfo)?;
    // Remove the watch status so it is not overwritten
    tags.remove("playcount");
    tags.remove("watched");
    tags.remove("watchedstatus");
    tags.remove("KEYWORDS"); // Watched status handled separately
    // Rating into COMMENT
    if let Some(rating) = tags.get("value").cloned()
        && let Ok(r) = rating.parse::<f64>()
    {
        let rounded = (r * 10.0).round() / 10.0;
        tags.insert("COMMENT".to_string(), format!("{} / 10", rounded));
    }
    // Year → RELEASETIME
    if let Some(year) = tags.get("year").cloned()
        && !year.is_empty()
    {
        tags.insert("RELEASETIME".to_string(), year);
    }
    // premiered → DATE_RELEASED (year only)
    if let Some(premiered) = tags.remove("premiered")
        && !premiered.is_empty()
    {
        let annee = premiered
            .split('-')
            .next()
            .unwrap_or(&premiered)
            .to_string();
        tags.insert("DATE_RELEASED".to_string(), annee);
    }
    let xml_content = creer_xml_tags(&tags);
    let temp_xml = temp_xml_path();
    std::fs::write(&temp_xml, xml_content).map_err(|e| e.to_string())?;
    let status = binaries::silent_cmd(binaries::get_mkvpropedit())
        .arg(mkv_path)
        .args(["--tags", &format!("global:{}", temp_xml.display())])
        .status()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&temp_xml);
    if status.success() {
        Ok(())
    } else {
        Err("Metadata injection failed".into())
    }
}

/// Resolves the NFO path to use for a given file.
/// Looks in the parent folder first, then in parent/Extras/.
/// - Series → {title}_season01.nfo then season01.nfo (compat)
/// - Movie  → stem.nfo
fn resolve_nfo(mkv_path: &Path) -> Option<std::path::PathBuf> {
    let parent = mkv_path.parent()?;
    let stem = mkv_path.file_stem()?.to_string_lossy();
    let extras_dir = parent.join("Extras");

    let find = |filename: &str| -> Option<std::path::PathBuf> {
        let p = parent.join(filename);
        if p.exists() {
            return Some(p);
        }
        if extras_dir.exists() {
            let p2 = extras_dir.join(filename);
            if p2.exists() {
                return Some(p2);
            }
        }
        None
    };

    if let Some((series_title, season_num)) = extract_series_info(&stem) {
        if let Some(p) = find(&format!("{}_season{:02}.nfo", series_title, season_num)) {
            return Some(p);
        }
        if let Some(p) = find(&format!("season{:02}.nfo", season_num)) {
            return Some(p);
        }
    }
    // Movie
    find(&format!("{}.nfo", stem))
}

/// Resolves the poster path to use for a given file:
/// Looks in the parent folder first, then in parent/Extras/ if it exists.
/// - Series → {title}_seasonXX_poster.jpg then compat season01_poster / season01-poster
/// - Movie  → stem_poster.jpg, stem-poster.jpg, poster.jpg
fn resolve_poster(mkv_path: &Path) -> Option<std::path::PathBuf> {
    let parent = mkv_path.parent()?;
    let stem = mkv_path.file_stem()?.to_string_lossy();
    let posters_dir = parent.join("Extras");

    // Closure that looks for a file in parent first, then in Extras/
    let find = |filename: &str| -> Option<std::path::PathBuf> {
        let p = parent.join(filename);
        if p.exists() {
            return Some(p);
        }
        if posters_dir.exists() {
            let p2 = posters_dir.join(filename);
            if p2.exists() {
                return Some(p2);
            }
        }
        None
    };

    if let Some((series_title, season_num)) = extract_series_info(&stem) {
        // Priority: {title}_seasonXX_poster.jpg
        if let Some(p) = find(&format!(
            "{}_season{:02}_poster.jpg",
            series_title, season_num
        )) {
            return Some(p);
        }
        // Compat: seasonXX_poster.jpg
        if let Some(p) = find(&format!("season{:02}_poster.jpg", season_num)) {
            return Some(p);
        }
        // Legacy compat: seasonXX-poster.jpg
        if let Some(p) = find(&format!("season{:02}-poster.jpg", season_num)) {
            return Some(p);
        }
        return None;
    }

    // Movie
    if let Some(p) = find(&format!("{}_poster.jpg", stem)) {
        return Some(p);
    }
    if let Some(p) = find(&format!("{}-poster.jpg", stem)) {
        return Some(p);
    }
    if let Some(p) = find("poster.jpg") {
        return Some(p);
    }
    None
}

/// 4. Poster-only injection (movie or series)
///    For a series: injects seasonXX-poster.jpg
///    For a movie : injects stem-poster.jpg / poster.jpg
///    No fanart or clearlogo
pub fn ajouter_images_mkv(mkv_path: &Path) -> Result<(), String> {
    let poster_path = match resolve_poster(mkv_path) {
        Some(p) => p,
        None => return Ok(()), // No poster found, nothing to do
    };
    let mime = if poster_path.extension().is_some_and(|e| e == "png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    let status = binaries::silent_cmd(binaries::get_mkvpropedit())
        .arg(mkv_path)
        .args([
            "--attachment-name",
            "cover",
            "--attachment-mime-type",
            mime,
            "--add-attachment",
        ])
        .arg(poster_path)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Poster injection failed".into())
    }
}

/// 4b. Injection of a manually chosen poster (custom override)
pub fn injecter_poster_custom(mkv_path: &Path, poster_path: &Path) -> Result<(), String> {
    let mime = if poster_path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        "image/png"
    } else {
        "image/jpeg"
    };
    let status = binaries::silent_cmd(binaries::get_mkvpropedit())
        .arg(mkv_path)
        .args([
            "--attachment-name",
            "cover",
            "--attachment-mime-type",
            mime,
            "--add-attachment",
            poster_path.to_str().ok_or("invalid path")?,
        ])
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err("Custom poster injection failed".into())
    }
}
pub fn injecter_nfo_et_poster(mkv_path: &Path) -> Result<(), String> {
    // NFO
    if let Some(nfo) = resolve_nfo(mkv_path) {
        appliquer_tags(mkv_path, &nfo)?;
    }
    // Poster only
    ajouter_images_mkv(mkv_path)?;
    Ok(())
}
/// 5b. Remove ALL tags and ALL attachments (full reset)
pub fn supprimer_tous_tags(mkv_path: &Path) -> Result<(), String> {
    let xml_vide = "<?xml version=\"1.0\"?>\n<Tags>\n</Tags>";
    let temp_xml = temp_xml_path();
    std::fs::write(&temp_xml, xml_vide).map_err(|e| e.to_string())?;
    let status = binaries::silent_cmd(binaries::get_mkvpropedit())
        .arg(mkv_path)
        .args([
            "--tags",
            &format!("global:{}", temp_xml.display()),
            "--edit",
            "info",
            "--set",
            "title=",
            "--delete-attachment",
            "mime-type:image/jpeg",
            "--delete-attachment",
            "mime-type:image/png",
        ])
        .status()
        .map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&temp_xml);
    if matches!(status.code(), Some(0 | 1)) {
        Ok(())
    } else {
        Err("Reset failed".into())
    }
}
