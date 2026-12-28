//! Zip volumes as WinZip and Info-ZIP write them: `name.z01`, `name.z02`... then
//! `name.zip`. Offsets in the central directory are relative to their volume.

use super::*;
use std::io::SeekFrom;

const SPLIT_SIGNATURE: [u8; 4] = *b"PK\x07\x08";
const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const END_64: u32 = 0x0606_4b50;
const LOCATOR_64: u32 = 0x0706_4b50;
const SHORT: u64 = 0xFFFF;
const LONG: u64 = 0xFFFF_FFFF;

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid zip directory")
}

/// Little endian number of `length` bytes at `at`.
fn number(bytes: &[u8], at: usize, length: usize) -> io::Result<u64> {
    let field = bytes.get(at..at + length).ok_or_else(invalid)?;
    Ok(field.iter().rev().fold(0, |n, &b| n << 8 | u64::from(b)))
}

fn put(bytes: &mut Vec<u8>, value: u64, length: usize) {
    bytes.extend_from_slice(&value.to_le_bytes()[..length]);
}

fn read_at(file: &mut fs::File, at: u64, length: u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(at))?;
    let mut bytes = Vec::new();
    file.take(length).read_to_end(&mut bytes)?;
    if bytes.len() as u64 == length {
        Ok(bytes)
    } else {
        Err(invalid())
    }
}

/// One entry of the central directory.
struct Record(Vec<u8>);

impl Record {
    /// The fields of the zip64 extra block, and the other extra blocks.
    fn extra(&self) -> io::Result<(&[u8], Vec<u8>)> {
        let start = 46 + number(&self.0, 28, 2)? as usize;
        let end = start + number(&self.0, 30, 2)? as usize;
        let mut rest = self.0.get(start..end).ok_or_else(invalid)?;
        let mut zip64: &[u8] = &[];
        let mut others = Vec::new();
        while rest.len() >= 4 {
            let size = 4 + number(rest, 2, 2)? as usize;
            let block = rest.get(..size).ok_or_else(invalid)?;
            if number(block, 0, 2)? == 1 {
                zip64 = &block[4..];
            } else {
                others.extend_from_slice(block);
            }
            rest = &rest[size..];
        }
        Ok((zip64, others))
    }

    /// Volume and offset of the local header.
    fn location(&self) -> io::Result<(u64, u64)> {
        let (zip64, _) = self.extra()?;
        let mut at = 0;
        for field in [24, 20] {
            if number(&self.0, field, 4)? == LONG {
                at += 8;
            }
        }
        let mut offset = number(&self.0, 42, 4)?;
        if offset == LONG {
            offset = number(zip64, at, 8)?;
            at += 8;
        }
        let mut disk = number(&self.0, 34, 2)?;
        if disk == SHORT {
            disk = number(zip64, at, 4)?;
        }
        Ok((disk, offset))
    }

    fn moved_to(&self, disk: u64, offset: u64) -> io::Result<Record> {
        let (zip64, others) = self.extra()?;
        let mut sizes = 0;
        for field in [24, 20] {
            if number(&self.0, field, 4)? == LONG {
                sizes += 8;
            }
        }
        let mut wide = zip64.get(..sizes).ok_or_else(invalid)?.to_vec();
        let wide_offset = number(&self.0, 42, 4)? == LONG || offset >= LONG;
        if wide_offset {
            put(&mut wide, offset, 8);
        }
        let mut extra = Vec::new();
        if !wide.is_empty() {
            put(&mut extra, 1, 2);
            put(&mut extra, wide.len() as u64, 2);
            extra.extend(wide);
        }
        extra.extend(others);
        let name_end = 46 + number(&self.0, 28, 2)? as usize;
        let extra_end = name_end + number(&self.0, 30, 2)? as usize;
        let mut bytes = self.0[..name_end].to_vec();
        bytes[30..32].copy_from_slice(&(extra.len() as u16).to_le_bytes());
        bytes[34..36].copy_from_slice(&(disk as u16).to_le_bytes());
        let field = if wide_offset { LONG } else { offset };
        bytes[42..46].copy_from_slice(&(field as u32).to_le_bytes());
        bytes.extend(extra);
        bytes.extend_from_slice(&self.0[extra_end..]);
        Ok(Record(bytes))
    }
}

