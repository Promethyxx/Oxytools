use super::*;
use crate::choices::RateMode;

/// Options of the Convert action beyond codec and acceleration.
#[derive(Clone, Default)]
pub struct ConvertOpts {
    /// "preset" (default), "crf" or "bitrate".
    pub(crate) rate_mode: RateMode,
    pub crf: u32,
    pub bitrate_kbps: u32,
    /// Target height in pixels, 0 keeps the source size.
    pub height: u32,
    pub tonemap: bool,
    /// Comma separated audio languages to keep, empty keeps everything.
    pub audio_langs: String,
    pub no_subs: bool,
    /// Loudness target in LUFS; normalizing re-encodes the audio tracks.
    pub normalize: Option<i32>,
    /// First pass measures; `loudnorm` works in one pass without them.
    pub loudness: Vec<Loudness>,
}

pub(super) const TONEMAP_FILTER: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p";

/// Converts a video or changes its container.
/// `codec`: "auto" (h264 for mp4/mkv/mov, vp9 for webm), "h264", "hevc", "av1", "vp9".
/// `accel`: "auto" (plausible hardware if available, else software), "software",
///                    "nvenc", "qsv", "amf", "videotoolbox", "vaapi".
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
pub(super) fn construire_commande(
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
        if opts.normalize.is_some() {
            args.extend(codecs_audio(&ext, &pistes.audio, opts));
        }
        args.extend(pochettes);
        args.extend(pistes.sous_titres);
    } else {
        let flux = probe_streams(input);
        let pistes = mapping_pistes(&ext, opts, &flux)?;
        let pochettes = args_pochettes(&ext, &pistes, output);
        args.extend(pistes.maps);
        args.extend(pistes.sous_titres);
        args.extend(codecs_audio(&ext, &pistes.audio, opts));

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
        if encodeur.ends_with("_vaapi")
            && let Some(vaapi) = vaapi()
        {
            filtres.push(filtre_vaapi(codec_effectif));
            let peripherique = vaapi.peripherique.clone().into_os_string();
            args.splice(1..1, ["-vaapi_device".into(), peripherique]);
        } else if codec_effectif == "h264" {
            // H.264 players rarely read anything but 8 bit 4:2:0.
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
        } else if opts.rate_mode == RateMode::Crf {
            Some(opts.crf)
        } else {
            None
        };
        let debit: Option<u32> = if !garder_qualite && opts.rate_mode == RateMode::Bitrate {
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

/// Audio codecs a container takes untouched, None meaning any.
pub(super) fn audio_accepte(ext: &str) -> Option<&'static [&'static str]> {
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
/// Normalizing re-encodes every track, in its own codec when possible.
pub(super) fn codecs_audio(
    ext: &str,
    pistes: &[&MediaStream],
    opts: &ConvertOpts,
) -> Vec<OsString> {
    let mut args: Vec<String> = Vec::new();
    for (i, piste) in pistes.iter().enumerate() {
        let accepte =
            audio_accepte(ext).is_none_or(|codecs| codecs.contains(&piste.codec.as_str()));
        let copie = accepte && opts.normalize.is_none();
        let encodeur = match ext {
            _ if copie => "copy",
            _ if opts.normalize.is_some() && accepte => match piste.codec.as_str() {
                "mp3" => "libmp3lame",
                "opus" => "libopus",
                "vorbis" => "libvorbis",
                "aac" => "aac",
                "mp2" => "mp2",
                "ac3" => "ac3",
                "eac3" => "eac3",
                "flac" => "flac",
                "alac" => "alac",
                "pcm_s16le" => "pcm_s16le",
                "pcm_s24le" => "pcm_s24le",
                _ => "flac",
            },
            "webm" => "libopus",
            "avi" => "ac3",
            _ => "aac",
        };
        args.extend([format!("-c:a:{i}"), encodeur.to_string()]);
        if copie {
            continue;
        }
        let sans_perte = matches!(encodeur, "flac" | "alac") || encodeur.starts_with("pcm_");
        if !sans_perte {
            let debit = if opts.normalize.is_some() && accepte && piste.bit_rate > 0 {
                piste.bit_rate.to_string()
            } else {
                format!("{}k", (64 * piste.channels.max(2)).min(640))
            };
            args.extend([format!("-b:a:{i}"), debit]);
        }
        let mut filtres = if let Some(cible) = opts.normalize {
            let mesure = opts.loudness.iter().find(|m| m.index == piste.index);
            loudness::filters(cible, mesure, &piste.sample_rate)
        } else {
            Vec::new()
        };
        if opts.normalize.is_some() && sans_perte && !piste.sample_fmt.is_empty() {
            filtres.push(format!("aformat=sample_fmts={}", piste.sample_fmt));
        }
        if encodeur == "libopus" {
            filtres.push(OPUS_LAYOUTS.to_string());
        } else if encodeur == "ac3" && piste.channels > 6 {
            filtres.push("aformat=channel_layouts=5.1".to_string());
        }
        if !filtres.is_empty() {
            args.extend([format!("-filter:a:{i}"), filtres.join(",")]);
        }
    }
    args.into_iter().map(OsString::from).collect()
}
