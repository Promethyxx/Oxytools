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
            compresser_ensemble(&inputs, &output, format, 6, None).is_ok(),
            "{format}"
        );
        let out = dir.join(format!("out_{format}"));
        assert!(extraire(&output, &out).is_ok(), "{format}");
        assert!(out.join("photos/a.txt").is_file(), "{format}");
        assert!(out.join("notes.txt").is_file(), "{format}");
    }
    assert!(compresser_ensemble(&inputs, &dir.join("all.gz"), "gz", 6, None).is_err());
    Ok(())
}

#[test]
fn a_password_protects_zip_and_7z() -> Outcome {
    let dir = folder("password")?;
    let inputs = sample(&dir)?;
    for format in ["zip", "7z"] {
        let output = dir.join(format!("secret.{format}"));
        assert!(compresser_ensemble(&inputs, &output, format, 6, Some("pw")).is_ok());
        assert!(
            extraire(&output, &dir.join(format!("none_{format}"))).is_err(),
            "{format}"
        );
        let wrong = dir.join(format!("wrong_{format}"));
        assert!(
            extraire_avec(&output, &wrong, Some("no")).is_err(),
            "{format}"
        );
        let out = dir.join(format!("out_{format}"));
        assert!(extraire_avec(&output, &out, Some("pw")).is_ok(), "{format}");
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

#[test]
fn zip_entries_of_other_methods_are_extracted() -> Outcome {
    use zip::CompressionMethod::{Bzip2, Ppmd, Xz};
    let dir = folder("methods")?;
    let data = "gamma ".repeat(400);
    for (name, method) in [("bz2", Bzip2), ("ppmd", Ppmd), ("xz", Xz)] {
        let path = dir.join(format!("{name}.zip"));
        let mut writer = zip::ZipWriter::new(fs::File::create(&path)?);
        let options = zip::write::SimpleFileOptions::default().compression_method(method);
        writer.start_file("a.txt", options)?;
        writer.write_all(data.as_bytes())?;
        writer.finish()?;
        let out = dir.join(name);
        assert!(extraire(&path, &out).is_ok(), "{name}");
        assert_eq!(fs::read_to_string(out.join("a.txt"))?, data);
    }
    Ok(())
}

#[test]
fn a_zstd_zip_entry_is_extracted() -> Outcome {
    let dir = folder("zipzstd")?;
    let data = "delta ".repeat(400);
    let mut packed = Vec::new();
    ruzstd::encoding::compress(
        data.as_bytes(),
        &mut packed,
        ruzstd::encoding::CompressionLevel::Fastest,
    );
    let mut crc = flate2::Crc::new();
    crc.update(data.as_bytes());
    let (crc, small, large) = (
        crc.sum(),
        u32::try_from(packed.len())?,
        u32::try_from(data.len())?,
    );
    let header = |signature: &[u8], made_by: bool| {
        let mut bytes = signature.to_vec();
        if made_by {
            bytes.extend(63u16.to_le_bytes());
        }
        for value in [63u16, 0, 93, 0, 33] {
            bytes.extend(value.to_le_bytes());
        }
        for value in [crc, small, large] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend([5, 0, 0, 0]);
        bytes
    };
    let mut zip = header(b"PK\x03\x04", false);
    zip.extend(b"a.txt");
    zip.extend(&packed);
    let start = u32::try_from(zip.len())?;
    let mut central = header(b"PK\x01\x02", true);
    central.extend([0; 14]);
    central.extend(b"a.txt");
    let size = u32::try_from(central.len())?;
    zip.extend(central);
    zip.extend(b"PK\x05\x06\0\0\0\0\x01\0\x01\0");
    zip.extend(size.to_le_bytes());
    zip.extend(start.to_le_bytes());
    zip.extend([0, 0]);
    let path = dir.join("z.zip");
    fs::write(&path, zip)?;
    assert!(extraire(&path, &dir.join("out")).is_ok());
    assert_eq!(fs::read_to_string(dir.join("out/a.txt"))?, data);
    Ok(())
}

#[test]
fn the_contents_are_listed_and_partly_extracted() -> Outcome {
    let dir = folder("listing")?;
    let inputs = sample(&dir)?;
    for format in CONTAINER_FORMATS {
        let output = dir.join(format!("all.{format}"));
        assert!(
            compresser_ensemble(&inputs, &output, format, 6, None).is_ok(),
            "{format}"
        );
        let listed = lister(&output, None)?;
        let note = listed
            .iter()
            .find(|e| e.name.ends_with("notes.txt"))
            .ok_or("missing")?;
        assert_eq!((listed.len(), note.size), (2, 5), "{format}");
        let out = dir.join(format!("part_{format}"));
        let wanted = [note.name.clone()].into();
        assert!(
            extraire_selection(&output, &out, None, &wanted).is_ok(),
            "{format}"
        );
        assert!(out.join("notes.txt").is_file(), "{format}");
        assert!(!out.join("photos/a.txt").exists(), "{format}");
    }
    Ok(())
}

#[test]
fn a_damaged_archive_fails_the_test() -> Outcome {
    let dir = folder("integrity")?;
    let inputs = sample(&dir)?;
    for format in ["zip", "7z", "tar.gz", "tar.xz", "tar.bz2"] {
        let output = dir.join(format!("all.{format}"));
        assert!(
            compresser_ensemble(&inputs, &output, format, 6, None).is_ok(),
            "{format}"
        );
        assert_eq!(tester(&output, None), Ok(()), "{format}");
        let mut bytes = fs::read(&output)?;
        bytes.truncate(bytes.len() / 2);
        fs::write(&output, bytes)?;
        assert!(tester(&output, None).is_err(), "{format}");
    }
    Ok(())
}

#[test]
fn the_level_changes_the_size_of_a_7z() -> Outcome {
    let dir = folder("level")?;
    let input = dir.join("data.txt");
    // Only a dictionary larger than the block can reuse its second copy.
    let mut state = 1u32;
    let mut data: Vec<u8> = (0..2_000_000)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state.to_le_bytes()[0]
        })
        .collect();
    data.extend_from_within(..);
    fs::write(&input, data)?;
    let size = |level: u32| -> io::Result<u64> {
        let output = dir.join(format!("{level}.7z"));
        assert!(compresser(&input, &output, "7z", level).is_ok());
        Ok(fs::metadata(output)?.len())
    };
    assert!(size(9)? < size(1)?);
    Ok(())
}

