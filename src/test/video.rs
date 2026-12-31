use super::*;

// ═══════════════════════════════════════════════════════════════
//  VIDEO — conversions (codec actually checked according to target container)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_video_mkv_vers_webm() {
    let out_dir = setup("test_video_mkv_vers_webm");
    let input_str = format!("{TEST_VIDEO}/mkv.mkv");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_mkv2webm.webm");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "mkv→webm",
    );
    assert_output(&output, "mkv→webm");
    assert_video_codec(&output, "vp9", "mkv→webm");
    assert_duree_preservee(&input_str, &output, "mkv→webm");
    cleanup(&output);
}

#[test]
fn test_video_mkv_vers_mp4() {
    let out_dir = setup("test_video_mkv_vers_mp4");
    let input_str = format!("{TEST_VIDEO}/mkv.mkv");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_mkv2mp4.mp4");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "mkv→mp4",
    );
    assert_output(&output, "mkv→mp4");
    assert_video_codec(&output, "h264", "mkv→mp4");
    assert_duree_preservee(&input_str, &output, "mkv→mp4");
    cleanup(&output);
}

#[test]
fn test_video_mp4_vers_mkv() {
    let out_dir = setup("test_video_mp4_vers_mkv");
    let input_str = format!("{TEST_VIDEO}/mp4.mp4");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_mp42mkv.mkv");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "mp4→mkv",
    );
    assert_output(&output, "mp4→mkv");
    assert_video_codec(&output, "h264", "mp4→mkv");
    assert_duree_preservee(&input_str, &output, "mp4→mkv");
    cleanup(&output);
}

#[test]
fn test_video_webm_vers_mp4() {
    let out_dir = setup("test_video_webm_vers_mp4");
    let input_str = format!("{TEST_VIDEO}/webm.webm");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_webm2mp4.mp4");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "webm→mp4",
    );
    assert_output(&output, "webm→mp4");
    assert_video_codec(&output, "h264", "webm→mp4");
    assert_duree_preservee(&input_str, &output, "webm→mp4");
    cleanup(&output);
}

#[test]
fn test_video_copie_flux() {
    let out_dir = setup("test_video_copie_flux");
    let input_str = format!("{TEST_VIDEO}/mkv.mkv");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_copy.mp4");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                true,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "copie flux",
    );
    assert_output(&output, "copie flux");
    // copie_flux=true → "-c copy", the source codec must be kept as is, not re-encoded.
    let codec_source = probe_stream_field(&input_str, "v:0", "codec_name");
    let codec_sortie = probe_stream_field(&output, "v:0", "codec_name");
    assert_eq!(
        codec_source, codec_sortie,
        "FAIL stream copy — video codec changed although -c copy should not re-encode"
    );
    assert_duree_preservee(&input_str, &output, "copie flux");
    cleanup(&output);
}

/// Builds a 1 s MKV with 1 video and 2 audio tracks to check track preservation.
pub(super) fn creer_mkv_multi_audio(chemin: &str) {
    let status = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffmpeg())
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=160x120:rate=10",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=880:duration=1",
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:a",
            "-c:v",
            "libx264",
            "-y",
            chemin,
        ])
        .status()
        .expect("ffmpeg fixture spawn failed");
    assert!(status.success(), "FAIL fixture multi-audio mkv");
}

#[test]
fn test_video_copie_mkv_mkvmerge_garde_toutes_les_pistes() {
    let out_dir = setup("test_video_copie_mkv_mkvmerge");
    let input_str = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&input_str);
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_copy.mkv");
    assert!(
        crate::modules::video::utilise_mkvmerge(
            &input,
            Path::new(&output),
            true,
            false,
            &crate::modules::video::ConvertOpts::default(),
        ),
        "FAIL mkvmerge should handle mkv→mkv stream copy"
    );
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                true,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "mkvmerge copy",
    );
    assert_output(&output, "mkvmerge copy");
    assert!(
        probe_stream_field(&output, "a:1", "codec_name").is_some(),
        "FAIL mkvmerge copy — second audio track lost"
    );
}

#[test]
fn test_video_copie_mp4_garde_toutes_les_pistes_audio() {
    let out_dir = setup("test_video_copie_mp4_pistes");
    let input_str = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&input_str);
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_copy.mp4");
    assert!(
        !crate::modules::video::utilise_mkvmerge(
            &input,
            Path::new(&output),
            true,
            false,
            &crate::modules::video::ConvertOpts::default(),
        ),
        "FAIL mkvmerge must not handle mp4 output"
    );
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                true,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "ffmpeg copy mp4",
    );
    assert_output(&output, "ffmpeg copy mp4");
    assert!(
        probe_stream_field(&output, "a:1", "codec_name").is_some(),
        "FAIL ffmpeg copy mp4 — second audio track lost"
    );
}

pub(super) fn lancer_et_attendre(child: std::process::Child, context: &str) {
    let mut child = child;
    let status = child
        .wait()
        .unwrap_or_else(|e| panic!("{context} wait failed : {e:?}"));
    assert!(status.success(), "{context} code={:?}", status.code());
}

#[test]
fn test_video_crf_resize_et_filtre_langues() {
    let out_dir = setup("test_video_crf_resize");
    let source = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);
    let output = format!("{out_dir}/vid_crf.mp4");
    let opts = crate::modules::video::ConvertOpts {
        rate_mode: crate::choices::RateMode::Crf,
        crf: 28,
        height: 60,
        ..Default::default()
    };
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video_opts(
                &input,
                Path::new(&output),
                false,
                false,
                7,
                "h264",
                "software",
                false,
                &opts,
            )
        },
        "crf + resize",
    );
    assert_output(&output, "crf + resize");
    assert_eq!(
        probe_stream_field(&output, "v:0", "height").as_deref(),
        Some("60"),
        "FAIL resize — height not applied"
    );
}

