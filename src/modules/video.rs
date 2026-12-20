use crate::modules::binaries;
use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::OnceLock;

// ════════════════════════════════════════════════════════════════════════
//  DYNAMIC DETECTION OF THE ENCODERS AVAILABLE IN FFMPEG
// ════════════════════════════════════════════════════════════════════════

/// List of video encoders actually compiled into the ffmpeg binary in use
/// (bundled or system), queried only once per app launch.
/// Hardcoding "libx264 is always available" is wrong as soon as a custom
/// ffmpeg or a minimal build is used; ask ffmpeg directly.
static ENCODEURS_DISPO: OnceLock<HashSet<String>> = OnceLock::new();

fn encodeurs_disponibles() -> &'static HashSet<String> {
    ENCODEURS_DISPO.get_or_init(|| {
        let out = binaries::silent_cmd(binaries::get_ffmpeg())
            .stdin(Stdio::null())
            .arg("-hide_banner")
            .arg("-encoders")
            .output();

        let mut set = HashSet::new();
        if let Ok(o) = out {
            let texte = String::from_utf8_lossy(&o.stdout);
            // ffmpeg -encoders output format: "  V..... libx264   H.264 / AVC ..."
            // Only keep the encoder name (2nd column), on video lines (leading V).
            for ligne in texte.lines() {
                let ligne = ligne.trim_start();
                if !ligne.starts_with('V') {
                    continue;
                }
                if let Some(nom) = ligne.split_whitespace().nth(1) {
                    set.insert(nom.to_string());
                }
            }
        }
        crate::log_info(&format!(
            "video::encodeurs_disponibles | {} video encoders detected",
            set.len()
        ));
        set
    })
}

// ════════════════════════════════════════════════════════════════════════
//  REAL VERIFICATION OF HARDWARE ACCELERATIONS
// ════════════════════════════════════════════════════════════════════════

/// Hardware accelerations verified to *actually* work on this machine:
/// not just "a GPU of this brand is listed by the OS", but "ffmpeg managed
/// to encode a frame with it". A GPU detected by Windows/Linux does not
/// guarantee that the driver or the matching hardware acceleration works
/// (VM, missing driver, disabled adapter...), the only reliable check is
/// to really test it.
static ACCEL_FONCTIONNELLES: OnceLock<HashSet<&'static str>> = OnceLock::new();

fn accels_fonctionnelles() -> &'static HashSet<&'static str> {
    ACCEL_FONCTIONNELLES.get_or_init(|| {
        let mut ok = HashSet::new();
        for &accel in ACCEL_MATERIELLES {
            if tester_encodeur_reel(accel) {
                ok.insert(accel);
            }
        }
        crate::log_info(&format!(
            "video::accels_fonctionnelles | tested and working: {:?}",
            ok
        ));
        ok
    })
}

/// Attempts a minimal encode (1 frame, 64x64) with the h264 encoder matching
/// this acceleration. Serves as a representative test for the whole family
/// (if h264_nvenc works, hevc_nvenc/av1_nvenc are likely to work on the same
/// hardware too), testing every codec×accel combination individually would
/// needlessly multiply the micro-encodes.
fn tester_encodeur_reel(accel: &str) -> bool {
    let Some(encodeur) = nom_encodeur("h264", accel) else {
        return false;
    };
    if !encodeurs_disponibles().contains(&encodeur) {
        return false; // not even compiled into this ffmpeg, no need to test
    }
    let resultat = binaries::silent_cmd(binaries::get_ffmpeg())
        .stdin(Stdio::null())
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=black:size=64x64",
        ])
        .args(["-frames:v", "1", "-c:v", &encodeur, "-f", "null", "-"])
        .output();
    matches!(resultat, Ok(o) if o.status.success())
}

fn accel_plausible(accel: &str) -> bool {
    accels_fonctionnelles().contains(accel)
}

const ACCEL_MATERIELLES: &[&str] = &["nvenc", "qsv", "amf", "videotoolbox"];

/// ffmpeg encoder name for a given codec + acceleration.
/// VP9 has no widely available/tested hardware acceleration here,
/// never pretend a hardware combination exists for it.
fn nom_encodeur(codec: &str, accel: &str) -> Option<String> {
    match (codec, accel) {
        ("h264", "software") => Some("libx264".into()),
        ("h264", hw) => Some(format!("h264_{hw}")),
        ("hevc", "software") => Some("libx265".into()),
        ("hevc", hw) => Some(format!("hevc_{hw}")),
        ("av1", "software") => Some("libsvtav1".into()),
        ("av1", hw) => Some(format!("av1_{hw}")),
        ("vp9", "software") => Some("libvpx-vp9".into()),
        ("vp9", _) => None,
        _ => None,
    }
}

