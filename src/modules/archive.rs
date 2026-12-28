use crate::modules::progress::{self, Counted};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const CONTAINER_FORMATS: [&str; 8] = [
    "zip", "7z", "tar", "tar.gz", "tar.bz2", "tar.xz", "tar.lz4", "tar.zst",
];
pub const SINGLE_FILE_FORMATS: [&str; 5] = ["gz", "bz2", "xz", "lz4", "zst"];

#[derive(Clone, Copy)]
enum Codec {
    Gz,
    Bz2,
    Xz,
    Lz4,
    Zst,
}

#[derive(Clone, Copy)]
enum Kind {
    Zip,
    SevenZ,
    Rar,
    Tar(Option<Codec>),
    Single(Codec),
}

const SUFFIXES: [(&str, Kind); 18] = [
    (".tar.gz", Kind::Tar(Some(Codec::Gz))),
    (".tar.bz2", Kind::Tar(Some(Codec::Bz2))),
    (".tar.xz", Kind::Tar(Some(Codec::Xz))),
    (".tar.lz4", Kind::Tar(Some(Codec::Lz4))),
    (".tar.zst", Kind::Tar(Some(Codec::Zst))),
    (".tgz", Kind::Tar(Some(Codec::Gz))),
    (".tbz2", Kind::Tar(Some(Codec::Bz2))),
    (".txz", Kind::Tar(Some(Codec::Xz))),
    (".tzst", Kind::Tar(Some(Codec::Zst))),
    (".tar", Kind::Tar(None)),
    (".gz", Kind::Single(Codec::Gz)),
    (".bz2", Kind::Single(Codec::Bz2)),
    (".xz", Kind::Single(Codec::Xz)),
    (".lz4", Kind::Single(Codec::Lz4)),
    (".zst", Kind::Single(Codec::Zst)),
    (".zip", Kind::Zip),
    (".7z", Kind::SevenZ),
    (".rar", Kind::Rar),
];

fn split_suffix(name: &str) -> Option<(&str, Kind)> {
    SUFFIXES.iter().find_map(|(suffix, kind)| {
        let start = name.len().checked_sub(suffix.len())?;
        name.get(start..)?
            .eq_ignore_ascii_case(suffix)
            .then(|| (&name[..start], *kind))
    })
}

fn kind_of_format(format: &str) -> Option<Kind> {
    split_suffix(&format!(".{format}")).map(|(_, kind)| kind)
}

pub fn is_single_file_format(format: &str) -> bool {
    matches!(kind_of_format(format), Some(Kind::Single(_)))
}

/// Creates an empty file or folder at `wanted`, or at `name_2`, `name_3`... if that
/// name is taken, so that nothing existing is overwritten. Returns the path created.
pub fn reserver(wanted: &Path, is_dir: bool) -> Result<PathBuf, String> {
    let name = file_name_of(wanted);
    // The number goes before the extensions: notes_2.txt.gz, photos_2.tar.gz
    let base = match split_suffix(&name) {
        _ if is_dir => name.as_str(),
        Some((base, Kind::Single(_))) => base.rsplit_once('.').map_or(base, |(stem, _)| stem),
        Some((base, _)) => base,
        None => name.as_str(),
    };
    let extensions = &name[base.len()..];
    for number in 1..10_000 {
        let candidate = match number {
            1 => wanted.to_path_buf(),
            _ => wanted.with_file_name(format!("{base}_{number}{extensions}")),
        };
        let created = if is_dir {
            fs::create_dir(&candidate)
        } else {
            fs::File::create_new(&candidate).map(drop)
        };
        match created {
            Ok(()) => return Ok(candidate),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("Could not create {}: {e}", candidate.display())),
        }
    }
    Err(format!("No free name for {}", wanted.display()))
}

/// Removes what `reserver` created if nothing was written to it.
pub fn liberer(path: &Path) {
    if path.is_dir() {
        // Only succeeds on an empty folder.
        let _ = fs::remove_dir(path);
    } else if fs::metadata(path).is_ok_and(|m| m.len() == 0) {
        let _ = fs::remove_file(path);
    }
}

