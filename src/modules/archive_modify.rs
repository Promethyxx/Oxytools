use super::*;
use std::collections::HashSet;

/// Extension of an archive whose format can be written back.
pub fn format_modifiable(input: &Path) -> Option<String> {
    let mut name = file_name_of(input);
    if let Some(joined) = name.strip_suffix(".001") {
        name = joined.to_string();
    }
    if zip_split::parts(input).is_some() {
        return Some("zip".to_string());
    }
    let (stem, kind) = split_suffix(&name)?;
    match kind {
        Kind::Single(_) => None,
        _ => Some(name[stem.len() + 1..].to_string()),
    }
}

fn normalised(name: &str) -> &str {
    name.trim_start_matches("./").trim_end_matches('/')
}

pub(super) struct Addition {
    pub(super) source: PathBuf,
    pub(super) name: String,
    pub(super) is_dir: bool,
}

/// Every file and folder to add, under the name it gets in the archive.
fn additions(added: &[PathBuf]) -> Result<Vec<Addition>, String> {
    let mut all = Vec::new();
    for (source, root) in added.iter().zip(noms_racine(added)?) {
        let is_dir = source.is_dir();
        all.push(Addition {
            source: source.clone(),
            name: root.clone(),
            is_dir,
        });
        if is_dir {
            parcourir(source, source, &|_, _| false, &mut |path, name, is_dir| {
                all.push(Addition {
                    source: path.to_path_buf(),
                    name: format!("{root}/{name}"),
                    is_dir,
                });
                Ok(())
            })?;
        }
    }
    Ok(all)
}

/// Which of the existing entries stay.
pub(super) struct Plan<'a> {
    removed: &'a HashSet<String>,
    /// Names taken over by an added item.
    replaced: HashSet<String>,
    /// Folders the removal leaves without any file.
    emptied: HashSet<String>,
}

impl<'a> Plan<'a> {
    fn new(
        files: &[Entry],
        removed: &'a HashSet<String>,
        adds: &[Addition],
    ) -> Result<Self, String> {
        let listed: HashSet<&str> = files.iter().map(|e| e.name.as_str()).collect();
        if let Some(name) = removed.iter().find(|name| !listed.contains(name.as_str())) {
            return Err(format!("Not in the archive: {name}"));
        }
        let replaced: HashSet<String> = adds.iter().map(|a| a.name.clone()).collect();
        let kept: Vec<&str> = files
            .iter()
            .filter(|e| !removed.contains(&e.name))
            .map(|e| normalised(&e.name))
            .collect();
        if kept.is_empty() && adds.is_empty() {
            return Err("The archive would be empty".to_string());
        }
        let mut emptied = HashSet::new();
        for name in removed {
            for (end, _) in normalised(name).match_indices('/') {
                let folder = &normalised(name)[..end];
                let prefix = format!("{folder}/");
                let used = kept.iter().any(|k| k.starts_with(&prefix))
                    || adds.iter().any(|a| a.name.starts_with(&prefix));
                if !used {
                    emptied.insert(folder.to_string());
                }
            }
        }
        Ok(Self {
            removed,
            replaced,
            emptied,
        })
    }

    pub(super) fn keeps(&self, name: &str, is_dir: bool) -> bool {
        !self.removed.contains(name)
            && !self.replaced.contains(normalised(name))
            && !(is_dir && self.emptied.contains(normalised(name)))
    }
}

