//! In-place edits of MKV files with mkvpropedit, and the snapshot that undoes them.

use crate::modules::binaries;
use crate::modules::tag;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_COUNT: AtomicUsize = AtomicUsize::new(0);

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Track {
    /// mkvpropedit selector, such as `track:a2`.
    pub selector: String,
    pub default: bool,
    pub forced: bool,
    pub language: String,
    pub name: String,
}

#[derive(Serialize, Deserialize)]
struct Picture {
    name: String,
    mime: String,
    file: String,
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    title: String,
    tags: BTreeMap<String, String>,
    tracks: Vec<Track>,
    chapters: String,
    pictures: Vec<Picture>,
}

/// What to change on one track of every file; `None` keeps the current value.
#[derive(Default)]
pub struct TrackEdit {
    /// `v`, `a` or `s`.
    pub kind: String,
    pub number: u32,
    pub default: Option<bool>,
    pub forced: Option<bool>,
    pub language: Option<String>,
    pub name: Option<String>,
}

fn temp_path(extension: &str) -> PathBuf {
    crate::utils::temp_dir().join(format!(
        "oxytools_mkv_{}_{}.{extension}",
        std::process::id(),
        TEMP_COUNT.fetch_add(1, Ordering::Relaxed)
    ))
}

fn run_propedit(mut command: Command) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|e| format!("mkvpropedit failed to start: {e}"))?;
    // 1 is a warning: the file is written.
    if matches!(output.status.code(), Some(0 | 1)) {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }
}

fn propedit(file: &Path) -> Command {
    let mut command = binaries::silent_cmd(binaries::get_mkvpropedit());
    command.arg(file);
    command
}

fn identify(file: &Path) -> Result<Value, String> {
    let output = binaries::silent_cmd(binaries::get_mkvmerge())
        .arg("-J")
        .arg(file)
        .output()
        .map_err(|e| format!("mkvmerge failed to start: {e}"))?;
    let json: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    if json["container"]["type"].as_str() != Some("Matroska") {
        return Err("not a Matroska file".into());
    }
    Ok(json)
}

