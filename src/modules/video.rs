use crate::modules::binaries;
use crate::utils::{MediaStream, OPUS_LAYOUTS, probe_streams};
use std::collections::HashSet;
use std::ffi::OsString;
use std::hash::{DefaultHasher, Hash, Hasher};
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
    )
    .map_err(std::io::Error::other)?;
    let mkvmerge = utilise_mkvmerge(input, output, copie_flux, est_audio_uniquement, opts);
    if !mkvmerge {
        extraire_pochettes(input, output, &args)?;
    }
    crate::log_info(&format!(
        "video::traiter_video | {:?} {:?}",
        programme, args
    ));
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
    let commande = construire_commande(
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
    let (programme, args) = match commande {
        Ok(commande) => commande,
        Err(e) => return e,
    };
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
) -> Result<(PathBuf, Vec<OsString>), String> {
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
        return Ok((binaries::get_mkvmerge(), args));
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
                "0:V:0",
                "-vf",
                "fps=12,scale=480:-1:flags=lanczos",
                "-loop",
                "0",
            ]
            .map(OsString::from),
        );
    } else if copie_flux {
        let flux = probe_streams(input);
        let pistes = mapping_pistes(&ext, opts, &flux)?;
        let pochettes = args_pochettes(&ext, &pistes, output);
        args.extend(pistes.maps);
        args.extend(["-c", "copy"].map(OsString::from));
        args.extend(pochettes);
        args.extend(pistes.sous_titres);
    } else {
        let flux = probe_streams(input);
        let pistes = mapping_pistes(&ext, opts, &flux)?;
        let pochettes = args_pochettes(&ext, &pistes, output);
        args.extend(pistes.maps);
        args.extend(pistes.sous_titres);
        args.extend(codecs_audio(&ext, &pistes.audio));

        // "auto" keeps the historical per-container behavior; an explicit user
        // choice (h264/hevc/av1/vp9) takes precedence if the container holds it.
        let codec_effectif = if codecs_pour_conteneur(&ext).contains(&codec) {
            codec
        } else {
            match ext.as_str() {
                "webm" => "vp9",
                _ => "h264",
            }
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
        // H.264 players rarely read anything but 8 bit 4:2:0.
        if codec_effectif == "h264" {
            filtres.push("format=yuv420p".to_string());
        }
        // Covers are copied: a filter on every video stream would reject them.
        if !filtres.is_empty() {
            let chaine = OsString::from(filtres.join(","));
            for n in 0..pistes.videos.max(1) {
                args.extend([format!("-filter:v:{n}").into(), chaine.clone()]);
            }
        }
        args.extend(pochettes);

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
            args.extend(options_materielles(&encodeur, codec_effectif, speed, crf));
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
    Ok((binaries::get_ffmpeg(), args))
}

/// Video codecs the output container can hold.
pub fn codecs_pour_conteneur(ext: &str) -> &'static [&'static str] {
    match ext {
        "webm" => &["vp9", "av1"],
        "mov" | "ts" => &["h264", "hevc"],
        _ => &["h264", "hevc", "av1", "vp9"],
    }
}

/// Speed and constant quality options, named differently by every vendor.
/// Without a CRF the encoder keeps its own rate control.
fn options_materielles(encodeur: &str, codec: &str, speed: u32, crf: Option<u32>) -> Vec<OsString> {
    let niveau = |choix: [&'static str; 4]| match speed {
        0..=1 => choix[0],
        2..=4 => choix[1],
        5..=6 => choix[2],
        _ => choix[3],
    };
    let mut args: Vec<String> = Vec::new();
    let mut option = |nom: &str, valeur: &str| args.extend([nom.to_string(), valeur.to_string()]);
    if encodeur.ends_with("_nvenc") {
        option("-preset", niveau(["p7", "p5", "p3", "p1"]));
        if let Some(c) = crf {
            option("-rc", "vbr");
            option("-cq", &c.to_string());
            option("-b:v", "0");
        }
    } else if encodeur.ends_with("_qsv") {
        option("-preset", niveau(["slow", "medium", "fast", "veryfast"]));
        if let Some(c) = crf {
            option("-global_quality", &c.max(1).to_string());
        }
    } else if encodeur.ends_with("_amf") {
        option(
            "-quality",
            niveau(["quality", "balanced", "speed", "speed"]),
        );
        if let Some(c) = crf {
            // AV1 quantizers go up to 255 instead of 51.
            let qp = if codec == "av1" { (c * 4).min(255) } else { c }.to_string();
            option("-rc", "cqp");
            option("-qp_i", &qp);
            option("-qp_p", &qp);
            if codec == "h264" {
                option("-qp_b", &qp);
            }
        }
    } else if encodeur.ends_with("_videotoolbox")
        && let Some(c) = crf
    {
        // VideoToolbox rates quality from 1 to 100, higher being better.
        option("-q:v", &100u32.saturating_sub(c * 2).max(1).to_string());
    }
    args.into_iter().map(OsString::from).collect()
}

