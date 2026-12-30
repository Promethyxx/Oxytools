//! Duration, codec and size of the loaded files, read in the background.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Details {
    pub size: String,
    pub duration: String,
    pub codec: String,
}

#[derive(Default)]
struct Entry {
    stamp: (u64, Option<SystemTime>),
    details: Details,
}

#[derive(Default, Clone)]
pub struct Cache(Arc<Mutex<HashMap<PathBuf, Entry>>>);

impl Cache {
    /// What is known about `file`; a new or changed file is read again.
    pub fn get(&self, file: &Path, ready: impl FnOnce() + Send + 'static) -> Details {
        let Ok(meta) = std::fs::metadata(file) else {
            return Details::default();
        };
        if meta.is_dir() {
            return Details::default();
        }
        let stamp = (meta.len(), meta.modified().ok());
        let mut entries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = entries.get(file)
            && entry.stamp == stamp
        {
            return entry.details.clone();
        }
        let details = Details {
            size: super::media_info::size(meta.len()),
            ..Default::default()
        };
        entries.insert(
            file.to_path_buf(),
            Entry {
                stamp,
                details: details.clone(),
            },
        );
        let cache = self.clone();
        let file = file.to_path_buf();
        std::thread::spawn(move || {
            let Some((duration, codec)) = probe(&file) else {
                return;
            };
            if let Some(entry) = cache
                .0
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_mut(&file)
            {
                entry.details.duration = duration;
                entry.details.codec = codec;
            }
            ready();
        });
        details
    }
}

fn probe(file: &Path) -> Option<(String, String)> {
    let out = super::binaries::silent_cmd(super::binaries::get_ffprobe())
        .stdin(std::process::Stdio::null())
        .args(["-v", "error", "-print_format", "json", "-show_entries"])
        .arg("format=format_name,duration:stream=codec_name,codec_type:stream_disposition=attached_pic")
        .arg(file)
        .output()
        .ok()?;
    read(&serde_json::from_slice(&out.stdout).ok()?)
}

fn read(json: &serde_json::Value) -> Option<(String, String)> {
    let format = json["format"]["format_name"].as_str()?;
    // Plain text is taken for a terminal recording.
    if format == "tty" {
        return None;
    }
    let still = format.contains("image2") || format.ends_with("_pipe");
    let duration = json["format"]["duration"]
        .as_str()
        .and_then(|d| d.parse::<f64>().ok())
        .filter(|_| !still)
        .map_or_else(String::new, clock);
    let streams = json["streams"].as_array()?;
    let first = |kind: &str| {
        streams.iter().find(|s| {
            s["codec_type"] == kind && s["disposition"]["attached_pic"].as_u64() != Some(1)
        })
    };
    let codec = first("video")
        .or_else(|| first("audio"))
        .and_then(|s| s["codec_name"].as_str())
        .unwrap_or_default();
    Some((duration, codec.to_string()))
}

fn clock(seconds: f64) -> String {
    let total = seconds.round() as u64;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_and_text_files_are_not_taken_for_videos() {
        let music = serde_json::json!({
            "format": { "format_name": "mp3", "duration": "3725.4" },
            "streams": [
                { "codec_type": "video", "codec_name": "mjpeg", "disposition": { "attached_pic": 1 } },
                { "codec_type": "audio", "codec_name": "mp3" }
            ]
        });
        assert_eq!(read(&music), Some(("1:02:05".into(), "mp3".into())));
        let text = serde_json::json!({ "format": { "format_name": "tty" }, "streams": [] });
        assert_eq!(read(&text), None);
        let photo = serde_json::json!({
            "format": { "format_name": "image2", "duration": "0.04" },
            "streams": [{ "codec_type": "video", "codec_name": "mjpeg" }]
        });
        assert_eq!(read(&photo), Some((String::new(), "mjpeg".into())));
    }
}
