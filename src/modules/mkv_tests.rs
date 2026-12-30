use super::*;

#[test]
fn chapters_are_spread_over_the_duration() {
    assert_eq!(
        interval_chapters(150.0, 2),
        "CHAPTER01=00:00:00.000\nCHAPTER01NAME=Chapter 1\n\
         CHAPTER02=00:02:00.000\nCHAPTER02NAME=Chapter 2\n"
    );
}

#[test]
fn every_edit_can_be_undone() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_undo_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = dir.join("film.mkv");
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
        .args(["-f", "lavfi", "-i", "sine=duration=5"])
        .args(["-f", "lavfi", "-i", "sine=duration=5"])
        .args([
            "-map",
            "0",
            "-map",
            "1",
            "-map",
            "2",
            "-metadata",
            "title=Before",
        ])
        .args([
            "-metadata",
            "DIRECTOR=Someone",
            "-metadata:s:a:0",
            "language=fre",
        ])
        .arg(&file)
        .status()
        .map_err(|e| e.to_string())?;
    assert!(made.success());
    let root = dir.join("backups");
    let tags = read_tags(&file)?;
    let tracks = tracks_of(&identify(&file)?);

    backup(&root, &file)?;
    set_fields(
        &file,
        &[
            ("MOOD".into(), "calm & <odd>".into()),
            ("DIRECTOR".into(), String::new()),
        ],
    )?;
    edit_track(
        &file,
        &TrackEdit {
            kind: "a".into(),
            number: 2,
            default: Some(true),
            forced: Some(true),
            language: Some("jpn".into()),
            name: Some("Original".into()),
        },
    )?;
    set_chapters(&file, &interval_chapters(5.0, 1))?;

    let changed = read_tags(&file)?;
    assert_eq!(
        changed.get("MOOD").map(String::as_str),
        Some("calm & <odd>")
    );
    assert!(!changed.contains_key("DIRECTOR"));
    let edited = tracks_of(&identify(&file)?);
    assert!(edited[2].default && edited[2].forced && !edited[1].default);
    assert_eq!(edited[2].name, "Original");
    assert!(read_chapters(&file)?.contains("Chapter 1"));

    restore(&root, &file)?;
    assert_eq!(read_tags(&file)?, tags);
    assert_eq!(tracks_of(&identify(&file)?), tracks);
    assert_eq!(read_chapters(&file)?, "");
    assert_eq!(title_of(&identify(&file)?), "Before");
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}
