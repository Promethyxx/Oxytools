use super::*;

pub struct Entry {
    pub name: String,
    pub size: u64,
}

pub(super) fn ouvrir_7z(
    input: &Path,
    password: Option<&str>,
) -> Result<sevenz_rust2::ArchiveReader<Counted<fs::File>>, String> {
    let file = fs::File::open(input).map_err(|e| format!("7z open error: {e}"))?;
    sevenz_rust2::ArchiveReader::new(Counted::new(file), password.unwrap_or("").into())
        .map_err(|e| format!("7z read error: {e}"))
}

pub(super) fn parcourir_7z(
    input: &Path,
    password: Option<&str>,
    sink: &mut Sink,
) -> Result<(), String> {
    let mut failure = None;
    ouvrir_7z(input, password)?
        .for_each_entries(|entry, source| {
            let done = sink(entry.name(), entry.is_directory())
                .and_then(|mut target| copier(source, &mut target));
            Ok(match done {
                Ok(()) => true,
                Err(e) => {
                    failure = Some(e);
                    false
                }
            })
        })
        .map_err(|e| format!("7z read error: {e}"))?;
    failure.map_or(Ok(()), Err)
}

pub(super) fn lecteur_tar(input: &Path, codec: Option<Codec>) -> Result<Box<dyn Read>, String> {
    let codec = codec.or_else(|| est_gzip(input).then_some(Codec::Gz));
    match codec {
        Some(codec) => decompressor(input, codec),
        None => fs::File::open(input).map(|f| Box::new(Counted::new(f)) as Box<dyn Read>),
    }
    .map_err(|e| format!("Tar open error: {e}"))
}

pub(super) type TarVisit<'a> = dyn FnMut(&str, bool, u64, &mut dyn Read) -> Result<(), String> + 'a;

/// Calls `visit` for every file and folder of a tar archive, links left out.
pub(super) fn entrees_tar(
    input: &Path,
    codec: Option<Codec>,
    visit: &mut TarVisit,
) -> Result<(), String> {
    let mut archive = tar::Archive::new(lecteur_tar(input, codec)?);
    let error = |e: io::Error| format!("Tar read error: {e}");
    for entry in archive.entries().map_err(error)? {
        let mut entry = entry.map_err(error)?;
        let kind = entry.header().entry_type();
        if !(kind.is_file() || kind.is_dir()) {
            continue;
        }
        let name = entry.path().map_err(error)?.to_string_lossy().into_owned();
        let size = entry.size();
        visit(&name, kind.is_dir(), size, &mut entry)?;
    }
    // Reading to the end checks the checksum of the compressed stream.
    io::copy(&mut archive.into_inner(), &mut io::sink()).map_err(error)?;
    Ok(())
}

pub(super) fn nom_decompresse(input: &Path) -> Result<String, String> {
    let name = file_name_of(input);
    match split_suffix(&name) {
        Some((base, _)) if !base.is_empty() => Ok(base.to_string()),
        _ => Err(format!(
            "No file name left after removing the extension: {name}"
        )),
    }
}

pub(super) fn ouvrir_rar(input: &Path, password: Option<&str>) -> Result<rars::Archive, String> {
    let options = password.map_or_else(rars::ArchiveReadOptions::new, |p| {
        rars::ArchiveReadOptions::with_password(p.as_bytes())
    });
    rars::ArchiveReader::read_path_with_options(input, options)
        .map_err(|e| format!("RAR read error: {e}"))
}

/// The archive and, for a split RAR, the volumes that follow it.
pub(super) fn volumes_rar(
    input: &Path,
    password: Option<&str>,
) -> Result<Vec<rars::Archive>, String> {
    let first = ouvrir_rar(input, password)?;
    if first.is_first_volume() == Some(false) {
        return Err("Start from the first volume of the set".to_string());
    }
    let mut paths = Vec::new();
    if first.is_volume() {
        for index in 1.. {
            match first.volume_path(input, index) {
                Some(path) if path.is_file() => paths.push(path),
                _ => break,
            }
        }
    }
    let mut volumes = vec![first];
    for path in paths {
        volumes.push(ouvrir_rar(&path, password)?);
    }
    Ok(volumes)
}

pub(super) fn parcourir_rar(
    input: &Path,
    password: Option<&str>,
    sink: &mut Sink,
) -> Result<(), String> {
    let volumes = volumes_rar(input, password)?;
    progress::expect(
        volumes
            .iter()
            .flat_map(|volume| volume.members())
            .filter(|m| !m.meta.is_split_before)
            .map(|m| m.meta.unpacked_size)
            .sum(),
    );
    let open = |entry: &rars::ExtractedEntryMeta| {
        sink(&entry.name_lossy(), entry.is_directory)
            .map(|target| Box::new(Counted::new(target)) as Box<dyn Write>)
            .map_err(|e| io::Error::other(e).into())
    };
    let secret = password.map(str::as_bytes);
    match volumes.as_slice() {
        [single] => single.extract_to(secret, open),
        _ => rars::extract_volumes_to(&volumes, secret, open),
    }
    .map_err(|e| format!("RAR extraction error: {e}"))
}

