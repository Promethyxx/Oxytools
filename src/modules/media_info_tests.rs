use super::*;
use std::io::Write;

fn value<'a>(report: &'a Report, name: &str) -> Option<&'a str> {
    report
        .rows
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.as_str())
}

#[test]
fn images_and_documents_are_read_without_ffprobe() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_info_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let picture = dir.join("a.png");
    image::RgbImage::new(4, 3)
        .save(&picture)
        .map_err(|e| e.to_string())?;
    let report = read(&picture, Kind::Image);
    assert_eq!(value(&report, "Dimensions"), Some("4x3"));

    let notes = dir.join("notes.txt");
    std::fs::write(&notes, "one two\nthree\n").map_err(|e| e.to_string())?;
    let report = read(&notes, Kind::Document);
    assert_eq!(value(&report, "Words"), Some("3"));
    assert_eq!(value(&report, "Lines"), Some("2"));

    let office = dir.join("a.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&office).map_err(|e| e.to_string())?);
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("docProps/app.xml", options)
        .map_err(|e| e.to_string())?;
    zip.write_all(b"<PagesX>9</PagesX><Pages>2</Pages><Application>A &amp; B</Application>")
        .map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())?;
    let report = read(&office, Kind::Document);
    assert_eq!(value(&report, "Pages"), Some("2"));
    assert_eq!(value(&report, "Application"), Some("A & B"));

    let broken = dir.join("broken.pdf");
    std::fs::write(&broken, "not a pdf").map_err(|e| e.to_string())?;
    assert!(value(&read(&broken, Kind::Document), "Error").is_some());
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

#[test]
fn the_export_aligns_columns_and_defuses_formulas() {
    let report = |name: &str, rows: &[(&str, &str)]| Report {
        file: name.into(),
        rows: rows
            .iter()
            .map(|(n, v)| (n.to_string(), v.to_string()))
            .collect(),
    };
    let text = csv(&[
        report("a", &[("Title", "=1+1"), ("Offset", "-3")]),
        report("b", &[("Offset", "say \"hi\"")]),
    ]);
    assert_eq!(
        text,
        "\u{feff}\"File\";\"Title\";\"Offset\"\r\n\"a\";\"'=1+1\";\"-3\"\r\n\"b\";\"\";\"say \"\"hi\"\"\"\r\n"
    );
}

#[cfg(feature = "full")]
#[test]
fn every_stream_of_a_media_file_has_its_line() {
    let json = serde_json::json!({
        "format": {"duration": "3725.4", "bit_rate": "128000", "tags": {"TITLE": "Song"}},
        "streams": [
            {"codec_type": "video", "codec_name": "h264", "width": 1920, "height": 1080,
             "avg_frame_rate": "24000/1001"},
            {"codec_type": "audio", "codec_name": "aac", "sample_rate": "48000",
             "channel_layout": "stereo", "tags": {"language": "fre"}},
        ]
    });
    let mut rows = Rows::new();
    probe_rows(&json, &mut rows);
    let report = Report {
        file: "a".into(),
        rows,
    };
    assert_eq!(value(&report, "Duration"), Some("01:02:05"));
    assert_eq!(value(&report, "Title"), Some("Song"));
    assert_eq!(
        value(&report, "Video 1"),
        Some("h264, 1920x1080, 23.976 fps")
    );
    assert_eq!(
        value(&report, "Audio 1"),
        Some("aac, 48000 Hz, stereo, fre")
    );
}