#[test]
fn a_rar_is_listed_tested_and_extracted() -> Outcome {
    let dir = folder("rar")?;
    for (name, version) in [
        ("old.rar", rars::ArchiveVersion::Rar40),
        ("new.rar", rars::ArchiveVersion::Rar50),
    ] {
        let mut builder = rars::Builder::new(version);
        let data = "epsilon ".repeat(300).into_bytes();
        builder.add_bytes(b"a.txt".to_vec(), data.clone(), None, None)?;
        let path = dir.join(name);
        fs::write(&path, builder.to_bytes()?)?;
        assert_eq!(tester(&path, None), Ok(()), "{name}");
        assert_eq!(lister(&path, None)?.len(), 1, "{name}");
        let out = dir.join(format!("out_{name}"));
        assert!(extraire(&path, &out).is_ok(), "{name}");
        assert_eq!(fs::read(out.join("a.txt"))?, data, "{name}");
    }
    let mut builder = rars::Builder::new(rars::ArchiveVersion::Rar50);
    builder
        .add_bytes(b"../escape.txt".to_vec(), b"x".to_vec(), None, None)
        .ok();
    let path = dir.join("evil.rar");
    fs::write(&path, builder.to_bytes()?)?;
    let _ = extraire(&path, &dir.join("evil"));
    assert!(!dir.join("escape.txt").exists());
    Ok(())
}

#[test]
fn an_archive_is_cut_into_volumes_and_read_back() -> Outcome {
    let dir = folder("volumes")?;
    let inputs = sample(&dir)?;
    let mut state = 1u32;
    let noise: Vec<u8> = (0..4000)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect();
    fs::write(dir.join("photos/noise.bin"), noise)?;
    for round in ["all.7z.001", "all_2.7z.001"] {
        let output = dir.join("all.7z");
        assert!(compresser_ensemble(&inputs, &output, "7z", 6, None).is_ok());
        let first = decouper(&output, 1000)?;
        assert_eq!(first, dir.join(round));
        assert!(!output.exists());
        assert_eq!(tester(&first, None), Ok(()));
        assert_eq!(lister(&first, None)?.len(), 3);
        let out = dir.join(format!("out_{round}"));
        assert!(extraire(&first, &out).is_ok());
        assert_eq!(fs::read_to_string(out.join("notes.txt"))?, "notes");
    }
    assert_eq!(folder_stem("all.zip"), "all");
    Ok(())
}

