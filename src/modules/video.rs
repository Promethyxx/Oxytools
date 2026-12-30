use crate::modules::binaries;
use crate::modules::loudness::{self, Loudness};
use crate::utils::{MediaStream, OPUS_LAYOUTS, probe_streams};
use std::collections::HashSet;
use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::OnceLock;

mod encoders;
use encoders::*;
mod command;
pub use command::*;
mod tracks;
pub use tracks::*;
mod edit;
pub use edit::*;

// ════════════════════════════════════════════════════════════════════════
//  DYNAMIC DETECTION OF THE ENCODERS AVAILABLE IN FFMPEG
// ════════════════════════════════════════════════════════════════════════

fn lancer_ffmpeg(args: Vec<OsString>) -> Result<Child, std::io::Error> {
    crate::log_info(&format!("video::ffmpeg {:?}", args));
    let child = binaries::silent_cmd(binaries::get_ffmpeg())
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    if let Err(ref e) = child {
        crate::log_error(&format!("video::lancer_ffmpeg failed to start: {}", e));
    }
    child
}

fn num_cpus() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
}

/// Reads the audio codec of a file via ffprobe
pub fn extraire_nom_codec(input: &PathBuf) -> String {
    let out = binaries::silent_cmd(binaries::get_ffprobe())
        .stdin(Stdio::null())
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(input)
        .output();

    if let Ok(o) = out {
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    } else {
        String::new()
    }
}

/// Lists, for each codec, the accelerations actually usable on this machine
/// with this ffmpeg (compiled AND plausible hardware), to build the UI
/// dropdowns without ever offering an option bound to fail.
pub fn codecs_et_accelerations_disponibles() -> Vec<(&'static str, Vec<&'static str>)> {
    let dispo = encodeurs_disponibles();
    let mut resultat = Vec::new();

    for codec in ["h264", "hevc", "av1", "vp9"] {
        let mut accels = vec!["software"];
        for &accel in ACCEL_MATERIELLES {
            if !accel_pour_codec(codec, accel) {
                continue;
            }
            if let Some(enc) = nom_encodeur(codec, accel)
                && dispo.contains(&enc)
            {
                accels.push(accel);
            }
        }
        resultat.push((codec, accels));
    }
    resultat
}
