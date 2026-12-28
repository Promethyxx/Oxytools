//! Writing RAR 5 archives with `rars`.

use super::modify::{Addition, Plan};
use super::*;
use rars::{ArchiveReadOptions, ArchiveVersion, Builder, EntrySource, WriteProgress};
use std::sync::Arc;

/// Passes a cancellation on to the writer.
struct Watch(Option<Arc<progress::Progress>>);

impl WriteProgress for Watch {
    fn report(&self, _: rars::WriteProgressEvent<'_>) {}

    fn is_cancelled(&self) -> bool {
        self.0.as_ref().is_some_and(|p| p.is_cancelled())
    }
}

/// The 1 to 9 slider spread over the RAR levels, its default (6) on the usual 3.
fn rar_level(niveau: u32) -> u8 {
    match niveau {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        5 | 6 => 3,
        7 | 8 => 4,
        _ => 5,
    }
}

fn mtime_of(path: &Path) -> Option<rars::Timestamp> {
    let time = fs::metadata(path).and_then(|data| data.modified()).ok()?;
    let time = rars::Timestamp::try_from(time).ok()?;
    Some(rars::Timestamp::from_unix_seconds(time.unix_seconds()))
}

/// Queues a file or an empty folder. The file is counted as it is read.
fn queue(builder: &mut Builder, path: &Path, name: &str, is_dir: bool) -> Result<(), String> {
    let error = |e: rars::Error| format!("RAR error: {e}");
    if is_dir {
        return builder
            .add_directory(name.as_bytes().to_vec(), mtime_of(path), None)
            .map_err(error);
    }
    builder.add_path(path, name.as_bytes()).map_err(error)?;
    let Some(id) = builder.member_ids().last() else {
        return Ok(());
    };
    builder
        .set_source_by_id(id, counted(path.to_path_buf()))
        .map_err(error)
}

/// A file counted in the job's progress as the writer reads it, on whatever thread.
fn counted(path: PathBuf) -> EntrySource {
    let follower = progress::current();
    let length = progress::size_of(&path);
    EntrySource::from_opener(length, move || {
        let file = fs::File::open(&path)?;
        Ok(Box::new(Counted::following(file, follower.clone())))
    })
}

/// The free name `name.part1.rar`, or `name_2.part1.rar`... of a new set.
fn first_volume(output: &Path) -> Result<PathBuf, String> {
    let stem = output.file_stem().unwrap_or_default().to_string_lossy();
    let folder = output.parent().unwrap_or(Path::new("."));
    let taken: Vec<String> = fs::read_dir(folder)
        .map_err(|e| format!("Folder read error: {e}"))?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().to_lowercase())
        .collect();
    (1..10_000)
        .map(|number| match number {
            1 => stem.to_string(),
            _ => format!("{stem}_{number}"),
        })
        .find(|base| {
            let prefix = format!("{}.part", base.to_lowercase());
            !taken
                .iter()
                .any(|name| name.starts_with(&prefix) && name.ends_with(".rar"))
        })
        .map(|base| output.with_file_name(format!("{base}.part1.rar")))
        .ok_or_else(|| "No free name for the volumes".to_string())
}

/// The first volume of the set written in `folder`.
pub(super) fn first_written(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "rar"))
        .min()
}

/// Writes what `builder` holds to `output`, in volumes of `volume` bytes if not zero.
fn write_out(builder: Builder, output: &Path, volume: u64) -> Result<(), String> {
    let watch = Watch(progress::current());
    let error = |e: rars::Error| format!("RAR writing error: {e}");
    if volume == 0 {
        return builder.write_to_path(output, Some(&watch)).map_err(error);
    }
    let size = usize::try_from(volume).unwrap_or(usize::MAX);
    let written = builder
        .volume_size(Some(size))
        .write_volumes_to_path(
            &first_volume(output)?,
            false,
            &Default::default(),
            Some(&watch),
        )
        .map_err(error)?;
    // `output` only held the name: a set that fits in one volume takes it.
    match written.as_slice() {
        [single] => fs::rename(single, output),
        _ => fs::remove_file(output).or_else(|e| match e.kind() {
            io::ErrorKind::NotFound => Ok(()),
            _ => Err(e),
        }),
    }
    .map_err(|e| format!("Volume error: {e}"))
}

