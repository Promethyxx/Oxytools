use std::fs;
use std::io::{self, BufRead, BufReader, Read, Seek, Write};
use std::path::Path;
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
    Tar(Option<Codec>),
    Single(Codec),
}

const SUFFIXES: [(&str, Kind); 17] = [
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

/// Name of the folder an archive extracts to: `photos.tar` (from `photos.tar.gz`) gives `photos`.
pub fn folder_stem(stem: &str) -> &str {
    match split_suffix(stem) {
        Some((base, Kind::Tar(None))) if !base.is_empty() => base,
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

/// ruzstd panics on I/O errors: they are kept aside and reported after it returns.
struct Guarded<'a, T> {
    inner: T,
    error: &'a mut Option<io::Error>,
}

impl<T: Read> Read for Guarded<'_, T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.error.is_some() {
            return Ok(0);
        }
        match self.inner.read(buf) {
            Err(e) if e.kind() != io::ErrorKind::Interrupted => {
                *self.error = Some(e);
                Ok(0)
            }
            other => other,
        }
    }
}

impl<T: Write> Write for Guarded<'_, T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.error.is_none()
            && let Err(e) = self.inner.write_all(buf)
        {
            *self.error = Some(e);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.error.is_none()
            && let Err(e) = self.inner.flush()
        {
            *self.error = Some(e);
        }
        Ok(())
    }
}

fn compress_stream(
    source: &mut dyn Read,
    mut target: fs::File,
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
        Codec::Lz4 => {
            let mut encoder = lz4_flex::frame::FrameEncoder::new(target);
            io::copy(source, &mut encoder)?;
            encoder.finish().map_err(io::Error::other)?;
        }
        Codec::Zst => {
            let mut read_error = None;
            let mut write_error = None;
            ruzstd::encoding::compress(
                Guarded {
                    inner: source,
                    error: &mut read_error,
                },
                Guarded {
                    inner: &mut target,
                    error: &mut write_error,
                },
                ruzstd::encoding::CompressionLevel::Fastest,
            );
            if let Some(e) = read_error.or(write_error) {
                return Err(e);
            }
        }
    }
    Ok(())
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
    let file = BufReader::new(fs::File::open(input)?);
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
    let mut source = fs::File::open(input).map_err(|e| format!("Read error: {}", e))?;
    let target = fs::File::create(output).map_err(|e| format!("Creation error: {}", e))?;
    compress_stream(&mut source, target, codec, niveau)
        .map_err(|e| format!("Compression error: {}", e))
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

fn compresser_zip(input: &Path, output: &Path, niveau: u32) -> Result<(), String> {
    let file = fs::File::create(output).map_err(|e| format!("Zip creation error: {}", e))?;
    let mut zip_writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(niveau as i64));

    if input.is_dir() {
        ajouter_dossier_zip(&mut zip_writer, input, input, options)?;
    } else {
        let name = input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        zip_writer
            .start_file(&name, options)
            .map_err(|e| format!("Zip start_file error: {}", e))?;
        let data = fs::read(input).map_err(|e| format!("Read error: {}", e))?;
        zip_writer
            .write_all(&data)
            .map_err(|e| format!("Zip write error: {}", e))?;
    }

    zip_writer
        .finish()
        .map_err(|e| format!("Zip finalization error: {}", e))?;
    Ok(())
}

fn ajouter_dossier_zip<W: Write + Seek>(
    zip_writer: &mut zip::ZipWriter<W>,
    base: &Path,
    current: &Path,
    options: zip::write::SimpleFileOptions,
) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| format!("Folder read error: {}", e))? {
        let entry = entry.map_err(|e| format!("Entry error: {}", e))?;
        let path = entry.path();
        let relative = path.strip_prefix(base).unwrap_or(&path);
        let name = relative.to_string_lossy().replace('\\', "/");

        if path.is_dir() {
            zip_writer
                .add_directory(format!("{}/", name), options)
                .map_err(|e| format!("Zip add_directory error: {}", e))?;
            ajouter_dossier_zip(zip_writer, base, &path, options)?;
        } else {
            zip_writer
                .start_file(&name, options)
                .map_err(|e| format!("Zip start_file error: {}", e))?;
            let data = fs::read(&path).map_err(|e| format!("Read error: {}", e))?;
            zip_writer
                .write_all(&data)
                .map_err(|e| format!("Write error: {}", e))?;
        }
    }
    Ok(())
}