/// Entries are copied as they are, without being compressed again.
fn modifier_zip(
    source: &Path,
    target: &Path,
    plan: &Plan,
    adds: &[Addition],
    niveau: u32,
    password: Option<&str>,
) -> Result<(), String> {
    let mut archive = ouvrir_zip(source)?;
    let mut encrypted = None;
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|e| format!("Zip read error: {e}"))?;
        if entry.encrypted() {
            encrypted = Some(index);
            break;
        }
    }
    // Added files are protected like the others, so the password has to be the right one.
    let password = match encrypted {
        Some(index) => {
            let password = password.ok_or("Password required")?;
            let mut entry = archive
                .by_index_decrypt(index, password.as_bytes())
                .map_err(|e| format!("Zip password: {e}"))?;
            io::copy(&mut entry, &mut io::sink()).map_err(|e| format!("Zip password: {e}"))?;
            Some(password)
        }
        None => None,
    };
    ecrire_archive(target, |file| {
        let mut writer = zip::ZipWriter::new(file);
        for index in 0..archive.len() {
            let entry = archive
                .by_index_raw(index)
                .map_err(|e| format!("Zip read error: {e}"))?;
            let name = entry
                .name()
                .map_err(|e| format!("Zip name error: {e}"))?
                .into_owned();
            if plan.keeps(&name, entry.is_dir()) {
                writer
                    .raw_copy_file(entry)
                    .map_err(|e| format!("Zip copy error: {e}"))?;
            }
        }
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(niveau as i64));
        let options = match password {
            Some(password) => options.with_aes_encryption(zip::AesMode::Aes256, password),
            None => options,
        };
        for add in adds {
            if add.is_dir {
                writer
                    .add_directory(format!("{}/", add.name), options)
                    .map_err(|e| format!("Zip add_directory error: {e}"))?;
            } else {
                ajouter_fichier_zip(&mut writer, &add.source, &add.name, options)?;
            }
        }
        writer
            .finish()
            .map_err(|e| format!("Zip finalization error: {e}"))?;
        Ok(())
    })
}

fn modifier_7z(
    source: &Path,
    target: &Path,
    plan: &Plan,
    adds: &[Addition],
    niveau: u32,
    password: Option<&str>,
) -> Result<(), String> {
    let mut reader = ouvrir_7z(source, password)?;
    let files = reader.archive().files.len();
    let encrypted = (0..files).any(|index| reader.archive().is_file_encrypted(index));
    let password = password.filter(|_| encrypted);
    ecrire_archive(target, |file| {
        let mut writer = sevenz_rust2::ArchiveWriter::new(file)
            .map_err(|e| format!("7z creation error: {e}"))?;
        let mut methods = Vec::new();
        if let Some(password) = password {
            methods.push(
                sevenz_rust2::encoder_options::AesEncoderOptions::new(password.into()).into(),
            );
        }
        methods.push(sevenz_rust2::encoder_options::Lzma2Options::from_level(niveau.min(9)).into());
        writer.set_content_methods(methods);
        let mut failure = None;
        reader
            .for_each_entries(|entry, data| {
                if !plan.keeps(entry.name(), entry.is_directory()) {
                    io::copy(data, &mut io::sink())?;
                    return Ok(true);
                }
                let data = entry.has_stream().then_some(data);
                Ok(match writer.push_archive_entry(entry.clone(), data) {
                    Ok(_) => true,
                    Err(e) => {
                        failure = Some(format!("7z compression error: {e}"));
                        false
                    }
                })
            })
            .map_err(|e| format!("7z read error: {e}"))?;
        if let Some(e) = failure {
            return Err(e);
        }
        for add in adds {
            ajouter_entree_7z(&mut writer, &add.source, &add.name, add.is_dir)?;
        }
        writer
            .finish()
            .map_err(|e| format!("7z finalization error: {e}"))?;
        Ok(())
    })
}