#[test]
fn a_split_rar_is_read_from_its_first_volume() -> Outcome {
    let dir = folder("rarvolumes")?;
    let data: Vec<u8> = (0..5000u32).flat_map(u32::to_le_bytes).collect();
    let mut builder = rars::Builder::new(rars::ArchiveVersion::Rar50)
        .store(true)
        .volume_size(Some(6000));
    builder.add_bytes(b"big.bin".to_vec(), data.clone(), None, None)?;
    let volumes = builder.build_volumes(None)?;
    assert!(volumes.len() > 1);
    for (index, bytes) in volumes.iter().enumerate() {
        fs::write(dir.join(format!("set.part{}.rar", index + 1)), bytes)?;
    }
    let first = dir.join("set.part1.rar");
    assert_eq!(tester(&first, None), Ok(()));
    assert_eq!(lister(&first, None)?.len(), 1);
    assert!(extraire(&first, &dir.join("out")).is_ok());
    assert_eq!(fs::read(dir.join("out/big.bin"))?, data);
    assert!(extraire(&dir.join("set.part2.rar"), &dir.join("no")).is_err());
    Ok(())
}

#[test]
fn progress_follows_the_bytes_and_a_cancelled_job_leaves_nothing() -> Outcome {
    let dir = folder("progress")?;
    let data = "progress ".repeat(100_000);
    fs::write(dir.join("big.txt"), &data)?;
    let progress = std::sync::Arc::new(crate::modules::progress::Progress::default());
    crate::modules::progress::follow(progress.clone());
    for format in ["zip", "7z", "tar", "tar.gz", "gz"] {
        progress.reset();
        let output = dir.join(format!("big.{format}"));
        assert!(
            compresser(&dir.join("big.txt"), &output, format, 1).is_ok(),
            "{format}"
        );
        let (done, total) = progress.bytes();
        assert_eq!(
            (done, total),
            (data.len() as u64, data.len() as u64),
            "{format}"
        );

        progress.reset();
        assert!(
            extraire(&output, &dir.join(format!("out_{format}"))).is_ok(),
            "{format}"
        );
        let (done, total) = progress.bytes();
        assert!(done > 0 && done <= total, "{format}");

        progress.reset();
        progress.cancel();
        assert!(
            extraire(&output, &dir.join(format!("no_{format}"))).is_err(),
            "{format}"
        );
        let again = dir.join(format!("again.{format}"));
        assert!(
            compresser(&dir.join("big.txt"), &again, format, 1).is_err(),
            "{format}"
        );
        assert!(!again.exists(), "{format}");
    }
    progress.reset();
    Ok(())
}

#[test]
fn zstd_and_lz4_levels_change_the_size_and_read_back() -> Outcome {
    let dir = folder("levels")?;
    let data: String = (0..300_000u32)
        .map(|i| {
            format!(
                "line {} of {}\n",
                i.wrapping_mul(2_654_435_761) % 5000,
                i % 97
            )
        })
        .collect();
    let input = dir.join("data.txt");
    fs::write(&input, &data)?;
    for format in ["zst", "lz4"] {
        let mut sizes = Vec::new();
        for level in [1, 6, 9] {
            let output = dir.join(format!("l{level}.txt.{format}"));
            assert!(
                compresser(&input, &output, format, level).is_ok(),
                "{format} {level}"
            );
            assert_eq!(tester(&output, None), Ok(()), "{format} {level}");
            let out = dir.join(format!("out_{format}_{level}"));
            assert!(extraire(&output, &out).is_ok(), "{format} {level}");
            assert_eq!(fs::read_to_string(out.join(format!("l{level}.txt")))?, data);
            sizes.push(fs::metadata(&output)?.len());
        }
        assert!(sizes[2] < sizes[0], "{format}: {sizes:?}");
    }
    Ok(())
}

