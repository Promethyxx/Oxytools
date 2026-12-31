use super::*;

// ═══════════════════════════════════════════════════════════════
//  ARCHIVE — zip, 7z, tar + extraction (content actually verified)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_archive_compresser_zip() {
    let out_dir = setup("test_archive_compresser_zip");
    let output = format!("{out_dir}/arc_test.zip");
    cleanup(&output);
    assert!(
        crate::modules::archive::compresser(
            Path::new(&format!("{TEST_PIC}/jpg.jpg")),
            Path::new(&output),
            "zip",
            6
        )
        .is_ok()
    );
    assert_output(&output, "archive zip");
    let file = fs::File::open(&output).unwrap();
    let archive = zip::ZipArchive::new(file)
        .unwrap_or_else(|e| panic!("FAIL zip archive — not a valid zip : {e}"));
    assert_eq!(
        archive.len(),
        1,
        "FAIL zip archive — {} entries, 1 expected",
        archive.len()
    );
    cleanup(&output);
}

#[test]
fn test_archive_compresser_7z() {
    let out_dir = setup("test_archive_compresser_7z");
    let output = format!("{out_dir}/arc_test.7z");
    cleanup(&output);
    assert!(
        crate::modules::archive::compresser(
            Path::new(&format!("{TEST_PIC}/jpg.jpg")),
            Path::new(&output),
            "7z",
            6
        )
        .is_ok()
    );
    assert_output(&output, "archive 7z");
    cleanup(&output);
}

#[test]
fn test_archive_compresser_tar() {
    let out_dir = setup("test_archive_compresser_tar");
    let output = format!("{out_dir}/arc_test.tar.gz");
    cleanup(&output);
    assert!(
        crate::modules::archive::compresser(
            Path::new(&format!("{TEST_PIC}/jpg.jpg")),
            Path::new(&output),
            "tar.gz",
            6
        )
        .is_ok()
    );
    assert_output(&output, "archive tar");
    cleanup(&output);
}

