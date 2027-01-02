use super::*;

/// Creates `output`, and removes it again if writing it fails.
pub(super) fn ecrire_archive(
    output: &Path,
    write: impl FnOnce(fs::File) -> Result<(), String>,
) -> Result<(), String> {
    let file = fs::File::create(output).map_err(|e| format!("Creation error: {}", e))?;
    write(file).inspect_err(|_| {
        let _ = fs::remove_file(output);
    })
}

/// Calls `add` for every file and folder below `current`, without following symbolic links.
pub(super) fn parcourir(
    base: &Path,
    current: &Path,
    exclude: &dyn Fn(&Path, &str) -> bool,
    add: &mut dyn FnMut(&Path, &str, bool) -> Result<(), String>,
) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| format!("Folder read error: {}", e))? {
        let entry = entry.map_err(|e| format!("Entry error: {}", e))?;
        let file_type = entry
            .file_type()
            .map_err(|e| format!("Entry error: {}", e))?;
        let path = entry.path();
        let relative = path.strip_prefix(base).unwrap_or(&path);
        let name = relative.to_string_lossy().replace('\\', "/");

        if exclude(&path, &name) {
            continue;
        }
        if file_type.is_symlink() {
            crate::log_warn(&format!("archive: symbolic link skipped | {path:?}"));
        } else if file_type.is_dir() {
            add(&path, &name, true)?;
            parcourir(base, &path, exclude, add)?;
        } else if file_type.is_file() {
            add(&path, &name, false)?;
        }
    }
    Ok(())
}

pub(super) fn ajouter_fichier_zip<W: Write + Seek>(
    zip_writer: &mut zip::ZipWriter<W>,
    path: &Path,
    name: &str,
    options: zip::write::FileOptions<'_, '_, ()>,
) -> Result<(), String> {
    let mut source = fs::File::open(path).map_err(|e| format!("Read error: {}", e))?;
    let size = source
        .metadata()
        .map_err(|e| format!("Read error: {}", e))?
        .len();
    // Zip64 is needed above 4 GiB; the margin covers data that grows when compressed.
    zip_writer
        .start_file(name, options.large_file(size >= 4_000_000_000))
        .map_err(|e| format!("Zip start_file error: {}", e))?;
    io::copy(&mut Counted::new(&mut source), zip_writer)
        .map_err(|e| format!("Zip write error: {}", e))?;
    Ok(())
}

/// Name each input gets at the root of an archive holding several of them.
pub(super) fn noms_racine(inputs: &[PathBuf]) -> Result<Vec<String>, String> {
    let names: Vec<String> = inputs.iter().map(|input| file_name_of(input)).collect();
    let mut seen = std::collections::HashSet::new();
    match names.iter().find(|name| !seen.insert(name.to_lowercase())) {
        Some(name) => Err(format!("Two items share the name {name}")),
        None => Ok(names),
    }
}

pub(super) fn compresser_zip(
    inputs: &[PathBuf],
    output: &Path,
    niveau: u32,
    password: Option<&str>,
    exclude: &dyn Fn(&Path, &str) -> bool,
) -> Result<(), String> {
    ecrire_archive(output, |file| {
        let mut zip_writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .compression_level(Some(niveau as i64));
        let options = match password {
            Some(password) => options.with_aes_encryption(zip::AesMode::Aes256, password),
            None => options,
        };

        for (input, root) in inputs.iter().zip(noms_racine(inputs)?) {
            // A lone folder is stored without its own name, several items keep theirs.
            let prefix = if inputs.len() > 1 && input.is_dir() {
                zip_writer
                    .add_directory(format!("{root}/"), options)
                    .map_err(|e| format!("Zip add_directory error: {}", e))?;
                format!("{root}/")
            } else {
                String::new()
            };
            if input.is_dir() {
                parcourir(input, input, exclude, &mut |path, name, is_dir| {
                    let name = format!("{prefix}{name}");
                    if is_dir {
                        zip_writer
                            .add_directory(format!("{}/", name), options)
                            .map_err(|e| format!("Zip add_directory error: {}", e))
                    } else {
                        ajouter_fichier_zip(&mut zip_writer, path, &name, options)
                    }
                })?;
            } else if !exclude(input, &root) {
                ajouter_fichier_zip(&mut zip_writer, input, &root, options)?;
            }
        }

        zip_writer
            .finish()
            .map_err(|e| format!("Zip finalization error: {}", e))?;
        Ok(())
    })
}

/// Path of an entry below `destination`, or `None` for names that would leave it.
pub(super) fn chemin_sur(destination: &Path, name: &str) -> Option<PathBuf> {
    let mut path = destination.to_path_buf();
    let mut parts = 0;
    for part in name.split(['/', '\\']) {
        match Path::new(part).components().next() {
            None | Some(std::path::Component::CurDir) => {}
            Some(std::path::Component::Normal(normal)) if normal == part => {
                path.push(part);
                parts += 1;
            }
            _ => return None,
        }
    }
    (parts > 0).then_some(path)
}

