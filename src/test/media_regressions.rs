use super::video::{creer_mkv_multi_audio, lancer_et_attendre};
use super::*;

// ═══════════════════════════════════════════════════════════════
//  AUDIO / VIDEO — regressions
// ═══════════════════════════════════════════════════════════════
pub(super) fn ffmpeg_fixture(args: &[&str]) {
    setup_tools();
    let status = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffmpeg())
        .args(["-nostdin", "-v", "error", "-y"])
        .args(args)
        .status()
        .expect("ffmpeg fixture spawn failed");
    assert!(status.success(), "FAIL fixture {args:?}");
}

#[test]
fn test_audio_extraire_pcm_et_alac() {
    let dir = setup("test_audio_extraire_pcm_alac");
    for (codec, extension) in [("pcm_s24le", "wav"), ("alac", "m4a")] {
        let source = format!("{dir}/{codec}.mkv");
        ffmpeg_fixture(&["-f", "lavfi", "-i", "sine=d=1", "-c:a", codec, &source]);
        let found = crate::modules::audio::detecter_extension(Path::new(&source));
        assert_eq!(found, extension);
        let output = format!("{dir}/{codec}_out.{found}");
        lancer_et_attendre(
            crate::modules::audio::extraire(Path::new(&source), Path::new(&output))
                .expect("extract spawn"),
            codec,
        );
        assert_eq!(
            probe_stream_field(&output, "a:0", "codec_name").as_deref(),
            Some(codec)
        );
    }
}

#[test]
fn test_audio_pochette_et_tags_conserves() {
    let dir = setup("test_audio_pochette");
    let cover = format!("{dir}/cover.jpg");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "color=red:s=640x640",
        "-frames:v",
        "1",
        &cover,
    ]);
    let source = format!("{dir}/source.mp3");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "sine=d=1",
        "-i",
        &cover,
        "-map",
        "0",
        "-map",
        "1",
        "-c:v",
        "copy",
        "-disposition:v",
        "attached_pic",
        "-metadata",
        "title=Titre",
        &source,
    ]);
    let mut input = source;
    // The last round reads the tags and cover back from an Ogg file.
    for name in ["a.mp3", "a.m4a", "a.flac", "a.ogg", "a.opus"] {
        let output = format!("{dir}/{name}");
        lancer_et_attendre(
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                2,
                crate::modules::audio::Volume::UNCHANGED,
            )
            .expect("convert spawn"),
            name,
        );
        let streams = crate::utils::probe_streams(Path::new(&output));
        assert!(
            streams.iter().any(|s| s.attached_pic && s.codec == "mjpeg"),
            "FAIL {name} — cover lost"
        );
        assert_eq!(streams.len(), 2, "FAIL {name} — unexpected streams");
        let tags = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffprobe())
            .args([
                "-v",
                "error",
                "-show_entries",
                "format_tags:stream_tags",
                &output,
            ])
            .output()
            .expect("ffprobe");
        assert!(
            String::from_utf8_lossy(&tags.stdout).contains("Titre"),
            "FAIL {name} — title lost"
        );
        if name == "a.ogg" {
            input = output;
        }
    }
}

#[test]
fn test_audio_wav_garde_la_profondeur() {
    let dir = setup("test_audio_wav_profondeur");
    let source = format!("{dir}/s24.flac");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "sine=d=1",
        "-sample_fmt",
        "s32",
        "-bits_per_raw_sample",
        "24",
        &source,
    ]);
    let output = format!("{dir}/s24.wav");
    lancer_et_attendre(
        crate::modules::audio::convertir(
            Path::new(&source),
            Path::new(&output),
            2,
            crate::modules::audio::Volume::UNCHANGED,
        )
        .expect("convert spawn"),
        "wav",
    );
    assert_eq!(
        probe_stream_field(&output, "a:0", "codec_name").as_deref(),
        Some("pcm_s24le")
    );
}