/// Name of the folder an archive extracts to: `photos.tar` (from `photos.tar.gz`) gives `photos`.
pub fn folder_stem(stem: &str) -> &str {
    match split_suffix(stem) {
        // `photos.zip` is what is left of the first volume `photos.zip.001`.
        Some((base, Kind::Zip | Kind::SevenZ | Kind::Tar(_))) if !base.is_empty() => base,
        _ => stem,
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

// ════════════════════════════════════════════════════════════════════════
//  COMPRESSED STREAMS (gz, bz2, xz, lz4, zst), all in pure Rust
// ════════════════════════════════════════════════════════════════════════

fn compress_stream(
    source: &mut dyn Read,
    target: fs::File,
    codec: Codec,
    niveau: u32,
) -> io::Result<()> {
    match codec {
        Codec::Gz => {
            let mut encoder =
                flate2::write::GzEncoder::new(target, flate2::Compression::new(niveau.min(9)));
            io::copy(source, &mut encoder)?;
            encoder.finish()?;
        }
        Codec::Bz2 => {
            let mut encoder =
                bzip2::write::BzEncoder::new(target, bzip2::Compression::new(niveau.clamp(1, 9)));
            io::copy(source, &mut encoder)?;
            encoder.finish()?;
        }
        Codec::Xz => {
            let options = lzma_rust2::XzOptions::with_preset(niveau.min(9));
            let mut encoder = lzma_rust2::XzWriter::new(target, options)?;
            io::copy(source, &mut encoder)?;
            encoder.finish()?;
        }
        Codec::Lz4 if niveau > 6 => lz4_hc(source, target, niveau)?,
        Codec::Lz4 => {
            let mut encoder = lz4_flex::frame::FrameEncoder::new(target);
            io::copy(source, &mut encoder)?;
            encoder.finish().map_err(io::Error::other)?;
        }
        Codec::Zst => {
            let level = structured_zstd::encoding::CompressionLevel::from_level(zstd_level(niveau));
            let mut encoder = structured_zstd::encoding::StreamingEncoder::new(target, level);
            encoder
                .set_content_checksum(true)
                .map_err(io::Error::other)?;
            io::copy(source, &mut encoder)?;
            encoder.finish()?;
        }
    }
    Ok(())
}

/// The 1 to 9 slider spread over zstd levels, its default (6) on zstd's own default (3).
fn zstd_level(niveau: u32) -> i32 {
    match niveau {
        0 | 5 | 6 => 3,
        1 | 2 => 1,
        3 | 4 => 2,
        7 => 7,
        8 => 12,
        _ => 19,
    }
}

/// An lz4 frame of independent high compression blocks: `lz4_flex` only has the fast mode.
fn lz4_hc(source: &mut dyn Read, mut target: fs::File, niveau: u32) -> io::Result<()> {
    const BLOCK: u64 = 4 << 20;
    // Magic number, version 1 with independent blocks of 4 MB at most, header checksum.
    const HEADER: [u8; 7] = [0x04, 0x22, 0x4d, 0x18, 0x60, 0x70, 0x73];
    // Above 9 the time explodes for hardly any gain.
    let level = match niveau {
        7 => 4,
        8 => 6,
        _ => 9,
    };
    target.write_all(&HEADER)?;
    let mut chunk = Vec::new();
    loop {
        chunk.clear();
        (&mut *source).take(BLOCK).read_to_end(&mut chunk)?;
        if chunk.is_empty() {
            break;
        }
        let packed = lz4_hc::block::compress_hc_to_vec(&chunk, level);
        // The high bit marks a block stored as it is.
        let (block, flag) = if packed.len() < chunk.len() {
            (&packed, 0)
        } else {
            (&chunk, 0x8000_0000)
        };
        target.write_all(&(block.len() as u32 | flag).to_le_bytes())?;
        target.write_all(block)?;
    }
    target.write_all(&[0; 4])
}

type ZstdFrame<R> = ruzstd::decoding::StreamingDecoder<R, ruzstd::decoding::FrameDecoder>;

/// Reads every zstd frame of a file, one after the other.
struct ZstdReader<R: BufRead> {
    source: Option<R>,
    frame: Option<ZstdFrame<R>>,
}

impl<R: BufRead> Read for ZstdReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if let Some(frame) = &mut self.frame {
                let read = frame.read(buf)?;
                if read > 0 || buf.is_empty() {
                    return Ok(read);
                }
                self.source = self.frame.take().map(|f| f.into_inner());
            }
            let Some(mut source) = self.source.take() else {
                return Ok(0);
            };
            if source.fill_buf()?.is_empty() {
                return Ok(0);
            }
            self.frame = Some(ZstdFrame::new(source).map_err(io::Error::other)?);
        }
    }
}

