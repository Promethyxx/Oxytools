use image::ImageEncoder;
use image::imageops::FilterType;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use zune_core::bit_depth::BitDepth;
use zune_core::colorspace::ColorSpace;
use zune_core::options::EncoderOptions;
use zune_jpegxl::JxlSimpleEncoder;

/// List of supported formats
#[derive(Debug, Clone, Copy)]
pub enum ImageFormat {
    // Base formats
    Gif,
    Jpg,
    Png,
    WebP,
    // Formats with features
    Exr,
    Jxl,
    Tiff,
    Ico,
    // Formats with external crates
    Svg,
    Raw,
    Dng,
    Psd,
}

impl ImageFormat {
    pub fn extension(&self) -> &str {
        match self {
            Self::Gif => "gif",
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::WebP => "webp",
            Self::Exr => "exr",
            Self::Jxl => "jxl",
            Self::Tiff => "tiff",
            Self::Ico => "ico",
            Self::Svg => "svg",
            Self::Raw => "raw",
            Self::Dng => "dng",
            Self::Psd => "psd",
        }
    }
}

/// Converts/compresses the image with quality control (1=fast, 10=max quality).
/// The resolution is NEVER modified.
pub fn compresser(input: &Path, output: &Path, qualite: u32) -> bool {
    crate::log_info(&format!(
        "pic::compresser | quality={} | {:?} -> {}",
        qualite,
        input,
        output.display()
    ));
    if output
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
    {
        return match ouvrir_par_contenu(input) {
            Some(img) => match ecrire_pdf(&img, output) {
                Ok(()) => true,
                Err(e) => {
                    crate::log_error(&format!("pic::ecrire_pdf failed | {:?}: {}", input, e));
                    false
                }
            },
            None => false,
        };
    }

    // Input format detection
    if let Some(ext) = input.extension().and_then(|e| e.to_str()) {
        match ext.to_lowercase().as_str() {
            "svg" => return convertir_svg(input, output),
            "psd" => return convertir_psd(input, output),
            "jxl" => return compresser_jxl_qualite(input, output, qualite),
            "dng" | "cr2" | "nef" | "arw" | "orf" | "rw2" => {
                return compresser_raw(input, output);
            }
            _ => {}
        }
    }

    // Standard format, detected by content (ignores the source extension)
    let img = match ouvrir_par_contenu(input) {
        Some(i) => i,
        None => return false,
    };
    let ext_out = output
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext_out == "jxl" {
        return encoder_jxl(&img, output);
    }
    if ext_out == "ico" {
        return convertir_ico_sizes(&img, output, &[256]);
    }
    if ext_out == "jpg" || ext_out == "jpeg" {
        return sauvegarder_jpeg(&img, output, qualite);
    }
    if ext_out == "webp" {
        return sauvegarder_webp(&img, output, qualite);
    }
    let fmt = detecter_format_image(output);
    let ok = match fmt {
        Some(f) => img.save_with_format(output, f).is_ok(),
        None => img.save(output).is_ok(),
    };
    if !ok {
        crate::log_error(&format!(
            "pic::compresser save failed | {:?} -> {}",
            input,
            output.display()
        ));
    }
    ok
}

/// Opens an image, detecting the format by content (ignores the extension)
fn ouvrir_par_contenu(input: &Path) -> Option<image::DynamicImage> {
    use image::ImageReader;
    let reader = match ImageReader::open(input) {
        Ok(r) => r,
        Err(e) => {
            crate::log_error(&format!(
                "pic::ouvrir_par_contenu could not open {:?} : {}",
                input, e
            ));
            return None;
        }
    };
    let reader = match reader.with_guessed_format() {
        Ok(r) => r,
        Err(e) => {
            crate::log_error(&format!(
                "pic::ouvrir_par_contenu format detection failed {:?} : {}",
                input, e
            ));
            return None;
        }
    };
    match reader.decode() {
        Ok(img) => Some(img),
        Err(e) => {
            crate::log_error(&format!(
                "pic::ouvrir_par_contenu decoding failed {:?} : {}",
                input, e
            ));
            None
        }
    }
}

/// Detects the output image format from the output path extension
fn detecter_format_image(output: &Path) -> Option<image::ImageFormat> {
    let ext = output.extension()?.to_str()?.to_lowercase();
    match ext.as_str() {
        "png" => Some(image::ImageFormat::Png),
        "jpg" | "jpeg" => Some(image::ImageFormat::Jpeg),
        "webp" => Some(image::ImageFormat::WebP),
        "gif" => Some(image::ImageFormat::Gif),
        "tiff" | "tif" => Some(image::ImageFormat::Tiff),
        "ico" => Some(image::ImageFormat::Ico),
        "bmp" => Some(image::ImageFormat::Bmp),
        "exr" => Some(image::ImageFormat::OpenExr),
        _ => None,
    }
}

