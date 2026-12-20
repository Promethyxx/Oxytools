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

/// Options of the Convert action beyond codec and acceleration.
#[derive(Clone, Default)]
pub struct ConvertOpts {
    /// "preset" (default), "crf" or "bitrate".
    pub rate_mode: String,
    pub crf: u32,
    pub bitrate_kbps: u32,
    /// Target height in pixels, 0 keeps the source size.
    pub height: u32,
    pub tonemap: bool,
    /// Comma separated audio languages to keep, empty keeps everything.
    pub audio_langs: String,
    pub no_subs: bool,
}

const TONEMAP_FILTER: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p";

/// Converts a video or changes its container.
/// `codec`: "auto" (h264 for mp4/mkv/mov, vp9 for webm), "h264", "hevc", "av1", "vp9".
/// `accel`: "auto" (plausible hardware if available, else software), "software",
///                    "nvenc", "qsv", "amf", "videotoolbox".
#[allow(clippy::too_many_arguments)]
pub fn traiter_video(
    input: &Path,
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
    input: &Path,
    output: &Path,
    copie_flux: bool,
    est_audio_uniquement: bool,
    speed: u32,
    codec: &str,
    accel: &str,
    garder_qualite: bool,
) -> Result<Child, std::io::Error> {
    traiter_video_opts(
        input,
        output,
        copie_flux,
        est_audio_uniquement,
        speed,
        codec,
        accel,
        garder_qualite,
        &ConvertOpts::default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn traiter_video_opts(
    input: &Path,
    output: &Path,
    copie_flux: bool,
    est_audio_uniquement: bool,
    speed: u32,
    codec: &str,
    accel: &str,
    garder_qualite: bool,
    opts: &ConvertOpts,
) -> Result<Child, std::io::Error> {
    let (programme, args) = construire_commande(
        input,
        output,
        copie_flux,
        est_audio_uniquement,
        speed,
        codec,
        accel,
        garder_qualite,
        opts,
    );
    crate::log_info(&format!(
        "video::traiter_video | {:?} {:?}",
        programme, args
    ));
    let mkvmerge = utilise_mkvmerge(input, output, copie_flux, est_audio_uniquement, opts);
    let mut cmd = binaries::silent_cmd(programme);
    cmd.args(&args).stdin(Stdio::null());
    if mkvmerge {
        cmd.stdout(Stdio::piped()).stderr(Stdio::null());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::piped());
    }
    let child = cmd.spawn();
    if let Err(ref e) = child {
        crate::log_error(&format!("video::traiter_video failed to start: {}", e));
    }
    child
}

/// One-line command shown in the UI, with the real binary name and arguments.
#[allow(clippy::too_many_arguments)]
pub fn apercu_commande(
    input: &Path,
    output: &Path,
    copie_flux: bool,
    speed: u32,
    codec: &str,
    accel: &str,
    garder_qualite: bool,
    opts: &ConvertOpts,
) -> String {
    let (programme, args) = construire_commande(
        input,
        output,
        copie_flux,
        false,
        speed,
        codec,
        accel,
        garder_qualite,
        opts,
    );
    let nom = programme
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("ffmpeg")
        .to_string();
    let mut ligne = nom;
    for a in &args {
        let a = a.to_string_lossy();
        ligne.push(' ');
        if a.contains(' ') {
            ligne.push_str(&format!("\"{a}\""));
        } else {
            ligne.push_str(&a);
        }
    }
    ligne
}

#[allow(clippy::too_many_arguments)]
fn construire_commande(
    input: &Path,
    output: &Path,
    copie_flux: bool,
    est_audio_uniquement: bool,
    speed: u32,
    codec: &str,
    accel: &str,
    garder_qualite: bool,
    opts: &ConvertOpts,
) -> (PathBuf, Vec<OsString>) {
    let ext = extension_minuscule(output);
    let est_gif = ext == "gif";
    let copie_flux = copie_flux && !est_gif;

    if utilise_mkvmerge(input, output, copie_flux, est_audio_uniquement, opts) {
        let mut args: Vec<OsString> = vec!["--gui-mode".into()];
        if opts.no_subs {
            args.push("-S".into());
        }
        args.push("-o".into());
        args.push(output.as_os_str().to_os_string());
        args.push(input.as_os_str().to_os_string());
        return (binaries::get_mkvmerge(), args);
    }

    let speed = if garder_qualite { 0 } else { speed };

    // -nostdin prevents FFmpeg from waiting for a user command in the background
    let mut args: Vec<OsString> = vec![
        "-nostdin".into(),
        "-i".into(),
        input.as_os_str().to_os_string(),
    ];

    if est_audio_uniquement {
        if copie_flux {
            args.extend(["-vn", "-c:a", "copy"].map(OsString::from));
        } else {
            args.push("-vn".into());
        }
    } else if est_gif {
        args.extend(
            [
                "-map",
                "0:v:0",
                "-vf",
                "fps=12,scale=480:-1:flags=lanczos",
                "-loop",
                "0",
            ]
            .map(OsString::from),
        );
    } else if copie_flux {
        args.extend(mapping_pistes(&ext, opts, input));
        args.extend(["-c", "copy"].map(OsString::from));
    } else {
        args.extend(mapping_pistes(&ext, opts, input));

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

        let mut filtres: Vec<String> = Vec::new();
        if opts.tonemap {
            filtres.push(TONEMAP_FILTER.to_string());
        }
        if opts.height > 0 {
            filtres.push(format!("scale=-2:{}", opts.height));
        }
        if !filtres.is_empty() {
            args.extend(["-vf".into(), OsString::from(filtres.join(","))]);
        }

        let crf: Option<u32> = if garder_qualite {
            Some(match codec_effectif {
                "vp9" => 15,
                "hevc" => 18,
                "av1" => 20,
                _ => 16,
            })
        } else if opts.rate_mode == "crf" {
            Some(opts.crf)
        } else {
            None
        };
        let debit: Option<u32> = if !garder_qualite && opts.rate_mode == "bitrate" {
            Some(opts.bitrate_kbps)
        } else {
            None
        };

        if est_materiel {
            // Hardware encoders each have their own presets/options (often
            // incompatible with each other), let ffmpeg use its defaults rather
            // than guessing vendor specific flags (Nvidia/Intel/AMD) without
            // being able to test them here. Only the bitrate is universal.
            if let Some(kbps) = debit {
                args.extend(["-b:v".into(), OsString::from(format!("{kbps}k"))]);
            }
        } else {
            match codec_effectif {
                "vp9" => {
                    let threads = num_cpus();
                    args.extend(["-row-mt", "1", "-deadline", "realtime"].map(OsString::from));
                    args.extend(["-threads".into(), OsString::from(threads.to_string())]);
                    args.extend(["-speed".into(), OsString::from(speed.to_string())]);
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
                }
                _ => {
                    // h264, hevc (and default fallback)
                    let preset = match speed {
                        0..=1 => "slow",
                        2..=4 => "medium",
                        5..=6 => "fast",
                        _ => "ultrafast",
                    };
                    args.extend(["-preset", preset].map(OsString::from));
                }
            }
            if let Some(c) = crf {
                args.extend(["-crf".into(), OsString::from(c.to_string())]);
                if codec_effectif == "vp9" {
                    args.extend(["-b:v", "0"].map(OsString::from));
                }
            } else if let Some(kbps) = debit {
                args.extend(["-b:v".into(), OsString::from(format!("{kbps}k"))]);
            }
        }
    }

    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    (binaries::get_ffmpeg(), args)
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
    opts: &ConvertOpts,
) -> bool {
    copie_flux
        && !est_audio_uniquement
        && opts.audio_langs.trim().is_empty()
        && extension_minuscule(output) == "mkv"
        && ENTREES_MKVMERGE.contains(&extension_minuscule(input).as_str())
}

/// Streams kept by ffmpeg: everything MKV can hold, only video and audio for
/// containers that reject subtitle, attachment and data streams.
fn mapping_pistes(ext: &str, opts: &ConvertOpts, input: &Path) -> Vec<OsString> {
    let langues: Vec<&str> = opts
        .audio_langs
        .split(',')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut args: Vec<String> = Vec::new();
    if ext == "mkv" && langues.is_empty() && !opts.no_subs {
        args.extend(["-map", "0", "-map", "-0:d", "-c:s", "copy"].map(String::from));
    } else {
        args.extend(["-map", "0:v?"].map(String::from));
        if langues.is_empty() {
            args.extend(["-map", "0:a?"].map(String::from));
        } else {
            let indices = pistes_audio_par_langue(input, &langues);
            if indices.is_empty() {
                args.extend(["-map", "0:a?"].map(String::from));
            }
            for i in indices {
                args.extend(["-map".to_string(), format!("0:{i}")]);
            }
        }
        if ext == "mkv" {
            if !opts.no_subs {
                args.extend(["-map", "0:s?"].map(String::from));
            }
            args.extend(["-map", "0:t?", "-c:s", "copy"].map(String::from));
        }
    }
    args.into_iter().map(OsString::from).collect()
}

/// Indexes of the audio streams whose language is in `langues` (a stream with
/// no language tag counts as "und"). Empty when nothing matches or on error.
fn pistes_audio_par_langue(input: &Path, langues: &[&str]) -> Vec<u32> {
    let sortie = binaries::silent_cmd(binaries::get_ffprobe())
        .stdin(Stdio::null())
        .args([
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=index:stream_tags=language",
            "-of",
            "csv=p=0",
        ])
        .arg(input)
        .output();
    let Ok(sortie) = sortie else {
        return Vec::new();
    };
    String::from_utf8_lossy(&sortie.stdout)
        .lines()
        .filter_map(|ligne| {
            let mut champs = ligne.trim().split(',');
            let index = champs.next()?.trim().parse::<u32>().ok()?;
            let langue = champs.next().map(str::trim).unwrap_or("");
            let langue = if langue.is_empty() { "und" } else { langue };
            langues
                .iter()
                .any(|l| l.eq_ignore_ascii_case(langue))
                .then_some(index)
        })
        .collect()
}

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

/// Seconds from "90", "1:30" or "00:01:30.5".
fn parse_instant(texte: &str) -> Option<f64> {
    let t = texte.trim();
    if t.is_empty() {
        None
    } else if t.contains(':') {
        crate::utils::parse_time_to_secs(t)
    } else {
        t.parse::<f64>().ok()
    }
}

/// Start and length (seconds) of a trim; the length is None up to the end.
pub fn plage_decoupe(debut: &str, fin: &str, duree_totale: Option<f64>) -> (f64, Option<f64>) {
    let start = parse_instant(debut).unwrap_or(0.0).max(0.0);
    let end = parse_instant(fin).or(duree_totale);
    (start, end.map(|e| (e - start).max(0.0)))
}

/// Cuts a time range without re-encoding (the cut snaps to the nearest keyframe).
pub fn decouper(
    input: &Path,
    output: &Path,
    debut: &str,
    fin: &str,
) -> Result<Child, std::io::Error> {
    let (start, longueur) = plage_decoupe(debut, fin, None);
    let mut args: Vec<OsString> = vec!["-nostdin".into(), "-ss".into(), start.to_string().into()];
    args.extend(["-i".into(), input.as_os_str().to_os_string()]);
    if let Some(l) = longueur {
        args.extend(["-t".into(), l.to_string().into()]);
    }
    args.extend(mapping_pistes(
        &extension_minuscule(output),
        &ConvertOpts::default(),
        input,
    ));
    args.extend(["-c", "copy", "-avoid_negative_ts", "make_zero"].map(OsString::from));
    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    lancer_ffmpeg(args)
}

/// Joins files end to end without re-encoding. Returns the child and the
/// temporary list file to delete once it has finished.
pub fn fusionner(inputs: &[PathBuf], output: &Path) -> Result<(Child, PathBuf), std::io::Error> {
    let liste = std::env::temp_dir().join(format!("oxytools_concat_{}.txt", std::process::id()));
    let mut contenu = String::new();
    for p in inputs {
        let absolu = std::path::absolute(p).unwrap_or_else(|_| p.clone());
        let chemin = absolu
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "'\\''");
        contenu.push_str(&format!("file '{chemin}'\n"));
    }
    std::fs::write(&liste, contenu)?;
    let mut args: Vec<OsString> = vec![
        "-nostdin".into(),
        "-f".into(),
        "concat".into(),
        "-safe".into(),
        "0".into(),
        "-i".into(),
        liste.as_os_str().to_os_string(),
    ];
    args.extend(mapping_pistes(
        &extension_minuscule(output),
        &ConvertOpts::default(),
        Path::new(""),
    ));
    args.extend(["-c", "copy"].map(OsString::from));
    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    lancer_ffmpeg(args).map(|c| (c, liste))
}