/// Same as `ZstdReader` for lz4: the frame decoder stops at the end of each frame.
struct Lz4Reader<R: BufRead> {
    decoder: lz4_flex::frame::FrameDecoder<R>,
}

impl<R: BufRead> Read for Lz4Reader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let read = self.decoder.read(buf)?;
            if read > 0 || buf.is_empty() || self.decoder.get_mut().fill_buf()?.is_empty() {
                return Ok(read);
            }
        }
    }
}

fn decompressor(input: &Path, codec: Codec) -> io::Result<Box<dyn Read>> {
    let file = BufReader::new(Counted::new(fs::File::open(input)?));
    Ok(match codec {
        Codec::Gz => Box::new(flate2::bufread::MultiGzDecoder::new(file)),
        Codec::Bz2 => Box::new(bzip2::bufread::MultiBzDecoder::new(file)),
        Codec::Xz => Box::new(lzma_rust2::XzReader::new(file, true)),
        Codec::Lz4 => Box::new(Lz4Reader {
            decoder: lz4_flex::frame::FrameDecoder::new(file),
        }),
        Codec::Zst => Box::new(ZstdReader {
            source: Some(file),
            frame: None,
        }),
    })
}

fn compresser_fichier(
    input: &Path,
    output: &Path,
    codec: Codec,
    niveau: u32,
) -> Result<(), String> {
    let source = fs::File::open(input).map_err(|e| format!("Read error: {}", e))?;
    let mut source = Counted::new(source);
    ecrire_archive(output, |target| {
        compress_stream(&mut source, target, codec, niveau)
            .map_err(|e| format!("Compression error: {}", e))
    })
}

fn extraire_fichier(input: &Path, destination: &Path, codec: Codec) -> Result<(), String> {
    let name = file_name_of(input);
    let base = match split_suffix(&name) {
        Some((base, _)) if !base.is_empty() => base,
        _ => {
            return Err(format!(
                "No file name left after removing the extension: {name}"
            ));
        }
    };
    fs::create_dir_all(destination).map_err(|e| format!("Folder creation error: {}", e))?;
    let target = destination.join(base);
    let mut source = decompressor(input, codec).map_err(|e| format!("Open error: {}", e))?;
    let mut file = fs::File::create(&target).map_err(|e| format!("Creation error: {}", e))?;
    if let Err(e) = io::copy(&mut source, &mut file) {
        drop(file);
        let _ = fs::remove_file(&target);
        return Err(format!("Decompression error: {}", e));
    }
    Ok(())
}

// ════════════════════════════════════════════════════════════════════════
//  ZIP — via crate `zip`
// ════════════════════════════════════════════════════════════════════════

/// Creates `output`, and removes it again if writing it fails.
fn ecrire_archive(
    output: &Path,
    write: impl FnOnce(fs::File) -> Result<(), String>,
) -> Result<(), String> {
    let file = fs::File::create(output).map_err(|e| format!("Creation error: {}", e))?;
    write(file).inspect_err(|_| {
        let _ = fs::remove_file(output);
    })
}