/// Saves JPEG with quality (1-10 → 10-100%)
/// Writes a single page PDF holding the image, one point per pixel, transparency over white.
fn ecrire_pdf(img: &image::DynamicImage, output: &Path) -> Result<(), String> {
    use lopdf::content::{Content, Operation};
    use lopdf::{Document, Object, Stream, dictionary};

    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let rgb = image::RgbImage::from_fn(width, height, |x, y| {
        let p = rgba.get_pixel(x, y).0;
        let alpha = u16::from(p[3]);
        image::Rgb([0, 1, 2].map(|i| ((u16::from(p[i]) * alpha + 255 * (255 - alpha)) / 255) as u8))
    });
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

fn sauvegarder_jpeg(img: &image::DynamicImage, output: &Path, qualite: u32) -> bool {
    use image::codecs::jpeg::JpegEncoder;
    let q = (qualite.clamp(1, 10) * 10) as u8; // 1→10%, 10→100%
    let file = match std::fs::File::create(output) {
        Ok(f) => f,
        Err(e) => {
            crate::log_error(&format!(
                "pic::sauvegarder_jpeg file creation {} : {}",
                output.display(),
                e
            ));
            return false;
        }
    };
    let mut encoder = JpegEncoder::new_with_quality(file, q);
    let rgb = img.to_rgb8();
    match encoder.encode(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    ) {
        Ok(()) => true,
        Err(e) => {
            crate::log_error(&format!(
                "pic::sauvegarder_jpeg encoding failed {} : {}",
                output.display(),
                e
            ));
            false
        }
    }
}

/// Saves WebP, quality through the image crate save (lossless)
fn sauvegarder_webp(img: &image::DynamicImage, output: &Path, _qualite: u32) -> bool {
    // The image crate encodes lossless WebP by default
    match img.save(output) {
        Ok(()) => true,
        Err(e) => {
            crate::log_error(&format!(
                "pic::sauvegarder_webp save failed {} : {}",
                output.display(),
                e
            ));
            false
        }
    }
}

// ════════════════════════════════════════════════════════════════════════
//  ICO — multi-size conversion (PNG-encoded, compatible with all sizes)
// ════════════════════════════════════════════════════════════════════════

/// Converts an image to ICO with the requested sizes.
/// Each entry is PNG-encoded inside the ICO file (universally compatible).
fn convertir_ico_sizes(img: &image::DynamicImage, output: &Path, sizes: &[u32]) -> bool {
    crate::log_info(&format!(
        "pic::convertir_ico_sizes | sizes={:?} | -> {}",
        sizes,
        output.display()
    ));

    // Prepare the PNG entries
    let mut png_entries: Vec<(u32, Vec<u8>)> = Vec::new();
    for &size in sizes {
        let s = size.clamp(1, 768);
        let resized = img.resize_exact(s, s, FilterType::Lanczos3).to_rgba8();
        let mut png_buf: Vec<u8> = Vec::new();
        let cursor = std::io::Cursor::new(&mut png_buf);
        let encoder = image::codecs::png::PngEncoder::new(cursor);
        match encoder.write_image(resized.as_raw(), s, s, image::ExtendedColorType::Rgba8) {
            Ok(()) => {}
            Err(e) => {
                crate::log_error(&format!(
                    "pic::convertir_ico_sizes PNG encode {}x{} : {}",
                    s, s, e
                ));
                return false;
            }
        }
        png_entries.push((s, png_buf));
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
    for (size, png_data) in &png_entries {
        // width/height : 0 means 256 in ICO spec, but for PNG entries
        // values > 255 should be stored as 0
        let wh = if *size >= 256 { 0u8 } else { *size as u8 };
        buf.push(wh); // width
        buf.push(wh); // height
        buf.push(0); // color palette count
        buf.push(0); // reserved
        buf.extend_from_slice(&1u16.to_le_bytes()); // color planes
        buf.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        buf.extend_from_slice(&(png_data.len() as u32).to_le_bytes()); // data size
        buf.extend_from_slice(&data_offset.to_le_bytes()); // data offset
        data_offset += png_data.len() as u32;
    }

    // Append PNG data
    for (_, png_data) in &png_entries {
        buf.extend_from_slice(png_data);
    }

    match std::fs::write(output, &buf) {
        Ok(()) => {
            crate::log_info(&format!(
                "pic::convertir_ico_sizes OK | {} entries | {} bytes",
                n,
                buf.len()
            ));
            true
        }
        Err(e) => {
            crate::log_error(&format!(
                "pic::convertir_ico_sizes write failed {} : {}",
                output.display(),
                e
            ));
            false
        }
    }
}

/// Public entry point for multi-size ICO conversion.
/// `sizes` holds the requested sizes (e.g. [16, 32, 64, 256]).
/// Generates a .ico file with all sizes.
pub fn generer_ico_multi(input: &Path, output: &Path, sizes: &[u32]) -> bool {
    crate::log_info(&format!(
        "pic::generer_ico_multi | sizes={:?} | {:?} -> {}",
        sizes,
        input,
        output.display()
    ));

    // Open according to the input format
    let img = if let Some(ext) = input.extension().and_then(|e| e.to_str()) {
        match ext.to_lowercase().as_str() {
            "svg" => {
                // SVG → rasterize first
                let mut file = match File::open(input) {
                    Ok(f) => f,
                    Err(_) => return false,
                };
                let mut svg_data = Vec::new();
                if file.read_to_end(&mut svg_data).is_err() {
                    return false;
                }
                let opt = resvg::usvg::Options::default();
                let tree = match resvg::usvg::Tree::from_data(
                    &svg_data,
                    &opt,
                    &resvg::usvg::Resolvers::default(),
                ) {
                    Ok(t) => t,
                    Err(_) => return false,
                };
                let size = tree.size();
                let mut pixmap = match resvg::tiny_skia::Pixmap::new(
                    size.width() as u32,
                    size.height() as u32,
                ) {
                    Some(p) => p,
                    None => return false,
                };
                resvg::render(
                    &tree,
                    resvg::tiny_skia::Transform::default(),
                    &mut pixmap.as_mut(),
                );
                let rgba = match image::RgbaImage::from_raw(
                    pixmap.width(),
                    pixmap.height(),
                    pixmap.data().to_vec(),
                ) {
                    Some(i) => i,
                    None => return false,
                };
                image::DynamicImage::ImageRgba8(rgba)
            }
            "psd" => {
                let mut file = match File::open(input) {
                    Ok(f) => f,
                    Err(_) => return false,
                };
                let mut psd_data = Vec::new();
                if file.read_to_end(&mut psd_data).is_err() {
                    return false;
                }
                let psd_file = match psd::Psd::from_bytes(&psd_data) {
                    Ok(p) => p,
                    Err(_) => return false,
                };
                let rgba = match psd_file.flatten_layers_rgba(&|_| true) {
                    Ok(r) => r,
                    Err(_) => return false,
                };
                let img =
                    match image::RgbaImage::from_raw(psd_file.width(), psd_file.height(), rgba) {
                        Some(i) => i,
                        None => return false,
                    };
                image::DynamicImage::ImageRgba8(img)
            }
            "jxl" => match decoder_jxl(input) {
                Some(img) => img,
                None => return false,
            },
            _ => match image::open(input) {
                Ok(img) => img,
                Err(_) => return false,
            },
        }
    } else {
        match image::open(input) {
            Ok(img) => img,
            Err(_) => return false,
        }
    };

    convertir_ico_sizes(&img, output, sizes)
}

/// Format conversion (e.g. PNG -> JPG, WEBP -> PNG)
pub fn convertir(input: &Path, output: &Path) -> bool {
    if let Some(ext) = input.extension().and_then(|e| e.to_str()) {
        match ext.to_lowercase().as_str() {
            "svg" => return convertir_svg(input, output),
            "psd" => return convertir_psd(input, output),
            "jxl" => return convertir_jxl(input, output),
            "dng" | "cr2" | "nef" | "arw" | "orf" | "rw2" => {
                return convertir_raw(input, output);
            }
            _ => {}
        }
    }

    let img = match ouvrir_par_contenu(input) {
        Some(i) => i,
        None => return false,
    };
    let ext_out = output
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext_out == "jxl" {
        return encoder_jxl(&img, output);
    }
    if ext_out == "ico" {
        return convertir_ico_sizes(&img, output, &[256]);
    }
    if ext_out == "jpg" || ext_out == "jpeg" {
        return sauvegarder_jpeg(&img, output, 10);
    }
    if ext_out == "webp" {
        return sauvegarder_webp(&img, output, 10);
    }
    let fmt = detecter_format_image(output);
    let ok = match fmt {
        Some(f) => img.save_with_format(output, f).is_ok(),
        None => img.save(output).is_ok(),
    };
    if !ok {
        crate::log_error(&format!(
            "pic::convertir save failed | {:?} -> {}",
            input,
            output.display()
        ));
    }
    ok
}

/// Reads EXIF metadata (GPS, camera, date)
pub fn lire_exif(input: &Path) -> Vec<String> {
    let mut resultats = Vec::new();
    if let Ok(file) = File::open(input) {
        let mut reader = BufReader::new(file);
        let exifreader = exif::Reader::new();
        if let Ok(exdata) = exifreader.read_from_container(&mut reader) {
            for f in exdata.fields() {
                resultats.push(format!(
                    "{}: {}",
                    f.tag,
                    f.display_value().with_unit(&exdata)
                ));
            }
        }
    }
    resultats
}

/// Removes EXIF by re-saving the bare pixels
pub fn supprimer_exif(input: &Path, output: &Path) -> bool {
    if let Ok(img) = image::open(input) {
        // Saves only the pixel data, ignoring source metadata
        img.save(output).is_ok()
    } else {
        false
    }
}

/// Simple rotation (90, 180, 270)
pub fn pivoter(input: &Path, output: &Path, angle: u32) -> bool {
    crate::log_info(&format!(
        "pic::pivoter | angle={} | {:?} -> {}",
        angle,
        input,
        output.display()
    ));
    match image::open(input) {
        Ok(img) => {
            let rotated = match angle {
                90 => img.rotate90(),
                180 => img.rotate180(),
                270 => img.rotate270(),
                _ => {
                    crate::log_warn(&format!(
                        "pic::pivoter invalid angle {} for {:?}, image unchanged",
                        angle, input
                    ));
                    img
                }
            };
            let ok = rotated.save(output).is_ok();
            if !ok {
                crate::log_error(&format!("pic::pivoter save failed {:?}", output));
            }
            ok
        }
        Err(e) => {
            crate::log_error(&format!("pic::pivoter could not open {:?} : {}", input, e));
            false
        }
    }
}

/// Image cropping, coordinates as a percentage of the image
/// x, y = top-left corner (0-100)
/// width, height = crop dimensions (0-100)
pub fn recadrer(
    input: &Path,
    output: &Path,
    x_pct: u32,
    y_pct: u32,
    width_pct: u32,
    height_pct: u32,
) -> bool {
    crate::log_info(&format!(
        "pic::recadrer | x={}% y={}% w={}% h={}% | {:?} -> {}",
        x_pct,
        y_pct,
        width_pct,
        height_pct,
        input,
        output.display()
    ));
    match image::open(input) {
        Ok(img) => {
            let (img_w, img_h) = (img.width(), img.height());

            // Convert percentages to pixels
            let x = (img_w * x_pct) / 100;
            let y = (img_h * y_pct) / 100;
            let width = (img_w * width_pct) / 100;
            let height = (img_h * height_pct) / 100;

            // Check bounds
            if x + width > img_w || y + height > img_h {
                crate::log_error(&format!(
                    "pic::recadrer crop out of bounds | image={}x{} | crop x={} y={} w={} h={} | {:?}",
                    img_w, img_h, x, y, width, height, input
                ));
                return false;
            }

            let cropped = img.crop_imm(x, y, width, height);
            let ok = cropped.save(output).is_ok();
            if !ok {
                crate::log_error(&format!("pic::recadrer save failed {:?}", output));
            }
            ok
        }
        Err(e) => {
            crate::log_error(&format!("pic::recadrer could not open {:?} : {}", input, e));
            false
        }
    }
}

/// Resizes to a specific width/height in pixels
pub fn redimensionner_pixels(
    input: &Path,
    output: &Path,
    target_width: u32,
    target_height: u32,
) -> bool {
    crate::log_info(&format!(
        "pic::redimensionner_pixels | {}x{} | {:?} -> {}",
        target_width,
        target_height,
        input,
        output.display()
    ));
    match image::open(input) {
        Ok(img) => {
            let resized = img.resize_exact(target_width, target_height, FilterType::Lanczos3);
            let ok = resized.save(output).is_ok();
            if !ok {
                crate::log_error(&format!(
                    "pic::redimensionner_pixels save failed {:?}",
                    output
                ));
            }
            ok
        }
        Err(e) => {
            crate::log_error(&format!(
                "pic::redimensionner_pixels could not open {:?} : {}",
                input, e
            ));
            false
        }
    }
}

/// Resizes to reach a maximum file size (in KB)
/// Shrinks progressively until the target size is reached
pub fn redimensionner_poids(input: &Path, output: &Path, max_size_kb: u32) -> bool {
    crate::log_info(&format!(
        "pic::redimensionner_poids | max={}KB | {:?} -> {}",
        max_size_kb,
        input,
        output.display()
    ));
    let img = match image::open(input) {
        Ok(i) => i,
        Err(e) => {
            crate::log_error(&format!(
                "pic::redimensionner_poids could not open {:?} : {}",
                input, e
            ));
            return false;
        }
    };

    let (orig_w, orig_h) = (img.width(), img.height());
    let max_size_bytes = max_size_kb as u64 * 1024;
    let est_jpeg = output
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
        .unwrap_or(false);

    let taille_fichier = |path: &Path| std::fs::metadata(path).map(|m| m.len()).unwrap_or(u64::MAX);

    // Phase A (JPEG only): lower the quality at unchanged dimensions
    // before touching the image size, which is usually enough
    // without ever visibly shrinking the image.
    if est_jpeg {
        for qualite in (1..=10).rev() {
            if sauvegarder_jpeg(&img, output, qualite) {
                let taille = taille_fichier(output);
                crate::log_info(&format!(
                    "pic::redimensionner_poids quality={} -> {}KB (target={}KB)",
                    qualite * 10,
                    taille / 1024,
                    max_size_kb
                ));
                if taille <= max_size_bytes {
                    return true;
                }
            }
        }
    }

    // Phase B: progressive dimension reduction in 10% steps rather
    // than integer ratios (1/2, 1/3...) which compressed far more
    // than necessary.
    for pourcent in (10..=90).rev().step_by(10) {
        let new_w = (orig_w * pourcent) / 100;
        let new_h = (orig_h * pourcent) / 100;

        if new_w < 10 || new_h < 10 {
            crate::log_warn(&format!(
                "pic::redimensionner_poids too small at {}% ({}x{}) for {:?}",
                pourcent, new_w, new_h, input
            ));
            break;
        }

        let resized = img.resize(new_w, new_h, FilterType::Lanczos3);
        let sauvegarde_ok = if est_jpeg {
            sauvegarder_jpeg(&resized, output, 6) // 60% quality, reasonable once resized
        } else {
            resized.save(output).is_ok()
        };

        if sauvegarde_ok {
            let taille = taille_fichier(output);
            crate::log_info(&format!(
                "pic::redimensionner_poids {}% -> {}KB (target={}KB)",
                pourcent,
                taille / 1024,
                max_size_kb
            ));
            if taille <= max_size_bytes {
                return true;
            }
        }
    }

    // Failure: do not leave an oversized output file while the job is
    // reported as failed, otherwise the caller believes no file was
    // produced while the last (too large) attempt remains on disk.
    let _ = std::fs::remove_file(output);
    crate::log_error(&format!(
        "pic::redimensionner_poids could not reach {}KB for {:?}",
        max_size_kb, input
    ));
    false
}

// === FUNCTIONS FOR SPECIAL FORMATS ===

/// SVG to raster format conversion
fn convertir_svg(input: &Path, output: &Path) -> bool {
    let mut file = match File::open(input) {
        Ok(f) => f,
        Err(_) => return false,
    };

    let mut svg_data = Vec::new();
    if file.read_to_end(&mut svg_data).is_err() {
        return false;
    }

    let opt = resvg::usvg::Options::default();
    let tree =
        match resvg::usvg::Tree::from_data(&svg_data, &opt, &resvg::usvg::Resolvers::default()) {
            Ok(t) => t,
            Err(_) => return false,
        };

    let size = tree.size();
    let mut pixmap = match resvg::tiny_skia::Pixmap::new(size.width() as u32, size.height() as u32)
    {
        Some(p) => p,
        None => return false,
    };

    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );

    // Convert to image::RgbaImage
    let img =
        match image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixmap.data().to_vec()) {
            Some(i) => i,
            None => return false,
        };

    image::DynamicImage::ImageRgba8(img).save(output).is_ok()
}