/// Resolves the actual ffmpeg encoder to use for a requested codec, taking
/// into account the requested acceleration (or "auto"), what this ffmpeg can
/// really do, and the GPU actually present on the machine. Falls back to
/// software if the requested/auto hardware is unavailable or not plausible,
/// rather than failing with a cryptic ffmpeg error.
fn resoudre_encodeur(codec: &str, accel_demande: &str) -> (String, bool) {
    let dispo = encodeurs_disponibles();

    if accel_demande != "auto" && accel_demande != "software" {
        // Acceleration explicitly requested by the user: it takes precedence,
        // but only if the matching GPU is really there.
        if accel_plausible(accel_demande)
            && let Some(enc) = nom_encodeur(codec, accel_demande)
            && dispo.contains(&enc)
        {
            return (enc, true);
        }
        crate::log_warn(&format!(
            "video::resoudre_encodeur | acceleration '{}' requested but unavailable/not plausible for {}, falling back to software",
            accel_demande, codec
        ));
    } else if accel_demande == "auto" {
        // Auto: hardware in priority order, only among what is both compiled
        // into ffmpeg AND plausible on this machine.
        for &accel in ACCEL_MATERIELLES {
            if !accel_plausible(accel) {
                continue;
            }
            if let Some(enc) = nom_encodeur(codec, accel)
                && dispo.contains(&enc)
            {
                return (enc, true);
            }
        }
    }

    (
        nom_encodeur(codec, "software").unwrap_or_else(|| "libx264".into()),
        false,
    )
}

// ════════════════════════════════════════════════════════════════════════
//  CONVERSION
// ════════════════════════════════════════════════════════════════════════