fn probe(file: &Path, what: &str) -> Result<Value, String> {
    let output = binaries::silent_cmd(binaries::get_ffprobe())
        .args(["-v", "error", "-print_format", "json", what])
        .arg(file)
        .output()
        .map_err(|e| format!("ffprobe failed to start: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())
}

fn tracks_of(info: &Value) -> Vec<Track> {
    let mut counts = BTreeMap::new();
    info["tracks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|track| {
            let kind = match track["type"].as_str()? {
                "video" => 'v',
                "audio" => 'a',
                "subtitles" => 's',
                _ => return None,
            };
            let number = counts.entry(kind).or_insert(0);
            *number += 1;
            let properties = &track["properties"];
            let text = |key: &str| properties[key].as_str().unwrap_or_default().to_string();
            let ietf = text("language_ietf");
            Some(Track {
                selector: format!("track:{kind}{number}"),
                default: properties["default_track"].as_bool().unwrap_or(false),
                forced: properties["forced_track"].as_bool().unwrap_or(false),
                language: if ietf.is_empty() {
                    text("language")
                } else {
                    ietf
                },
                name: text("track_name"),
            })
        })
        .collect()
}

fn title_of(info: &Value) -> String {
    info["container"]["properties"]["title"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// Global tags, without the segment title and what the muxer writes by itself.
pub fn read_tags(file: &Path) -> Result<BTreeMap<String, String>, String> {
    let title = title_of(&identify(file)?);
    let json = probe(file, "-show_format")?;
    Ok(json["format"]["tags"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| Some((k.to_uppercase(), v.as_str()?.to_string())))
        .filter(|(k, v)| {
            !matches!(k.as_str(), "ENCODER" | "CREATION_TIME") && !(k == "TITLE" && *v == title)
        })
        .collect())
}

fn write_tags(file: &Path, tags: &BTreeMap<String, String>) -> Result<(), String> {
    let xml = temp_path("xml");
    let tags = tags.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    std::fs::write(&xml, tag::creer_xml_tags(&tags)).map_err(|e| e.to_string())?;
    let mut argument = OsString::from("global:");
    argument.push(&xml);
    let mut command = propedit(file);
    command.arg("--tags").arg(argument);
    let result = run_propedit(command);
    let _ = std::fs::remove_file(&xml);
    result
}

/// Sets the given global tags and keeps the others; an empty value removes the tag.
pub fn set_fields(file: &Path, fields: &[(String, String)]) -> Result<(), String> {
    let mut tags = read_tags(file)?;
    for (name, value) in fields {
        let name = name.trim().to_uppercase();
        if name.is_empty() {
            continue;
        }
        if value.is_empty() {
            tags.remove(&name);
        } else {
            tags.insert(name, value.clone());
        }
    }
    write_tags(file, &tags)
}

fn flag(value: bool) -> &'static str {
    if value { "1" } else { "0" }
}

pub fn edit_track(file: &Path, edit: &TrackEdit) -> Result<(), String> {
    let tracks = tracks_of(&identify(file)?);
    let selector = format!("track:{}{}", edit.kind, edit.number);
    if !tracks.iter().any(|t| t.selector == selector) {
        return Err(format!("no {selector} in this file"));
    }
    let mut command = propedit(file);
    // Only one default track per type: the others lose the flag.
    if edit.default == Some(true) {
        let same_kind = format!("track:{}", edit.kind);
        for other in tracks
            .iter()
            .filter(|t| t.selector.starts_with(&same_kind) && t.selector != selector)
        {
            command.args(["--edit", &other.selector, "--set", "flag-default=0"]);
        }
    }
    command.args(["--edit", &selector]);
    let mut changed = false;
    for (property, value) in [("flag-default", edit.default), ("flag-forced", edit.forced)] {
        if let Some(value) = value {
            command.args(["--set", &format!("{property}={}", flag(value))]);
            changed = true;
        }
    }
    if let Some(language) = &edit.language {
        command.args(["--set", &format!("language={language}")]);
        changed = true;
    }
    match edit.name.as_deref() {
        Some("") => {
            command.args(["--delete", "name"]);
            changed = true;
        }
        Some(name) => {
            command.args(["--set", &format!("name={name}")]);
            changed = true;
        }
        None => {}
    }
    if !changed {
        return Err("nothing to change".into());
    }
    run_propedit(command)
}

fn timestamp(seconds: f64) -> String {
    let millis = (seconds.max(0.0) * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        millis / 3_600_000,
        millis / 60_000 % 60,
        millis / 1000 % 60,
        millis % 1000
    )
}

/// The simple `CHAPTERnn=` format that mkvpropedit reads.
fn chapter_text(chapters: &[(f64, String)]) -> String {
    chapters
        .iter()
        .enumerate()
        .map(|(i, (start, name))| {
            let n = i + 1;
            format!(
                "CHAPTER{n:02}={}\nCHAPTER{n:02}NAME={name}\n",
                timestamp(*start)
            )
        })
        .collect()
}

pub fn read_chapters(file: &Path) -> Result<String, String> {
    let json = probe(file, "-show_chapters")?;
    let chapters: Vec<(f64, String)> = json["chapters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| {
            Some((
                c["start_time"].as_str()?.parse().ok()?,
                c["tags"]["title"].as_str().unwrap_or_default().to_string(),
            ))
        })
        .collect();
    Ok(chapter_text(&chapters))
}

/// Replaces the chapters; an empty text removes them.
pub fn set_chapters(file: &Path, text: &str) -> Result<(), String> {
    let mut command = propedit(file);
    command.arg("--chapters");
    if text.trim().is_empty() {
        command.arg("");
        return run_propedit(command);
    }
    let path = temp_path("txt");
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    command.arg(&path);
    let result = run_propedit(command);
    let _ = std::fs::remove_file(&path);
    result
}

/// One chapter every `minutes`, named by number.
pub fn interval_chapters(duration: f64, minutes: u32) -> String {
    let step = f64::from(minutes.max(1)) * 60.0;
    let mut chapters = Vec::new();
    let mut start = 0.0;
    while start < duration {
        chapters.push((start, format!("Chapter {}", chapters.len() + 1)));
        start += step;
    }
    chapter_text(&chapters)
}

/// Writes `<name>.chapters.txt` next to the file.
pub fn export_chapters(file: &Path) -> Result<PathBuf, String> {
    let text = read_chapters(file)?;
    if text.is_empty() {
        return Err("no chapters".into());
    }
    let output = crate::modules::archive::reserver(&file.with_extension("chapters.txt"), false)?;
    std::fs::write(&output, text).map_err(|e| e.to_string())?;
    Ok(output)
}

fn snapshot_dir(root: &Path, file: &Path) -> PathBuf {
    let full = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
    let key: String = Sha256::digest(full.as_os_str().as_encoded_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect();
    root.join(key)
}

fn save_pictures(file: &Path, dir: &Path) -> Result<Vec<Picture>, String> {
    let json = probe(file, "-show_streams")?;
    let mut pictures = Vec::new();
    for stream in json["streams"].as_array().into_iter().flatten() {
        if stream["disposition"]["attached_pic"].as_i64() != Some(1) {
            continue;
        }
        let Some(index) = stream["index"].as_u64() else {
            continue;
        };
        let text = |key: &str| stream["tags"][key].as_str().unwrap_or_default().to_string();
        let saved = format!("picture{index}");
        let output = binaries::silent_cmd(binaries::get_ffmpeg())
            .args(["-v", "error", "-y", "-i"])
            .arg(file)
            .args([
                "-map",
                &format!("0:{index}"),
                "-c",
                "copy",
                "-frames:v",
                "1",
            ])
            .args(["-update", "1", "-f", "image2"])
            .arg(dir.join(&saved))
            .output()
            .map_err(|e| format!("ffmpeg failed to start: {e}"))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        pictures.push(Picture {
            name: text("filename"),
            mime: text("mimetype"),
            file: saved,
        });
    }
    Ok(pictures)
}

/// Saves what an edit can overwrite. Only the last snapshot of a file is kept.
pub fn backup(root: &Path, file: &Path) -> Result<(), String> {
    let info = identify(file)?;
    let dir = snapshot_dir(root, file);
    // The earlier snapshot is only replaced by a complete one.
    let fresh = dir.with_extension("new");
    if fresh.exists() {
        std::fs::remove_dir_all(&fresh).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(&fresh).map_err(|e| e.to_string())?;
    let written = write_snapshot(file, &info, &fresh).and_then(|()| {
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&fresh, &dir).map_err(|e| e.to_string())
    });
    if written.is_err() {
        let _ = std::fs::remove_dir_all(&fresh);
    }
    written
}

fn write_snapshot(file: &Path, info: &Value, dir: &Path) -> Result<(), String> {
    let snapshot = Snapshot {
        title: title_of(info),
        tags: read_tags(file)?,
        tracks: tracks_of(info),
        chapters: read_chapters(file)?,
        pictures: save_pictures(file, dir)?,
    };
    let json = serde_json::to_vec(&snapshot).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("snapshot.json"), json).map_err(|e| e.to_string())
}

/// Puts the file back as it was before the last edit.
pub fn restore(root: &Path, file: &Path) -> Result<(), String> {
    let dir = snapshot_dir(root, file);
    let json = std::fs::read(dir.join("snapshot.json"))
        .map_err(|e| format!("no backup for this file: {e}"))?;
    let snapshot: Snapshot = serde_json::from_slice(&json).map_err(|e| e.to_string())?;
    let info = identify(file)?;

    let mut command = propedit(file);
    command.args(["--edit", "info", "--set"]);
    command.arg(format!("title={}", snapshot.title));
    let current = tracks_of(&info);
    for track in &snapshot.tracks {
        let Some(now) = current.iter().find(|t| t.selector == track.selector) else {
            continue;
        };
        command.args(["--edit", &track.selector]);
        command.args(["--set", &format!("flag-default={}", flag(track.default))]);
        command.args(["--set", &format!("flag-forced={}", flag(track.forced))]);
        // Writing an unchanged language would turn `fre` into `fr`.
        if now.language != track.language && !track.language.is_empty() {
            command.args(["--set", &format!("language={}", track.language)]);
        }
        if !track.name.is_empty() {
            command.args(["--set", &format!("name={}", track.name)]);
        } else if !now.name.is_empty() {
            command.args(["--delete", "name"]);
        }
    }
    let mimes: std::collections::BTreeSet<&str> = info["attachments"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["content_type"].as_str())
        .filter(|m| m.starts_with("image/"))
        .collect();
    for mime in mimes {
        command.args(["--delete-attachment", &format!("mime-type:{mime}")]);
    }
    for picture in &snapshot.pictures {
        command.args(["--attachment-name", &picture.name]);
        command.args(["--attachment-mime-type", &picture.mime]);
        command.arg("--add-attachment").arg(dir.join(&picture.file));
    }
    run_propedit(command)?;
    write_tags(file, &snapshot.tags)?;
    set_chapters(file, &snapshot.chapters)
}

#[cfg(test)]
#[path = "mkv_tests.rs"]
mod tests;
