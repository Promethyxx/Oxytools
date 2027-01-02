// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Pure utility functions (no dependency on Core)
// ═══════════════════════════════════════════════════════════════

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Folder of the temporary files, closed to the other users of the machine.
pub fn temp_dir() -> PathBuf {
    #[cfg(unix)]
    {
        static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        DIR.get_or_init(|| {
            let user = std::env::var("USER").unwrap_or_default();
            let shared = std::env::temp_dir();
            let dir = shared.join(format!("oxytools_private_{user}"));
            if owned_privately(&dir) {
                return dir;
            }
            // The name was taken by somebody else.
            let nanos = std::time::SystemTime::UNIX_EPOCH
                .elapsed()
                .map_or(0, |d| d.as_nanos());
            let fallback = shared.join(format!("oxytools_{}_{nanos}", std::process::id()));
            if owned_privately(&fallback) {
                fallback
            } else {
                shared
            }
        })
        .clone()
    }
    // Elsewhere the temporary folder already belongs to the user.
    #[cfg(not(unix))]
    std::env::temp_dir()
}

/// Changing the permissions fails on a folder of another user.
#[cfg(unix)]
fn owned_privately(dir: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::create_dir(dir);
    !dir.is_symlink()
        && std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).is_ok()
}

fn is_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    // A name of our own: a file of the user is never emptied nor removed.
    let nanos = std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .map_or(0, |d| d.as_nanos());
    let probe = dir.join(format!(".write_test_{}_{nanos}", std::process::id()));
    let ok = std::fs::File::create_new(&probe).is_ok();
    if ok {
        let _ = std::fs::remove_file(&probe);
    }
    ok
}

static CONFIG_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Android has no writable folder next to the executable: the system provides one.
#[cfg(target_os = "android")]
pub fn set_default_config_dir(dir: PathBuf) {
    let _ = CONFIG_DIR.set(dir);
}