/// Calls `add` for every file and folder below `current`, without following symbolic links.
fn parcourir(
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

fn ajouter_fichier_zip<W: Write + Seek>(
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
fn noms_racine(inputs: &[PathBuf]) -> Result<Vec<String>, String> {
    let names: Vec<String> = inputs.iter().map(|input| file_name_of(input)).collect();
    let mut seen = std::collections::HashSet::new();
    match names.iter().find(|name| !seen.insert(name.to_lowercase())) {
        Some(name) => Err(format!("Two items share the name {name}")),
        None => Ok(names),
    }
}

fn compresser_zip(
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
fn chemin_sur(destination: &Path, name: &str) -> Option<PathBuf> {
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
type Sink<'a> = dyn FnMut(&str, bool) -> Result<Box<dyn Write>, String> + 'a;

/// Writes the entries chosen by `wanted` below `destination`.
fn vers_dossier(destination: &Path, name: &str, is_dir: bool) -> Result<Box<dyn Write>, String> {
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

fn copier(source: &mut dyn Read, target: &mut dyn Write) -> Result<(), String> {
    io::copy(source, target)
        .and_then(|_| target.flush())
        .map_err(|e| format!("Decompression error: {e}"))
}

fn ouvrir_zip(input: &Path) -> Result<zip::ZipArchive<Counted<fs::File>>, String> {
    let file = fs::File::open(input).map_err(|e| format!("Zip open error: {}", e))?;
    zip::ZipArchive::new(Counted::new(file)).map_err(|e| format!("Zip read error: {}", e))
}

/// Zstandard entries are read with ruzstd: the zip crate would need C code for them.
const ZIP_ZSTD: [zip::CompressionMethod; 1] = [zip::CompressionMethod::ZSTD];

fn copier_zip_zstd(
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
fn zip_ordinaire(archive: &mut zip::ZipArchive<Counted<fs::File>>) -> Result<bool, String> {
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

fn parcourir_zip(input: &Path, password: Option<&str>, sink: &mut Sink) -> Result<(), String> {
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

fn extraire_zip(input: &Path, destination: &Path, password: Option<&str>) -> Result<(), String> {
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

fn ajouter_entree_7z<W: Write + Seek>(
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

fn compresser_7z(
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

fn extraire_7z(input: &Path, destination: &Path, password: Option<&str>) -> Result<(), String> {
    let file = fs::File::open(input).map_err(|e| format!("7z open error: {e}"))?;
    let password = password.unwrap_or("").into();
    sevenz_rust2::decompress_with_password(Counted::new(file), destination, password)
        .map_err(|e| format!("7z extraction error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  TAR, plain or compressed — via crate `tar`
// ════════════════════════════════════════════════════════════════════════

fn ecrire_tar<W: Write>(inputs: &[PathBuf], writer: W) -> io::Result<()> {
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

fn compresser_tar(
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
fn est_gzip(input: &Path) -> bool {
    let mut magic = [0u8; 2];
    fs::File::open(input)
        .and_then(|mut f| f.read_exact(&mut magic))
        .is_ok()
        && magic == [0x1f, 0x8b]
}

fn extraire_tar(input: &Path, destination: &Path, codec: Option<Codec>) -> Result<(), String> {
    let codec = codec.or_else(|| est_gzip(input).then_some(Codec::Gz));
    let reader = match codec {
        Some(codec) => decompressor(input, codec),
        None => fs::File::open(input).map(|f| Box::new(Counted::new(f)) as Box<dyn Read>),
    }
    .map_err(|e| format!("Tar open error: {}", e))?;
    tar::Archive::new(reader)
        .unpack(destination)
        .map_err(|e| format!("Tar extraction error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  VOLUMES: name.zip.001, name.zip.002... as 7-Zip writes them
// ════════════════════════════════════════════════════════════════════════

fn volume(base: &Path, number: u32) -> PathBuf {
    let mut name = base.as_os_str().to_owned();
    name.push(format!(".{number:03}"));
    PathBuf::from(name)
}

/// `path` itself, or `name_2`, `name_3`... if volumes already exist under that name.
fn base_de_volumes(path: &Path) -> Result<PathBuf, String> {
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
struct Source {
    path: PathBuf,
    temporary: Option<PathBuf>,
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

fn dossier_temporaire(purpose: &str) -> Result<PathBuf, String> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "oxytools_archive_{purpose}_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&folder).map_err(|e| format!("Folder creation error: {e}"))?;
    Ok(folder)
}

fn ouvrir_volumes(input: &Path) -> Result<Source, String> {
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

pub struct Entry {
    pub name: String,
    pub size: u64,
}

fn ouvrir_7z(
    input: &Path,
    password: Option<&str>,
) -> Result<sevenz_rust2::ArchiveReader<Counted<fs::File>>, String> {
    let file = fs::File::open(input).map_err(|e| format!("7z open error: {e}"))?;
    sevenz_rust2::ArchiveReader::new(Counted::new(file), password.unwrap_or("").into())
        .map_err(|e| format!("7z read error: {e}"))
}

fn parcourir_7z(input: &Path, password: Option<&str>, sink: &mut Sink) -> Result<(), String> {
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

fn lecteur_tar(input: &Path, codec: Option<Codec>) -> Result<Box<dyn Read>, String> {
    let codec = codec.or_else(|| est_gzip(input).then_some(Codec::Gz));
    match codec {
        Some(codec) => decompressor(input, codec),
        None => fs::File::open(input).map(|f| Box::new(Counted::new(f)) as Box<dyn Read>),
    }
    .map_err(|e| format!("Tar open error: {e}"))
}

type TarVisit<'a> = dyn FnMut(&str, bool, u64, &mut dyn Read) -> Result<(), String> + 'a;

/// Calls `visit` for every file and folder of a tar archive, links left out.
fn entrees_tar(input: &Path, codec: Option<Codec>, visit: &mut TarVisit) -> Result<(), String> {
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

fn nom_decompresse(input: &Path) -> Result<String, String> {
    let name = file_name_of(input);
    match split_suffix(&name) {
        Some((base, _)) if !base.is_empty() => Ok(base.to_string()),
        _ => Err(format!(
            "No file name left after removing the extension: {name}"
        )),
    }
}

fn ouvrir_rar(input: &Path, password: Option<&str>) -> Result<rars::Archive, String> {
    let options = password.map_or_else(rars::ArchiveReadOptions::new, |p| {
        rars::ArchiveReadOptions::with_password(p.as_bytes())
    });
    rars::ArchiveReader::read_path_with_options(input, options)
        .map_err(|e| format!("RAR read error: {e}"))
}

/// The archive and, for a split RAR, the volumes that follow it.
fn volumes_rar(input: &Path, password: Option<&str>) -> Result<Vec<rars::Archive>, String> {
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

fn parcourir_rar(input: &Path, password: Option<&str>, sink: &mut Sink) -> Result<(), String> {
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
fn parcourir_archive(input: &Path, password: Option<&str>, sink: &mut Sink) -> Result<(), String> {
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
) -> bool {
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
    done.is_ok()
}

// ════════════════════════════════════════════════════════════════════════
//  PUBLIC API, same signatures as the previous module
// ════════════════════════════════════════════════════════════════════════

/// Compression: creates an archive (7z, zip, tar)
pub fn compresser(input: &Path, output: &Path, format_archive: &str, niveau: u32) -> bool {
    compresser_ensemble(&[input.to_path_buf()], output, format_archive, niveau, None)
}

/// Compression of one or several files and folders into a single archive.
pub fn compresser_ensemble(
    inputs: &[PathBuf],
    output: &Path,
    format_archive: &str,
    niveau: u32,
    password: Option<&str>,
) -> bool {
    let password = password.filter(|p| !p.is_empty());
    let Some(input) = inputs.first().map(PathBuf::as_path) else {
        return false;
    };
    crate::log_info(&format!(
        "archive::compresser | format={} | level={} | {:?} -> {} | items={}",
        format_archive,
        niveau,
        input,
        output.display(),
        inputs.len()
    ));
    if input.is_dir() {
        // Count the files to anticipate the duration
        let nb = std::fs::read_dir(input).map(|d| d.count()).unwrap_or(0);
        crate::log_info(&format!(
            "archive::compresser | folder with ~{} entries",
            nb
        ));
    } else {
        let taille = std::fs::metadata(input).map(|m| m.len()).unwrap_or(0);
        crate::log_info(&format!(
            "archive::compresser | file size={} bytes ({:.1} MB)",
            taille,
            taille as f64 / 1_048_576.0
        ));
    }
    progress::expect(inputs.iter().map(|i| progress::size_of(i)).sum());
    let result = match kind_of_format(&format_archive.to_lowercase()) {
        _ if inputs.iter().any(|i| i.is_dir() && output.starts_with(i)) => {
            Err("The archive cannot be created inside a folder it contains".to_string())
        }
        Some(Kind::Zip) => compresser_zip(inputs, output, niveau, password, &|_, _| false),
        Some(Kind::SevenZ) => compresser_7z(inputs, output, niveau, password),
        Some(Kind::Rar) => Err("RAR archives can only be read".to_string()),
        Some(Kind::Tar(codec)) => compresser_tar(inputs, output, codec, niveau),
        Some(Kind::Single(_)) if inputs.len() > 1 => Err(format!(
            "{format_archive} only holds one file: use tar.{format_archive} for several"
        )),
        Some(Kind::Single(_)) if input.is_dir() => Err(format!(
            "{} only holds one file: use tar.{} for a folder",
            format_archive, format_archive
        )),
        Some(Kind::Single(codec)) => compresser_fichier(input, output, codec, niveau),
        None => Err(format!("Unsupported archive format: {}", format_archive)),
    };
    match &result {
        Ok(()) => crate::log_info(&format!("archive::compresser OK | {}", output.display())),
        Err(e) => crate::log_error(&format!(
            "archive::compresser FAILED | format={} | {:?} | reason={}",
            format_archive, input, e
        )),
    }
    result.is_ok()
}

/// The bytes of the archive are what gets counted, except for RAR.
fn expect_archive(input: &Path) {
    if !matches!(split_suffix(&file_name_of(input)), Some((_, Kind::Rar))) {
        progress::expect(progress::size_of(input));
    }
}

/// Extraction: decompresses an archive
pub fn extraire(input: &Path, destination: &Path) -> bool {
    extraire_avec(input, destination, None)
}

pub fn extraire_avec(input: &Path, destination: &Path, password: Option<&str>) -> bool {
    let source = match ouvrir_volumes(input) {
        Ok(source) => source,
        Err(e) => {
            crate::log_error(&format!("archive::extraire FAILED | {input:?} | {e}"));
            return false;
        }
    };
    let input = source.path.as_path();
    let password = password.filter(|p| !p.is_empty());
    expect_archive(input);
    let ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let taille = std::fs::metadata(input).map(|m| m.len()).unwrap_or(0);
    crate::log_info(&format!(
        "archive::extraire | ext={} | size={:.1} MB || {:?} -> {}",
        ext,
        taille as f64 / 1_048_576.0,
        input,
        destination.display()
    ));

    let result = match split_suffix(&file_name_of(input)) {
        Some((_, Kind::Zip)) => extraire_zip(input, destination, password),
        Some((_, Kind::SevenZ)) => extraire_7z(input, destination, password),
        Some((_, Kind::Rar)) => parcourir_rar(input, password, &mut |name, is_dir| {
            vers_dossier(destination, name, is_dir)
        }),
        Some((_, Kind::Tar(codec))) => extraire_tar(input, destination, codec),
        Some((_, Kind::Single(codec))) => extraire_fichier(input, destination, codec),
        None => Err(format!("Unrecognized archive format: .{}", ext)),
    };
    if let Err(e) = &result {
        crate::log_error(&format!(
            "archive::extraire FAILED | ext={} | {:?} | reason={}",
            ext, input, e
        ));
    } else {
        crate::log_info(&format!("archive::extraire OK | {:?}", input));
    }
    result.is_ok()
}

// ════════════════════════════════════════════════════════════════════════
//  MODIFY: a new archive with entries removed or added
// ════════════════════════════════════════════════════════════════════════

/// Extension a modified copy of `input` gets, when its format can be written.
pub fn format_modifiable(input: &Path) -> Option<String> {
    let mut name = file_name_of(input);
    if let Some(joined) = name.strip_suffix(".001") {
        name = joined.to_string();
    }
    let (stem, kind) = split_suffix(&name)?;
    match kind {
        Kind::Rar | Kind::Single(_) => None,
        _ => Some(name[stem.len() + 1..].to_string()),
    }
}

/// Copies a file, or a folder and all it holds, to `target`.
fn ajouter_au_dossier(source: &Path, target: &Path) -> Result<(), String> {
    let copy = |from: &Path, to: &Path| {
        let mut from = Counted::new(fs::File::open(from)?);
        io::copy(&mut from, &mut fs::File::create(to)?).map(drop)
    };
    let error = |e: io::Error| format!("Could not add {}: {e}", source.display());
    if !source.is_dir() {
        return copy(source, target).map_err(error);
    }
    fs::create_dir_all(target).map_err(error)?;
    parcourir(source, source, &|_, _| false, &mut |path, name, is_dir| {
        let target = target.join(name);
        if is_dir {
            fs::create_dir_all(target).map_err(error)
        } else {
            copy(path, &target).map_err(error)
        }
    })
}

/// Writes to `output` the content of `input` without the `removed` entries, plus
/// the `added` files and folders at its root, replacing those of the same name.
/// The original archive is left as it is.
pub fn modifier(
    input: &Path,
    output: &Path,
    removed: &std::collections::HashSet<String>,
    added: &[PathBuf],
    niveau: u32,
    password: Option<&str>,
) -> Result<(), String> {
    let Some(format) = format_modifiable(input) else {
        return Err("This archive format cannot be modified".to_string());
    };
    let work = dossier_temporaire("modify")?;
    let done = (|| {
        let content = work.join("content");
        fs::create_dir(&content).map_err(|e| format!("Folder creation error: {e}"))?;
        if !extraire_avec(input, &content, password) {
            return Err("The archive could not be extracted".to_string());
        }
        for name in removed {
            let path =
                chemin_sur(&content, name).ok_or_else(|| format!("Unsafe entry name: {name}"))?;
            fs::remove_file(&path).map_err(|e| format!("Could not remove {name}: {e}"))?;
            // Folders left empty by the removal go too: `remove_dir` keeps the others.
            for folder in path.ancestors().skip(1).take_while(|f| *f != content) {
                if fs::remove_dir(folder).is_err() {
                    break;
                }
            }
        }
        progress::expect(added.iter().map(|path| progress::size_of(path)).sum());
        for path in added {
            ajouter_au_dossier(path, &content.join(file_name_of(path)))?;
        }
        let mut children = Vec::new();
        for entry in fs::read_dir(&content).map_err(|e| format!("Folder read error: {e}"))? {
            children.push(entry.map_err(|e| format!("Entry error: {e}"))?.path());
        }
        if children.is_empty() {
            return Err("The archive would be empty".to_string());
        }
        children.sort();
        // Zip and 7z store a lone folder without its name, tar keeps every name.
        if !matches!(kind_of_format(&format), Some(Kind::Tar(_))) {
            children = vec![content];
        }
        if compresser_ensemble(&children, output, &format, niveau, password) {
            Ok(())
        } else {
            Err("The new archive could not be written".to_string())
        }
    })();
    if let Err(e) = fs::remove_dir_all(&work) {
        crate::log_warn(&format!("archive::modifier cleanup | {work:?}: {e}"));
    }
    done
}

// ════════════════════════════════════════════════════════════════════════
//  ZIP with exclusions (for backup)
// ════════════════════════════════════════════════════════════════════════

fn doit_exclure(relative: &str, exclusions: &[&str]) -> bool {
    let normalized = relative.replace('\\', "/");
    for excl in exclusions {
        let pat = excl.trim_start_matches('/').trim_end_matches('/');
        // Match a full path segment
        if normalized == pat
            || normalized.starts_with(&format!("{}/", pat))
            || normalized.contains(&format!("/{}/", pat))
            || normalized.ends_with(&format!("/{}", pat))
        {
            return true;
        }
    }
    false
}

// ════════════════════════════════════════════════════════════════════════
//  BACKUP — dated archive with exclusions (replaces oxyz.ps1)
// ════════════════════════════════════════════════════════════════════════

/// Creates a dated zip (Backup_YYYYMMDD_HHMMSS.zip) of the source folder in dest_dir.
/// Excludes .git, .github, target by default.
/// Returns the path of the created zip or an error.
pub fn backup_zip(source: &Path, dest_dir: &Path, exclusions: &[&str]) -> Result<String, String> {
    if !source.exists() {
        return Err(format!("Source not found: {}", source.display()));
    }

    if !dest_dir.exists() {
        fs::create_dir_all(dest_dir)
            .map_err(|e| format!("Could not create {}: {}", dest_dir.display(), e))?;
    }

    let now = jiff::ZonedDateTime::now()
        .strftime("%Y%m%d_%H%M%S")
        .to_string();
    let zip_path = reserver(&dest_dir.join(format!("Backup_{}.zip", now)), false)?;
    let zip_str = zip_path.to_string_lossy().to_string();

    crate::log_info(&format!(
        "archive::backup_zip | {:?} -> {} | exclusions={:?}",
        source, zip_str, exclusions
    ));

    // The backup never includes itself nor the earlier backups stored in the source.
    let root = fs::canonicalize(source).map_err(|e| format!("Source error: {}", e))?;
    let backups = fs::canonicalize(dest_dir).map_err(|e| format!("Destination error: {}", e))?;
    let exclude = |path: &Path, name: &str| {
        let is_backup = || {
            let file = file_name_of(path);
            file.starts_with("Backup_") && file.ends_with(".zip")
        };
        doit_exclure(name, exclusions)
            || (backups == root && path.parent() == Some(root.as_path()) && is_backup())
            || (backups != root && path == backups)
    };
    if let Err(e) = compresser_zip(std::slice::from_ref(&root), &zip_path, 9, None, &exclude) {
        liberer(&zip_path);
        return Err(e);
    }

    let taille = fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);
    crate::log_info(&format!(
        "archive::backup_zip OK | {} | {:.1} MB",
        zip_str,
        taille as f64 / 1_048_576.0
    ));

    Ok(zip_str)
}

// ════════════════════════════════════════════════════════════════════════
//  MULTI — compresses each subfolder into an archive (replaces oxyzm.ps1)
// ════════════════════════════════════════════════════════════════════════

/// For each direct subfolder of `parent`, creates an archive in the given format
/// in the same parent directory. Returns (successes, errors).
pub fn compresser_multi(parent: &Path, format_archive: &str, niveau: u32) -> (usize, Vec<String>) {
    let mut ok = 0usize;
    let mut erreurs: Vec<String> = Vec::new();

    crate::log_info(&format!(
        "archive::compresser_multi | {:?} | format={} | level={}",
        parent, format_archive, niveau
    ));

    let entries = match fs::read_dir(parent) {
        Ok(e) => e,
        Err(e) => {
            erreurs.push(format!("Could not read {}: {}", parent.display(), e));
            return (ok, erreurs);
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                erreurs.push(format!("Entry error: {}", e));
                continue;
            }
        };
        let path = entry.path();
        if progress::cancelled() {
            break;
        }
        if !path.is_dir() {
            continue;
        }

        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let output = match reserver(&parent.join(format!("{}.{}", name, format_archive)), false) {
            Ok(output) => output,
            Err(e) => {
                erreurs.push(format!("{name} → {e}"));
                continue;
            }
        };

        crate::log_info(&format!(
            "archive::compresser_multi | {} -> {}",
            name,
            output.display()
        ));

        if compresser(&path, &output, format_archive, niveau) {
            ok += 1;
        } else {
            liberer(&output);
            erreurs.push(format!("{} → compression failed", name));
        }
    }

    crate::log_info(&format!(
        "archive::compresser_multi DONE | ok={} err={}",
        ok,
        erreurs.len()
    ));

    (ok, erreurs)
}

/// Conversion: changes the format through a temporary folder
pub fn convertir(input: &Path, output: &Path, format_cible: &str) -> bool {
    convertir_avec(input, output, format_cible, None)
}

/// A protected archive stays protected when the new format allows it.
pub fn convertir_avec(
    input: &Path,
    output: &Path,
    format_cible: &str,
    password: Option<&str>,
) -> bool {
    // One folder per conversion: several run in parallel.
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let work_dir = std::env::temp_dir().join(format!(
        "oxytools_archive_conv_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    // The tar format keeps this folder name as its root.
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let content_dir = work_dir.join(folder_stem(&stem));

    // 1. Extract, 2. Recompress
    let success = extraire_avec(input, &content_dir, password)
        && compresser_ensemble(
            std::slice::from_ref(&content_dir),
            output,
            format_cible,
            6,
            password,
        );
    // 3. Clean up
    if work_dir.exists()
        && let Err(e) = fs::remove_dir_all(&work_dir)
    {
        crate::log_warn(&format!("archive::convertir cleanup | {work_dir:?}: {e}"));
    }
    success
}

#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;