// === FUNCTIONS FOR THE JXL FORMAT ===

/// Encodes a DynamicImage to JXL via zune-jpegxl (lossless)
fn encoder_jxl(img: &image::DynamicImage, output: &Path) -> bool {
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());
    let pixels = rgba.as_raw();
    let opts = EncoderOptions::new(w as usize, h as usize, ColorSpace::RGBA, BitDepth::Eight);
    let encoder = JxlSimpleEncoder::new(pixels, opts);
    let mut buf: Vec<u8> = Vec::new();
    match encoder.encode(&mut buf) {
        Ok(_) => std::fs::write(output, &buf).is_ok(),
        Err(e) => {
            crate::log_error(&format!("pic::encoder_jxl JXL encoding failed: {:?}", e));
            false
        }
    }
}

/// Decodes JXL to DynamicImage via jxl-oxide
fn decoder_jxl(input: &Path) -> Option<image::DynamicImage> {
    let data = match std::fs::read(input) {
        Ok(d) => d,
        Err(e) => {
            crate::log_error(&format!(
                "pic::decoder_jxl could not read {:?} : {}",
                input, e
            ));
            return None;
        }
    };
    let cursor = std::io::Cursor::new(data);
    let decoder = match jxl_oxide::integration::JxlDecoder::new(cursor) {
        Ok(d) => d,
        Err(e) => {
            crate::log_error(&format!(
                "pic::decoder_jxl decoder init failed {:?} : {}",
                input, e
            ));
            return None;
        }
    };
    match image::DynamicImage::from_decoder(decoder) {
        Ok(img) => Some(img),
        Err(e) => {
            crate::log_error(&format!(
                "pic::decoder_jxl decoding failed {:?} : {}",
                input, e
            ));
            None
        }
    }
}