/// Audio codecs a container takes untouched, None meaning any.
fn audio_accepte(ext: &str) -> Option<&'static [&'static str]> {
    match ext {
        "mp4" => Some(&["aac", "mp3", "ac3", "eac3", "alac", "opus", "flac"]),
        "mov" => Some(&[
            "aac",
            "mp3",
            "ac3",
            "eac3",
            "alac",
            "pcm_s16le",
            "pcm_s24le",
        ]),
        "ts" => Some(&["aac", "mp3", "mp2", "ac3", "eac3", "dts", "opus"]),
        "avi" => Some(&["mp3", "mp2", "ac3", "pcm_s16le"]),
        "webm" => Some(&["opus", "vorbis"]),
        _ => None,
    }
}

/// Copies each audio track the container holds and converts only the others.
fn codecs_audio(ext: &str, pistes: &[&MediaStream]) -> Vec<OsString> {
    let mut args: Vec<String> = Vec::new();
    for (i, piste) in pistes.iter().enumerate() {
        let copie = audio_accepte(ext).is_none_or(|codecs| codecs.contains(&piste.codec.as_str()));
        let encodeur = match ext {
            _ if copie => "copy",
            "webm" => "libopus",
            "avi" => "ac3",
            _ => "aac",
        };
        args.extend([format!("-c:a:{i}"), encodeur.to_string()]);
        if copie {
            continue;
        }
        let debit = (64 * piste.channels.max(2)).min(640);
        args.extend([format!("-b:a:{i}"), format!("{debit}k")]);
        if encodeur == "libopus" {
            args.extend([format!("-filter:a:{i}"), OPUS_LAYOUTS.to_string()]);
        } else if encodeur == "ac3" && piste.channels > 6 {
            args.extend([
                format!("-filter:a:{i}"),
                "aformat=channel_layouts=5.1".to_string(),
            ]);
        }
    }
    args.into_iter().map(OsString::from).collect()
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

struct Pistes<'a> {
    maps: Vec<OsString>,
    /// Number of real video streams, covers excluded.
    videos: usize,
    pieces_jointes: usize,
    pochettes: Vec<&'a MediaStream>,
    /// Audio tracks in output order.
    audio: Vec<&'a MediaStream>,
    /// Codec overrides to place after the generic codec options.
    sous_titres: Vec<OsString>,
}