#[test]
fn test_video_bitrate_et_gif() {
    let out_dir = setup("test_video_bitrate_gif");
    let source = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);
    let opts = crate::modules::video::ConvertOpts {
        rate_mode: crate::choices::RateMode::Bitrate,
        bitrate_kbps: 300,
        ..Default::default()
    };
    let mov = format!("{out_dir}/vid.mov");
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video_opts(
                &input,
                Path::new(&mov),
                false,
                false,
                7,
                "h264",
                "software",
                false,
                &opts,
            )
        },
        "bitrate mov",
    );
    assert_output(&mov, "bitrate mov");
    let gif = format!("{out_dir}/vid.gif");
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&gif),
                false,
                false,
                7,
                "auto",
                "auto",
            )
        },
        "gif",
    );
    assert_output(&gif, "gif");
    assert_video_codec(&gif, "gif", "gif");
}

#[test]
fn test_video_langues_audio_filtrees() {
    let out_dir = setup("test_video_langues");
    let source = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);
    let output = format!("{out_dir}/vid_one_audio.mkv");
    let opts = crate::modules::video::ConvertOpts {
        audio_langs: "und".into(),
        ..Default::default()
    };
    assert!(
        !crate::modules::video::utilise_mkvmerge(&input, Path::new(&output), true, false, &opts),
        "FAIL language filter must bypass mkvmerge"
    );
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video_opts(
                &input,
                Path::new(&output),
                true,
                false,
                4,
                "auto",
                "auto",
                false,
                &opts,
            )
        },
        "langues",
    );
    assert_output(&output, "langues");
}

#[test]
fn test_video_decoupe_miniature_et_fusion() {
    let out_dir = setup("test_video_decoupe");
    let source = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);

    let coupe = format!("{out_dir}/cut.mkv");
    lancer_et_attendre(
        crate::modules::video::decouper(&input, Path::new(&coupe), "0", "0.5").expect("trim spawn"),
        "trim",
    );
    assert_output(&coupe, "trim");

    let jpg = format!("{out_dir}/thumb.jpg");
    lancer_et_attendre(
        crate::modules::video::miniature(&input, Path::new(&jpg), "0.5").expect("thumb spawn"),
        "thumbnail",
    );
    assert_output(&jpg, "thumbnail");

    let fusion = format!("{out_dir}/merged.mkv");
    let (child, liste) =
        crate::modules::video::fusionner(&[input.clone(), input.clone()], Path::new(&fusion))
            .expect("merge spawn");
    lancer_et_attendre(child, "merge");
    let _ = fs::remove_file(liste);
    assert_output(&fusion, "merge");
    let d_src = crate::utils::get_duration_secs(&input).unwrap_or(0.0);
    let d_out = crate::utils::get_duration_secs(Path::new(&fusion)).unwrap_or(0.0);
    assert!(
        d_out > d_src * 1.8,
        "FAIL merge — duration {d_out} vs {d_src}"
    );
}

#[test]
fn test_video_sous_titres_et_mux() {
    let out_dir = setup("test_video_sous_titres");
    let source = format!("{out_dir}/film.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);
    fs::write(
        format!("{out_dir}/film.fr.srt"),
        "1\n00:00:00,000 --> 00:00:00,800\nBonjour\n",
    )
    .expect("write srt");

    let externes = crate::modules::video::trouver_pistes_externes(&input);
    assert_eq!(externes.len(), 1, "FAIL mux — external srt not found");
    let muxe = format!("{out_dir}/film_oxytools.mkv");
    lancer_et_attendre(
        crate::modules::video::ajouter_pistes(&input, &externes, Path::new(&muxe))
            .expect("mux spawn"),
        "mux",
    );
    assert!(
        probe_stream_field(&muxe, "s:0", "codec_name").is_some(),
        "FAIL mux — subtitle track missing"
    );

    let srt = format!("{out_dir}/extracted.srt");
    lancer_et_attendre(
        crate::modules::video::extraire_sous_titres(Path::new(&muxe), Path::new(&srt))
            .expect("extract spawn")
            .0,
        "sub extract",
    );
    assert_output(&srt, "sub extract");

    let brule = format!("{out_dir}/burned.mp4");
    lancer_et_attendre(
        crate::modules::video::incruster_sous_titres(Path::new(&muxe), Path::new(&brule))
            .expect("burn spawn"),
        "sub burn",
    );
    assert_output(&brule, "sub burn");
}

#[test]
fn test_video_codecs_disponibles() {
    setup_tools();
    let liste = crate::modules::video::codecs_et_accelerations_disponibles();
    assert_eq!(
        liste.len(),
        4,
        "FAIL codecs_disponibles — 4 codecs expected (h264/hevc/av1/vp9)"
    );
    for (codec, accels) in &liste {
        // "software" must always be offered, whatever hardware is detected.
        assert!(
            accels.contains(&"software"),
            "FAIL codecs_disponibles — {} has no software option",
            codec
        );
        println!("  {} : {:?}", codec, accels);
    }
}

#[test]
fn test_video_codec_hevc_explicite() {
    let out_dir = setup("test_video_codec_hevc_explicite");
    let input_str = format!("{TEST_VIDEO}/mkv.mkv");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_hevc.mp4");
    cleanup(&output);
    // Codec explicitly chosen by the user (software, for a result that is
    // reproducible regardless of the GPU of the machine running the test).
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                4,
                "hevc",
                "software",
            )
        },
        "hevc explicite",
    );
    assert_output(&output, "hevc explicite");
    assert_video_codec(&output, "hevc", "explicit hevc (user choice respected)");
    cleanup(&output);
}
