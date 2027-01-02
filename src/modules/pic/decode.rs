use super::*;

/// Rasterizes a SVG, with the system fonts for its text
pub(super) fn decoder_svg(input: &Path) -> Result<DynamicImage, String> {
    let svg_data = std::fs::read(input).map_err(|e| e.to_string())?;
    let resolvers = resvg::usvg::Resolvers {
        font: font_resolver(),
        ..Default::default()
    };
    let tree =
        resvg::usvg::Tree::from_data(&svg_data, &resvg::usvg::Options::default(), &resolvers)
            .map_err(|e| e.to_string())?;
    rasteriser(&tree)
        .map(DynamicImage::ImageRgba8)
        .ok_or_else(|| "SVG rendering failed".into())
}

/// Renders a SVG tree; tiny-skia premultiplies the alpha, image expects it straight
pub(super) fn rasteriser(tree: &resvg::usvg::Tree) -> Option<image::RgbaImage> {
    let size = tree.size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width() as u32, size.height() as u32)?;
    resvg::render(
        tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );
    let data = pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), data)
}

// === FUNCTIONS FOR THE JXL FORMAT ===

/// Encodes a DynamicImage to JXL via zune-jpegxl (lossless, 8 or 16 bits)
pub(super) fn encoder_jxl(img: &DynamicImage, output: &Path) -> Result<(), String> {
    let color = img.color();
    let large = color.bytes_per_pixel() > color.channel_count();
    let natifs = |pixels: &[u16]| pixels.iter().flat_map(|v| v.to_ne_bytes()).collect();
    let (colorspace, pixels): (ColorSpace, Vec<u8>) = match (color.channel_count(), large) {
        (1, false) => (ColorSpace::Luma, img.to_luma8().into_raw()),
        (1, true) => (ColorSpace::Luma, natifs(&img.to_luma16())),
        (2, false) => (ColorSpace::LumaA, img.to_luma_alpha8().into_raw()),
        (2, true) => (ColorSpace::LumaA, natifs(&img.to_luma_alpha16())),
        (3, false) => (ColorSpace::RGB, img.to_rgb8().into_raw()),
        (3, true) => (ColorSpace::RGB, natifs(&img.to_rgb16())),
        (_, false) => (ColorSpace::RGBA, img.to_rgba8().into_raw()),
        (_, true) => (ColorSpace::RGBA, natifs(&img.to_rgba16())),
    };
    let depth = if large {
        BitDepth::Sixteen
    } else {
        BitDepth::Eight
    };
    let opts = EncoderOptions::new(
        img.width() as usize,
        img.height() as usize,
        colorspace,
        depth,
    );
    let mut buf: Vec<u8> = Vec::new();
    JxlSimpleEncoder::new(&pixels, opts)
        .encode(&mut buf)
        .map_err(|e| format!("JXL encoding failed: {e:?}"))?;
    crate::utils::write_atomic(output, &buf).map_err(|e| e.to_string())
}

/// Decodes JXL to DynamicImage via jxl-oxide
pub(super) fn decoder_jxl(input: &Path) -> Result<DynamicImage, String> {
    let data = std::fs::read(input).map_err(|e| e.to_string())?;
    let decoder = jxl_oxide::integration::JxlDecoder::new(std::io::Cursor::new(data))
        .map_err(|e| e.to_string())?;
    DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())
}

