use crate::modules::progress::{self, Counted};
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[path = "archive_streams.rs"]
mod streams;
use streams::*;
#[path = "archive_formats.rs"]
mod formats;
use formats::*;
#[path = "archive_volumes.rs"]
mod volumes;
pub use volumes::*;
#[path = "archive_listing.rs"]
mod listing;
pub use listing::*;
#[path = "archive_backup.rs"]
mod backup;
pub use backup::*;

pub const CONTAINER_FORMATS: [&str; 9] = [
    "zip", "7z", "rar", "tar", "tar.gz", "tar.bz2", "tar.xz", "tar.lz4", "tar.zst",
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
        None => name
            .rsplit_once('.')
            .filter(|(stem, _)| !stem.is_empty())
            .map_or(name.as_str(), |(stem, _)| stem),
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

/// Compression: creates an archive (7z, zip, tar)
pub fn compresser(
    input: &Path,
    output: &Path,
    format_archive: &str,
    niveau: u32,
) -> Result<(), String> {
    compresser_ensemble(&[input.to_path_buf()], output, format_archive, niveau, None)
}

/// Compression of one or several files and folders into a single archive.
pub fn compresser_ensemble(
    inputs: &[PathBuf],
    output: &Path,
    format_archive: &str,
    niveau: u32,
    password: Option<&str>,
) -> Result<(), String> {
    compresser_en_volumes(inputs, output, format_archive, niveau, password, 0)
}

/// Same as `compresser_ensemble`, cut into volumes of `volume` bytes if not zero.
pub fn compresser_en_volumes(
    inputs: &[PathBuf],
    output: &Path,
    format_archive: &str,
    niveau: u32,
    password: Option<&str>,
    volume: u64,
) -> Result<(), String> {
    let password = password.filter(|p| !p.is_empty());
    let Some(input) = inputs.first().map(PathBuf::as_path) else {
        return Err("Nothing to compress".to_string());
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
        Some(Kind::Rar) => rar::compresser_rar(inputs, output, niveau, password, volume),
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
    // RAR makes its own volumes, the other formats are cut once written.
    let result = result.and_then(|()| match kind_of_format(&format_archive.to_lowercase()) {
        Some(Kind::Rar) => Ok(()),
        _ => decouper(output, volume).map(drop),
    });
    match &result {
        Ok(()) => crate::log_info(&format!("archive::compresser OK | {}", output.display())),
        Err(e) => crate::log_error(&format!(
            "archive::compresser FAILED | format={} | {:?} | reason={}",
            format_archive, input, e
        )),
    }
    result
}

/// The bytes of the archive are what gets counted, except for RAR.
fn expect_archive(input: &Path) {
    if !matches!(split_suffix(&file_name_of(input)), Some((_, Kind::Rar))) {
        progress::expect(progress::size_of(input));
    }
}

/// Extraction: decompresses an archive
pub fn extraire(input: &Path, destination: &Path) -> Result<(), String> {
    extraire_avec(input, destination, None)
}

/// A thousand times the archive, and never under 50 GiB.
fn limite_extraction(archive: u64) -> u64 {
    archive.saturating_mul(1000).max(50 << 30)
}

/// Fails once more than `left` bytes were read.
struct Borne<R> {
    source: R,
    left: u64,
}

impl<R: Read> Read for Borne<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.source.read(buffer)?;
        self.left = self.left.checked_sub(read as u64).ok_or_else(|| {
            io::Error::other("Archive too large once unpacked: possible decompression bomb")
        })?;
        Ok(read)
    }
}

pub fn extraire_avec(
    input: &Path,
    destination: &Path,
    password: Option<&str>,
) -> Result<(), String> {
    let source = match ouvrir_volumes(input) {
        Ok(source) => source,
        Err(e) => {
            crate::log_error(&format!("archive::extraire FAILED | {input:?} | {e}"));
            return Err(e);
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

    // Zip, 7z and rar announce their sizes, the others are counted while unpacked.
    let limit = limite_extraction(taille);
    if matches!(
        split_suffix(&file_name_of(input)),
        Some((_, Kind::Zip | Kind::SevenZ | Kind::Rar))
    ) {
        let announced = lister(input, password).map(|entries| {
            entries
                .iter()
                .fold(0u64, |sum, e| sum.saturating_add(e.size))
        });
        if announced.is_ok_and(|total| total > limit) {
            let e = "Archive too large once unpacked: possible decompression bomb".to_string();
            crate::log_error(&format!("archive::extraire FAILED | {input:?} | {e}"));
            return Err(e);
        }
    }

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
    result
}

// ════════════════════════════════════════════════════════════════════════
//  ZIP with exclusions (for backup)
// ════════════════════════════════════════════════════════════════════════

/// Conversion: changes the format through a temporary folder
pub fn convertir(input: &Path, output: &Path, format_cible: &str) -> Result<(), String> {
    convertir_avec(input, output, format_cible, None)
}

/// A protected archive stays protected when the new format allows it.
pub fn convertir_avec(
    input: &Path,
    output: &Path,
    format_cible: &str,
    password: Option<&str>,
) -> Result<(), String> {
    // One folder per conversion: several run in parallel.
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let work_dir = crate::utils::temp_dir().join(format!(
        "oxytools_archive_conv_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    // The tar format keeps this folder name as its root.
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let content_dir = work_dir.join(folder_stem(&stem));

    // 1. Extract, 2. Recompress
    let result = extraire_avec(input, &content_dir, password).and_then(|()| {
        compresser_ensemble(
            std::slice::from_ref(&content_dir),
            output,
            format_cible,
            6,
            password,
        )
    });
    // 3. Clean up
    if work_dir.exists()
        && let Err(e) = fs::remove_dir_all(&work_dir)
    {
        crate::log_warn(&format!("archive::convertir cleanup | {work_dir:?}: {e}"));
    }
    result
}

#[path = "archive_rar.rs"]
mod rar;

#[path = "archive_zip_split.rs"]
mod zip_split;

#[path = "archive_modify.rs"]
mod modify;
pub use modify::{format_modifiable, modifier};

#[cfg(test)]
#[path = "archive_tests.rs"]
mod tests;