/// JXL to standard format conversion (PNG, JPG, etc.)
fn convertir_jxl(input: &Path, output: &Path) -> bool {
    match decoder_jxl(input) {
        Some(img) => {
            if output
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("jxl"))
                .unwrap_or(false)
            {
                return encoder_jxl(&img, output);
            }
            img.save(output).is_ok()
        }
        None => false,
    }
}

/// JXL compression with quality (decodes then re-encodes without resizing)
fn compresser_jxl_qualite(input: &Path, output: &Path, _qualite: u32) -> bool {
    match decoder_jxl(input) {
        Some(img) => {
            if output
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("jxl"))
                .unwrap_or(false)
            {
                return encoder_jxl(&img, output);
            }
            img.save(output).is_ok()
        }
        None => false,
    }
}
/// RAW to standard format conversion
fn convertir_raw(input: &Path, output: &Path) -> bool {
    let mut file = match File::open(input) {
        Ok(f) => f,
        Err(_) => return false,
    };

    let decoded = match rawloader::decode(&mut file) {
        Ok(d) => d,
        Err(_) => return false,
    };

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
        return false;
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

    let img = match image::RgbImage::from_raw(width as u32, height as u32, rgb) {
        Some(i) => i,
        None => return false,
    };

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

    image::DynamicImage::ImageRgb8(recadre).save(output).is_ok()
}