/// Entries keep their header: permissions, dates, links and extended attributes.
fn modifier_tar(
    source: &Path,
    target: &Path,
    codec: Option<Codec>,
    plan: &Plan,
    adds: &[Addition],
    niveau: u32,
) -> Result<(), String> {
    let codec = codec.or_else(|| est_gzip(source).then_some(Codec::Gz));
    let plain = target.with_file_name("plain.tar");
    let error = |e: io::Error| format!("Tar error: {e}");
    let mut archive = tar::Archive::new(lecteur_tar(source, codec)?);
    let mut builder = tar::Builder::new(Counted::new(fs::File::create(&plain).map_err(error)?));
    for entry in archive.entries().map_err(error)? {
        let mut entry = entry.map_err(error)?;
        let kind = entry.header().entry_type();
        let path = entry.path().map_err(error)?.into_owned();
        let name = path.to_string_lossy().into_owned();
        if matches!(normalised(&name), "" | ".") || !plan.keeps(&name, kind.is_dir()) {
            continue;
        }
        let mut extensions = Vec::new();
        if let Some(all) = entry.pax_extensions().map_err(error)? {
            for extension in all {
                let extension = extension.map_err(error)?;
                // The builder writes these again from the header.
                if let Ok(key) = extension.key()
                    && !matches!(key, "path" | "linkpath" | "size")
                {
                    extensions.push((key.to_string(), extension.value_bytes().to_vec()));
                }
            }
        }
        builder
            .append_pax_extensions(extensions.iter().map(|(k, v)| (k.as_str(), v.as_slice())))
            .map_err(error)?;
        let mut header = entry.header().clone();
        if kind.is_symlink() || kind.is_hard_link() {
            let link = entry.link_name().map_err(error)?.unwrap_or_default();
            builder
                .append_link(&mut header, &path, link)
                .map_err(error)?;
        } else {
            if kind.is_gnu_sparse() {
                header.set_entry_type(tar::EntryType::Regular);
            }
            header.set_size(entry.size());
            builder
                .append_data(&mut header, &path, &mut entry)
                .map_err(error)?;
        }
    }
    for add in adds {
        if add.is_dir {
            builder.append_dir(&add.name, &add.source).map_err(error)?;
        } else {
            let file = fs::File::open(&add.source).map_err(error)?;
            let mut header = tar::Header::new_gnu();
            header.set_metadata(&file.metadata().map_err(error)?);
            builder
                .append_data(&mut header, &add.name, Counted::new(file))
                .map_err(error)?;
        }
    }
    builder
        .into_inner()
        .and_then(|mut w| w.flush())
        .map_err(error)?;
    match codec {
        None => fs::rename(&plain, target).map_err(error),
        Some(codec) => {
            let mut plain = fs::File::open(&plain).map_err(error)?;
            ecrire_archive(target, |file| {
                compress_stream(&mut plain, file, codec, niveau)
                    .map_err(|e| format!("Compression error: {e}"))
            })
        }
    }
}

/// Puts the files of `new` where those of `old` were. The old ones come back if
/// that fails.
fn remplacer(old: &[PathBuf], new: &[PathBuf], work: &Path) -> Result<(), String> {
    let error = |e: io::Error| format!("The archive could not be replaced: {e}");
    let folder = old
        .first()
        .and_then(|p| p.parent())
        .unwrap_or(Path::new(""));
    // One file over one file is a single, atomic rename.
    if let ([old], [new]) = (old, new)
        && old.file_name() == new.file_name()
    {
        return fs::rename(new, old).map_err(error);
    }
    let aside = work.join("previous");
    fs::create_dir(&aside).map_err(error)?;
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let done = old
        .iter()
        .try_for_each(|path| {
            let keep = aside.join(file_name_of(path));
            fs::rename(path, &keep)?;
            moved.push((keep, path.clone()));
            io::Result::Ok(())
        })
        .and_then(|()| {
            new.iter().try_for_each(|path| {
                let place = folder.join(file_name_of(path));
                if place.exists() {
                    return Err(io::Error::other(format!("{} exists", place.display())));
                }
                fs::rename(path, &place)?;
                moved.push((place, path.clone()));
                Ok(())
            })
        });
    if done.is_err() {
        for (from, to) in moved.into_iter().rev() {
            if let Err(e) = fs::rename(&from, &to) {
                crate::log_error(&format!("archive::remplacer | {from:?} -> {to:?}: {e}"));
                // The work folder holds what could not be put back: keep it.
                return Err(format!(
                    "Replacement failed, files left in {}",
                    work.display()
                ));
            }
        }
    }
    done.map_err(error)
}

/// The files an archive is made of.
fn fichiers_de(input: &Path, password: Option<&str>) -> Vec<PathBuf> {
    if let Some(parts) = zip_split::parts(input) {
        return parts;
    }
    if let Some((_, Kind::Rar)) = split_suffix(&file_name_of(input)) {
        return fichiers_rar(input, password);
    }
    if input.extension().is_none_or(|e| e != "001") {
        return vec![input.to_path_buf()];
    }
    let base = input.with_extension("");
    (1..1000)
        .map(|number| volume(&base, number))
        .take_while(|path| path.is_file())
        .collect()
}

/// The volumes of a RAR set from its first one, or the archive alone.
fn fichiers_rar(input: &Path, password: Option<&str>) -> Vec<PathBuf> {
    let mut files = vec![input.to_path_buf()];
    // Encrypted headers only open with the password.
    if let Ok(first) = ouvrir_rar(input, password)
        && first.is_volume()
    {
        files.extend(
            (1..)
                .map_while(|index| first.volume_path(input, index))
                .take_while(|path| path.is_file()),
        );
    }
    files
}

