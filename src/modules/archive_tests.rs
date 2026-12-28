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
        assert!(compresser_ensemble(&inputs, &output, format, 6), "{format}");
        let out = dir.join(format!("out_{format}"));
        assert!(extraire(&output, &out), "{format}");
        assert!(out.join("photos/a.txt").is_file(), "{format}");
        assert!(out.join("notes.txt").is_file(), "{format}");
    }
    assert!(!compresser_ensemble(&inputs, &dir.join("all.gz"), "gz", 6));
    Ok(())
}