/// RAW compression (decodes without resizing)
fn compresser_raw(input: &Path, output: &Path) -> bool {
    convertir_raw(input, output)
}

/// PSD to standard format conversion
fn convertir_psd(input: &Path, output: &Path) -> bool {
    let mut file = match File::open(input) {
        Ok(f) => f,
        Err(_) => return false,
    };

    let mut psd_data = Vec::new();
    if file.read_to_end(&mut psd_data).is_err() {
        return false;
    }

    let psd_file = match psd::Psd::from_bytes(&psd_data) {
        Ok(p) => p,
        Err(_) => return false,
    };

    // Get the composite image (flatten)
    let rgba = match psd_file.flatten_layers_rgba(&|_| true) {
        Ok(r) => r,
        Err(_) => return false,
    };

    let img = match image::RgbaImage::from_raw(psd_file.width(), psd_file.height(), rgba) {
        Some(i) => i,
        None => return false,
    };

    image::DynamicImage::ImageRgba8(img).save(output).is_ok()
}

// ════════════════════════════════════════════════════════════════════════
//  JXL BATCH — replaces oxyj.ps1, oxyjf.ps1, oxyjp.ps1
// ════════════════════════════════════════════════════════════════════════

/// Source extensions for JXL conversion
fn est_source_jxl(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "png" | "webp")
}