/// Gives the content of an entry of an archive to where it has to be written.
pub(super) type Sink<'a> = dyn FnMut(&str, bool) -> Result<Box<dyn Write>, String> + 'a;

/// Writes the entries chosen by `wanted` below `destination`.
pub(super) fn vers_dossier(
    destination: &Path,
    name: &str,
    is_dir: bool,
) -> Result<Box<dyn Write>, String> {
    let path =
        chemin_sur(destination, name).ok_or_else(|| format!("Unsafe name in archive: {name}"))?;
    let folder = if is_dir {
        Some(path.as_path())
    } else {
        path.parent()
    };
    if let Some(folder) = folder {
        fs::create_dir_all(folder).map_err(|e| format!("Folder creation error: {e}"))?;
    }
    if is_dir {
        return Ok(Box::new(io::sink()));
    }
    let file = fs::File::create(&path).map_err(|e| format!("Creation error: {e}"))?;
    Ok(Box::new(file))
}

pub(super) fn copier(source: &mut dyn Read, target: &mut dyn Write) -> Result<(), String> {
    io::copy(source, target)
        .and_then(|_| target.flush())
        .map_err(|e| format!("Decompression error: {e}"))
}

pub(super) fn ouvrir_zip(input: &Path) -> Result<zip::ZipArchive<Counted<fs::File>>, String> {
    let file = fs::File::open(input).map_err(|e| format!("Zip open error: {}", e))?;
    zip::ZipArchive::new(Counted::new(file)).map_err(|e| format!("Zip read error: {}", e))
}

/// Zstandard entries are read with ruzstd: the zip crate would need C code for them.
pub(super) const ZIP_ZSTD: [zip::CompressionMethod; 1] = [zip::CompressionMethod::ZSTD];

pub(super) fn copier_zip_zstd(
    archive: &mut zip::ZipArchive<Counted<fs::File>>,
    index: usize,
    target: &mut dyn Write,
) -> Result<(), String> {
    let entry = archive
        .by_index_raw(index)
        .map_err(|e| format!("Zip read error: {}", e))?;
    let expected = entry.crc32();
    let source = ZstdReader {
        source: Some(BufReader::new(entry)),
        frame: None,
    };
    let mut source = flate2::CrcReader::new(source);
    copier(&mut source, target)?;
    if source.crc().sum() == expected {
        Ok(())
    } else {
        Err("Checksum mismatch".to_string())
    }
}