const PISTES_EXTERNES: &[&str] = &[
    "srt", "ass", "ssa", "vtt", "sup", "mka", "aac", "ac3", "eac3", "dts", "flac", "mp3", "opus",
    "ogg",
];

/// Audio and subtitle files named after the video (`movie.fr.srt` for `movie.mkv`).
pub fn trouver_pistes_externes(input: &Path) -> Vec<PathBuf> {
    let (Some(dossier), Some(nom)) = (input.parent(), input.file_stem().and_then(|n| n.to_str()))
    else {
        return Vec::new();
    };
    let prefixe = format!("{}.", nom.to_lowercase());
    let Ok(entrees) = std::fs::read_dir(dossier) else {
        return Vec::new();
    };
    let mut trouves: Vec<PathBuf> = entrees
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p != input)
        .filter(|p| {
            let fichier = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_lowercase();
            fichier.starts_with(&prefixe)
                && !fichier.contains("_oxytools")
                && PISTES_EXTERNES.contains(&extension_minuscule(p).as_str())
        })
        .collect();
    trouves.sort();
    trouves
}

/// Muxes external tracks into a new MKV with mkvmerge.
pub fn ajouter_pistes(
    input: &Path,
    externes: &[PathBuf],
    output: &Path,
) -> Result<Child, std::io::Error> {
    let mut cmd = binaries::silent_cmd(binaries::get_mkvmerge());
    cmd.arg("--gui-mode").arg("-o").arg(output).arg(input);
    for p in externes {
        cmd.arg(p);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

/// Extracts the first subtitle track to SRT (text subtitles only).
pub fn extraire_sous_titres(input: &Path, output: &Path) -> Result<Child, std::io::Error> {
    let mut args: Vec<OsString> = vec!["-nostdin".into(), "-i".into(), input.as_os_str().into()];
    args.extend(["-map", "0:s:0", "-c:s", "srt"].map(OsString::from));
    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    lancer_ffmpeg(args)
}

/// Draws the first subtitle track onto the picture (re-encodes the video).
pub fn incruster_sous_titres(input: &Path, output: &Path) -> Result<Child, std::io::Error> {
    let chemin = input
        .to_string_lossy()
        .replace('\\', "/")
        .replace(':', "\\:")
        .replace('\'', "\\'");
    let est_webm = extension_minuscule(output) == "webm";
    let mut args: Vec<OsString> = vec!["-nostdin".into(), "-i".into(), input.as_os_str().into()];
    args.extend(["-map", "0:v:0", "-map", "0:a?"].map(OsString::from));
    args.extend(["-vf".into(), format!("subtitles='{chemin}':si=0").into()]);
    if est_webm {
        args.extend(
            [
                "-c:v",
                "libvpx-vp9",
                "-crf",
                "20",
                "-b:v",
                "0",
                "-c:a",
                "libopus",
            ]
            .map(OsString::from),
        );
    } else {
        args.extend(
            [
                "-c:v", "libx264", "-crf", "18", "-preset", "medium", "-c:a", "copy",
            ]
            .map(OsString::from),
        );
    }
    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    lancer_ffmpeg(args)
}

/// Saves one frame as an image.
pub fn miniature(input: &Path, output: &Path, instant: &str) -> Result<Child, std::io::Error> {
    let t = parse_instant(instant).unwrap_or(5.0).max(0.0);
    let mut args: Vec<OsString> = vec!["-nostdin".into(), "-ss".into(), t.to_string().into()];
    args.extend(["-i".into(), input.as_os_str().to_os_string()]);
    args.extend(["-frames:v", "1", "-q:v", "2"].map(OsString::from));
    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    lancer_ffmpeg(args)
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