/// Converts an image file to lossless JXL (in place, next to the source file).
/// Skips if the .jxl already exists. (oxyj.ps1)
pub fn convertir_jxl_lossless(input: &Path) -> Result<(), String> {
    let out = input.with_extension("jxl");
    if out.exists() {
        return Ok(()); // already converted
    }

    crate::log_info(&format!(
        "pic::convertir_jxl_lossless | {:?} -> {:?}",
        input, out
    ));

    let img = image::open(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    if encoder_jxl(&img, &out) {
        Ok(())
    } else {
        Err(format!("JXL encoding failed for {:?}", input))
    }
}

/// Converts to JXL into a separate "{folder} jxl" folder.
/// Tries direct encoding first, then falls back to pixel mode. (oxyjf.ps1)
pub fn convertir_jxl_dossier(input: &Path) -> Result<(), String> {
    let parent = input.parent().ok_or("No parent folder")?;
    let dir_name = parent
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    // Do not process files already inside a " jxl" folder
    if dir_name.ends_with(" jxl") {
        return Ok(());
    }

    let jxl_dir = parent
        .parent()
        .unwrap_or(parent)
        .join(format!("{} jxl", dir_name));

    if !jxl_dir.exists() {
        std::fs::create_dir_all(&jxl_dir)
            .map_err(|e| format!("Could not create {:?}: {}", jxl_dir, e))?;
    }

    let stem = input
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let out = jxl_dir.join(format!("{}.jxl", stem));

    if out.exists() {
        return Ok(());
    }

    crate::log_info(&format!(
        "pic::convertir_jxl_dossier | {:?} -> {:?}",
        input, out
    ));

    let img = image::open(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    if encoder_jxl(&img, &out) {
        Ok(())
    } else {
        Err(format!("JXL encoding failed for {:?}", input))
    }
}

/// Converts to JXL through a PNG pivot (for problematic files). (oxyjp.ps1)
/// Decodes the image with the image crate (equivalent of System.Drawing in the PS1),
/// saves a temporary PNG, then encodes to JXL.
pub fn convertir_jxl_pivot(input: &Path) -> Result<(), String> {
    let stem = input
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let parent = input.parent().ok_or("No parent folder")?;
    let out = parent.join(format!("{}_pivot.jxl", stem));

    if out.exists() {
        return Ok(());
    }

    crate::log_info(&format!(
        "pic::convertir_jxl_pivot | {:?} -> {:?}",
        input, out
    ));

    // Load with the image crate (equivalent of System.Drawing.Bitmap)
    let img = image::open(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    // Save as temporary PNG (clean pivot format)
    let temp_png = std::env::temp_dir().join(format!("oxytools_pivot_{}.png", stem));
    img.save(&temp_png)
        .map_err(|e| format!("Could not save pivot PNG: {}", e))?;

    // Reopen the clean PNG and encode to JXL
    let clean_img =
        image::open(&temp_png).map_err(|e| format!("Could not reopen pivot PNG: {}", e))?;

    let result = if encoder_jxl(&clean_img, &out) {
        Ok(())
    } else {
        Err(format!("Pivot JXL encoding failed for {:?}", input))
    };

    // Cleanup
    let _ = std::fs::remove_file(&temp_png);
    result
}

/// Recursively collects image files (jpg, png, webp) in a folder.
pub fn collecter_sources_jxl(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut result = Vec::new();
    collecter_sources_jxl_inner(dir, &mut result);
    result
}

fn collecter_sources_jxl_inner(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // Skip " jxl" folders already created
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                if !name.ends_with(" jxl") {
                    collecter_sources_jxl_inner(&path, out);
                }
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str())
                && est_source_jxl(&ext.to_lowercase())
            {
                out.push(path);
            }
        }
    }
}

// ════════════════════════════════════════════════════════════════════════
//  IMAGE WATERMARK — semi-transparent diagonal text
// ════════════════════════════════════════════════════════════════════════

/// Adds a diagonal text watermark at the center of the image.
/// taille = text size in pixels, opacite = 0.0..1.0
/// Renders text through resvg with a real system font (accents/Unicode handled
/// natively, unlike a homemade bitmap font) and returns an RGBA image with a
/// transparent background, just large enough to hold the text.
/// System font database, loaded only once for the whole process:
/// reloading it on every rendre_texte_svg() call was needlessly slow
/// (and the slowness could add up on each watermark/meme/html_to_image).
static FONT_RESOLVER: std::sync::OnceLock<resvg::usvg::FontdbResolver> = std::sync::OnceLock::new();

fn font_resolver() -> &'static resvg::usvg::FontdbResolver {
    FONT_RESOLVER.get_or_init(|| {
        resvg::usvg::FontdbResolver::new(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            db
        })
    })
}

