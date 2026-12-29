use super::media_regressions::ffmpeg_fixture;
use super::*;

// ═══════════════════════════════════════════════════════════════
//  AUDIO — conversion (codec + duration actually verified)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_audio_mp3_vers_wav() {
    let out_dir = setup("test_audio_mp3_vers_wav");
    let input = format!("{TEST_AUDIO}/mp3.mp3");
    let output = format!("{out_dir}/audio_mp3_to_wav.wav");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                1,
                crate::modules::audio::Volume::UNCHANGED,
            )
        },
        "audio mp3→wav",
    );
    assert_output(&output, "audio mp3→wav");
    assert_audio_codec(&output, "pcm_s16le", "audio mp3→wav");
    assert_duree_preservee(&input, &output, "audio mp3→wav");
    cleanup(&output);
}

#[test]
fn test_audio_wav_vers_flac() {
    let out_dir = setup("test_audio_wav_vers_flac");
    let input = format!("{TEST_AUDIO}/wav.wav");
    let output = format!("{out_dir}/audio_wav_to_flac.flac");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                1,
                crate::modules::audio::Volume::UNCHANGED,
            )
        },
        "audio wav→flac",
    );
    assert_output(&output, "audio wav→flac");
    assert_audio_codec(&output, "flac", "audio wav→flac");
    assert_duree_preservee(&input, &output, "audio wav→flac");
    cleanup(&output);
}

#[test]
fn test_audio_ogg_vers_mp3() {
    let out_dir = setup("test_audio_ogg_vers_mp3");
    let input = format!("{TEST_AUDIO}/ogg.ogg");
    let output = format!("{out_dir}/audio_ogg_to_mp3.mp3");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                1,
                crate::modules::audio::Volume::UNCHANGED,
            )
        },
        "audio ogg→mp3",
    );
    assert_output(&output, "audio ogg→mp3");
    assert_audio_codec(&output, "mp3", "audio ogg→mp3");
    assert_duree_preservee(&input, &output, "audio ogg→mp3");
    cleanup(&output);
}

#[test]
fn test_audio_aac_vers_mp3() {
    let out_dir = setup("test_audio_aac_vers_mp3");
    let input = format!("{TEST_AUDIO}/aac.aac");
    let output = format!("{out_dir}/audio_aac_to_mp3.mp3");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                1,
                crate::modules::audio::Volume::UNCHANGED,
            )
        },
        "audio aac→mp3",
    );
    assert_output(&output, "audio aac→mp3");
    assert_audio_codec(&output, "mp3", "audio aac→mp3");
    assert_duree_preservee(&input, &output, "audio aac→mp3");
    cleanup(&output);
}

#[test]
fn test_audio_flac_vers_mp3() {
    let out_dir = setup("test_audio_flac_vers_mp3");
    let input = format!("{TEST_AUDIO}/flac.flac");
    let output = format!("{out_dir}/audio_flac_to_mp3.mp3");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                1,
                crate::modules::audio::Volume::UNCHANGED,
            )
        },
        "audio flac→mp3",
    );
    assert_output(&output, "audio flac→mp3");
    assert_audio_codec(&output, "mp3", "audio flac→mp3");
    assert_duree_preservee(&input, &output, "audio flac→mp3");
    cleanup(&output);
}

#[test]
fn test_audio_wav_vers_mp3() {
    let out_dir = setup("test_audio_wav_vers_mp3");
    let input = format!("{TEST_AUDIO}/wav.wav");
    let output = format!("{out_dir}/audio_wav_to_mp3.mp3");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                1,
                crate::modules::audio::Volume::UNCHANGED,
            )
        },
        "audio wav→mp3",
    );
    assert_output(&output, "audio wav→mp3");
    assert_audio_codec(&output, "mp3", "audio wav→mp3");
    assert_duree_preservee(&input, &output, "audio wav→mp3");
    cleanup(&output);
}

#[test]
fn test_audio_mp3_vers_ogg() {
    let out_dir = setup("test_audio_mp3_vers_ogg");
    let input = format!("{TEST_AUDIO}/mp3.mp3");
    let output = format!("{out_dir}/audio_mp3_to_ogg.ogg");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                1,
                crate::modules::audio::Volume::UNCHANGED,
            )
        },
        "audio mp3→ogg",
    );
    assert_output(&output, "audio mp3→ogg");
    assert_audio_codec(&output, "vorbis", "audio mp3→ogg");
    assert_duree_preservee(&input, &output, "audio mp3→ogg");
    cleanup(&output);
}

