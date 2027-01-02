use super::*;

/// Seconds from "90", "1:30" or "00:01:30.5", None when the field is empty.
pub(super) fn parse_instant(texte: &str) -> Result<Option<f64>, String> {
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
    let liste =
        crate::utils::temp_dir().join(format!("oxytools_concat_{}.txt", std::process::id()));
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
pub(super) fn verifier_fusion(inputs: &[PathBuf]) -> Result<(), String> {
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

pub(super) const PISTES_EXTERNES: &[&str] = &[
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
pub(super) fn langue_externe(input: &Path, externe: &Path) -> Option<&'static str> {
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
pub(super) const SOUS_TITRES_IMAGES: &[&str] =
    &["hdmv_pgs_subtitle", "dvd_subtitle", "dvb_subtitle", "xsub"];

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
    args.extend(codecs_audio(&ext, &audio, &ConvertOpts::default()));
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
pub(super) fn echapper_filtre(valeur: &str) -> String {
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
