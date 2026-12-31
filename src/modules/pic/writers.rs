use super::*;

/// Writes a single page PDF holding the image, one point per pixel, transparency over white.
pub(super) fn ecrire_pdf(img: &image::DynamicImage, output: &Path) -> Result<(), String> {
    use lopdf::content::{Content, Operation};
    use lopdf::{Document, Object, Stream, dictionary};

    let rgb = sur_blanc(img);
    let (width, height) = rgb.dimensions();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95)
        .encode_image(&rgb)
        .map_err(|e| e.to_string())?;

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let image_id = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(width),
            "Height" => i64::from(height),
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
        },
        jpeg,
    ));
    let content = Content {
        operations: vec![
            Operation::new("q", vec![]),
            Operation::new(
                "cm",
                vec![
                    i64::from(width).into(),
                    0.into(),
                    0.into(),
                    i64::from(height).into(),
                    0.into(),
                    0.into(),
                ],
            ),
            Operation::new("Do", vec!["Im0".into()]),
            Operation::new("Q", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(
        dictionary! {},
        content.encode().map_err(|e| e.to_string())?,
    ));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "Contents" => content_id,
        "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
        "MediaBox" => vec![0.into(), 0.into(), i64::from(width).into(), i64::from(height).into()],
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page_id.into()],
            "Count" => 1,
        }),
    );
    let catalog_id = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog_id);
    doc.save(output).map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn sauvegarder_jpeg(
    img: &DynamicImage,
    output: &Path,
    qualite: u8,
    meta: Meta,
) -> Result<(), String> {
    let file = File::create(output).map_err(|e| e.to_string())?;
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(file, qualite);
    ajouter_meta(&mut encoder, meta)?;
    encoder
        .encode_image(&sur_blanc(img))
        .map_err(|e| e.to_string())
}

// ════════════════════════════════════════════════════════════════════════
//  ICO — multi-size conversion (PNG-encoded, compatible with all sizes)
// ════════════════════════════════════════════════════════════════════════

/// Writes an ICO file with the requested (width, height) entries.
/// Each entry is PNG-encoded inside the ICO file (universally compatible).
pub(super) fn ecrire_ico(
    img: &DynamicImage,
    output: &Path,
    sizes: &[(u32, u32)],
) -> Result<(), String> {
    crate::log_info(&format!(
        "pic::ecrire_ico | sizes={:?} | -> {}",
        sizes,
        output.display()
    ));

    // Prepare the PNG entries
    let mut png_entries: Vec<(u32, u32, Vec<u8>)> = Vec::new();
    for &(width, height) in sizes {
        let (w, h) = (width.clamp(1, 768), height.clamp(1, 768));
        let resized = img.resize_exact(w, h, FilterType::Lanczos3).to_rgba8();
        let mut png_buf: Vec<u8> = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png_buf)
            .write_image(resized.as_raw(), w, h, image::ExtendedColorType::Rgba8)
            .map_err(|e| format!("PNG encode {w}x{h}: {e}"))?;
        png_entries.push((w, h, png_buf));
    }

    // Write the ICO file manually
    // ICO format:
    //   ICONDIR header (6 bytes)
    //   ICONDIRENTRY * n (16 bytes each)
    //   Image data (PNG blobs)
    let n = png_entries.len() as u16;
    let header_size = 6 + 16 * png_entries.len();
    let mut data_offset = header_size as u32;

    let mut buf: Vec<u8> = Vec::new();

    // ICONDIR
    buf.extend_from_slice(&0u16.to_le_bytes()); // reserved
    buf.extend_from_slice(&1u16.to_le_bytes()); // type (1 = ICO)
    buf.extend_from_slice(&n.to_le_bytes()); // count

    // ICONDIRENTRY for each image
    for (width, height, png_data) in &png_entries {
        // width/height : 0 means 256 in ICO spec, but for PNG entries
        // values > 255 should be stored as 0
        buf.push(u8::try_from(*width).unwrap_or(0));
        buf.push(u8::try_from(*height).unwrap_or(0));
        buf.push(0); // color palette count
        buf.push(0); // reserved
        buf.extend_from_slice(&1u16.to_le_bytes()); // color planes
        buf.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        buf.extend_from_slice(&(png_data.len() as u32).to_le_bytes()); // data size
        buf.extend_from_slice(&data_offset.to_le_bytes()); // data offset
        data_offset += png_data.len() as u32;
    }

    // Append PNG data
    for (_, _, png_data) in &png_entries {
        buf.extend_from_slice(png_data);
    }

    std::fs::write(output, &buf).map_err(|e| e.to_string())
}

/// Public entry point for multi-size ICO conversion.
/// `sizes` holds the requested (width, height) entries.
pub fn generer_ico_multi(input: &Path, output: &Path, sizes: &[(u32, u32)]) -> Result<(), String> {
    crate::log_info(&format!(
        "pic::generer_ico_multi | sizes={:?} | {:?} -> {}",
        sizes,
        input,
        output.display()
    ));
    let res = charger(input).and_then(|img| ecrire_ico(&img, output, sizes));
    journaliser("generer_ico_multi", input, res)
}