/// Whether the zip crate can extract every entry by itself.
pub(super) fn zip_ordinaire(
    archive: &mut zip::ZipArchive<Counted<fs::File>>,
) -> Result<bool, String> {
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .map_err(|e| format!("Zip read error: {}", e))?;
        if entry.encrypted() || ZIP_ZSTD.contains(&entry.compression()) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn parcourir_zip(
    input: &Path,
    password: Option<&str>,
    sink: &mut Sink,
) -> Result<(), String> {
    let mut archive = ouvrir_zip(input)?;
    for index in 0..archive.len() {
        let (name, is_dir, encrypted, zstd) = {
            let entry = archive
                .by_index_raw(index)
                .map_err(|e| format!("Zip read error: {}", e))?;
            let name = entry.name().map_err(|e| format!("Zip name error: {}", e))?;
            (
                name.into_owned(),
                entry.is_dir(),
                entry.encrypted(),
                ZIP_ZSTD.contains(&entry.compression()),
            )
        };
        let mut target = sink(&name, is_dir)?;
        if is_dir {
            continue;
        }
        if zstd {
            if encrypted {
                return Err(format!("Encrypted zstd entry is not supported: {name}"));
            }
            copier_zip_zstd(&mut archive, index, &mut target)
                .map_err(|e| format!("Zip entry {name}: {e}"))?;
            continue;
        }
        let mut entry = match (encrypted, password) {
            (false, _) => archive.by_index(index),
            (true, Some(password)) => archive.by_index_decrypt(index, password.as_bytes()),
            (true, None) => return Err("Password required".to_string()),
        }
        .map_err(|e| format!("Zip entry {name}: {e}"))?;
        copier(&mut entry, &mut target)?;
    }
    Ok(())
}

pub(super) fn extraire_zip(
    input: &Path,
    destination: &Path,
    password: Option<&str>,
) -> Result<(), String> {
    let mut archive = ouvrir_zip(input)?;
    if zip_ordinaire(&mut archive)? {
        return archive
            .extract(destination)
            .map_err(|e| format!("Zip extraction error: {}", e));
    }
    parcourir_zip(input, password, &mut |name, is_dir| {
        vers_dossier(destination, name, is_dir)
    })
}

// ════════════════════════════════════════════════════════════════════════
//  7Z — via crate `sevenz-rust2`
// ════════════════════════════════════════════════════════════════════════

pub(super) fn ajouter_entree_7z<W: Write + Seek>(
    archive: &mut sevenz_rust2::ArchiveWriter<W>,
    path: &Path,
    name: &str,
    is_dir: bool,
) -> Result<(), String> {
    let entry = sevenz_rust2::ArchiveEntry::from_path(path, name.to_string());
    let source = if is_dir {
        None
    } else {
        let file = fs::File::open(path).map_err(|e| format!("Read error: {}", e))?;
        Some(Counted::new(file))
    };
    archive
        .push_archive_entry(entry, source)
        .map_err(|e| format!("7z compression error: {}", e))?;
    Ok(())
}

pub(super) fn compresser_7z(
    inputs: &[PathBuf],
    output: &Path,
    niveau: u32,
    password: Option<&str>,
) -> Result<(), String> {
    ecrire_archive(output, |file| {
        let mut archive = sevenz_rust2::ArchiveWriter::new(file)
            .map_err(|e| format!("7z creation error: {}", e))?;
        let mut methods = Vec::new();
        if let Some(password) = password {
            methods.push(
                sevenz_rust2::encoder_options::AesEncoderOptions::new(password.into()).into(),
            );
        }
        methods.push(sevenz_rust2::encoder_options::Lzma2Options::from_level(niveau.min(9)).into());
        archive.set_content_methods(methods);
        for (input, root) in inputs.iter().zip(noms_racine(inputs)?) {
            let prefix = if inputs.len() > 1 && input.is_dir() {
                ajouter_entree_7z(&mut archive, input, &root, true)?;
                format!("{root}/")
            } else {
                String::new()
            };
            if input.is_dir() {
                parcourir(input, input, &|_, _| false, &mut |path, name, is_dir| {
                    ajouter_entree_7z(&mut archive, path, &format!("{prefix}{name}"), is_dir)
                })?;
            } else {
                ajouter_entree_7z(&mut archive, input, &root, false)?;
            }
        }
        archive
            .finish()
            .map_err(|e| format!("7z finalization error: {}", e))?;
        Ok(())
    })
}

pub(super) fn extraire_7z(
    input: &Path,
    destination: &Path,
    password: Option<&str>,
) -> Result<(), String> {
    let file = fs::File::open(input).map_err(|e| format!("7z open error: {e}"))?;
    let password = password.unwrap_or("").into();
    sevenz_rust2::decompress_with_password(Counted::new(file), destination, password)
        .map_err(|e| format!("7z extraction error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  TAR, plain or compressed — via crate `tar`
// ════════════════════════════════════════════════════════════════════════

pub(super) fn ecrire_tar<W: Write>(inputs: &[PathBuf], writer: W) -> io::Result<()> {
    let mut archive = tar::Builder::new(writer);
    archive.follow_symlinks(false);
    let names = noms_racine(inputs).map_err(io::Error::other)?;
    for (input, name) in inputs.iter().zip(names) {
        if input.is_dir() {
            archive.append_dir_all(&name, input)?;
        } else {
            archive.append_file(&name, &mut fs::File::open(input)?)?;
        }
    }
    archive.into_inner()?.flush()
}

pub(super) fn compresser_tar(
    inputs: &[PathBuf],
    output: &Path,
    codec: Option<Codec>,
    niveau: u32,
) -> Result<(), String> {
    ecrire_archive(output, |target| {
        let Some(codec) = codec else {
            return ecrire_tar(inputs, Counted::new(target))
                .map_err(|e| format!("Tar error: {}", e));
        };
        let (reader, writer) = io::pipe().map_err(|e| format!("Pipe error: {}", e))?;
        let mut reader = Counted::new(reader);
        std::thread::scope(|scope| {
            let tar = scope.spawn(move || ecrire_tar(inputs, writer));
            let compressed = compress_stream(&mut reader, target, codec, niveau);
            drop(reader);
            compressed.map_err(|e| format!("Compression error: {}", e))?;
            tar.join()
                .map_err(|_| "Tar thread stopped unexpectedly".to_string())?
                .map_err(|e| format!("Tar error: {}", e))
        })
    })
}

/// Archives named `.tar` by earlier versions are gzip compressed.
pub(super) fn est_gzip(input: &Path) -> bool {
    let mut magic = [0u8; 2];
    fs::File::open(input)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && magic == [0x1f, 0x8b]
}

pub(super) fn extraire_tar(
    input: &Path,
    destination: &Path,
    codec: Option<Codec>,
) -> Result<(), String> {
    let codec = codec.or_else(|| est_gzip(input).then_some(Codec::Gz));
    let reader = match codec {
        Some(codec) => decompressor(input, codec),
        None => fs::File::open(input).map(|f| Box::new(Counted::new(f)) as Box<dyn Read>),
    }
    .map_err(|e| format!("Tar open error: {}", e))?;
    let size = fs::metadata(input).map_or(0, |m| m.len());
    let reader = Borne {
        source: reader,
        left: limite_extraction(size),
    };
    tar::Archive::new(reader)
        .unpack(destination)
        .map_err(|e| format!("Tar extraction error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  VOLUMES: name.zip.001, name.zip.002... as 7-Zip writes them
// ════════════════════════════════════════════════════════════════════════