pub fn default_config_dir() -> PathBuf {
    CONFIG_DIR
        .get_or_init(|| {
            let beside = std::env::current_exe()
                .unwrap_or_default()
                .parent()
                .unwrap_or(Path::new("."))
                .join("oxytools_config");
            if is_writable(&beside) {
                return beside;
            }
            let base = if cfg!(windows) {
                std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
            } else {
                std::env::var_os("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            };
            let dir = base.map(|b| b.join("Oxytools")).unwrap_or(beside);
            let _ = std::fs::create_dir_all(&dir);
            dir
        })
        .clone()
}

/// Writes `path` in one go: an interruption leaves the earlier content whole.
pub fn write_atomic(path: &Path, content: impl AsRef<[u8]>) -> std::io::Result<()> {
    use std::io::Write;
    // The target of a link is what gets replaced.
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut partial = path.clone().into_os_string();
    partial.push(format!(".{}.part", std::process::id()));
    let partial = PathBuf::from(partial);
    let written = std::fs::File::create(&partial)
        .and_then(|mut file| {
            file.write_all(content.as_ref())?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&partial, &path));
    if written.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    written
}

/// Renames an unreadable file to `name.bad`, `name.bad_2`... so that it can be recovered.
pub fn set_aside(path: &Path) -> Result<PathBuf, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let kept = (1..1000)
        .map(|n| match n {
            1 => path.with_file_name(format!("{name}.bad")),
            _ => path.with_file_name(format!("{name}.bad_{n}")),
        })
        .find(|p| !p.exists())
        .ok_or_else(|| format!("No free name to keep {}", path.display()))?;
    std::fs::rename(path, &kept).map_err(|e| e.to_string())?;
    Ok(kept)
}

/// Output stem of each file: two files of a folder sharing a stem must not share their results.
pub fn output_stems(files: &[PathBuf]) -> HashMap<PathBuf, String> {
    let lossy = |s: Option<&std::ffi::OsStr>| s.unwrap_or_default().to_string_lossy().into_owned();
    let key = |path: &Path, stem: &str| (path.parent().map(Path::to_path_buf), stem.to_lowercase());
    let mut sorted: Vec<&PathBuf> = files.iter().collect();
    sorted.sort();
    sorted.dedup();
    let originals: HashSet<_> = sorted
        .iter()
        .map(|p| key(p, &lossy(p.file_stem())))
        .collect();
    let mut taken = HashSet::new();
    let mut stems = HashMap::new();
    for path in sorted {
        let original = lossy(path.file_stem());
        let mut stem = original.clone();
        if !taken.insert(key(path, &stem)) {
            let base = format!("{original}_{}", lossy(path.extension()).to_lowercase());
            stem = base.clone();
            let mut n = 2;
            while originals.contains(&key(path, &stem)) || !taken.insert(key(path, &stem)) {
                stem = format!("{base}_{n}");
                n += 1;
            }
        }
        stems.insert(path.clone(), stem);
    }
    stems
}

/// A quoted CSV cell. A spreadsheet must not run what a name or a metadata carries.
pub fn csv_cell(value: &str) -> String {
    let formula = value
        .trim_start_matches(' ')
        .starts_with(['=', '+', '@', '\t', '\r', '\n'])
        || (value.starts_with('-') && value.parse::<f64>().is_err());
    let guard = if formula { "'" } else { "" };
    format!("\"{guard}{}\"", value.replace('"', "\"\""))
}

/// A linked folder that leads back to one of the folders holding it.
pub fn is_loop(dir: &Path) -> bool {
    dir.is_symlink()
        && dir.canonicalize().is_ok_and(|target| {
            dir.ancestors()
                .skip(1)
                .any(|a| a.canonicalize().is_ok_and(|a| a == target))
        })
}

pub fn expand_to_mkv(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut result = Vec::new();
    for p in paths {
        if p.is_dir() {
            if let Ok(entries) = std::fs::read_dir(p) {
                let mut sub: Vec<PathBuf> =
                    entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
                sub.sort();
                for sp in &sub {
                    if is_loop(sp) {
                        continue;
                    }
                    if sp.is_dir() {
                        // Trailers and bonus videos stay untouched.
                        if sp
                            .file_name()
                            .is_some_and(|n| n.eq_ignore_ascii_case("Extras"))
                        {
                            continue;
                        }
                        result.extend(expand_to_mkv(std::slice::from_ref(sp)));
                    } else if sp
                        .extension()
                        .is_some_and(|e| e.eq_ignore_ascii_case("mkv"))
                    {
                        result.push(sp.clone());
                    }
                }
            }
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mkv")) {
            result.push(p.clone());
        }
    }
    result
}

/// Reads the duration of a media file via ffprobe. Returns seconds or None.
pub fn get_duration_secs(path: &std::path::Path) -> Option<f64> {
    let out = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffprobe())
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_entries",
            "format=duration",
        ])
        .arg(path)
        .output()
        .ok()?;
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    json["format"]["duration"].as_str()?.parse().ok()
}

/// One stream of a media file, as reported by ffprobe.
#[derive(Clone, Default)]
pub struct MediaStream {
    pub index: u32,
    /// "video", "audio", "subtitle", "attachment" or "data".
    pub kind: String,
    pub codec: String,
    pub language: String,
    pub channels: u32,
    pub sample_rate: String,
    pub sample_fmt: String,
    pub bits_per_raw_sample: u32,
    pub width: u64,
    pub height: u64,
    pub attached_pic: bool,
    pub bit_rate: u64,
}

type ProbeKey = (PathBuf, Option<std::time::SystemTime>, u64);