pub(super) fn compresser_rar(
    inputs: &[PathBuf],
    output: &Path,
    niveau: u32,
    password: Option<&str>,
    volume: u64,
) -> Result<(), String> {
    let mut builder = Builder::new(ArchiveVersion::Rar50)
        .compression_level(Some(rar_level(niveau)))
        .password(password.map(|p| p.as_bytes().to_vec()))
        .header_encryption(password.is_some());
    for (input, root) in inputs.iter().zip(noms_racine(inputs)?) {
        if !input.is_dir() {
            queue(&mut builder, input, &root, false)?;
            continue;
        }
        // A lone folder is stored without its own name, several items keep theirs.
        let prefix = if inputs.len() > 1 {
            queue(&mut builder, input, &root, true)?;
            format!("{root}/")
        } else {
            String::new()
        };
        parcourir(input, input, &|_, _| false, &mut |path, name, is_dir| {
            queue(&mut builder, path, &format!("{prefix}{name}"), is_dir)
        })?;
    }
    write_out(builder, output, volume).inspect_err(|_| liberer(output))
}

/// Writes the modified copy of a RAR archive. Files that stay are copied without
/// being compressed again when the archive is in one piece.
pub(super) fn modifier_rar(
    source: &Path,
    target: &Path,
    plan: &Plan,
    adds: &[Addition],
    niveau: u32,
    password: Option<&str>,
    volume: u64,
) -> Result<(), String> {
    let error = |e: rars::Error| format!("RAR rewrite error: {e}");
    let volumes = volumes_rar(source, password)?;
    let Some((first, later)) = volumes.split_first() else {
        return Err("No archive to read".to_string());
    };
    let options = match password {
        Some(password) => ArchiveReadOptions::with_password(password.as_bytes()),
        None => ArchiveReadOptions::new(),
    };
    let (mut builder, mut payloads) = if volume == 0 {
        first.rewrite_builder_copying(options).map_err(error)?
    } else {
        // `rars` can not preserve a set of volumes: the set is written afresh,
        // protected the same way as before.
        let (builder, payloads) = first
            .rewrite_builder(later, options, false)
            .map_err(error)?;
        let headers = first.has_encrypted_headers();
        let protected = headers || first.members().any(|member| member.meta.is_encrypted);
        let builder = builder
            .password(
                password
                    .filter(|_| protected)
                    .map(|p| p.as_bytes().to_vec()),
            )
            .header_encryption(headers);
        (builder, payloads)
    };
    let gone: Vec<usize> = builder
        .member_ids()
        .zip(builder.names())
        .filter(|(_, name)| !plan.keeps(&String::from_utf8_lossy(name), true))
        .map(|(id, _)| id)
        .collect();
    builder.remove_by_ids(&gone).map_err(error)?;
    payloads.retain(|payload| !gone.contains(&payload.id));
    builder = builder.compression_level(Some(rar_level(niveau)));
    for add in adds {
        queue(&mut builder, &add.source, &add.name, add.is_dir)?;
    }
    if payloads.is_empty() {
        return write_out(builder, target, volume);
    }
    let staging = rars::RewriteStaging {
        directory: target.parent().unwrap_or(Path::new(".")).to_path_buf(),
        max_staged_bytes: u64::MAX,
    };
    let watch = Arc::new(Watch(progress::current()));
    let mut failure = None;
    first
        .with_rewrite_payloads(
            later,
            &payloads,
            options,
            &staging,
            Some(watch),
            &mut builder,
            |builder| {
                failure = write_out(builder.clone(), target, volume).err();
                Ok(())
            },
        )
        .map_err(error)?;
    failure.map_or(Ok(()), Err)
}