/// Streams kept by ffmpeg: everything MKV can hold, only video and audio for
/// containers that reject subtitle, attachment and data streams.
fn mapping_pistes<'a>(
    ext: &str,
    opts: &ConvertOpts,
    flux: &'a [MediaStream],
) -> Result<Pistes<'a>, String> {
    let langues: Vec<&str> = opts
        .audio_langs
        .split(',')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let mut audio: Vec<&MediaStream> = flux.iter().filter(|f| f.kind == "audio").collect();
    let mut args: Vec<String> = Vec::new();
    let (pochettes, videos): (Vec<&MediaStream>, Vec<&MediaStream>) = flux
        .iter()
        .filter(|f| f.kind == "video")
        .partition(|f| f.attached_pic);
    {
        // By index: the concat demuxer forgets which streams are covers.
        if videos.is_empty() {
            args.extend(["-map", "0:V?"].map(String::from));
        }
        for f in &videos {
            args.extend(["-map".to_string(), format!("0:{}", f.index)]);
        }
        if langues.is_empty() || audio.is_empty() {
            args.extend(["-map", "0:a?"].map(String::from));
        } else {
            let presentes: Vec<&str> = audio.iter().map(|f| langue_de(f)).collect();
            let presentes = presentes.join(", ");
            audio.retain(|f| langues.iter().any(|l| meme_langue(l, langue_de(f))));
            if audio.is_empty() {
                return Err(format!(
                    "no audio track matches '{}' (tracks: {presentes})",
                    opts.audio_langs.trim()
                ));
            }
            for f in &audio {
                args.extend(["-map".to_string(), format!("0:{}", f.index)]);
            }
        }
        if ext == "mkv" {
            if !opts.no_subs {
                args.extend(["-map", "0:s?"].map(String::from));
            }
            args.extend(["-map", "0:t?", "-c:s", "copy"].map(String::from));
        }
    }
    // Matroska has no room for the MP4 text subtitles: they become SRT.
    let mut sous_titres = Vec::new();
    if ext == "mkv" && !opts.no_subs {
        for (i, f) in flux.iter().filter(|f| f.kind == "subtitle").enumerate() {
            if f.codec == "mov_text" {
                sous_titres.extend([format!("-c:s:{i}"), "srt".to_string()]);
            }
        }
    }
    Ok(Pistes {
        videos: videos.len(),
        pieces_jointes: flux.iter().filter(|f| f.kind == "attachment").count(),
        pochettes,
        maps: args.into_iter().map(OsString::from).collect(),
        audio,
        sous_titres: sous_titres.into_iter().map(OsString::from).collect(),
    })
}

/// Covers stay covers: an attachment in MKV, a marked picture in MP4. The other
/// containers cannot hold one.
fn args_pochettes(ext: &str, pistes: &Pistes, output: &Path) -> Vec<OsString> {
    let mut args: Vec<OsString> = Vec::new();
    for (i, pochette) in pistes.pochettes.iter().enumerate() {
        if ext == "mp4" {
            let n = pistes.videos + i;
            args.extend(["-map".into(), format!("0:{}", pochette.index).into()]);
            args.extend([format!("-c:v:{n}").into(), "copy".into()]);
            args.extend([format!("-disposition:v:{n}").into(), "attached_pic".into()]);
        } else if ext == "mkv" {
            let (nom, mime) = nom_pochette(i, pochette);
            args.extend([
                "-attach".into(),
                dossier_pochettes(output).join(&nom).into(),
            ]);
            // Attachments mapped from the source come first.
            let flux = format!("-metadata:s:t:{}", pistes.pieces_jointes + i);
            args.extend([flux.clone().into(), format!("mimetype={mime}").into()]);
            args.extend([flux.into(), format!("filename={nom}").into()]);
        }
    }
    args
}

fn nom_pochette(i: usize, pochette: &MediaStream) -> (String, &'static str) {
    let (extension, mime) = if pochette.codec == "png" {
        ("png", "image/png")
    } else {
        ("jpg", "image/jpeg")
    };
    match i {
        0 => (format!("cover.{extension}"), mime),
        _ => (format!("cover_{}.{extension}", i + 1), mime),
    }
}

/// Temporary folder of the covers to attach to `output`.
fn dossier_pochettes(output: &Path) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    output.hash(&mut hasher);
    std::env::temp_dir().join(format!(
        "oxytools_cover_{}_{:x}",
        std::process::id(),
        hasher.finish()
    ))
}