#[test]
fn test_audio_mp3_vers_aac() {
    let out_dir = setup("test_audio_mp3_vers_aac");
    let input = format!("{TEST_AUDIO}/mp3.mp3");
    let output = format!("{out_dir}/audio_mp3_to_aac.aac");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::audio::convertir(
                Path::new(&input),
                Path::new(&output),
                1,
                crate::modules::audio::Volume::UNCHANGED,
            )
        },
        "audio mp3→aac",
    );
    assert_output(&output, "audio mp3→aac");
    assert_audio_codec(&output, "aac", "audio mp3→aac");
    // Raw ADTS stores no duration: decode it into a container which does.
    let decoded = format!("{out_dir}/audio_mp3_to_aac.wav");
    ffmpeg_fixture(&["-i", &output, &decoded]);
    assert_duree_preservee(&input, &decoded, "audio mp3→aac");
    cleanup(&output);
}

#[test]
fn test_audio_detecter_extension_ogg() {
    setup_tools();
    let ext =
        crate::modules::audio::detecter_extension(Path::new(&format!("{TEST_AUDIO}/ogg.ogg")));
    println!("  codec OGG: '{}'", ext);
    assert!(!ext.is_empty(), "detecter_extension empty for OGG");
}

#[test]
fn test_audio_detecter_extension_mp3() {
    setup_tools();
    let ext =
        crate::modules::audio::detecter_extension(Path::new(&format!("{TEST_AUDIO}/mp3.mp3")));
    println!("  codec MP3: '{}'", ext);
    assert!(!ext.is_empty(), "detecter_extension empty for MP3");
}

#[test]
fn test_audio_detecter_extension_flac() {
    setup_tools();
    let ext =
        crate::modules::audio::detecter_extension(Path::new(&format!("{TEST_AUDIO}/flac.flac")));
    println!("  codec FLAC: '{}'", ext);
    assert!(!ext.is_empty(), "detecter_extension empty for FLAC");
}

#[test]
fn test_audio_formats_compatibles() {
    let fmts = crate::modules::audio::formats_compatibles("mp3");
    assert!(!fmts.is_empty(), "formats_compatibles mp3 is empty");
    assert!(fmts.contains(&"wav"), "mp3 should be convertible to wav");
    println!("  formats compatibles mp3: {:?}", fmts);
}

// ═══════════════════════════════════════════════════════════════
//  AUDIO — extraction from video (codec + duration verified)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_audio_extraire_depuis_mkv() {
    let out_dir = setup("test_audio_extraire_depuis_mkv");
    let input = format!("{TEST_VIDEO}/mkv.mkv");
    let output = format!("{out_dir}/audio_extrait.mkv");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::extraire(Path::new(&input), Path::new(&output)),
        "audio extract mkv",
    );
    assert_output(&output, "audio extract mkv");
    // extraire() only removes the video (-vn), the original audio codec must be kept.
    let codec_source = probe_stream_field(&input, "a:0", "codec_name");
    let codec_sortie = probe_stream_field(&output, "a:0", "codec_name");
    assert_eq!(
        codec_source, codec_sortie,
        "FAIL audio extract mkv — audio codec changed although -vn should not touch it"
    );
    assert_duree_preservee(&input, &output, "audio extract mkv");
    cleanup(&output);
}

#[test]
fn test_audio_extraire_depuis_mp4() {
    let out_dir = setup("test_audio_extraire_depuis_mp4");
    let input = format!("{TEST_VIDEO}/mp4.mp4");
    let output = format!("{out_dir}/audio_extrait_mp4.mkv");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::extraire(Path::new(&input), Path::new(&output)),
        "audio extract mp4",
    );
    assert_output(&output, "audio extract mp4");
    let codec_source = probe_stream_field(&input, "a:0", "codec_name");
    let codec_sortie = probe_stream_field(&output, "a:0", "codec_name");
    assert_eq!(
        codec_source, codec_sortie,
        "FAIL audio extract mp4 — audio codec changed although -vn should not touch it"
    );
    assert_duree_preservee(&input, &output, "audio extract mp4");
    cleanup(&output);
}