fn names_of(archive: &Path, password: Option<&str>) -> Result<Vec<String>, String> {
    let mut names: Vec<String> = lister(archive, password)?
        .into_iter()
        .map(|e| e.name)
        .collect();
    names.sort();
    Ok(names)
}

#[test]
fn an_archive_is_modified_in_place() -> Outcome {
    let dir = folder("modify")?;
    let inputs = sample(&dir)?;
    fs::write(dir.join("photos/empty.txt"), "")?;
    fs::create_dir_all(dir.join("photos/hollow"))?;
    fs::write(dir.join("new.txt"), "new")?;
    fs::write(dir.join("notes2.txt"), "other")?;
    fs::create_dir_all(dir.join("extra/deep"))?;
    fs::write(dir.join("extra/deep/e.txt"), "extra")?;
    let added = [dir.join("new.txt"), dir.join("extra")];
    let removed = std::collections::HashSet::from(["photos/a.txt".to_string()]);
    let expected = [
        "extra/deep/e.txt",
        "new.txt",
        "notes.txt",
        "photos/empty.txt",
    ];
    for format in ["zip", "7z", "tar", "tar.gz", "tgz", "tar.zst"] {
        let box_dir = dir.join(format!("in_{format}"));
        fs::create_dir(&box_dir)?;
        let archive = box_dir.join(format!("all.{format}"));
        assert!(compresser_ensemble(&inputs, &archive, format, 6, None).is_ok());
        modifier(&archive, &removed, &added, 6, None)?;
        assert_eq!(names_of(&archive, None)?, expected, "{format}");
        assert_eq!(fs::read_dir(&box_dir)?.count(), 1, "{format}");
        let out = dir.join(format!("out_{format}"));
        assert!(extraire(&archive, &out).is_ok(), "{format}");
        assert_eq!(fs::read_to_string(out.join("notes.txt"))?, "notes");
        assert!(out.join("photos/hollow").is_dir(), "{format}");

        let before = fs::read(&archive)?;
        let unknown = std::collections::HashSet::from(["nothing".to_string()]);
        assert!(modifier(&archive, &unknown, &[], 6, None).is_err());
        assert_eq!(fs::read(&archive)?, before, "{format}");
    }
    Ok(())
}

#[test]
fn a_protected_archive_stays_protected_when_modified() -> Outcome {
    let dir = folder("modifysecret")?;
    let inputs = sample(&dir)?;
    fs::write(dir.join("new.txt"), "new")?;
    let added = [dir.join("new.txt")];
    let none = std::collections::HashSet::new();
    for format in ["zip", "7z"] {
        let archive = dir.join(format!("secret.{format}"));
        assert!(compresser_ensemble(&inputs, &archive, format, 6, Some("pw")).is_ok());
        let before = fs::read(&archive)?;
        for wrong in [None, Some("nope")] {
            assert!(
                modifier(&archive, &none, &added, 6, wrong).is_err(),
                "{format}"
            );
            assert_eq!(fs::read(&archive)?, before, "{format}");
        }
        modifier(&archive, &none, &added, 6, Some("pw"))?;
        assert_eq!(tester(&archive, Some("pw")), Ok(()), "{format}");
        assert!(tester(&archive, None).is_err(), "{format}");
        assert_eq!(names_of(&archive, Some("pw"))?.len(), 3, "{format}");
    }
    Ok(())
}

#[test]
fn a_split_archive_is_modified_and_stays_split() -> Outcome {
    let dir = folder("modifyvolumes")?;
    let data: Vec<u8> = (0..3000u32).flat_map(u32::to_le_bytes).collect();
    fs::write(dir.join("big.bin"), &data)?;
    fs::write(dir.join("new.txt"), "new")?;
    let archive = dir.join("all.tar");
    assert!(compresser(&dir.join("big.bin"), &archive, "tar", 6).is_ok());
    let first = decouper(&archive, 4000)?;
    let none = std::collections::HashSet::new();
    modifier(&first, &none, &[dir.join("new.txt")], 6, None)?;
    assert_eq!(names_of(&first, None)?, ["big.bin", "new.txt"]);
    assert_eq!(fs::metadata(&first)?.len(), 4000);
    assert_eq!(
        format_modifiable(Path::new("a.rar")).as_deref(),
        Some("rar")
    );
    assert_eq!(format_modifiable(Path::new("a.txt.gz")), None);
    Ok(())
}

