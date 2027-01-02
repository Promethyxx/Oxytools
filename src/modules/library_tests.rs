use super::*;

#[test]
fn gaps_duplicates_and_odd_names_are_found() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_library_{}", std::process::id()));
    let show = dir.join("Show");
    let films = dir.join("Films");
    for folder in [&show, &films, &show.join("Extras")] {
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    for name in [
        "Show/Show S01E01.mkv",
        "Show/Show S01E04.mkv",
        "Show/Show.S01E04.mp4",
        "Show/Shw S01E02.mkv",
        "Show/Extras/Trailer.mkv",
        "Films/Film (2001).mkv",
        "Films/Film.(2001) [tmdbid-5].mp4",
        "Films/Film (2001).nfo",
    ] {
        std::fs::write(dir.join(name), b"").map_err(|e| e.to_string())?;
    }
    let issues = check(std::slice::from_ref(&dir));
    let of = |kind| issues.iter().filter(|i| i.kind == kind).collect::<Vec<_>>();
    assert!(
        of(Kind::MissingEpisodes)
            .iter()
            .any(|i| i.detail == "S01E02, S01E03")
    );
    assert_eq!(of(Kind::Duplicate).len(), 2);
    assert_eq!(of(Kind::Name).len(), 1);
    assert_eq!(of(Kind::MissingNfo).len(), 5);
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

#[test]
fn a_formula_in_a_name_stays_text() {
    let issue = Issue {
        kind: Kind::Name,
        file: PathBuf::from("=1+1.mkv"),
        detail: "  @SUM(A1)".into(),
    };
    let out = csv(&[issue], |_| "Name");
    assert!(out.contains("\"'=1+1.mkv\",\"'  @SUM(A1)\""), "{out}");
}

#[cfg(unix)]
#[test]
fn a_link_back_to_its_own_folder_is_not_followed() -> Result<(), std::io::Error> {
    let dir = std::env::temp_dir().join(format!("oxytools_loop_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("a"))?;
    std::fs::write(dir.join("a/Film.mkv"), b"")?;
    std::os::unix::fs::symlink(&dir, dir.join("a/up"))?;
    std::os::unix::fs::symlink(dir.join("a"), dir.join("other"))?;
    let mut found = Vec::new();
    videos(&dir, &mut found);
    assert_eq!(found.len(), 2);
    std::fs::remove_dir_all(&dir)
}