/// Decompresses every entry, in archive order, into what `sink` returns for it.
pub(super) fn parcourir_archive(
    input: &Path,
    password: Option<&str>,
    sink: &mut Sink,
) -> Result<(), String> {
    match split_suffix(&file_name_of(input)) {
        Some((_, Kind::Zip)) => parcourir_zip(input, password, sink),
        Some((_, Kind::SevenZ)) => parcourir_7z(input, password, sink),
        Some((_, Kind::Rar)) => parcourir_rar(input, password, sink),
        Some((_, Kind::Tar(codec))) => entrees_tar(input, codec, &mut |name, is_dir, _, source| {
            copier(source, &mut sink(name, is_dir)?)
        }),
        Some((_, Kind::Single(codec))) => {
            let mut source = decompressor(input, codec).map_err(|e| format!("Open error: {e}"))?;
            copier(&mut source, &mut sink(&nom_decompresse(input)?, false)?)
        }
        None => Err("Unrecognized archive format".to_string()),
    }
}

/// Files held by an archive, folders left out.
pub fn lister(input: &Path, password: Option<&str>) -> Result<Vec<Entry>, String> {
    let password = password.filter(|p| !p.is_empty());
    let source = ouvrir_volumes(input)?;
    let input = source.path.as_path();
    let mut entries = Vec::new();
    match split_suffix(&file_name_of(input)) {
        Some((_, Kind::Zip)) => {
            let mut archive = ouvrir_zip(input)?;
            for index in 0..archive.len() {
                let entry = archive
                    .by_index_raw(index)
                    .map_err(|e| format!("Zip read error: {e}"))?;
                if !entry.is_dir() {
                    let name = entry.name().map_err(|e| format!("Zip name error: {e}"))?;
                    entries.push(Entry {
                        name: name.into_owned(),
                        size: entry.size(),
                    });
                }
            }
        }
        Some((_, Kind::SevenZ)) => entries.extend(
            ouvrir_7z(input, password)?
                .archive()
                .files
                .iter()
                .filter(|f| !f.is_directory())
                .map(|f| Entry {
                    name: f.name().to_string(),
                    size: f.size(),
                }),
        ),
        Some((_, Kind::Rar)) => {
            for volume in volumes_rar(input, password)? {
                entries.extend(
                    volume
                        .members()
                        .filter(|m| {
                            !(m.meta.is_directory
                                || m.meta.is_redirection
                                || m.meta.is_split_before)
                        })
                        .map(|m| Entry {
                            name: String::from_utf8_lossy(&m.meta.name).into_owned(),
                            size: m.meta.unpacked_size,
                        }),
                );
            }
        }
        Some((_, Kind::Tar(codec))) => entrees_tar(input, codec, &mut |name, is_dir, size, _| {
            if !is_dir {
                entries.push(Entry {
                    name: name.to_string(),
                    size,
                });
            }
            Ok(())
        })?,
        Some((_, Kind::Single(_))) => entries.push(Entry {
            name: nom_decompresse(input)?,
            size: 0,
        }),
        None => return Err("Unrecognized archive format".to_string()),
    }
    Ok(entries)
}

/// Decompresses the whole archive without writing anything, so that damaged data,
/// a bad checksum or a wrong password is reported.
pub fn tester(input: &Path, password: Option<&str>) -> Result<(), String> {
    let password = password.filter(|p| !p.is_empty());
    let source = ouvrir_volumes(input)?;
    expect_archive(&source.path);
    parcourir_archive(&source.path, password, &mut |_, _| Ok(Box::new(io::sink())))
}

/// Extracts only the files named in `wanted`.
pub fn extraire_selection(
    input: &Path,
    destination: &Path,
    password: Option<&str>,
    wanted: &std::collections::HashSet<String>,
) -> Result<(), String> {
    let password = password.filter(|p| !p.is_empty());
    let done = if wanted.is_empty() {
        Err("Nothing selected".to_string())
    } else {
        ouvrir_volumes(input).and_then(|source| {
            expect_archive(&source.path);
            parcourir_archive(&source.path, password, &mut |name, is_dir| {
                if !is_dir && wanted.contains(name) {
                    vers_dossier(destination, name, false)
                } else {
                    Ok(Box::new(io::sink()))
                }
            })
        })
    };
    if let Err(e) = &done {
        crate::log_error(&format!("archive::extraire_selection | {input:?} | {e}"));
    }
    done
}

// ════════════════════════════════════════════════════════════════════════
//  PUBLIC API, same signatures as the previous module
// ════════════════════════════════════════════════════════════════════════