struct Directory {
    records: Vec<Record>,
    comment: Vec<u8>,
    disk: u64,
    offset: u64,
    disks: u64,
}

/// Reads the directory of a file made of volumes that begin at `starts`.
fn directory(file: &mut fs::File, starts: &[u64]) -> io::Result<Directory> {
    let length = file.seek(SeekFrom::End(0))?;
    let tail_start = length.saturating_sub(22 + SHORT);
    let tail = read_at(file, tail_start, length - tail_start)?;
    let end = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|&at| {
            number(&tail, at, 4).is_ok_and(|n| n == u64::from(END))
                && number(&tail, at + 20, 2).is_ok_and(|n| n as usize == tail.len() - at - 22)
        })
        .ok_or_else(invalid)?;
    let mut disks = number(&tail, end + 4, 2)? + 1;
    let mut disk = number(&tail, end + 6, 2)?;
    let mut count = number(&tail, end + 10, 2)?;
    let mut size = number(&tail, end + 12, 4)?;
    let mut offset = number(&tail, end + 16, 4)?;
    let comment = tail[end + 22..].to_vec();
    let absolute = |disk: u64, offset: u64| {
        starts
            .get(disk as usize)
            .map(|start| start + offset)
            .ok_or_else(|| io::Error::other("A volume is missing"))
    };
    let locator = (tail_start + end as u64).checked_sub(20);
    if let Some(locator) = locator {
        let locator = read_at(file, locator, 20)?;
        if number(&locator, 0, 4)? == u64::from(LOCATOR_64) {
            disks = number(&locator, 16, 4)?;
            let at = absolute(number(&locator, 4, 4)?, number(&locator, 8, 8)?)?;
            let wide = read_at(file, at, 56)?;
            if number(&wide, 0, 4)? != u64::from(END_64) {
                return Err(invalid());
            }
            disk = number(&wide, 20, 4)?;
            count = number(&wide, 32, 8)?;
            size = number(&wide, 40, 8)?;
            offset = number(&wide, 48, 8)?;
        }
    }
    if disks != starts.len() as u64 {
        return Err(io::Error::other("A volume is missing"));
    }
    if size > length {
        return Err(invalid());
    }
    let bytes = read_at(file, absolute(disk, offset)?, size)?;
    let mut records = Vec::new();
    let mut at = 0;
    for _ in 0..count {
        if number(&bytes, at, 4)? != u64::from(CENTRAL) {
            return Err(invalid());
        }
        let length = 46
            + (number(&bytes, at + 28, 2)?
                + number(&bytes, at + 30, 2)?
                + number(&bytes, at + 32, 2)?) as usize;
        records.push(Record(
            bytes.get(at..at + length).ok_or_else(invalid)?.to_vec(),
        ));
        at += length;
    }
    Ok(Directory {
        records,
        comment,
        disk,
        offset,
        disks,
    })
}

/// Where the directory and the end records sit.
struct Layout {
    entries: u64,
    entries_on_last: u64,
    size: u64,
    disk: u64,
    offset: u64,
    end_disk: u64,
    end_offset: u64,
}

fn end_records(layout: &Layout, comment: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    if layout.entries >= SHORT || layout.size >= LONG || layout.offset >= LONG {
        put(&mut bytes, END_64.into(), 4);
        put(&mut bytes, 44, 8);
        put(&mut bytes, 45, 2);
        put(&mut bytes, 45, 2);
        put(&mut bytes, layout.end_disk, 4);
        put(&mut bytes, layout.disk, 4);
        put(&mut bytes, layout.entries_on_last, 8);
        put(&mut bytes, layout.entries, 8);
        put(&mut bytes, layout.size, 8);
        put(&mut bytes, layout.offset, 8);
        put(&mut bytes, LOCATOR_64.into(), 4);
        put(&mut bytes, layout.end_disk, 4);
        put(&mut bytes, layout.end_offset, 8);
        put(&mut bytes, layout.end_disk + 1, 4);
    }
    put(&mut bytes, END.into(), 4);
    put(&mut bytes, layout.end_disk, 2);
    put(&mut bytes, layout.disk, 2);
    put(&mut bytes, layout.entries_on_last.min(SHORT), 2);
    put(&mut bytes, layout.entries.min(SHORT), 2);
    put(&mut bytes, layout.size.min(LONG), 4);
    put(&mut bytes, layout.offset.min(LONG), 4);
    put(&mut bytes, comment.len() as u64, 2);
    bytes.extend_from_slice(comment);
    bytes
}