fn extraire_zip(input: &Path, destination: &Path) -> Result<(), String> {
    let file = fs::File::open(input).map_err(|e| format!("Zip open error: {}", e))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Zip read error: {}", e))?;
    archive
        .extract(destination)
        .map_err(|e| format!("Zip extraction error: {}", e))?;
    Ok(())
}

// ════════════════════════════════════════════════════════════════════════
//  7Z — via crate `sevenz-rust2`
// ════════════════════════════════════════════════════════════════════════

fn compresser_7z(input: &Path, output: &Path, _niveau: u32) -> Result<(), String> {
    sevenz_rust2::compress_to_path(input, output)
        .map_err(|e| format!("7z compression error: {}", e))
}

fn extraire_7z(input: &Path, destination: &Path) -> Result<(), String> {
    sevenz_rust2::decompress_file(input, destination)
        .map_err(|e| format!("7z extraction error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  TAR, plain or compressed — via crate `tar`
// ════════════════════════════════════════════════════════════════════════

fn ecrire_tar<W: Write>(input: &Path, writer: W) -> io::Result<()> {
    let mut archive = tar::Builder::new(writer);
    let name = file_name_of(input);
    if input.is_dir() {
        archive.append_dir_all(&name, input)?;
    } else {
        archive.append_path_with_name(input, &name)?;
    }
    archive.into_inner()?.flush()
}

fn compresser_tar(
    input: &Path,
    output: &Path,
    codec: Option<Codec>,
    niveau: u32,
) -> Result<(), String> {
    let target = fs::File::create(output).map_err(|e| format!("Tar creation error: {}", e))?;
    let Some(codec) = codec else {
        return ecrire_tar(input, target).map_err(|e| format!("Tar error: {}", e));
    };
    let (mut reader, writer) = io::pipe().map_err(|e| format!("Pipe error: {}", e))?;
    std::thread::scope(|scope| {
        let tar = scope.spawn(move || ecrire_tar(input, writer));
        let compressed = compress_stream(&mut reader, target, codec, niveau);
        drop(reader);
        compressed.map_err(|e| format!("Compression error: {}", e))?;
        tar.join()
            .map_err(|_| "Tar thread stopped unexpectedly".to_string())?
            .map_err(|e| format!("Tar error: {}", e))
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
        None => fs::File::open(input).map(|f| Box::new(f) as Box<dyn Read>),
    }
    .map_err(|e| format!("Tar open error: {}", e))?;
    tar::Archive::new(reader)
        .unpack(destination)
        .map_err(|e| format!("Tar extraction error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  PUBLIC API, same signatures as the previous module
// ════════════════════════════════════════════════════════════════════════

/// Compression: creates an archive (7z, zip, tar)
pub fn compresser(input: &Path, output: &Path, format_archive: &str, niveau: u32) -> bool {
    crate::log_info(&format!(
        "archive::compresser | format={} | level={} | {:?} -> {} | is_dir={}",
        format_archive,
        niveau,
        input,
        output.display(),
        input.is_dir()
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
    let result = match kind_of_format(&format_archive.to_lowercase()) {
        Some(Kind::Zip) => compresser_zip(input, output, niveau),
        Some(Kind::SevenZ) => compresser_7z(input, output, niveau),
        Some(Kind::Tar(codec)) => compresser_tar(input, output, codec, niveau),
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

/// Extraction: decompresses an archive
pub fn extraire(input: &Path, destination: &Path) -> bool {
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
        Some((_, Kind::Zip)) => extraire_zip(input, destination),
        Some((_, Kind::SevenZ)) => extraire_7z(input, destination),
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

fn compresser_zip_exclusions(
    input: &Path,
    output: &Path,
    niveau: u32,
    exclusions: &[&str],
) -> Result<(), String> {
    let file = fs::File::create(output).map_err(|e| format!("Zip creation error: {}", e))?;
    let mut zip_writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(niveau as i64));

    if input.is_dir() {
        ajouter_dossier_zip_exclusions(&mut zip_writer, input, input, options, exclusions)?;
    } else {
        let name = input
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if !doit_exclure(&name, exclusions) {
            zip_writer
                .start_file(&name, options)
                .map_err(|e| format!("Zip start_file error: {}", e))?;
            let data = fs::read(input).map_err(|e| format!("Read error: {}", e))?;
            zip_writer
                .write_all(&data)
                .map_err(|e| format!("Zip write error: {}", e))?;
        }
    }

    zip_writer
        .finish()
        .map_err(|e| format!("Zip finalization error: {}", e))?;
    Ok(())
}

fn ajouter_dossier_zip_exclusions<W: Write + Seek>(
    zip_writer: &mut zip::ZipWriter<W>,
    base: &Path,
    current: &Path,
    options: zip::write::SimpleFileOptions,
    exclusions: &[&str],
) -> Result<(), String> {
    for entry in fs::read_dir(current).map_err(|e| format!("Folder read error: {}", e))? {
        let entry = entry.map_err(|e| format!("Entry error: {}", e))?;
        let path = entry.path();
        let relative = path.strip_prefix(base).unwrap_or(&path);
        let name = relative.to_string_lossy().replace('\\', "/");

        if doit_exclure(&name, exclusions) {
            continue;
        }

        if path.is_dir() {
            zip_writer
                .add_directory(format!("{}/", name), options)
                .map_err(|e| format!("Zip add_directory error: {}", e))?;
            ajouter_dossier_zip_exclusions(zip_writer, base, &path, options, exclusions)?;
        } else {
            zip_writer
                .start_file(&name, options)
                .map_err(|e| format!("Zip start_file error: {}", e))?;
            let data = fs::read(&path).map_err(|e| format!("Read error: {}", e))?;
            zip_writer
                .write_all(&data)
                .map_err(|e| format!("Write error: {}", e))?;
        }
    }
    Ok(())
}

// ════════════════════════════════════════════════════════════════════════
//  BACKUP — dated archive with exclusions (replaces oxyz.ps1)
// ════════════════════════════════════════════════════════════════════════

/// Creates a dated zip (Backup_YYYYMMDD.zip) of the source folder in dest_dir.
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

    let today = jiff::ZonedDateTime::now().strftime("%Y%m%d").to_string();
    let zip_path = dest_dir.join(format!("Backup_{}.zip", today));
    let zip_str = zip_path.to_string_lossy().to_string();

    crate::log_info(&format!(
        "archive::backup_zip | {:?} -> {} | exclusions={:?}",
        source, zip_str, exclusions
    ));

    compresser_zip_exclusions(source, &zip_path, 9, exclusions)?;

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
        if !path.is_dir() {
            continue;
        }

        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let output = parent.join(format!("{}.{}", name, format_archive));

        crate::log_info(&format!(
            "archive::compresser_multi | {} -> {}",
            name,
            output.display()
        ));

        if compresser(&path, &output, format_archive, niveau) {
            ok += 1;
        } else {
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
    let success =
        extraire(input, &content_dir) && compresser(&content_dir, output, format_cible, 6);
    // 3. Clean up
    if work_dir.exists()
        && let Err(e) = fs::remove_dir_all(&work_dir)
    {
        crate::log_warn(&format!("archive::convertir cleanup | {work_dir:?}: {e}"));
    }
    success
}
