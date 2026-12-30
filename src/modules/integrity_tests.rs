use super::*;

#[test]
fn errors_and_missing_audio_mark_a_file_as_damaged() {
    let progress = "out_time_us=5000000\nout_time_us=9900000\n";
    assert!(verdict(true, "[warning] odd tag", progress, Some(10.0)).is_ok());
    assert!(
        verdict(
            true,
            "[flac @ 0x1] [error] invalid sync",
            progress,
            Some(10.0)
        )
        .is_err()
    );
    assert!(verdict(false, "[warning] stopped", progress, Some(10.0)).is_err());
    assert!(verdict(true, "", progress, Some(20.0)).is_err());
    let guessed = "[warning] Estimating duration from bitrate, this may be inaccurate";
    assert!(verdict(true, guessed, progress, Some(20.0)).is_ok());
}

#[test]
fn a_sound_file_passes_and_a_damaged_one_does_not() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_check_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let good = dir.join("good.flac");
    let made = binaries::silent_cmd(binaries::get_ffmpeg())
        .args(["-v", "error", "-y", "-f", "lavfi", "-i", "sine=duration=5"])
        .arg(&good)
        .status()
        .map_err(|e| e.to_string())?;
    assert!(made.success());
    let pids = Arc::default();
    check(&good, false, &pids)?;

    let bytes = std::fs::read(&good).map_err(|e| e.to_string())?;
    let cut = dir.join("cut.flac");
    std::fs::write(&cut, &bytes[..bytes.len() / 2]).map_err(|e| e.to_string())?;
    assert!(check(&cut, false, &pids).is_err());

    let mut altered = bytes.clone();
    let middle = altered.len() / 2;
    for byte in &mut altered[middle..middle + 64] {
        *byte = !*byte;
    }
    let damaged = dir.join("damaged.flac");
    std::fs::write(&damaged, altered).map_err(|e| e.to_string())?;
    assert!(check(&damaged, false, &pids).is_err());
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

#[test]
fn a_cut_video_is_reported() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_vcheck_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let good = dir.join("good.mkv");
    let made = binaries::silent_cmd(binaries::get_ffmpeg())
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=5:size=128x72",
        ])
        .args(["-f", "lavfi", "-i", "sine=duration=5", "-shortest"])
        .arg(&good)
        .status()
        .map_err(|e| e.to_string())?;
    assert!(made.success());
    let pids = Arc::default();
    check(&good, true, &pids)?;

    let bytes = std::fs::read(&good).map_err(|e| e.to_string())?;
    let cut = dir.join("cut.mkv");
    std::fs::write(&cut, &bytes[..bytes.len() / 2]).map_err(|e| e.to_string())?;
    assert!(check(&cut, true, &pids).is_err());
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}