/// RAW decoding
pub(super) fn decoder_raw(input: &Path) -> Result<DynamicImage, String> {
    let mut file = File::open(input).map_err(|e| e.to_string())?;
    let decoded = rawloader::decode(&mut file).map_err(|e| e.to_string())?;

    let width = decoded.width;
    let height = decoded.height;

    // rawloader only provides the raw sensor data (Bayer mosaic, one
    // value per photosite), NOT an assembled RGB image. Using it as is,
    // as if it were interleaved RGB, causes either a systematic failure
    // (wrong buffer size) or a completely corrupted image. It must be
    // demosaiced.
    let data_u16: Vec<u16> = match &decoded.data {
        rawloader::RawImageData::Integer(d) => d.clone(),
        rawloader::RawImageData::Float(d) => d
            .iter()
            .map(|&v| (v.clamp(0.0, 1.0) * 65535.0) as u16)
            .collect(),
    };
    if data_u16.len() != width * height {
        return Err("unsupported RAW layout".into());
    }

    let mut rgb: Vec<u8> = vec![0u8; width * height * 3];

    // Simple 2x2 block demosaicing: for each block, identify the color
    // of each photosite via cfa.color_at(), average the two greens, and
    // apply the same RGB triplet to the 4 pixels of the block.
    // Deliberately simple (no fine AHD/VNG interpolation and no color
    // correction via xyz_to_cam): the goal is a correct color image
    // rather than studio quality rendering.
    for by in (0..height).step_by(2) {
        for bx in (0..width).step_by(2) {
            let mut somme = [0f32; 3];
            let mut compte = [0u32; 3];
            for dy in 0..2 {
                for dx in 0..2 {
                    let (r, c) = (by + dy, bx + dx);
                    if r >= height || c >= width {
                        continue;
                    }
                    let couleur = (decoded.cfa.color_at(r, c) as usize).min(2); // "E" (rare 4th color) treated as B
                    let brut = data_u16[r * width + c] as f32;
                    let noir = decoded.blacklevels[couleur] as f32;
                    let blanc = decoded.whitelevels[couleur] as f32;
                    let normalise = ((brut - noir) / (blanc - noir).max(1.0)).clamp(0.0, 1.0);
                    let balance = normalise * decoded.wb_coeffs[couleur];
                    somme[couleur] += balance;
                    compte[couleur] += 1;
                }
            }
            let mut triplet = [0u8; 3];
            for (canal, t) in triplet.iter_mut().enumerate() {
                let moyenne = if compte[canal] > 0 {
                    somme[canal] / compte[canal] as f32
                } else {
                    0.0
                };
                // Sensor data is linear light, approximate gamma correction for a
                // visually correct result.
                let gamma = moyenne.clamp(0.0, 1.0).powf(1.0 / 2.2);
                *t = (gamma * 255.0) as u8;
            }
            for dy in 0..2 {
                for dx in 0..2 {
                    let (r, c) = (by + dy, bx + dx);
                    if r >= height || c >= width {
                        continue;
                    }
                    let idx = (r * width + c) * 3;
                    rgb[idx] = triplet[0];
                    rgb[idx + 1] = triplet[1];
                    rgb[idx + 2] = triplet[2];
                }
            }
        }
    }

    let img = image::RgbImage::from_raw(width as u32, height as u32, rgb)
        .ok_or("invalid RAW dimensions")?;

    // Crop the unusable sensor areas (masked borders).
    let (top, right, bottom, left) = (
        decoded.crops[0],
        decoded.crops[1],
        decoded.crops[2],
        decoded.crops[3],
    );
    let recadre =
        if top + bottom < height && left + right < width && (top + right + bottom + left) > 0 {
            image::imageops::crop_imm(
                &img,
                left as u32,
                top as u32,
                (width - left - right) as u32,
                (height - top - bottom) as u32,
            )
            .to_image()
        } else {
            img
        };

    let mut img = DynamicImage::ImageRgb8(recadre);
    if let Some(orientation) =
        image::metadata::Orientation::from_exif(orientation_exif(decoded.orientation))
    {
        img.apply_orientation(orientation);
    }
    Ok(img)
}

pub(super) fn orientation_exif(orientation: rawloader::Orientation) -> u8 {
    use rawloader::Orientation as O;
    match orientation {
        O::Normal | O::Unknown => 1,
        O::HorizontalFlip => 2,
        O::Rotate180 => 3,
        O::VerticalFlip => 4,
        O::Transpose => 5,
        O::Rotate90 => 6,
        O::Transverse => 7,
        O::Rotate270 => 8,
    }
}

/// HEIC decoding, with the orientation applied and the colours in sRGB
pub(super) fn decoder_heic(input: &Path) -> Result<DynamicImage, String> {
    use heif_oxide::Pixels;

    let decoded = heif_oxide::decode_file(input).map_err(|e| e.to_string())?;
    let (w, h) = (decoded.width, decoded.height);
    match decoded.pixels {
        Pixels::Rgb8(v) => image::RgbImage::from_raw(w, h, v).map(DynamicImage::ImageRgb8),
        Pixels::Rgba8(v) => image::RgbaImage::from_raw(w, h, v).map(DynamicImage::ImageRgba8),
        Pixels::Rgb16(v) => image::ImageBuffer::from_raw(w, h, v).map(DynamicImage::ImageRgb16),
        Pixels::Rgba16(v) => image::ImageBuffer::from_raw(w, h, v).map(DynamicImage::ImageRgba16),
    }
    .ok_or_else(|| "invalid HEIC dimensions".into())
}

/// PSD decoding (flattened composite)
pub(super) fn decoder_psd(input: &Path) -> Result<DynamicImage, String> {
    let psd_data = std::fs::read(input).map_err(|e| e.to_string())?;
    let psd_file = psd::Psd::from_bytes(&psd_data).map_err(|e| e.to_string())?;
    let rgba = psd_file
        .flatten_layers_rgba(&|_| true)
        .map_err(|e| e.to_string())?;
    image::RgbaImage::from_raw(psd_file.width(), psd_file.height(), rgba)
        .map(DynamicImage::ImageRgba8)
        .ok_or_else(|| "invalid PSD dimensions".into())
}

// ════════════════════════════════════════════════════════════════════════
//  JXL BATCH — replaces oxyj.ps1, oxyjf.ps1, oxyjp.ps1
// ════════════════════════════════════════════════════════════════════════