fn rendre_texte_svg(texte: &str, taille: f32, couleur_hex: &str) -> Option<image::RgbaImage> {
    let echappe = texte
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    // Generous estimate of the required canvas size, resvg naturally
    // clips the empty areas, so a generous estimate is enough.
    let largeur = (texte.chars().count() as f32 * taille * 0.65)
        .ceil()
        .max(1.0) as u32
        + 10;
    let hauteur = (taille * 1.5).ceil() as u32 + 10;

    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{largeur}" height="{hauteur}">
<text x="5" y="{baseline}" font-family="sans-serif" font-size="{taille}" fill="{couleur_hex}">{echappe}</text>
</svg>"#,
        baseline = (taille * 1.0).ceil() as u32,
    );

    let opt = resvg::usvg::Options::default();
    let resolvers = resvg::usvg::Resolvers {
        font: font_resolver(),
        ..Default::default()
    };

    let tree = resvg::usvg::Tree::from_str(&svg, &opt, &resolvers).ok()?;
    let size = tree.size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width() as u32, size.height() as u32)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::default(),
        &mut pixmap.as_mut(),
    );

    image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixmap.data().to_vec())
}

/// Composites a text image (transparent background) onto a base image at the
/// given position, applying an additional global opacity.
fn composer_texte(
    base: &mut image::RgbaImage,
    texte_img: &image::RgbaImage,
    x: u32,
    y: u32,
    opacite: f32,
) {
    let (bw, bh) = (base.width(), base.height());
    for (tx, ty, px) in texte_img.enumerate_pixels() {
        let alpha = ((px[3] as f32) * opacite.clamp(0.0, 1.0)) as u8;
        if alpha == 0 {
            continue;
        }
        let dx = x + tx;
        let dy = y + ty;
        if dx < bw && dy < bh {
            let dest = base.get_pixel_mut(dx, dy);
            dest[0] = blend_channel(dest[0], px[0], alpha);
            dest[1] = blend_channel(dest[1], px[1], alpha);
            dest[2] = blend_channel(dest[2], px[2], alpha);
        }
    }
}

pub fn watermark(input: &Path, output: &Path, texte: &str, taille: f32, opacite: f32) -> bool {
    crate::log_info(&format!(
        "pic::watermark | text='{}' size={} opacity={} | {:?} -> {}",
        texte,
        taille,
        opacite,
        input,
        output.display()
    ));
    let img = match image::open(input) {
        Ok(i) => i,
        Err(e) => {
            crate::log_error(&format!(
                "pic::watermark could not open {:?} : {}",
                input, e
            ));
            return false;
        }
    };
    let mut rgba = img.to_rgba8();
    let (w, h) = (rgba.width(), rgba.height());

    let texte_img = match rendre_texte_svg(texte, taille, "#ffffff") {
        Some(t) => t,
        None => {
            crate::log_error("pic::watermark text rendering failed");
            return false;
        }
    };
    let (tw, th) = (texte_img.width(), texte_img.height());
    let start_x = w.saturating_sub(tw) / 2;
    let start_y = h.saturating_sub(th) / 2;

    // Semi-transparent grey rectangle behind the text, for readability
    let alpha = (opacite.clamp(0.0, 1.0) * 255.0) as u8;
    let bg_alpha = alpha / 3;
    for dy in 0..th.min(h) {
        for dx in 0..tw.min(w) {
            let px = start_x + dx;
            let py = start_y + dy;
            if px < w && py < h {
                let pixel = rgba.get_pixel_mut(px, py);
                pixel[0] = blend_channel(pixel[0], 128, bg_alpha);
                pixel[1] = blend_channel(pixel[1], 128, bg_alpha);
                pixel[2] = blend_channel(pixel[2], 128, bg_alpha);
            }
        }
    }

    composer_texte(&mut rgba, &texte_img, start_x, start_y, opacite);

    image::DynamicImage::ImageRgba8(rgba).save(output).is_ok()
}

fn blend_channel(bg: u8, fg: u8, alpha: u8) -> u8 {
    let a = alpha as u16;
    let result = (fg as u16 * a + bg as u16 * (255 - a)) / 255;
    result as u8
}

// ════════════════════════════════════════════════════════════════════════
//  MEME GENERATOR — text at the top and bottom of an image
// ════════════════════════════════════════════════════════════════════════

/// Adds meme-style text (top + bottom) on the image.
/// Black bar with white text, classic style.
pub fn meme(input: &Path, output: &Path, top_text: &str, bottom_text: &str) -> bool {
    crate::log_info(&format!(
        "pic::meme | top='{}' bottom='{}' | {:?} -> {}",
        top_text,
        bottom_text,
        input,
        output.display()
    ));
    let img = match image::open(input) {
        Ok(i) => i,
        Err(e) => {
            crate::log_error(&format!("pic::meme could not open {:?} : {}", input, e));
            return false;
        }
    };

    let (w, h) = (img.width(), img.height());
    let bar_h = (h / 8).max(40);
    let new_h = h
        + if !top_text.is_empty() { bar_h } else { 0 }
        + if !bottom_text.is_empty() { bar_h } else { 0 };

    let mut canvas = image::RgbaImage::from_pixel(w, new_h, image::Rgba([0, 0, 0, 255]));
    let top_offset = if !top_text.is_empty() { bar_h } else { 0 };

    // Copy the original image in the middle
    image::imageops::overlay(&mut canvas, &img.to_rgba8(), 0, top_offset as i64);

    // Draw the top text
    if !top_text.is_empty() {
        draw_meme_text(&mut canvas, top_text, w, 0, bar_h);
    }

    // Draw the bottom text
    if !bottom_text.is_empty() {
        let y_start = top_offset + h;
        draw_meme_text(&mut canvas, bottom_text, w, y_start, bar_h);
    }

    image::DynamicImage::ImageRgba8(canvas).save(output).is_ok()
}

