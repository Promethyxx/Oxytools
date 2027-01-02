use super::*;

pub(super) fn compress_stream(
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
pub(super) fn zstd_level(niveau: u32) -> i32 {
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
pub(super) fn lz4_hc(source: &mut dyn Read, mut target: fs::File, niveau: u32) -> io::Result<()> {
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

pub(super) type ZstdFrame<R> =
    ruzstd::decoding::StreamingDecoder<R, ruzstd::decoding::FrameDecoder>;

/// Reads every zstd frame of a file, one after the other.
pub(super) struct ZstdReader<R: BufRead> {
    pub(super) source: Option<R>,
    pub(super) frame: Option<ZstdFrame<R>>,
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
pub(super) struct Lz4Reader<R: BufRead> {
    pub(super) decoder: lz4_flex::frame::FrameDecoder<R>,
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

pub(super) fn decompressor(input: &Path, codec: Codec) -> io::Result<Box<dyn Read>> {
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

pub(super) fn compresser_fichier(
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

pub(super) fn extraire_fichier(
    input: &Path,
    destination: &Path,
    codec: Codec,
) -> Result<(), String> {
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
    let size = fs::metadata(input).map_or(0, |m| m.len());
    let mut source = Borne {
        source: decompressor(input, codec).map_err(|e| format!("Open error: {}", e))?,
        left: limite_extraction(size),
    };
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