fn part(zip: &Path, number: usize) -> PathBuf {
    zip.with_extension(format!("z{number:02}"))
}

fn is_part_extension(extension: &str) -> bool {
    extension
        .strip_prefix(['z', 'Z'])
        .is_some_and(|n| n.len() >= 2 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The volumes of a split zip, the `.zip` last, from any of the first or last one.
pub(super) fn parts(input: &Path) -> Option<Vec<PathBuf>> {
    let extension = input.extension()?.to_str()?;
    if !(extension.eq_ignore_ascii_case("zip") || is_part_extension(extension)) {
        return None;
    }
    let zip = if extension.eq_ignore_ascii_case("zip") {
        input.to_path_buf()
    } else {
        input.with_extension("zip")
    };
    let mut parts: Vec<PathBuf> = (1..)
        .map(|number| part(&zip, number))
        .take_while(|path| path.is_file())
        .collect();
    if parts.is_empty() {
        return None;
    }
    parts.push(zip);
    Some(parts)
}

/// Writes the volumes back into one ordinary zip.
pub(super) fn join(parts: &[PathBuf], target: &Path) -> io::Result<()> {
    let mut joined = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(target)?;
    let mut starts = Vec::new();
    let mut length = 0;
    for path in parts {
        starts.push(length);
        let mut source = Counted::new(fs::File::open(path)?);
        length += io::copy(&mut source, &mut joined)?;
    }
    let dir = directory(&mut joined, &starts)?;
    let at = |disk: u64, offset: u64| {
        starts
            .get(disk as usize)
            .map(|start| start + offset)
            .ok_or_else(invalid)
    };
    let offset = at(dir.disk, dir.offset)?;
    let mut bytes = Vec::new();
    for record in &dir.records {
        let (disk, local) = record.location()?;
        bytes.extend(record.moved_to(0, at(disk, local)?)?.0);
    }
    let layout = Layout {
        entries: dir.records.len() as u64,
        entries_on_last: dir.records.len() as u64,
        size: bytes.len() as u64,
        disk: 0,
        offset,
        end_disk: 0,
        end_offset: offset + bytes.len() as u64,
    };
    bytes.extend(end_records(&layout, &dir.comment));
    joined.set_len(offset)?;
    joined.seek(SeekFrom::Start(offset))?;
    joined.write_all(&bytes)
}

/// The volumes being written, into temporary names.
struct Volumes {
    zip: PathBuf,
    size: u64,
    written: Vec<PathBuf>,
    current: fs::File,
    used: u64,
}

impl Volumes {
    fn path(zip: &Path, index: usize) -> PathBuf {
        part(zip, index + 1)
    }

    fn create(zip: PathBuf, size: u64) -> io::Result<Self> {
        let first = Self::path(&zip, 0);
        let mut current = fs::File::create_new(&first)?;
        current.write_all(&SPLIT_SIGNATURE)?;
        Ok(Self {
            zip,
            size,
            written: vec![first],
            current,
            used: SPLIT_SIGNATURE.len() as u64,
        })
    }

    fn disk(&self) -> u64 {
        self.written.len() as u64 - 1
    }

    fn next(&mut self) -> io::Result<()> {
        if self.written.len() >= 999 {
            return Err(io::Error::other("Too many volumes, the limit is 999"));
        }
        let path = Self::path(&self.zip, self.written.len());
        self.current = fs::File::create_new(&path)?;
        self.written.push(path);
        self.used = 0;
        Ok(())
    }

    /// Writes a record that must stay in one volume.
    fn whole(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.used + bytes.len() as u64 > self.size {
            self.next()?;
        }
        self.current.write_all(bytes)?;
        self.used += bytes.len() as u64;
        Ok(())
    }
}

fn write_volumes(archive: &Path, volumes: &mut Volumes) -> io::Result<Vec<u8>> {
    let mut source = fs::File::open(archive)?;
    let dir = directory(&mut source, &[0])?;
    if dir.disks != 1 {
        return Err(invalid());
    }
    // Local headers, which must not be cut in two.
    let mut headers = Vec::new();
    for record in &dir.records {
        let (_, at) = record.location()?;
        let header = read_at(&mut source, at, 30)?;
        if number(&header, 0, 4)? != u64::from(LOCAL) {
            return Err(invalid());
        }
        let length = 30 + number(&header, 26, 2)? + number(&header, 28, 2)?;
        headers.push((at, at + length));
    }
    headers.sort_unstable();
    // Position in the whole archive where each volume begins.
    let mut begins = vec![0];
    let mut position = 0;
    while position < dir.offset {
        let mut end = dir.offset.min(position + (volumes.size - volumes.used));
        let inside = headers.partition_point(|&(start, _)| start < end);
        if let Some(&(start, stop)) = inside.checked_sub(1).and_then(|i| headers.get(i))
            && end < stop
        {
            end = start;
        }
        if end == position && volumes.used == 0 {
            return Err(io::Error::other(
                "The volumes are too small for this archive",
            ));
        }
        source.seek(SeekFrom::Start(position))?;
        let mut piece = Counted::new(&mut source).take(end - position);
        io::copy(&mut piece, &mut volumes.current)?;
        volumes.used += end - position;
        position = end;
        if position < dir.offset {
            volumes.next()?;
            begins.push(position);
        }
    }
    let mut first = None;
    let mut size = 0;
    let mut on_disk = vec![0u64; 1];
    let mut counted_disk = volumes.disk();
    for record in &dir.records {
        let (_, at) = record.location()?;
        let disk = begins.partition_point(|&begin| begin <= at) - 1;
        let prefix = if disk == 0 { 4 } else { 0 };
        let moved = record.moved_to(disk as u64, at - begins[disk] + prefix)?;
        volumes.whole(&moved.0)?;
        if volumes.disk() != counted_disk {
            counted_disk = volumes.disk();
            on_disk.push(0);
        }
        if let Some(count) = on_disk.last_mut() {
            *count += 1;
        }
        first.get_or_insert((volumes.disk(), volumes.used - moved.0.len() as u64));
        size += moved.0.len() as u64;
    }
    let (disk, offset) = first.unwrap_or((volumes.disk(), volumes.used));
    let mut layout = Layout {
        entries: dir.records.len() as u64,
        entries_on_last: on_disk.last().copied().unwrap_or(0),
        size,
        disk,
        offset,
        end_disk: volumes.disk(),
        end_offset: volumes.used,
    };
    let mut end = end_records(&layout, &dir.comment);
    if volumes.used + end.len() as u64 > volumes.size {
        volumes.next()?;
        layout.entries_on_last = 0;
        layout.end_disk = volumes.disk();
        layout.end_offset = 0;
        end = end_records(&layout, &dir.comment);
    }
    Ok(end)
}

/// Cuts `archive` into `name.z01`, `name.z02`... and `name.zip`, or `name_2.*` if
/// volumes already exist under that name. Returns the path of the `.zip`.
pub(super) fn split(archive: &Path, size: u64) -> Result<PathBuf, String> {
    let error = |e: io::Error| format!("Volume error: {e}");
    let stem = archive.file_stem().unwrap_or_default().to_string_lossy();
    let zip = (1..10_000)
        .map(|number| match number {
            1 => archive.to_path_buf(),
            _ => archive.with_file_name(format!("{stem}_{number}.zip")),
        })
        .find(|zip| !part(zip, 1).exists() && (zip == archive || !zip.exists()))
        .ok_or("No free name for the volumes")?;
    progress::expect(progress::size_of(archive));
    let mut volumes = Volumes::create(zip.clone(), size).map_err(error)?;
    let done = write_volumes(archive, &mut volumes).and_then(|end| {
        volumes.current.write_all(&end)?;
        // The last volume is the one that carries the `.zip` name.
        let Some(last) = volumes.written.last() else {
            return Err(invalid());
        };
        fs::rename(last, &zip)
    });
    if let Err(e) = done {
        for path in &volumes.written {
            let _ = fs::remove_file(path);
        }
        return Err(error(e));
    }
    if zip != archive {
        fs::remove_file(archive).map_err(error)?;
    }
    Ok(zip)
}