#[test]
fn a_backup_reports_its_progress_and_can_be_cancelled() -> Outcome {
    let dir = folder("backupprogress")?;
    fs::create_dir_all(dir.join("src/target"))?;
    fs::write(dir.join("src/a.txt"), "a".repeat(200_000))?;
    fs::write(dir.join("src/target/skipped"), "s".repeat(1000))?;
    let progress = std::sync::Arc::new(crate::modules::progress::Progress::default());
    crate::modules::progress::follow(progress.clone());
    backup_zip(&dir.join("src"), &dir.join("dest"), &["target"])?;
    assert_eq!(progress.bytes(), (200_000, 200_000));
    progress.reset();
    progress.cancel();
    assert!(backup_zip(&dir.join("src"), &dir.join("other"), &["target"]).is_err());
    assert_eq!(fs::read_dir(dir.join("other"))?.count(), 0);
    progress.reset();
    Ok(())
}

#[test]
fn a_zip_is_split_the_zip_way_and_read_back() -> Outcome {
    let dir = folder("zipsplit")?;
    let mut state = 1u32;
    let noise: Vec<u8> = (0..20_000)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect();
    fs::write(dir.join("noise.bin"), &noise)?;
    for n in 0..40 {
        fs::write(dir.join(format!("small_{n}.txt")), format!("file {n}"))?;
    }
    let inputs: Vec<PathBuf> = std::iter::once(dir.join("noise.bin"))
        .chain((0..40).map(|n| dir.join(format!("small_{n}.txt"))))
        .collect();
    for (password, name) in [(None, "all"), (Some("pw"), "secret")] {
        let output = dir.join(format!("{name}.zip"));
        assert!(compresser_ensemble(&inputs, &output, "zip", 6, password).is_ok());
        assert_eq!(decouper(&output, 3000)?, output);
        assert!(dir.join(format!("{name}.z07")).is_file());
        assert!(fs::metadata(dir.join(format!("{name}.z01")))?.len() <= 3000);
        for first in [output.clone(), dir.join(format!("{name}.z01"))] {
            assert_eq!(tester(&first, password), Ok(()), "{name}");
            assert_eq!(lister(&first, password)?.len(), 41);
        }
        let out = dir.join(format!("out_{name}"));
        assert!(extraire_avec(&output, &out, password).is_ok());
        assert_eq!(fs::read(out.join("noise.bin"))?, noise);
        assert_eq!(fs::read_to_string(out.join("small_39.txt"))?, "file 39");
    }
    // A second run does not overwrite the volumes of the first.
    let output = dir.join("all_again.zip");
    fs::copy(dir.join("noise.bin"), dir.join("copy.bin"))?;
    assert!(compresser(&dir.join("copy.bin"), &output, "zip", 6).is_ok());
    fs::rename(&output, dir.join("all.zip.new"))?;
    fs::rename(dir.join("all.zip"), dir.join("all.zip.kept"))?;
    fs::rename(dir.join("all.zip.new"), dir.join("all.zip"))?;
    assert_eq!(decouper(&dir.join("all.zip"), 3000)?, dir.join("all_2.zip"));
    fs::remove_file(dir.join("all_2.z02"))?;
    assert!(tester(&dir.join("all_2.zip"), None).is_err());
    Ok(())
}

#[test]
fn a_split_zip_is_modified_and_stays_split() -> Outcome {
    let dir = folder("zipsplitmodify")?;
    let mut state = 1u32;
    let data: Vec<u8> = (0..12_000)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect();
    fs::write(dir.join("big.bin"), &data)?;
    fs::write(dir.join("new.txt"), "new")?;
    let archive = dir.join("all.zip");
    assert!(compresser(&dir.join("big.bin"), &archive, "zip", 6).is_ok());
    decouper(&archive, 4000)?;
    assert!(dir.join("all.z01").is_file());
    let none = std::collections::HashSet::new();
    modifier(&archive, &none, &[dir.join("new.txt")], 6, None)?;
    assert!(dir.join("all.z01").is_file());
    assert_eq!(names_of(&archive, None)?, ["big.bin", "new.txt"]);
    let out = dir.join("out");
    assert!(extraire(&archive, &out).is_ok());
    assert_eq!(fs::read(out.join("big.bin"))?, data);
    Ok(())
}