/// Removes the `removed` entries of an archive and adds the `added` files and
/// folders at its root, replacing those of the same name. The archive is only
/// replaced once the new one has been written and checked.
pub fn modifier(
    input: &Path,
    removed: &HashSet<String>,
    added: &[PathBuf],
    niveau: u32,
    password: Option<&str>,
) -> Result<(), String> {
    let password = password.filter(|p| !p.is_empty());
    let Some(format) = format_modifiable(input) else {
        return Err("This archive format cannot be modified".to_string());
    };
    if removed.is_empty() && added.is_empty() {
        return Ok(());
    }
    // The target of a link is what gets rewritten.
    let input = if fs::symlink_metadata(input).is_ok_and(|m| m.is_symlink()) {
        fs::canonicalize(input).map_err(|e| format!("Read error: {e}"))?
    } else {
        input.to_path_buf()
    };
    let old = fichiers_de(&input, password);
    let adds = additions(added)?;
    let source = ouvrir_volumes(&input)?;
    let plan = Plan::new(&lister(&input, password)?, removed, &adds)?;

    // Next to the archive: renaming does not work from one disk to another.
    let parent = input.parent().unwrap_or(Path::new(""));
    let work = (1..10_000)
        .map(|n| parent.join(format!(".oxytools-modify-{}-{n}", std::process::id())))
        .find(|path| fs::create_dir(path).is_ok())
        .ok_or("Could not create a work folder next to the archive")?;
    let mut keep_work = false;
    let done = (|| {
        let data = old
            .first()
            .and_then(|p| fs::metadata(p).ok())
            .ok_or("No archive to replace")?;
        let rar = matches!(kind_of_format(&format), Some(Kind::Rar));
        // RAR writes its own volumes, named after the set rather than its first one.
        let name = file_name_of(&source.path);
        let name = match split_suffix(&name) {
            Some((base, Kind::Rar)) if rar && old.len() > 1 => {
                let base = base.rsplit_once(".part").map_or(base, |(base, _)| base);
                format!("{base}.rar")
            }
            _ => name,
        };
        let target = work.join(name);
        progress::expect(
            progress::size_of(&source.path)
                + added.iter().map(|p| progress::size_of(p)).sum::<u64>(),
        );
        match kind_of_format(&format) {
            Some(Kind::Zip) => modifier_zip(&source.path, &target, &plan, &adds, niveau, password)?,
            Some(Kind::SevenZ) => {
                modifier_7z(&source.path, &target, &plan, &adds, niveau, password)?
            }
            Some(Kind::Tar(codec)) => {
                modifier_tar(&source.path, &target, codec, &plan, &adds, niveau)?
            }
            Some(Kind::Rar) => {
                let volume = if old.len() > 1 { data.len() } else { 0 };
                rar::modifier_rar(
                    &source.path,
                    &target,
                    &plan,
                    &adds,
                    niveau,
                    password,
                    volume,
                )?
            }
            _ => return Err("This archive format cannot be modified".to_string()),
        }
        // A RAR set was written directly, under the name of its first volume.
        let target = match target.is_file() {
            true => target,
            false => rar::first_written(&work).ok_or("The new archive was not written")?,
        };
        parcourir_archive(&target, password, &mut |_, _| Ok(Box::new(io::sink())))
            .map_err(|e| format!("The new archive does not read back: {e}"))?;
        // A split archive is split again, into volumes of the size of its first one.
        if let Err(e) = fs::set_permissions(&target, data.permissions()) {
            crate::log_warn(&format!("archive::modifier permissions | {e}"));
        }
        let new = if rar && old.len() > 1 {
            fichiers_de(&target, password)
        } else if old.len() == 1 {
            vec![target]
        } else {
            let first = decouper(&target, data.len())?;
            if first == target && input.extension().is_some_and(|e| e == "001") {
                let numbered = volume(&target, 1);
                fs::rename(&target, &numbered).map_err(|e| format!("Volume error: {e}"))?;
                vec![numbered]
            } else {
                fichiers_de(&first, password)
            }
        };
        remplacer(&old, &new, &work).inspect_err(|_| keep_work = work.join("previous").exists())
    })();
    if !keep_work && let Err(e) = fs::remove_dir_all(&work) {
        crate::log_warn(&format!("archive::modifier cleanup | {work:?}: {e}"));
    }
    done
}
