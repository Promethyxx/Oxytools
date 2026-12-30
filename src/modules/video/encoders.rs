use super::*;

/// List of video encoders actually compiled into the ffmpeg binary in use
/// (bundled or system), queried only once per app launch.
/// Hardcoding "libx264 is always available" is wrong as soon as a custom
/// ffmpeg or a minimal build is used; ask ffmpeg directly.
pub(super) static ENCODEURS_DISPO: OnceLock<HashSet<String>> = OnceLock::new();

pub(super) fn encodeurs_disponibles() -> &'static HashSet<String> {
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
pub(super) static ACCEL_FONCTIONNELLES: OnceLock<HashSet<&'static str>> = OnceLock::new();

pub(super) fn accels_fonctionnelles() -> &'static HashSet<&'static str> {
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
pub(super) fn tester_encodeur_reel(accel: &str) -> bool {
    if accel == "vaapi" {
        return vaapi().is_some();
    }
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

pub(super) fn accel_plausible(accel: &str) -> bool {
    accels_fonctionnelles().contains(accel)
}

pub(super) fn accel_pour_codec(codec: &str, accel: &str) -> bool {
    accel_plausible(accel)
        && (accel != "vaapi" || vaapi().is_some_and(|v| v.codecs.contains(codec)))
}

// VAAPI comes last: on Linux it is what remains when no vendor encoder works.
pub(super) const ACCEL_MATERIELLES: &[&str] = &["nvenc", "qsv", "amf", "videotoolbox", "vaapi"];

// ════════════════════════════════════════════════════════════════════════
//  VAAPI (Linux)
// ════════════════════════════════════════════════════════════════════════

pub(super) struct Vaapi {
    pub(super) peripherique: PathBuf,
    codecs: HashSet<&'static str>,
}

/// First render node able to encode, with the codecs it accepts. Unlike other
/// vendors, support varies from one codec to the next, so each one is tried.
pub(super) fn vaapi() -> Option<&'static Vaapi> {
    static VAAPI: OnceLock<Option<Vaapi>> = OnceLock::new();
    VAAPI
        .get_or_init(|| {
            if !cfg!(target_os = "linux") {
                return None;
            }
            noeuds_rendu().into_iter().find_map(|peripherique| {
                let codecs: HashSet<&'static str> = ["h264", "hevc", "av1"]
                    .into_iter()
                    .filter(|codec| tester_vaapi(&peripherique, codec))
                    .collect();
                (!codecs.is_empty()).then_some(Vaapi {
                    peripherique,
                    codecs,
                })
            })
        })
        .as_ref()
}

fn noeuds_rendu() -> Vec<PathBuf> {
    let mut noeuds: Vec<PathBuf> = std::fs::read_dir("/dev/dri")
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with("renderD"))
                .map(|e| e.path())
                .collect()
        })
        .unwrap_or_default();
    noeuds.sort();
    noeuds
}

fn tester_vaapi(peripherique: &Path, codec: &str) -> bool {
    let encodeur = format!("{codec}_vaapi");
    if !encodeurs_disponibles().contains(&encodeur) {
        return false;
    }
    let resultat = binaries::silent_cmd(binaries::get_ffmpeg())
        .stdin(Stdio::null())
        .args(["-hide_banner", "-loglevel", "error", "-vaapi_device"])
        .arg(peripherique)
        .args(["-f", "lavfi", "-i", "color=black:size=320x240"])
        .args(["-vf", &filtre_vaapi(codec), "-frames:v", "1"])
        .args(["-c:v", &encodeur, "-f", "null", "-"])
        .output();
    matches!(resultat, Ok(o) if o.status.success())
}

/// Sends the frames to the GPU. H.264 is limited to 8 bit, the others keep 10.
pub(super) fn filtre_vaapi(codec: &str) -> String {
    let formats = if codec == "h264" { "nv12" } else { "nv12|p010" };
    format!("format={formats},hwupload")
}

/// ffmpeg encoder name for a given codec + acceleration.
/// VP9 has no widely available/tested hardware acceleration here,
/// never pretend a hardware combination exists for it.
pub(super) fn nom_encodeur(codec: &str, accel: &str) -> Option<String> {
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
pub(super) fn resoudre_encodeur(codec: &str, accel_demande: &str) -> (String, bool) {
    let dispo = encodeurs_disponibles();

    if accel_demande != "auto" && accel_demande != "software" {
        // Acceleration explicitly requested by the user: it takes precedence,
        // but only if the matching GPU is really there.
        if accel_pour_codec(codec, accel_demande)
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
            if !accel_pour_codec(codec, accel) {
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

/// Speed and constant quality options, named differently by every vendor.
/// Without a CRF the encoder keeps its own rate control.
pub(super) fn options_materielles(
    encodeur: &str,
    codec: &str,
    speed: u32,
    crf: Option<u32>,
) -> Vec<OsString> {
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
    } else if encodeur.ends_with("_vaapi") {
        // The speed scale of VAAPI depends on the driver, so it is left alone.
        if let Some(c) = crf {
            let qp = if codec == "av1" { (c * 4).min(255) } else { c };
            option("-rc_mode", "CQP");
            option("-global_quality", &qp.max(1).to_string());
        }
    } else if encodeur.ends_with("_videotoolbox")
        && let Some(c) = crf
    {
        // VideoToolbox rates quality from 1 to 100, higher being better.
        option("-q:v", &100u32.saturating_sub(c * 2).max(1).to_string());
    }
    args.into_iter().map(OsString::from).collect()
}

#[cfg(test)]
#[path = "encoders_tests.rs"]
mod tests;