/// Draws centered text in a band of the image (black background, white text)
fn draw_meme_text(
    canvas: &mut image::RgbaImage,
    text: &str,
    width: u32,
    y_start: u32,
    bar_height: u32,
) {
    let taille = (bar_height as f32 * 0.6).max(10.0);
    let texte_img = match rendre_texte_svg(text, taille, "#ffffff") {
        Some(t) => t,
        None => return,
    };
    let (tw, th) = (texte_img.width(), texte_img.height());
    let x_start = width.saturating_sub(tw) / 2;
    let y_center = y_start + bar_height.saturating_sub(th) / 2;
    composer_texte(canvas, &texte_img, x_start, y_center, 1.0);
}

// ════════════════════════════════════════════════════════════════════════
//  UPSCALE — enlargement by interpolation (nearest / lanczos)
// ════════════════════════════════════════════════════════════════════════

/// Enlarges the image by an integer factor (2x, 3x, 4x).
/// Uses Lanczos3 for decent quality.
pub fn upscale(input: &Path, output: &Path, factor: u32) -> bool {
    let factor = factor.clamp(2, 8);
    crate::log_info(&format!(
        "pic::upscale | factor={}x | {:?} -> {}",
        factor,
        input,
        output.display()
    ));
    match image::open(input) {
        Ok(img) => {
            let new_w = img.width() * factor;
            let new_h = img.height() * factor;
            let upscaled = img.resize_exact(new_w, new_h, FilterType::Lanczos3);
            let ok = upscaled.save(output).is_ok();
            if !ok {
                crate::log_error(&format!("pic::upscale save failed {:?}", output));
            }
            ok
        }
        Err(e) => {
            crate::log_error(&format!("pic::upscale could not open {:?} : {}", input, e));
            false
        }
    }
}

// ════════════════════════════════════════════════════════════════════════
//  HTML TO IMAGE — converts an HTML file to a PNG image
// ════════════════════════════════════════════════════════════════════════

/// Converts an HTML file to a PNG image by rendering the HTML as styled text.
/// Simple approach without a browser: extracts the text and renders it on a canvas.
pub fn html_to_image(input: &Path, output: &Path, width: u32) -> bool {
    crate::log_info(&format!(
        "pic::html_to_image | width={} | {:?} -> {}",
        width,
        input,
        output.display()
    ));

    let html = match std::fs::read_to_string(input) {
        Ok(h) => h,
        Err(e) => {
            crate::log_error(&format!(
                "pic::html_to_image could not read {:?} : {}",
                input, e
            ));
            return false;
        }
    };

    // Extract the raw text from the HTML
    let text = strip_html_tags(&html);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();

    let scale = 2u32;
    let char_w = 6 * scale;
    let char_h = 7 * scale;
    let line_h = char_h + 4 * scale;
    let margin = 20u32;
    let max_chars = ((width - 2 * margin) / char_w) as usize;

    // Word-wrap the lines
    let mut wrapped: Vec<String> = Vec::new();
    for line in &lines {
        if line.len() <= max_chars {
            wrapped.push(line.to_string());
        } else {
            let mut remaining = *line;
            while !remaining.is_empty() {
                if remaining.len() <= max_chars {
                    wrapped.push(remaining.to_string());
                    break;
                }
                let cut = remaining[..max_chars].rfind(' ').unwrap_or(max_chars);
                wrapped.push(remaining[..cut].to_string());
                remaining = remaining[cut..].trim_start();
            }
        }
    }

    let img_h = (wrapped.len() as u32 * line_h + 2 * margin).max(100);
    let mut canvas = image::RgbaImage::from_pixel(width, img_h, image::Rgba([255, 255, 255, 255]));

    // Draw each line with a real system font (accents/Unicode handled natively)
    let taille = char_h as f32;
    for (li, line) in wrapped.iter().enumerate() {
        let y = margin + li as u32 * line_h;
        if let Some(ligne_img) = rendre_texte_svg(line, taille, "#000000") {
            composer_texte(&mut canvas, &ligne_img, margin, y, 1.0);
        }
    }

    image::DynamicImage::ImageRgba8(canvas).save(output).is_ok()
}

/// Removes HTML tags and returns the raw text
fn strip_html_tags(html: &str) -> String {
    let mut result = String::new();
    let mut in_tag = false;
    let mut prev_was_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
                prev_was_tag = true;
            }
            '>' => {
                in_tag = false;
                if prev_was_tag {
                    result.push('\n');
                    prev_was_tag = false;
                }
            }
            _ if !in_tag => {
                result.push(ch);
                prev_was_tag = false;
            }
            _ => {}
        }
    }
    result
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}