/// Streams of a media file, empty when it cannot be read. The last answer is
/// kept: the command preview asks again on every frame.
pub fn probe_streams(path: &Path) -> Vec<MediaStream> {
    static LAST: Mutex<Option<(ProbeKey, Vec<MediaStream>)>> = Mutex::new(None);
    let Ok(meta) = std::fs::metadata(path) else {
        return Vec::new();
    };
    let key = (path.to_path_buf(), meta.modified().ok(), meta.len());
    if let Some((last, streams)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && *last == key
    {
        return streams.clone();
    }
    let out = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffprobe())
        .stdin(std::process::Stdio::null())
        .args(["-v", "error", "-print_format", "json", "-show_streams"])
        .arg(path)
        .output();
    let json: serde_json::Value = out
        .ok()
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or_default();
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let number = |v: &serde_json::Value| v.as_u64().unwrap_or_default();
    let streams: Vec<MediaStream> = json["streams"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| MediaStream {
            index: number(&v["index"]) as u32,
            kind: text(&v["codec_type"]),
            codec: text(&v["codec_name"]),
            language: text(&v["tags"]["language"]),
            channels: number(&v["channels"]) as u32,
            sample_rate: text(&v["sample_rate"]),
            sample_fmt: text(&v["sample_fmt"]),
            bits_per_raw_sample: v["bits_per_raw_sample"]
                .as_str()
                .and_then(|b| b.parse().ok())
                .unwrap_or_default(),
            width: number(&v["width"]),
            height: number(&v["height"]),
            attached_pic: v["disposition"]["attached_pic"] == 1,
            bit_rate: v["bit_rate"]
                .as_str()
                .and_then(|b| b.parse().ok())
                .unwrap_or_default(),
        })
        .collect();
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, streams.clone()));
    streams
}

/// Channel layouts libopus accepts: others, like 5.1(side), are remapped to one of them.
pub const OPUS_LAYOUTS: &str = "aformat=channel_layouts=7.1|6.1|5.1|5.0|quad|3.0|stereo|mono";

/// Progress (0 to 1) of each running conversion, by process id.
pub type Progress = Arc<Mutex<HashMap<u32, f32>>>;

fn set_progress(progress: &Progress, pid: u32, value: Option<f32>) {
    let mut progress = progress.lock().unwrap_or_else(|e| e.into_inner());
    match value {
        Some(value) => progress.insert(pid, value),
        None => progress.remove(&pid),
    };
}

/// Error of a job whose process was stopped with the Cancel button.
pub const CANCELLED: &str = "cancelled";

/// Parses "HH:MM:SS.ss" or "MM:SS.ss" into seconds.
pub fn parse_time_to_secs(t: &str) -> Option<f64> {
    let parts: Vec<&str> = t.split(':').collect();
    match parts.as_slice() {
        [h, m, s] => {
            let secs = h.parse::<f64>().ok()? * 3600.0
                + m.parse::<f64>().ok()? * 60.0
                + s.parse::<f64>().ok()?;
            Some(secs)
        }
        [m, s] => Some(m.parse::<f64>().ok()? * 60.0 + s.parse::<f64>().ok()?),
        _ => None,
    }
}

fn keep_line(line: &str, tail: &mut VecDeque<String>) {
    if line.is_empty() || line.contains("time=") {
        return;
    }
    if tail.len() == 6 {
        tail.pop_front();
    }
    tail.push_back(line.to_string());
}

/// Forgets a finished process. True when Cancel had already removed it.
pub(crate) fn release_pid(pid: u32, active_pids: &Arc<Mutex<Vec<u32>>>) -> bool {
    let mut pids = active_pids.lock().unwrap_or_else(|e| e.into_inner());
    let cancelled = !pids.contains(&pid);
    pids.retain(|&p| p != pid);
    cancelled
}