#[test]
fn test_video_audio_51_et_sous_titres_mp4() {
    let dir = setup("test_video_51");
    let srt = format!("{dir}/s.srt");
    fs::write(&srt, "1\n00:00:00,000 --> 00:00:00,800\nBonjour\n").expect("write srt");
    let source = format!("{dir}/source.mp4");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc=d=1:s=320x240",
        "-f",
        "lavfi",
        "-i",
        "sine=d=1",
        "-i",
        &srt,
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p10le",
        "-c:a",
        "ac3",
        "-ac",
        "6",
        "-c:s",
        "mov_text",
        &source,
    ]);
    for (name, audio) in [("o.mkv", "ac3"), ("o.mp4", "ac3"), ("o.webm", "opus")] {
        let output = format!("{dir}/{name}");
        lancer_et_attendre(
            crate::modules::video::traiter_video_opts(
                Path::new(&source),
                Path::new(&output),
                false,
                false,
                8,
                "h264",
                "software",
                false,
                &Default::default(),
            )
            .map(vider_stderr)
            .expect("convert spawn"),
            name,
        );
        assert_eq!(
            probe_stream_field(&output, "a:0", "codec_name").as_deref(),
            Some(audio),
            "FAIL {name} — audio codec"
        );
    }
    assert_eq!(
        probe_stream_field(&format!("{dir}/o.mkv"), "v:0", "pix_fmt").as_deref(),
        Some("yuv420p")
    );
    assert_eq!(
        probe_stream_field(&format!("{dir}/o.mkv"), "s:0", "codec_name").as_deref(),
        Some("subrip")
    );

    let burned = format!("{dir}/L'été [1], a;b.mkv");
    fs::copy(format!("{dir}/o.mkv"), &burned).expect("copy");
    let output = format!("{dir}/burned.mp4");
    lancer_et_attendre(
        crate::modules::video::incruster_sous_titres(Path::new(&burned), Path::new(&output))
            .map(vider_stderr)
            .expect("burn spawn"),
        "burn with punctuation",
    );
}

/// ffmpeg blocks once its stderr pipe is full and nobody reads it.
fn vider_stderr(mut child: std::process::Child) -> std::process::Child {
    if let Some(mut stderr) = child.stderr.take() {
        std::thread::spawn(move || std::io::copy(&mut stderr, &mut std::io::sink()));
    }
    child
}

#[test]
fn test_video_refus_explicites() {
    let dir = setup("test_video_refus");
    let source = format!("{dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);

    use crate::modules::video::{ConvertOpts, apercu_commande, fusionner, plage_decoupe};
    assert!(plage_decoupe("1h30", "", None).is_err());
    assert!(plage_decoupe("10", "5", None).is_err());
    assert_eq!(plage_decoupe("1:00", "90", None), Ok((60.0, Some(30.0))));

    let other = format!("{dir}/other.webm");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc=d=1:s=64x64",
        "-c:v",
        "libvpx-vp9",
        &other,
    ]);
    assert!(
        fusionner(
            &[input.clone(), other.into()],
            Path::new(&format!("{dir}/m.mkv"))
        )
        .is_err()
    );

    let tagged = format!("{dir}/tagged.mkv");
    ffmpeg_fixture(&[
        "-i",
        &source,
        "-map",
        "0",
        "-c",
        "copy",
        "-metadata:s:a:0",
        "language=fre",
        "-metadata:s:a:1",
        "language=eng",
        &tagged,
    ]);
    let preview = |langs: &str| {
        apercu_commande(
            Path::new(&tagged),
            Path::new("o.mp4"),
            true,
            4,
            "auto",
            "software",
            false,
            &ConvertOpts {
                audio_langs: langs.into(),
                ..Default::default()
            },
        )
    };
    assert!(preview("fr").contains("-map 0:1"));
    assert!(!preview("fr").contains("-map 0:2"));
    assert!(preview("de").contains("no audio track matches"));
}

