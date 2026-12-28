use super::*;

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn folder(name: &str) -> io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("oxytools_arc_{}_{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn sample(dir: &Path) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(dir.join("photos"))?;
    fs::write(dir.join("photos/a.txt"), "alpha ".repeat(500))?;
    fs::write(dir.join("notes.txt"), "notes")?;
    Ok(vec![dir.join("photos"), dir.join("notes.txt")])
}

#[test]
fn several_items_go_into_one_archive() -> Outcome {
    let dir = folder("several")?;
    let inputs = sample(&dir)?;
    for format in CONTAINER_FORMATS {
        let output = dir.join(format!("all.{format}"));
        assert!(
            compresser_ensemble(&inputs, &output, format, 6, None),
            "{format}"
        );
        let out = dir.join(format!("out_{format}"));
        assert!(extraire(&output, &out), "{format}");
        assert!(out.join("photos/a.txt").is_file(), "{format}");
        assert!(out.join("notes.txt").is_file(), "{format}");
    }
    assert!(!compresser_ensemble(
        &inputs,
        &dir.join("all.gz"),
        "gz",
        6,
        None
    ));
    Ok(())
}

#[test]
fn a_password_protects_zip_and_7z() -> Outcome {
    let dir = folder("password")?;
    let inputs = sample(&dir)?;
    for format in ["zip", "7z"] {
        let output = dir.join(format!("secret.{format}"));
        assert!(compresser_ensemble(&inputs, &output, format, 6, Some("pw")));
        assert!(
            !extraire(&output, &dir.join(format!("none_{format}"))),
            "{format}"
        );
        let wrong = dir.join(format!("wrong_{format}"));
        assert!(!extraire_avec(&output, &wrong, Some("no")), "{format}");
        let out = dir.join(format!("out_{format}"));
        assert!(extraire_avec(&output, &out, Some("pw")), "{format}");
        assert_eq!(fs::read_to_string(out.join("notes.txt"))?, "notes");
    }
    Ok(())
}

#[test]
fn entry_names_cannot_leave_the_destination() {
    let destination = Path::new("out");
    assert!(chemin_sur(destination, "../x").is_none());
    assert!(chemin_sur(destination, "a/../../x").is_none());
    assert_eq!(
        chemin_sur(destination, "/a/b"),
        Some(destination.join("a").join("b"))
    );
}