/// Writes the files the `-attach` options of a command expect.
fn extraire_pochettes(input: &Path, output: &Path, args: &[OsString]) -> std::io::Result<()> {
    if !args.iter().any(|a| a == "-attach") {
        return Ok(());
    }
    let dossier = dossier_pochettes(output);
    std::fs::create_dir_all(&dossier)?;
    let flux = probe_streams(input);
    let pochettes = flux.iter().filter(|f| f.kind == "video" && f.attached_pic);
    for (i, pochette) in pochettes.enumerate() {
        let status = binaries::silent_cmd(binaries::get_ffmpeg())
            .stdin(Stdio::null())
            .args(["-v", "error", "-y", "-i"])
            .arg(input)
            .args(["-map", &format!("0:{}", pochette.index)])
            .args(["-c", "copy", "-frames:v", "1", "-update", "1"])
            .arg(dossier.join(nom_pochette(i, pochette).0))
            .status()?;
        if !status.success() {
            return Err(std::io::Error::other("could not read the embedded cover"));
        }
    }
    Ok(())
}

/// Removes the temporary covers once the command writing `output` has ended.
pub fn nettoyer_pochettes(output: &Path) {
    let dossier = dossier_pochettes(output);
    if dossier.is_dir()
        && let Err(e) = std::fs::remove_dir_all(&dossier)
    {
        crate::log_warn(&format!("video::nettoyer_pochettes {dossier:?}: {e}"));
    }
}

/// A stream with no language tag counts as "und".
fn langue_de(flux: &MediaStream) -> &str {
    if flux.language.is_empty() {
        "und"
    } else {
        &flux.language
    }
}

/// ISO 639-1 code first, then the 639-2 codes found in media files.
const LANGUES: &[&[&str]] = &[
    &["am", "amh"],
    &["ar", "ara"],
    &["bn", "ben"],
    &["cs", "cze", "ces"],
    &["da", "dan"],
    &["de", "ger", "deu"],
    &["el", "gre", "ell"],
    &["en", "eng"],
    &["es", "spa"],
    &["fi", "fin"],
    &["fr", "fre", "fra"],
    &["ha", "hau"],
    &["he", "heb"],
    &["hi", "hin"],
    &["hu", "hun"],
    &["id", "ind"],
    &["it", "ita"],
    &["ja", "jpn"],
    &["ko", "kor"],
    &["mr", "mar"],
    &["nl", "dut", "nld"],
    &["no", "nor"],
    &["pl", "pol"],
    &["pt", "por"],
    &["ro", "rum", "ron"],
    &["ru", "rus"],
    &["sv", "swe"],
    &["sw", "swa"],
    &["ta", "tam"],
    &["te", "tel"],
    &["th", "tha"],
    &["tl", "tgl"],
    &["tr", "tur"],
    &["uk", "ukr"],
    &["vi", "vie"],
    &["zh", "chi", "zho"],
];

