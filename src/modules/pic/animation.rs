use super::*;

pub(super) fn format_reel(input: &Path) -> Option<image::ImageFormat> {
    image::ImageReader::open(input)
        .and_then(|r| r.with_guessed_format())
        .ok()?
        .format()
}

/// The frames of an animated GIF, WebP or PNG, when the output can hold them too
pub(super) fn lire_animation(
    input: &Path,
    output: &Path,
) -> Result<Option<Vec<image::Frame>>, String> {
    use image::codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder};

    if !matches!(extension_de(output).as_str(), "gif" | "webp" | "png") {
        return Ok(None);
    }
    let ouvrir = || {
        File::open(input)
            .map(BufReader::new)
            .map_err(|e| e.to_string())
    };
    let erreur = |e: image::ImageError| e.to_string();
    let images = match format_reel(input) {
        Some(image::ImageFormat::Gif) => GifDecoder::new(ouvrir()?)
            .map_err(erreur)?
            .into_frames()
            .collect_frames(),
        Some(image::ImageFormat::WebP) => {
            let decoder = WebPDecoder::new(ouvrir()?).map_err(erreur)?;
            if !decoder.has_animation() {
                return Ok(None);
            }
            decoder.into_frames().collect_frames()
        }
        Some(image::ImageFormat::Png) => {
            let decoder = PngDecoder::new(ouvrir()?).map_err(erreur)?;
            if !decoder.is_apng().map_err(erreur)? {
                return Ok(None);
            }
            decoder
                .apng()
                .map_err(erreur)?
                .into_frames()
                .collect_frames()
        }
        _ => return Ok(None),
    }
    .map_err(erreur)?;
    Ok((images.len() > 1).then_some(images))
}

/// Applies the operation to every frame and writes a looping animation
pub(super) fn ecrire_animation(
    images: Vec<image::Frame>,
    output: &Path,
    qualite: u8,
    meta: Meta,
    operation: impl Fn(DynamicImage) -> Result<DynamicImage, String>,
) -> Result<(), String> {
    let mut suite: Vec<(image::RgbaImage, u32)> = Vec::with_capacity(images.len());
    for frame in images {
        let (num, den) = frame.delay().numer_denom_ms();
        let img = operation(DynamicImage::ImageRgba8(frame.into_buffer()))?;
        suite.push((img.into_rgba8(), num / den.max(1)));
    }
    let data = match extension_de(output).as_str() {
        "webp" => animation_webp(&suite, qualite, meta)?,
        "png" => animation_png(&suite)?,
        _ => animation_gif(suite)?,
    };
    std::fs::write(output, data).map_err(|e| e.to_string())
}

pub(super) fn animation_gif(suite: Vec<(image::RgbaImage, u32)>) -> Result<Vec<u8>, String> {
    use image::codecs::gif::{GifEncoder, Repeat};

    let mut buf: Vec<u8> = Vec::new();
    {
        let mut encoder = GifEncoder::new_with_speed(&mut buf, 10);
        encoder
            .set_repeat(Repeat::Infinite)
            .map_err(|e| e.to_string())?;
        for (img, ms) in suite {
            let delay = image::Delay::from_numer_denom_ms(ms, 1);
            encoder
                .encode_frame(image::Frame::from_parts(img, 0, 0, delay))
                .map_err(|e| e.to_string())?;
        }
    }
    effacer_entre_images(&mut buf);
    Ok(buf)
}

pub(super) fn animation_webp(
    suite: &[(image::RgbaImage, u32)],
    qualite: u8,
    meta: Meta,
) -> Result<Vec<u8>, String> {
    use webp_lossy::{AnimationConfig, AnimationEncoder, Config, FrameKind};

    let erreur = |e: webp_lossy::EncodeError| e.to_string();
    let (width, height) = suite.first().ok_or("no frame")?.0.dimensions();
    let mut reglages = AnimationConfig::default();
    if qualite >= 100 {
        reglages.frames = FrameKind::Lossless;
    }
    let config = Config::new(f32::from(qualite));
    let mut encoder = AnimationEncoder::new(width, height, config, reglages).map_err(erreur)?;
    if let Some(exif) = meta.exif {
        encoder.set_exif(exif);
    }
    if let Some(icc) = meta.icc {
        encoder.set_icc_profile(icc);
    }
    let mut instant = 0u32;
    for (img, ms) in suite {
        encoder.add_frame(img.as_raw(), instant).map_err(erreur)?;
        // Timestamps have to increase
        instant = instant.saturating_add((*ms).max(1));
    }
    encoder.finish_at(instant).map_err(erreur)
}

pub(super) fn animation_png(suite: &[(image::RgbaImage, u32)]) -> Result<Vec<u8>, String> {
    let erreur = |e: png::EncodingError| e.to_string();
    let (width, height) = suite.first().ok_or("no frame")?.0.dimensions();
    let images = u32::try_from(suite.len()).map_err(|e| e.to_string())?;
    let mut buf: Vec<u8> = Vec::new();
    let mut encoder = png::Encoder::new(&mut buf, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_animated(images, 0).map_err(erreur)?;
    let mut writer = encoder.write_header().map_err(erreur)?;
    for (img, ms) in suite {
        writer
            .set_frame_delay(u16::try_from(*ms).unwrap_or(u16::MAX), 1000)
            .map_err(erreur)?;
        writer.set_blend_op(png::BlendOp::Source).map_err(erreur)?;
        writer.write_image_data(img.as_raw()).map_err(erreur)?;
    }
    writer.finish().map_err(erreur)?;
    Ok(buf)
}

/// Frames are full canvases, so each one must be cleared before the next, otherwise
/// the previous frame shows through the transparent pixels. The encoder cannot set
/// this, so the disposal method is patched in every graphic control extension.
pub(super) fn effacer_entre_images(gif: &mut [u8]) {
    const RESTORE_TO_BACKGROUND: u8 = 2 << 2;
    fn table(flags: u8) -> usize {
        if flags & 0x80 == 0 {
            0
        } else {
            3 << ((flags & 7) + 1)
        }
    }
    fn skip_blocks(gif: &[u8], mut pos: usize) -> usize {
        while let Some(&len) = gif.get(pos) {
            pos += 1 + usize::from(len);
            if len == 0 {
                break;
            }
        }
        pos
    }

    let Some(&flags) = gif.get(10) else { return };
    let mut pos = 13 + table(flags);
    while let Some(&introducer) = gif.get(pos) {
        match introducer {
            0x21 => {
                if gif.get(pos + 1) == Some(&0xF9)
                    && let Some(packed) = gif.get_mut(pos + 3)
                {
                    *packed = (*packed & !0x1C) | RESTORE_TO_BACKGROUND;
                }
                pos = skip_blocks(gif, pos + 2);
            }
            0x2C => {
                let Some(&local) = gif.get(pos + 9) else {
                    return;
                };
                pos = skip_blocks(gif, pos + 11 + table(local));
            }
            _ => return,
        }
    }
}
