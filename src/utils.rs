// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Pure utility functions (no dependency on OxytoolsApp)
// ═══════════════════════════════════════════════════════════════

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn is_writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(".write_test");
    let ok = std::fs::File::create(&probe).is_ok();
    let _ = std::fs::remove_file(&probe);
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

pub fn expand_to_mkv(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut result = Vec::new();
    for p in paths {
        if p.is_dir() {
            if let Ok(entries) = std::fs::read_dir(p) {
                let mut sub: Vec<PathBuf> =
                    entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
                sub.sort();
                for sp in &sub {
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
            path.to_str()?,
        ])
        .output()
        .ok()?;
    let json = String::from_utf8_lossy(&out.stdout);
    // "duration": "3725.123456"
    let key = "\"duration\":";
    let pos = json.find(key)?;
    let rest = json[pos + key.len()..].trim();
    let val = rest.trim_matches(|c| c == '"' || c == ' ' || c == '\n');
    val.split('"').next()?.trim().parse::<f64>().ok()
}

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

/// Runs an ffmpeg Child and reads its stderr in real time to update conv_progress.
/// Blocks until the process ends. Returns Ok/Err.
pub fn wait_ffmpeg_with_progress(
    mut child: std::process::Child,
    duration_secs: Option<f64>,
    conv_progress: &Arc<Mutex<f32>>,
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

    if let Some(mut stderr) = stderr {
        std::thread::spawn(move || {
            let mut buf = [0u8; 512];
            let mut accum = String::new();
            loop {
                match stderr.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        accum.push_str(&String::from_utf8_lossy(&buf[..n]));
                        // ffmpeg separates its progress lines with \r
                        while let Some(pos) = accum.find('\r') {
                            let line = accum[..pos].to_string();
                            accum = accum[pos + 1..].to_string();
                            let _ = tx.send(line);
                        }
                    }
                }
            }
        });
    }

    *conv_progress.lock().unwrap_or_else(|e| e.into_inner()) = 0.0;

    loop {
        for line in rx.try_iter() {
            if let Some(pos) = line.find("time=") {
                let time_str = line[pos + 5..].split_whitespace().next().unwrap_or("");
                if let (Some(elapsed), Some(total)) = (parse_time_to_secs(time_str), duration_secs)
                    && total > 0.0
                {
                    *conv_progress.lock().unwrap_or_else(|e| e.into_inner()) =
                        (elapsed / total).min(1.0) as f32;
                }
            }
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                *conv_progress.lock().unwrap_or_else(|e| e.into_inner()) = -1.0;
                active_pids
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .retain(|&p| p != pid);
                return if status.success() {
                    Ok(())
                } else {
                    Err(format!("ffmpeg exited with code {:?}", status.code()))
                };
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(e) => {
                *conv_progress.lock().unwrap_or_else(|e| e.into_inner()) = -1.0;
                active_pids
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .retain(|&p| p != pid);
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
    conv_progress: &Arc<Mutex<f32>>,
    active_pids: &Arc<Mutex<Vec<u32>>>,
) -> Result<(), String> {
    use std::io::{BufRead, BufReader};

    let pid = child.id();
    active_pids
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(pid);

    *conv_progress.lock().unwrap_or_else(|e| e.into_inner()) = 0.0;

    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(rest) = line.strip_prefix("#GUI#progress ")
                && let Ok(pct) = rest.trim().trim_end_matches('%').parse::<f32>()
            {
                *conv_progress.lock().unwrap_or_else(|e| e.into_inner()) =
                    (pct / 100.0).clamp(0.0, 1.0);
            }
        }
    }

    let result = child.wait();
    *conv_progress.lock().unwrap_or_else(|e| e.into_inner()) = -1.0;
    active_pids
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|&p| p != pid);

    match result {
        Ok(status) if matches!(status.code(), Some(0) | Some(1)) => Ok(()),
        Ok(status) => Err(format!("mkvmerge exited with code {:?}", status.code())),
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
