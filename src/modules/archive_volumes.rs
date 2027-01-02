use super::*;

pub(super) fn volume(base: &Path, number: u32) -> PathBuf {
    let mut name = base.as_os_str().to_owned();
    name.push(format!(".{number:03}"));
    PathBuf::from(name)
}

/// `path` itself, or `name_2`, `name_3`... if volumes already exist under that name.
pub(super) fn base_de_volumes(path: &Path) -> Result<PathBuf, String> {
    let name = file_name_of(path);
    let stem = split_suffix(&name).map_or(name.as_str(), |(base, _)| base);
    let extensions = &name[stem.len()..];
    (1..10_000)
        .map(|number| match number {
            1 => path.to_path_buf(),
            _ => path.with_file_name(format!("{stem}_{number}{extensions}")),
        })
        .find(|candidate| {
            !volume(candidate, 1).exists() && (candidate == path || !candidate.exists())
        })
        .ok_or_else(|| format!("No free name for the volumes of {name}"))
}

/// Cuts an archive into volumes of `size` bytes and removes the whole file.
/// Returns the first volume, or the archive itself when it is small enough.
pub fn decouper(archive: &Path, size: u64) -> Result<PathBuf, String> {
    let error = |e: io::Error| format!("Volume error: {e}");
    let length = fs::metadata(archive).map_err(error)?.len();
    if size == 0 || length <= size {
        return Ok(archive.to_path_buf());
    }
    // Zip has its own way of being split, which other tools expect.
    if archive
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
    {
        return zip_split::split(archive, size);
    }
    let count = length.div_ceil(size);
    if count > 999 {
        return Err(format!("{count} volumes would be needed, the limit is 999"));
    }
    let base = base_de_volumes(archive)?;
    progress::expect(length);
    let mut source = fs::File::open(archive).map_err(error)?;
    let mut written = Vec::new();
    let done = (1..=count as u32).try_for_each(|number| {
        let path = volume(&base, number);
        let mut target = fs::File::create_new(&path)?;
        written.push(path);
        io::copy(&mut Counted::new(&mut source).take(size), &mut target).map(drop)
    });
    if let Err(e) = done {
        for path in written {
            let _ = fs::remove_file(path);
        }
        return Err(error(e));
    }
    drop(source);
    fs::remove_file(archive).map_err(error)?;
    Ok(volume(&base, 1))
}

/// An archive ready to be read: volumes are joined in a temporary folder first.
pub(super) struct Source {
    pub(super) path: PathBuf,
    pub(super) temporary: Option<PathBuf>,
}

impl Drop for Source {
    fn drop(&mut self) {
        if let Some(folder) = &self.temporary
            && let Err(e) = fs::remove_dir_all(folder)
        {
            crate::log_warn(&format!("archive: cleanup | {folder:?}: {e}"));
        }
    }
}

pub(super) fn dossier_temporaire(purpose: &str) -> Result<PathBuf, String> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let folder = crate::utils::temp_dir().join(format!(
        "oxytools_archive_{purpose}_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&folder).map_err(|e| format!("Folder creation error: {e}"))?;
    Ok(folder)
}

pub(super) fn ouvrir_volumes(input: &Path) -> Result<Source, String> {
    if let Some(parts) = zip_split::parts(input) {
        let folder = dossier_temporaire("volumes")?;
        let name = file_name_of(&input.with_extension("zip"));
        let source = Source {
            path: folder.join(name),
            temporary: Some(folder),
        };
        zip_split::join(&parts, &source.path).map_err(|e| format!("Volume error: {e}"))?;
        return Ok(source);
    }
    let base = input.with_extension("");
    let name = file_name_of(&base);
    if input.extension().is_none_or(|e| e != "001") || split_suffix(&name).is_none() {
        return Ok(Source {
            path: input.to_path_buf(),
            temporary: None,
        });
    }
    let folder = dossier_temporaire("volumes")?;
    let source = Source {
        path: folder.join(&name),
        temporary: Some(folder),
    };
    let error = |e: io::Error| format!("Volume error: {e}");
    let mut joined = fs::File::create(&source.path).map_err(error)?;
    for number in 1..1000 {
        let part = volume(&base, number);
        if !part.is_file() {
            break;
        }
        let mut part = fs::File::open(part).map_err(error)?;
        io::copy(&mut part, &mut joined).map_err(error)?;
    }
    Ok(source)
}

// ════════════════════════════════════════════════════════════════════════
//  CONTENTS, for any format
// ════════════════════════════════════════════════════════════════════════