fn noise(length: usize) -> Vec<u8> {
    let mut state = 7u32;
    (0..length)
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 24) as u8
        })
        .collect()
}

#[test]
fn a_rar_is_created_with_a_password_and_modified() -> Outcome {
    let dir = folder("rarwrite")?;
    fs::create_dir_all(dir.join("in/sub"))?;
    fs::create_dir(dir.join("in/hollow"))?;
    fs::write(dir.join("in/café.txt"), "text ".repeat(500))?;
    fs::write(dir.join("in/sub/noise.bin"), noise(30_000))?;
    fs::write(dir.join("in/empty"), "")?;
    fs::write(dir.join("new.txt"), "new")?;
    for password in [None, Some("secret")] {
        let archive = dir.join(format!("out{}.rar", password.is_some()));
        assert!(compresser_ensemble(&[dir.join("in")], &archive, "rar", 6, password).is_ok());
        let out = dir.join(format!("plain{}", password.is_some()));
        assert!(extraire_avec(&archive, &out, password).is_ok());
        assert_eq!(
            fs::read(out.join("sub/noise.bin"))?,
            fs::read(dir.join("in/sub/noise.bin"))?
        );
        assert!(out.join("hollow").is_dir());
        let removed = std::collections::HashSet::from(["café.txt".to_string()]);
        modifier(&archive, &removed, &[dir.join("new.txt")], 6, password)?;
        let names = names_of(&archive, password)?;
        assert!(names.contains(&"new.txt".to_string()), "{names:?}");
        assert!(!names.contains(&"café.txt".to_string()), "{names:?}");
        let out = dir.join(format!("changed{}", password.is_some()));
        assert!(extraire_avec(&archive, &out, password).is_ok());
        assert_eq!(
            fs::read(out.join("sub/noise.bin"))?,
            fs::read(dir.join("in/sub/noise.bin"))?
        );
        if password.is_some() {
            assert!(tester(&archive, None).is_err());
            let none = std::collections::HashSet::new();
            assert!(modifier(&archive, &none, &[dir.join("new.txt")], 6, Some("no")).is_err());
        }
    }
    Ok(())
}

#[test]
fn a_split_rar_is_created_and_stays_split_when_modified() -> Outcome {
    let dir = folder("rarmade")?;
    let data = noise(20_000);
    fs::write(dir.join("big.bin"), &data)?;
    fs::write(dir.join("new.txt"), "new")?;
    for password in [None, Some("secret")] {
        let name = format!("all{}", password.is_some());
        let output = dir.join(format!("{name}.rar"));
        fs::write(&output, "")?;
        assert!(
            compresser_en_volumes(&[dir.join("big.bin")], &output, "rar", 6, password, 6000)
                .is_ok()
        );
        assert!(!output.exists());
        let mut volumes: Vec<PathBuf> = fs::read_dir(&dir)?
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                let file = path.file_name().unwrap_or_default().to_string_lossy();
                file.starts_with(&format!("{name}.part"))
            })
            .collect();
        volumes.sort();
        assert!(volumes.len() > 1, "{volumes:?}");
        let first = volumes.first().ok_or("no volume")?.clone();
        let none = std::collections::HashSet::new();
        modifier(&first, &none, &[dir.join("new.txt")], 6, password)?;
        assert_eq!(names_of(&first, password)?, ["big.bin", "new.txt"]);
        let out = dir.join(format!("out{}", password.is_some()));
        assert!(extraire_avec(&first, &out, password).is_ok());
        assert_eq!(fs::read(out.join("big.bin"))?, data);
    }
    Ok(())
}

#[test]
fn reading_past_the_limit_fails() {
    let mut out = Vec::new();
    let mut within = Borne {
        source: &b"abcd"[..],
        left: 4,
    };
    assert!(within.read_to_end(&mut out).is_ok());
    let mut beyond = Borne {
        source: &b"abcde"[..],
        left: 4,
    };
    assert!(beyond.read_to_end(&mut out).is_err());
}