#[test]
fn test_archive_extraire_zip() {
    let out_dir = setup("test_archive_extraire_zip");
    let zip = format!("{out_dir}/arc_ext.zip");
    let dir = format!("{out_dir}/arc_ext_zip");
    cleanup(&zip);
    let _ = fs::remove_dir_all(&dir);
    assert!(
        crate::modules::archive::compresser(
            Path::new(&format!("{TEST_PIC}/jpg.jpg")),
            Path::new(&zip),
            "zip",
            6
        )
        .is_ok()
    );
    let _ = fs::create_dir_all(&dir);
    assert!(
        crate::modules::archive::extraire(Path::new(&zip), Path::new(&dir)).is_ok(),
        "zip extraction failed"
    );
    let extrait = Path::new(&dir).join("jpg.jpg");
    assert!(
        extrait.exists(),
        "FAIL extraction zip — jpg.jpg missing from the extracted folder"
    );
    let taille_extraite = fs::metadata(&extrait).unwrap().len();
    let taille_source = fs::metadata(format!("{TEST_PIC}/jpg.jpg")).unwrap().len();
    assert_eq!(
        taille_extraite, taille_source,
        "FAIL extraction zip — extracted file size differs from the source"
    );
    cleanup(&zip);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_archive_extraire_7z() {
    let out_dir = setup("test_archive_extraire_7z");
    let sz = format!("{out_dir}/arc_ext.7z");
    let dir = format!("{out_dir}/arc_ext_7z");
    cleanup(&sz);
    let _ = fs::remove_dir_all(&dir);
    assert!(
        crate::modules::archive::compresser(
            Path::new(&format!("{TEST_PIC}/jpg.jpg")),
            Path::new(&sz),
            "7z",
            6
        )
        .is_ok()
    );
    let _ = fs::create_dir_all(&dir);
    assert!(
        crate::modules::archive::extraire(Path::new(&sz), Path::new(&dir)).is_ok(),
        "7z extraction failed"
    );
    let extrait = Path::new(&dir).join("jpg.jpg");
    assert!(
        extrait.exists(),
        "FAIL extraction 7z — jpg.jpg missing from the extracted folder"
    );
    let taille_extraite = fs::metadata(&extrait).unwrap().len();
    let taille_source = fs::metadata(format!("{TEST_PIC}/jpg.jpg")).unwrap().len();
    assert_eq!(
        taille_extraite, taille_source,
        "FAIL extraction 7z — extracted file size differs from the source"
    );
    cleanup(&sz);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_archive_extraire_tar() {
    let out_dir = setup("test_archive_extraire_tar");
    let tar = format!("{out_dir}/arc_ext.tar.gz");
    let dir = format!("{out_dir}/arc_ext_tar");
    cleanup(&tar);
    let _ = fs::remove_dir_all(&dir);
    assert!(
        crate::modules::archive::compresser(
            Path::new(&format!("{TEST_PIC}/jpg.jpg")),
            Path::new(&tar),
            "tar.gz",
            6
        )
        .is_ok()
    );
    let _ = fs::create_dir_all(&dir);
    assert!(
        crate::modules::archive::extraire(Path::new(&tar), Path::new(&dir)).is_ok(),
        "tar extraction failed"
    );
    let extrait = Path::new(&dir).join("jpg.jpg");
    assert!(
        extrait.exists(),
        "FAIL extraction tar — jpg.jpg missing from the extracted folder"
    );
    let taille_extraite = fs::metadata(&extrait).unwrap().len();
    let taille_source = fs::metadata(format!("{TEST_PIC}/jpg.jpg")).unwrap().len();
    assert_eq!(
        taille_extraite, taille_source,
        "FAIL extraction tar — extracted file size differs from the source"
    );
    cleanup(&tar);
    let _ = fs::remove_dir_all(&dir);
}

// ═══════════════════════════════════════════════════════════════
//  RENAME (already real checks — unchanged)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_rename_find_replace() {
    let cfg = crate::modules::rename::RenameConfig {
        replace_enabled: true,
        find: "foo".into(),
        replace_with: "bar".into(),
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("foo_test.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "bar_test.jpg");
    println!("  rename find/replace: OK");
}

#[test]
fn test_rename_insert() {
    let cfg = crate::modules::rename::RenameConfig {
        insert_enabled: true,
        insert_text: "PREFIX_".into(),
        insert_pos: 0,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("test.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "PREFIX_test.jpg");
    println!("  rename insert: OK");
}

#[test]
fn test_rename_delete_range() {
    let cfg = crate::modules::rename::RenameConfig {
        delete_enabled: true,
        delete_from: 0,
        delete_count: 3,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("abctest.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "test.jpg");
    println!("  rename delete range: OK");
}

#[test]
fn test_rename_numbering_suffix() {
    let cfg = crate::modules::rename::RenameConfig {
        num_enabled: true,
        num_start: 1,
        num_step: 1,
        num_padding: 2,
        num_pos: crate::modules::rename::NumPos::Suffix,
        num_sep: "_".into(),
        ..Default::default()
    };
    let files = vec![
        std::path::PathBuf::from("photo.jpg"),
        std::path::PathBuf::from("photo.jpg"),
    ];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "photo_01.jpg");
    assert_eq!(previews[1].1, "photo_02.jpg");
    println!("  rename numbering suffix: OK");
}

#[test]
fn test_rename_numbering_prefix() {
    let cfg = crate::modules::rename::RenameConfig {
        num_enabled: true,
        num_start: 10,
        num_step: 2,
        num_padding: 3,
        num_pos: crate::modules::rename::NumPos::Prefix,
        num_sep: " - ".into(),
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("file.mp4")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "010 - file.mp4");
    println!("  rename numbering prefix: OK");
}

#[test]
fn test_rename_case_upper() {
    let cfg = crate::modules::rename::RenameConfig {
        case_enabled: true,
        case_mode: crate::modules::rename::CaseMode::Upper,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("hello world.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "HELLO WORLD.jpg");
    println!("  rename case upper: OK");
}

#[test]
fn test_rename_case_title() {
    let cfg = crate::modules::rename::RenameConfig {
        case_enabled: true,
        case_mode: crate::modules::rename::CaseMode::Title,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("hello world.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "Hello World.jpg");
    println!("  rename case title: OK");
}

#[test]
fn test_rename_ext_lower() {
    let cfg = crate::modules::rename::RenameConfig {
        ext_enabled: true,
        ext_mode: crate::modules::rename::ExtMode::Lower,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("FILE.JPG")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "FILE.jpg");
    println!("  rename ext lower: OK");
}

#[test]
fn test_rename_ext_replace() {
    let cfg = crate::modules::rename::RenameConfig {
        ext_enabled: true,
        ext_mode: crate::modules::rename::ExtMode::Replace,
        ext_new: "png".into(),
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("image.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "image.png");
    println!("  rename ext replace: OK");
}

#[test]
fn test_rename_strip_double_spaces() {
    let cfg = crate::modules::rename::RenameConfig {
        strip_double_spaces: true,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("hello  world.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "hello world.jpg");
    println!("  rename strip double spaces: OK");
}

#[test]
fn test_rename_strip_chars() {
    let cfg = crate::modules::rename::RenameConfig {
        strip_chars: "!?#".into(),
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("he!llo?wo#rld.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "helloworld.jpg");
    println!("  rename strip chars: OK");
}

#[test]
fn test_rename_no_change() {
    let cfg = crate::modules::rename::RenameConfig::default();
    let files = vec![std::path::PathBuf::from("unchanged.mp4")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "unchanged.mp4");
    println!("  rename no change: OK");
}