fn meme_langue(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
        || LANGUES.iter().any(|codes| {
            codes.iter().any(|c| c.eq_ignore_ascii_case(a))
                && codes.iter().any(|c| c.eq_ignore_ascii_case(b))
        })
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

/// Seconds from "90", "1:30" or "00:01:30.5", None when the field is empty.
fn parse_instant(texte: &str) -> Result<Option<f64>, String> {
    let t = texte.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let secondes = if t.contains(':') {
        crate::utils::parse_time_to_secs(t)
    } else {
        t.parse::<f64>().ok()
    };
    secondes
        .filter(|s| s.is_finite() && *s >= 0.0)
        .map(Some)
        .ok_or_else(|| format!("invalid time '{t}' (expected 90, 1:30 or 00:01:30.5)"))
}

/// Start and length (seconds) of a trim; the length is None up to the end.
pub fn plage_decoupe(
    debut: &str,
    fin: &str,
    duree_totale: Option<f64>,
) -> Result<(f64, Option<f64>), String> {
    let start = parse_instant(debut)?.unwrap_or(0.0);
    let end = parse_instant(fin)?.or(duree_totale);
    match end {
        Some(e) if e <= start => Err(format!("nothing to keep between {start} s and {e} s")),
        _ => Ok((start, end.map(|e| e - start))),
    }
}

/// Cuts a time range without re-encoding (the cut snaps to the nearest keyframe).
pub fn decouper(
    input: &Path,
    output: &Path,
    debut: &str,
    fin: &str,
) -> Result<Child, std::io::Error> {
    let (start, longueur) = plage_decoupe(debut, fin, None).map_err(std::io::Error::other)?;
    let mut args: Vec<OsString> = vec!["-nostdin".into(), "-ss".into(), start.to_string().into()];
    args.extend(["-i".into(), input.as_os_str().to_os_string()]);
    if let Some(l) = longueur {
        args.extend(["-t".into(), l.to_string().into()]);
    }
    let flux = probe_streams(input);
    let pistes = mapping_pistes(&extension_minuscule(output), &ConvertOpts::default(), &flux)
        .map_err(std::io::Error::other)?;
    let pochettes = args_pochettes(&extension_minuscule(output), &pistes, output);
    args.extend(pistes.maps);
    args.extend(["-c", "copy", "-avoid_negative_ts", "make_zero"].map(OsString::from));
    args.extend(pochettes);
    args.extend(pistes.sous_titres);
    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    extraire_pochettes(input, output, &args)?;
    lancer_ffmpeg(args)
}

/// Joins files end to end without re-encoding. Returns the child and the
/// temporary list file to delete once it has finished.
pub fn fusionner(inputs: &[PathBuf], output: &Path) -> Result<(Child, PathBuf), std::io::Error> {
    verifier_fusion(inputs).map_err(std::io::Error::other)?;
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
    let flux = inputs.first().map(|p| probe_streams(p)).unwrap_or_default();
    let pistes = mapping_pistes(&extension_minuscule(output), &ConvertOpts::default(), &flux)
        .map_err(std::io::Error::other)?;
    let pochettes = args_pochettes(&extension_minuscule(output), &pistes, output);
    args.extend(pistes.maps);
    args.extend(["-c", "copy"].map(OsString::from));
    args.extend(pochettes);
    args.extend(pistes.sous_titres);
    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    if let Some(premier) = inputs.first() {
        extraire_pochettes(premier, output, &args)?;
    }
    lancer_ffmpeg(args).map(|c| (c, liste))
}

/// Joining without re-encoding only works between files built the same way.
fn verifier_fusion(inputs: &[PathBuf]) -> Result<(), String> {
    let signature = |p: &Path| -> Vec<(String, String, u64, u64, String, u32)> {
        probe_streams(p)
            .into_iter()
            .filter(|f| (f.kind == "video" && !f.attached_pic) || f.kind == "audio")
            .map(|f| {
                (
                    f.kind,
                    f.codec,
                    f.width,
                    f.height,
                    f.sample_rate,
                    f.channels,
                )
            })
            .collect()
    };
    let Some((premier, autres)) = inputs.split_first() else {
        return Ok(());
    };
    let attendue = signature(premier);
    match autres.iter().find(|p| signature(p) != attendue) {
        Some(autre) => Err(format!(
            "{autre:?} cannot be joined to {premier:?} without re-encoding: \
             codecs, sizes or audio tracks differ. Convert them to the same settings first"
        )),
        None => Ok(()),
    }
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
        if let Some(langue) = langue_externe(input, p) {
            cmd.args(["--language", &format!("0:{langue}")]);
        }
        cmd.arg(p);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

/// Language named between the video name and the extension: `movie.fr.srt`.
fn langue_externe(input: &Path, externe: &Path) -> Option<&'static str> {
    let nom = input.file_stem()?.to_str()?.to_lowercase();
    let piste = externe.file_stem()?.to_str()?.to_lowercase();
    let suite = piste.strip_prefix(&nom)?;
    suite.split('.').find_map(|partie| {
        LANGUES
            .iter()
            .find(|codes| codes.contains(&partie))
            .and_then(|codes| codes.get(1).copied())
    })
}

/// Subtitle codecs made of pictures, which have no text to save.
const SOUS_TITRES_IMAGES: &[&str] = &["hdmv_pgs_subtitle", "dvd_subtitle", "dvb_subtitle", "xsub"];

/// Extracts every text subtitle track to SRT. The first one goes to `output`,
/// the others are numbered next to it: the second value lists them.
pub fn extraire_sous_titres(
    input: &Path,
    output: &Path,
) -> Result<(Child, Vec<PathBuf>), std::io::Error> {
    let flux = probe_streams(input);
    let (images, textes): (Vec<&MediaStream>, Vec<&MediaStream>) = flux
        .iter()
        .filter(|f| f.kind == "subtitle")
        .partition(|f| SOUS_TITRES_IMAGES.contains(&f.codec.as_str()));
    if textes.is_empty() && !images.is_empty() {
        return Err(std::io::Error::other(
            "only picture subtitles (PGS, VobSub) found, they hold no text",
        ));
    }
    let base = output.file_stem().unwrap_or_default().to_string_lossy();
    let mut args: Vec<OsString> = vec!["-nostdin".into(), "-i".into(), input.as_os_str().into()];
    let premiere = textes
        .first()
        .map_or_else(|| "0:s:0".to_string(), |f| format!("0:{}", f.index));
    args.extend(["-map".into(), premiere.into()]);
    args.extend(["-c:s", "srt", "-y"].map(OsString::from));
    args.push(output.into());
    let mut autres = Vec::new();
    for (n, piste) in textes.iter().enumerate().skip(1) {
        let nom = format!("{base}.{}.{}.srt", n + 1, langue_de(piste));
        let chemin = crate::modules::archive::reserver(&output.with_file_name(nom), false)
            .map_err(std::io::Error::other)?;
        args.extend(["-map".into(), format!("0:{}", piste.index).into()]);
        args.extend(["-c:s", "srt"].map(OsString::from));
        args.push(chemin.clone().into());
        autres.push(chemin);
    }
    lancer_ffmpeg(args).map(|child| (child, autres))
}

/// Draws the first subtitle track onto the picture (re-encodes the video).
pub fn incruster_sous_titres(input: &Path, output: &Path) -> Result<Child, std::io::Error> {
    let chemin = echapper_filtre(&input.to_string_lossy().replace('\\', "/"));
    let ext = extension_minuscule(output);
    let flux = probe_streams(input);
    let audio: Vec<&MediaStream> = flux.iter().filter(|f| f.kind == "audio").collect();
    let mut args: Vec<OsString> = vec!["-nostdin".into(), "-i".into(), input.as_os_str().into()];
    args.extend(["-map", "0:V:0", "-map", "0:a?"].map(OsString::from));
    args.extend([
        "-filter:v:0".into(),
        format!("subtitles={chemin}:si=0,format=yuv420p").into(),
    ]);
    if ext == "webm" {
        args.extend(["-c:v", "libvpx-vp9", "-crf", "20", "-b:v", "0"].map(OsString::from));
    } else {
        args.extend(["-c:v", "libx264", "-crf", "18", "-preset", "medium"].map(OsString::from));
    }
    args.extend(codecs_audio(&ext, &audio));
    let pistes = Pistes {
        maps: Vec::new(),
        videos: 1,
        pieces_jointes: 0,
        pochettes: flux
            .iter()
            .filter(|f| f.kind == "video" && f.attached_pic)
            .collect(),
        audio: Vec::new(),
        sous_titres: Vec::new(),
    };
    args.extend(args_pochettes(&ext, &pistes, output));
    args.extend(["-y".into(), output.as_os_str().to_os_string()]);
    extraire_pochettes(input, output, &args)?;
    lancer_ffmpeg(args)
}

/// Escapes a filter option value twice: for the option list, then for the graph.
fn echapper_filtre(valeur: &str) -> String {
    let echapper = |texte: &str, speciaux: &str| {
        texte.chars().fold(String::new(), |mut sortie, c| {
            if speciaux.contains(c) {
                sortie.push('\\');
            }
            sortie.push(c);
            sortie
        })
    };
    echapper(&echapper(valeur, "\\':"), "\\'[],;")
}

/// Saves one frame as an image.
pub fn miniature(input: &Path, output: &Path, instant: &str) -> Result<Child, std::io::Error> {
    let t = parse_instant(instant)
        .map_err(std::io::Error::other)?
        .unwrap_or(5.0);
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