/// Runs an ffmpeg Child and reads its stderr in real time to update conv_progress.
/// Blocks until the process ends. Returns Ok/Err.
pub fn wait_ffmpeg_with_progress(
    mut child: std::process::Child,
    duration_secs: Option<f64>,
    conv_progress: &Progress,
    active_pids: &Arc<Mutex<Vec<u32>>>,
) -> Result<(), String> {
    use std::io::Read;

    // Register the PID so it can be killed from on_exit
    let pid = child.id();
    active_pids
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(pid);

    let stderr = child.stderr.take();
    let (tx, rx) = std::sync::mpsc::channel::<String>();

    // Returns the last lines which are not progress: they explain a failure.
    let reader = stderr.map(|mut stderr| {
        std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            let mut accum = String::new();
            let mut tail = VecDeque::new();
            loop {
                match stderr.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        accum.push_str(&String::from_utf8_lossy(&buf[..n]));
                        // ffmpeg separates its progress lines with \r
                        while let Some(pos) = accum.find(['\r', '\n']) {
                            let line: String = accum.drain(..=pos).collect();
                            keep_line(line.trim(), &mut tail);
                            let _ = tx.send(line);
                        }
                    }
                }
            }
            keep_line(accum.trim(), &mut tail);
            Vec::from(tail).join(" | ")
        })
    });

    set_progress(conv_progress, pid, Some(0.0));

    loop {
        for line in rx.try_iter() {
            if let Some(pos) = line.find("time=") {
                let time_str = line[pos + 5..].split_whitespace().next().unwrap_or("");
                if let (Some(elapsed), Some(total)) = (parse_time_to_secs(time_str), duration_secs)
                    && total > 0.0
                {
                    set_progress(conv_progress, pid, Some((elapsed / total).min(1.0) as f32));
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                set_progress(conv_progress, pid, None);
                if release_pid(pid, active_pids) {
                    return Err(CANCELLED.into());
                }
                if status.success() {
                    return Ok(());
                }
                let detail = reader.and_then(|r| r.join().ok()).unwrap_or_default();
                return Err(format!(
                    "ffmpeg exited with code {:?}: {detail}",
                    status.code()
                ));
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(e) => {
                set_progress(conv_progress, pid, None);
                release_pid(pid, active_pids);
                return Err(format!("wait error: {}", e));
            }
        }
    }
}

/// Runs an mkvmerge Child started with `--gui-mode` and reads its stdout in real
/// time (`#GUI#progress 45%`) to update conv_progress. Blocks until the process
/// ends. Exit code 1 means "finished with warnings" and is treated as success.
pub fn wait_mkvmerge_with_progress(
    mut child: std::process::Child,
    conv_progress: &Progress,
    active_pids: &Arc<Mutex<Vec<u32>>>,
) -> Result<(), String> {
    use std::io::{BufRead, BufReader};

    let pid = child.id();
    active_pids
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(pid);

    set_progress(conv_progress, pid, Some(0.0));

    let mut errors = VecDeque::new();
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("#GUI#progress ")
                && let Ok(pct) = rest.trim().trim_end_matches('%').parse::<f32>()
            {
                set_progress(conv_progress, pid, Some((pct / 100.0).clamp(0.0, 1.0)));
            } else if let Some(message) = line.strip_prefix("#GUI#error ") {
                keep_line(message, &mut errors);
            }
        }
    }

    let result = child.wait();
    set_progress(conv_progress, pid, None);
    if release_pid(pid, active_pids) {
        return Err(CANCELLED.into());
    }

    match result {
        Ok(status) if matches!(status.code(), Some(0) | Some(1)) => Ok(()),
        Ok(status) => Err(format!(
            "mkvmerge exited with code {:?}: {}",
            status.code(),
            Vec::from(errors).join(" | ")
        )),
        Err(e) => Err(format!("wait error: {}", e)),
    }
}

/// `None` means every page. An entry that is not a page number is an error,
/// so that a typo never applies the action to the whole document.
pub fn parse_pages_spec(spec: &str) -> Result<Option<Vec<u32>>, String> {
    let trimmed = spec.trim();
    if trimmed.is_empty() || trimmed == "1-end" {
        return Ok(None);
    }
    let pages = trimmed
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| match part.parse::<u32>() {
            Ok(page) if page > 0 => Ok(page),
            _ => Err(format!(
                "Invalid page number: '{part}' (expected e.g. 1,3,5)"
            )),
        })
        .collect::<Result<Vec<u32>, String>>()?;
    if pages.is_empty() {
        return Err(format!("No page number in '{trimmed}'"));
    }
    Ok(Some(pages))
}