#[test]
fn test_ffmpeg_erreur_et_annulation() {
    let dir = setup("test_ffmpeg_erreur");
    let progress = crate::utils::Progress::default();
    let pids = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let child = crate::modules::audio::extraire(
        Path::new(&format!("{dir}/absent.mkv")),
        Path::new(&format!("{dir}/o.mka")),
    )
    .expect("spawn");
    let error = crate::utils::wait_ffmpeg_with_progress(child, None, &progress, &pids)
        .expect_err("missing input");
    assert!(error.contains("No such file"), "FAIL error detail: {error}");

    let child = crate::modules::audio::extraire(
        Path::new(&format!("{TEST_VIDEO}/mkv.mkv")),
        Path::new(&format!("{dir}/o.mka")),
    )
    .expect("spawn");
    let cancel = {
        let pids = std::sync::Arc::clone(&pids);
        std::thread::spawn(move || {
            while pids.lock().expect("pids").is_empty() {
                std::thread::yield_now();
            }
            pids.lock().expect("pids").clear();
        })
    };
    let result = crate::utils::wait_ffmpeg_with_progress(child, None, &progress, &pids);
    cancel.join().expect("cancel thread");
    assert_eq!(result, Err(crate::utils::CANCELLED.to_string()));
}

#[test]
fn test_video_pochette_gardee() {
    let dir = setup("test_video_pochette");
    let cover = format!("{dir}/cover.jpg");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "color=red:s=200x200",
        "-frames:v",
        "1",
        &cover,
    ]);
    let plain = format!("{dir}/plain.mkv");
    creer_mkv_multi_audio(&plain);
    let source = format!("{dir}/covered.mkv");
    ffmpeg_fixture(&[
        "-i",
        &plain,
        "-map",
        "0",
        "-c",
        "copy",
        "-attach",
        &cover,
        "-metadata:s:t",
        "mimetype=image/jpeg",
        "-metadata:s:t",
        "filename=cover.jpg",
        &source,
    ]);

    let check = |output: &str, pictures: usize| {
        let streams = crate::utils::probe_streams(Path::new(output));
        let videos = streams.iter().filter(|s| s.kind == "video");
        let (covers, real): (Vec<_>, Vec<_>) = videos.partition(|s| s.attached_pic);
        assert_eq!(real.len(), 1, "FAIL {output} — video tracks");
        assert_eq!(covers.len(), pictures, "FAIL {output} — covers");
    };
    for (name, copy, pictures) in [
        ("e.mkv", false, 1),
        ("e.mp4", false, 1),
        ("c.mp4", true, 1),
        ("e.webm", false, 0),
    ] {
        let output = format!("{dir}/{name}");
        let child = crate::modules::video::traiter_video_opts(
            Path::new(&source),
            Path::new(&output),
            copy,
            false,
            8,
            "auto",
            "software",
            false,
            &Default::default(),
        )
        .map(vider_stderr)
        .expect("convert spawn");
        lancer_et_attendre(child, name);
        crate::modules::video::nettoyer_pochettes(Path::new(&output));
        check(&output, pictures);
    }

    let cut = format!("{dir}/cut.mkv");
    let child = crate::modules::video::decouper(Path::new(&source), Path::new(&cut), "0", "0.5")
        .map(vider_stderr)
        .expect("trim spawn");
    lancer_et_attendre(child, "trim");
    check(&cut, 1);

    let merged = format!("{dir}/merged.mkv");
    let inputs = [source.clone().into(), source.clone().into()];
    let (child, list) =
        crate::modules::video::fusionner(&inputs, Path::new(&merged)).expect("merge spawn");
    lancer_et_attendre(vider_stderr(child), "merge");
    let _ = fs::remove_file(list);
    check(&merged, 1);

    let burned = format!("{dir}/burned.mkv");
    fs::write(
        format!("{dir}/s.srt"),
        "1\n00:00:00,000 --> 00:00:00,800\nHi\n",
    )
    .expect("srt");
    let subbed = format!("{dir}/subbed.mkv");
    ffmpeg_fixture(&[
        "-i",
        &source,
        "-i",
        &format!("{dir}/s.srt"),
        "-map",
        "0:V",
        "-map",
        "0:a",
        "-map",
        "1",
        "-c",
        "copy",
        "-attach",
        &cover,
        "-metadata:s:t",
        "mimetype=image/jpeg",
        &subbed,
    ]);
    let child =
        crate::modules::video::incruster_sous_titres(Path::new(&subbed), Path::new(&burned))
            .map(vider_stderr)
            .expect("burn spawn");
    lancer_et_attendre(child, "burn");
    check(&burned, 1);
}

