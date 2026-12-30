use super::*;

const LOG: &str = r#"[Parsed_loudnorm_0 @ 0x1]
{
    "input_i" : "-27.61",
    "input_tp" : "-4.47",
    "input_lra" : "18.06",
    "input_thresh" : "-39.20",
    "target_offset" : "0.58"
}
"#;

#[test]
fn the_second_pass_reuses_the_measure_of_the_first() -> Result<(), &'static str> {
    let measured = parse(1, LOG).ok_or("no measure")?;
    let chain = filters(BROADCAST, Some(&measured), "44100").join(",");
    assert!(chain.starts_with("loudnorm=I=-23:"));
    assert!(chain.contains("measured_I=-27.61:measured_TP=-4.47"));
    assert!(chain.ends_with("offset=0.58:linear=true,aresample=44100"));
    Ok(())
}

#[test]
fn a_silent_stream_falls_back_to_one_pass() {
    assert_eq!(parse(0, &LOG.replace("-27.61", "-inf")), None);
    assert_eq!(parse(0, "no report"), None);
    assert_eq!(
        filters(target(false), None, ""),
        [loudnorm(STREAMING).as_str(), "aresample=48000"]
    );
}

#[test]
fn a_quiet_file_reaches_the_target() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_loudness_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let source = dir.join("quiet.mkv");
    let made = binaries::silent_cmd(binaries::get_ffmpeg())
        .args(["-v", "error", "-f", "lavfi", "-i", "color=size=64x64:d=5"])
        .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=5"])
        .args(["-af", "volume=0.1", "-c:v", "libx264", "-c:a", "aac", "-y"])
        .arg(&source)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    assert!(made.success());
    let pids = Arc::default();
    let before = measure(&source, &[1], STREAMING, &pids)?;
    let output = dir.join("normalized.mkv");
    let volume = crate::modules::audio::Volume {
        normalize: Some(STREAMING),
        ..crate::modules::audio::Volume::UNCHANGED
    };
    let status = crate::modules::audio::regler_volume_mesure(&source, &output, volume, &before)?
        .wait()
        .map_err(|e| e.to_string())?;
    assert!(status.success());
    let after = measure(&output, &[1], STREAMING, &pids)?;
    let level = after.first().ok_or("no measure")?.integrated;
    assert!((level + 16.0).abs() < 1.0, "{level}");

    let converted = dir.join("converted.mkv");
    let opts = crate::modules::video::ConvertOpts {
        normalize: Some(STREAMING),
        loudness: before,
        ..Default::default()
    };
    let status = crate::modules::video::traiter_video_opts(
        &source, &converted, true, false, 8, "auto", "software", false, &opts,
    )
    .map_err(|e| e.to_string())?
    .wait()
    .map_err(|e| e.to_string())?;
    assert!(status.success());
    let level = measure(&converted, &[1], STREAMING, &pids)?
        .first()
        .ok_or("no measure")?
        .integrated;
    assert!((level + 16.0).abs() < 1.0, "{level}");
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

#[test]
fn the_broadcast_target_is_lower() {
    assert_eq!(target(true), BROADCAST);
    assert_eq!(loudnorm(BROADCAST), "loudnorm=I=-23:TP=-1.5:LRA=11");
}