/// Converts a video or changes its container.
/// `codec`: "auto" (h264 for mp4/mkv/mov, vp9 for webm), "h264", "hevc", "av1", "vp9".
/// `accel`: "auto" (plausible hardware if available, else software), "software",
///                    "nvenc", "qsv", "amf", "videotoolbox".
#[allow(clippy::too_many_arguments)]
pub fn traiter_video(
    input: &PathBuf,
    output: &Path,
    copie_flux: bool,
    est_audio_uniquement: bool,
    speed: u32,
    codec: &str,
    accel: &str,
) -> Result<Child, std::io::Error> {
    traiter_video_qualite(
        input,
        output,
        copie_flux,
        est_audio_uniquement,
        speed,
        codec,
        accel,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn traiter_video_qualite(
    input: &PathBuf,
    output: &Path,
    copie_flux: bool,
    est_audio_uniquement: bool,
    speed: u32,
    codec: &str,
    accel: &str,
    garder_qualite: bool,
) -> Result<Child, std::io::Error> {
    if utilise_mkvmerge(input, output, copie_flux, est_audio_uniquement) {
        return remuxer_mkv(input, output);
    }
    let speed = if garder_qualite { 0 } else { speed };
    let ffmpeg = binaries::get_ffmpeg();
    crate::log_info(&format!(
        "video::traiter_video | ffmpeg={:?} | stream_copy={} | audio_only={} | speed={} | codec={} | accel={} | {:?} -> {:?}",
        ffmpeg, copie_flux, est_audio_uniquement, speed, codec, accel, input, output
    ));

    // -nostdin prevents FFmpeg from waiting for a user command in the background
    let mut args: Vec<OsString> = vec![
        "-nostdin".into(),
        "-i".into(),
        input.as_os_str().to_os_string(),
    ];

    let ext = output
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if copie_flux {
        if est_audio_uniquement {
            args.extend(["-vn", "-c:a", "copy"].map(OsString::from));
        } else {
            args.extend(mapping_pistes(&ext));
            args.extend(["-c", "copy"].map(OsString::from));
        }
    } else if est_audio_uniquement {
        args.push("-vn".into());
    } else {
        args.extend(mapping_pistes(&ext));

        // "auto" keeps the historical per-container behavior; an explicit user
        // choice (h264/hevc/av1/vp9) always takes precedence.
        let codec_effectif = if codec == "auto" {
            match ext.as_str() {
                "webm" => "vp9",
                _ => "h264",
            }
        } else {
            codec
        };

        let (encodeur, est_materiel) = resoudre_encodeur(codec_effectif, accel);
        crate::log_info(&format!(
            "video::traiter_video | selected encoder={} (hardware={})",
            encodeur, est_materiel
        ));

        args.extend(["-c:v".into(), OsString::from(&encodeur)]);

        if est_materiel {
            // Hardware encoders each have their own presets/options (often
            // incompatible with each other), let ffmpeg use its defaults rather
            // than guessing vendor specific flags (Nvidia/Intel/AMD) without
            // being able to test them here.
        } else {
            match codec_effectif {
                "vp9" => {
                    let threads = num_cpus();
                    args.extend(["-row-mt", "1", "-deadline", "realtime"].map(OsString::from));
                    args.extend(["-threads".into(), OsString::from(threads.to_string())]);
                    args.extend(["-speed".into(), OsString::from(speed.to_string())]);
                    if garder_qualite {
                        args.extend(["-crf", "15", "-b:v", "0"].map(OsString::from));
                    }
                }
                "hevc" => {
                    let preset = match speed {
                        0..=1 => "slow",
                        2..=4 => "medium",
                        5..=6 => "fast",
                        _ => "ultrafast",
                    };
                    args.extend(["-preset", preset].map(OsString::from));
                    if garder_qualite {
                        args.extend(["-crf", "18"].map(OsString::from));
                    }
                }
                "av1" => {
                    // libsvtav1: numeric preset 0 (slowest/best) to 13 (fastest)
                    let preset_svt = match speed {
                        0..=1 => 4,
                        2..=4 => 7,
                        5..=6 => 10,
                        _ => 12,
                    };
                    args.extend(["-preset".into(), OsString::from(preset_svt.to_string())]);
                    if garder_qualite {
                        args.extend(["-crf", "20"].map(OsString::from));
                    }
                }
                _ => {
                    // h264 (and default fallback)
                    let preset = match speed {
                        0..=1 => "slow",
                        2..=4 => "medium",
                        5..=6 => "fast",
                        _ => "ultrafast",
                    };
                    args.extend(["-preset", preset].map(OsString::from));
                    if garder_qualite {
                        args.extend(["-crf", "16"].map(OsString::from));
                    }
                }
            }
        }
    }

    args.extend(["-y".into(), output.as_os_str().to_os_string()]);

    // Redirect everything to nowhere: no logs, no full buffers, no blocking
    let child = binaries::silent_cmd(binaries::get_ffmpeg())
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();

    if let Err(ref e) = child {
        crate::log_error(&format!(
            "video::traiter_video failed to start ffmpeg: {}",
            e
        ));
    }
    child
}

/// Input extensions mkvmerge can read; anything else falls back to ffmpeg.
const ENTREES_MKVMERGE: &[&str] = &[
    "mkv", "mka", "mks", "webm", "mp4", "m4v", "mov", "avi", "ts", "m2ts", "mts", "mpg", "mpeg",
    "ogv", "ogm",
];

fn extension_minuscule(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// True when a stream copy to MKV can be done by mkvmerge instead of ffmpeg.
pub fn utilise_mkvmerge(
    input: &Path,
    output: &Path,
    copie_flux: bool,
    est_audio_uniquement: bool,
) -> bool {
    copie_flux
        && !est_audio_uniquement
        && extension_minuscule(output) == "mkv"
        && ENTREES_MKVMERGE.contains(&extension_minuscule(input).as_str())
}

/// Streams kept by ffmpeg: everything MKV can hold, only video and audio for
/// containers that reject subtitle, attachment and data streams.
fn mapping_pistes(ext: &str) -> Vec<OsString> {
    let args: &[&str] = if ext == "mkv" {
        &["-map", "0", "-map", "-0:d", "-c:s", "copy"]
    } else {
        &["-map", "0:v?", "-map", "0:a?"]
    };
    args.iter().map(OsString::from).collect()
}

/// Remuxes into MKV with mkvmerge, keeping every track, chapter and attachment.
/// Progress is printed on stdout as `#GUI#progress 45%`.
fn remuxer_mkv(input: &Path, output: &Path) -> Result<Child, std::io::Error> {
    crate::log_info(&format!(
        "video::remuxer_mkv | mkvmerge | {:?} -> {:?}",
        input, output
    ));
    let child = binaries::silent_cmd(binaries::get_mkvmerge())
        .arg("--gui-mode")
        .arg("-o")
        .arg(output)
        .arg(input)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();

    if let Err(ref e) = child {
        crate::log_error(&format!(
            "video::remuxer_mkv failed to start mkvmerge: {}",
            e
        ));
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
            if !accel_plausible(accel) {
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