#[test]
fn test_video_langues_du_mux_et_toutes_les_pistes_srt() {
    let dir = setup("test_video_srt");
    let film = format!("{dir}/film.mkv");
    creer_mkv_multi_audio(&film);
    for (name, text) in [("film.fr.srt", "Bonjour"), ("film.en.srt", "Hello")] {
        fs::write(
            format!("{dir}/{name}"),
            format!("1\n00:00:00,000 --> 00:00:00,800\n{text}\n"),
        )
        .expect("srt");
    }
    let film = Path::new(&film);
    let externes = crate::modules::video::trouver_pistes_externes(film);
    let muxed = format!("{dir}/muxed.mkv");
    lancer_et_attendre(
        crate::modules::video::ajouter_pistes(film, &externes, Path::new(&muxed)).expect("mux"),
        "mux",
    );
    let languages: Vec<String> = crate::utils::probe_streams(Path::new(&muxed))
        .into_iter()
        .filter(|s| s.kind == "subtitle")
        .map(|s| s.language)
        .collect();
    assert_eq!(languages, ["eng", "fre"]);

    let srt = format!("{dir}/film_oxytools.srt");
    let (child, others) =
        crate::modules::video::extraire_sous_titres(Path::new(&muxed), Path::new(&srt))
            .expect("extract spawn");
    lancer_et_attendre(vider_stderr(child), "extract");
    assert_eq!(others, [Path::new(&dir).join("film_oxytools.2.fre.srt")]);
    assert!(fs::read_to_string(&srt).expect("srt").contains("Hello"));
    assert!(
        fs::read_to_string(&others[0])
            .expect("srt")
            .contains("Bonjour")
    );
}

#[cfg(feature = "full")]
#[test]
fn test_jobs_video_sans_ecrasement() {
    use crate::app_state::{Core, ModuleType};
    let dir = setup("test_jobs_sans_ecrasement");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let source = format!("{dir}/film.mkv");
    creer_mkv_multi_audio(&source);
    let previous = format!("{dir}/film_oxytools.mp4");
    fs::write(&previous, "old result").expect("write");

    let run = |action: &str| {
        let mut app = Core {
            selection: crate::app_state::Selection {
                module_actif: ModuleType::Video,
                format_choisi: "mp4".into(),
                current_files: vec![source.clone().into()],
                ..Default::default()
            },
            full: crate::full::state::State {
                video: crate::full::state::VideoState {
                    action: crate::choices::VideoAction::from_id(action).unwrap_or_default(),
                    accel: "software".into(),
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        };
        app.lancer_batch();
        while app.exec.batch.lock().completed < 1 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        app.exec.batch.lock().outputs.clone()
    };
    assert_eq!(
        run("Convert"),
        [Path::new(&dir).join("film_oxytools_2.mp4")]
    );
    assert_eq!(fs::read_to_string(&previous).expect("read"), "old result");

    // No subtitle to extract: the failed job leaves nothing behind.
    assert!(run("sub_extract").is_empty());
    assert!(!Path::new(&format!("{dir}/film_oxytools.srt")).exists());
}
