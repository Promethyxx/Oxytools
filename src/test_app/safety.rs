#[test]
fn reserver_never_overwrites() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::archive::{liberer, reserver};
    let dir = std::env::temp_dir().join(format!("oxytools_reserve_{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    for (name, second) in [
        ("photos.zip", "photos_2.zip"),
        ("notes.txt.gz", "notes_2.txt.gz"),
        ("photos.tar.gz", "photos_2.tar.gz"),
    ] {
        assert_eq!(reserver(&dir.join(name), false), Ok(dir.join(name)));
        assert_eq!(reserver(&dir.join(name), false), Ok(dir.join(second)));
        liberer(&dir.join(second));
        assert!(!dir.join(second).exists());
    }
    assert_eq!(reserver(&dir.join("v1.0"), true), Ok(dir.join("v1.0")));
    assert_eq!(reserver(&dir.join("v1.0"), true), Ok(dir.join("v1.0_2")));
    std::fs::write(dir.join("v1.0/keep.txt"), "x")?;
    liberer(&dir.join("v1.0"));
    assert!(dir.join("v1.0/keep.txt").exists());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn a_backup_never_contains_backups() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::archive::backup_zip;
    let dir = std::env::temp_dir().join(format!("oxytools_backup_{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("data.txt"), "data")?;
    for dest in [dir.clone(), dir.join("saves")] {
        let first = backup_zip(&dir, &dest, &[])?;
        let second = backup_zip(&dir, &dest, &[])?;
        assert_ne!(first, second);
        let zip = zip::ZipArchive::new(std::fs::File::open(&second)?)?;
        let names = zip.file_names().collect::<Result<Vec<_>, _>>()?;
        assert!(names.iter().any(|n| n == "data.txt"), "{names:?}");
        assert!(
            !names.iter().any(|n| n.starts_with("saves/Backup_")),
            "{names:?}"
        );
        if dest == dir {
            assert!(!names.iter().any(|n| n.starts_with("Backup_")), "{names:?}");
        }
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn a_rename_never_leaves_the_folder() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::rename::apply_renames;
    let dir = std::env::temp_dir().join(format!("oxytools_traversal_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("inner/sub"))?;
    let file = dir.join("inner/a.txt");
    std::fs::write(&file, "a")?;
    for name in ["../a.txt", "sub/a.txt", "/tmp/a.txt", "..", ".", "", "b/"] {
        let results = apply_renames(&[(file.clone(), name.into())]);
        assert!(!results.iter().any(|r| r.success), "{name}");
        assert!(file.exists(), "{name}");
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn cleanup_keeps_the_tools_of_another_instance() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::binaries;
    binaries::extraire_deps()?;
    let ffmpeg = binaries::get_ffmpeg();
    let lock = std::env::temp_dir()
        .join("oxytools_tools")
        .join(format!("{}.lock", crate::VERSION));
    let other = std::fs::File::open(lock)?;
    other.lock_shared()?;
    binaries::cleanup();
    assert!(ffmpeg.exists());
    other.unlock()?;
    Ok(())
}

#[test]
fn an_invalid_regex_is_reported() {
    use crate::modules::rename::{RenameConfig, ReplaceRule};
    let mut cfg = RenameConfig {
        multi_replace: true,
        multi_replace_enabled: true,
        ..RenameConfig::default()
    };
    let mut rule = ReplaceRule::new("(", "");
    rule.use_regex = true;
    cfg.replace_list.rules.push(rule);
    assert!(cfg.regex_error().is_some_and(|e| e.starts_with("Regex:")));
    cfg.replace_list.rules[0].enabled = false;
    assert_eq!(cfg.regex_error(), None);
}
