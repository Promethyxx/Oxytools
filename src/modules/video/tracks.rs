use super::*;

/// Input extensions mkvmerge can read; anything else falls back to ffmpeg.
pub(super) const ENTREES_MKVMERGE: &[&str] = &[
    "mkv", "mka", "mks", "webm", "mp4", "m4v", "mov", "avi", "ts", "m2ts", "mts", "mpg", "mpeg",
    "ogv", "ogm",
];

pub(super) fn extension_minuscule(path: &Path) -> String {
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
        && opts.normalize.is_none()
        && opts.audio_langs.trim().is_empty()
        && extension_minuscule(output) == "mkv"
        && ENTREES_MKVMERGE.contains(&extension_minuscule(input).as_str())
}

pub(super) struct Pistes<'a> {
    pub(super) maps: Vec<OsString>,
    /// Number of real video streams, covers excluded.
    pub(super) videos: usize,
    pub(super) pieces_jointes: usize,
    pub(super) pochettes: Vec<&'a MediaStream>,
    /// Audio tracks in output order.
    pub(super) audio: Vec<&'a MediaStream>,
    /// Codec overrides to place after the generic codec options.
    pub(super) sous_titres: Vec<OsString>,
}

/// Streams kept by ffmpeg: everything MKV can hold, only video and audio for
/// containers that reject subtitle, attachment and data streams.
pub(super) fn mapping_pistes<'a>(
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
pub(super) fn args_pochettes(ext: &str, pistes: &Pistes, output: &Path) -> Vec<OsString> {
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

pub(super) fn nom_pochette(i: usize, pochette: &MediaStream) -> (String, &'static str) {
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
pub(super) fn dossier_pochettes(output: &Path) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    output.hash(&mut hasher);
    crate::utils::temp_dir().join(format!(
        "oxytools_cover_{}_{:x}",
        std::process::id(),
        hasher.finish()
    ))
}

/// Writes the files the `-attach` options of a command expect.
pub(super) fn extraire_pochettes(
    input: &Path,
    output: &Path,
    args: &[OsString],
) -> std::io::Result<()> {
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
pub(super) fn langue_de(flux: &MediaStream) -> &str {
    if flux.language.is_empty() {
        "und"
    } else {
        &flux.language
    }
}

/// ISO 639-1 code first, then the 639-2 codes found in media files.
pub(super) const LANGUES: &[&[&str]] = &[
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

pub(super) fn meme_langue(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
        || LANGUES.iter().any(|codes| {
            codes.iter().any(|c| c.eq_ignore_ascii_case(a))
                && codes.iter().any(|c| c.eq_ignore_ascii_case(b))
        })
}
