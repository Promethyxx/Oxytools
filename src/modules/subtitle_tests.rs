use super::*;

#[test]
fn only_the_timing_of_each_format_moves() {
    let srt = "1\r\n00:00:59,500 --> 00:01:02,000\r\nAt 00:00:01,000\r\n";
    assert_eq!(
        shift(srt, "srt", 1500),
        "1\r\n00:01:01,000 --> 00:01:03,500\r\nAt 00:00:01,000\r\n"
    );
    assert_eq!(
        shift("59:59.000 --> 59:59.900 align:start", "vtt", 2000),
        "01:00:01.000 --> 01:00:01.900 align:start"
    );
    assert_eq!(
        shift(
            "Dialogue: 0,0:00:01.50,0:00:04.00,Default,at 0:00:01.00",
            "ass",
            -2000
        ),
        "Dialogue: 0,0:00:00.00,0:00:02.00,Default,at 0:00:01.00"
    );
}

#[test]
fn old_encodings_become_utf8() {
    assert_eq!(decode(b"\xC9t\xE9 \x9Cuf"), "Été œuf");
    assert_eq!(decode(b"\xEF\xBB\xBFok"), "ok");
    assert_eq!(decode(b"\xFF\xFEo\0k\0"), "ok");
}

#[test]
fn a_subtitle_is_converted_and_shifted() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_subtitle_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let source = dir.join("movie.srt");
    std::fs::write(&source, b"1\n00:00:01,000 --> 00:00:02,000\n\xC9t\xE9\n")
        .map_err(|e| e.to_string())?;
    let read = |path: &Path| std::fs::read_to_string(path).map_err(|e| e.to_string());

    let shifted = dir.join("shifted.srt");
    assert!(convert(&source, &shifted, 500)?.is_none());
    assert!(read(&shifted)?.contains("00:00:01,500 --> 00:00:02,500\nÉté"));

    let ass = dir.join("movie.ass");
    let mut conversion = convert(&source, &ass, 500)?.ok_or("no process")?;
    assert!(
        conversion
            .child
            .wait()
            .map_err(|e| e.to_string())?
            .success()
    );
    assert!(read(&ass)?.contains("0:00:01.50,0:00:02.50"));

    assert!(convert(&dir.join("movie.mkv"), &shifted, 0).is_err());
    std::fs::remove_file(conversion.temporary).map_err(|e| e.to_string())?;
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}
