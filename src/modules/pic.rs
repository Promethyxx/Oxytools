use image::imageops::FilterType;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageEncoder};
use std::fs::File;
use std::io::BufReader;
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

/// Quality of the JPEG files written by the editing actions
const QUALITE_RETOUCHE: u8 = 95;

fn extension_de(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}

/// Extension an edited image keeps: its own when it can be written, PNG otherwise
pub fn format_conserve(input: &Path) -> String {
    let ext = extension_de(input);
    match ext.as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "tif" | "tiff" | "bmp" | "exr" | "jxl" => ext,
        // Cannot be written: photos go to JPEG
        "heic" | "heif" => "jpg".into(),
        _ => "png".into(),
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
    let res = transformer(input, output, pourcent_qualite(qualite), Ok);
    journaliser("compresser", input, res)
}

/// 1→10%, 10→100%
fn pourcent_qualite(qualite: u32) -> u8 {
    (qualite.clamp(1, 10) * 10) as u8
}

fn journaliser(action: &str, input: &Path, res: Result<(), String>) -> bool {
    match res {
        Ok(()) => true,
        Err(e) => {
            crate::log_error(&format!("pic::{action} failed | {:?}: {}", input, e));
            false
        }
    }
}

/// Opens an image, detecting the format by content (ignores the extension)
/// and applying the EXIF orientation
fn ouvrir_image(input: &Path) -> image::ImageResult<DynamicImage> {
    let mut decoder = image::ImageReader::open(input)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(img)
}

/// Opens every supported input, including the formats the image crate cannot read
fn charger(input: &Path) -> Result<DynamicImage, String> {
    match extension_de(input).as_str() {
        "svg" => decoder_svg(input),
        "psd" => decoder_psd(input),
        "jxl" => decoder_jxl(input),
        "heic" | "heif" => decoder_heic(input),
        "dng" | "cr2" | "nef" | "arw" | "orf" | "rw2" => decoder_raw(input),
        _ => ouvrir_image(input).map_err(|e| e.to_string()),
    }
}

/// Metadata carried over to an edited image
#[derive(Clone, Default)]
struct Meta {
    exif: Option<Vec<u8>>,
    icc: Option<Vec<u8>>,
}

/// Writes the image in the format named by the output extension; JPEG, PNG and WebP
/// receive the metadata. A quality of 100 makes a WebP lossless.
fn enregistrer(img: &DynamicImage, output: &Path, qualite: u8, meta: Meta) -> Result<(), String> {
    let creer = || {
        File::create(output)
            .map(std::io::BufWriter::new)
            .map_err(|e| e.to_string())
    };
    match extension_de(output).as_str() {
        "pdf" => ecrire_pdf(img, output),
        "jxl" => encoder_jxl(img, output),
        "ico" => ecrire_ico(img, output, &[(256, 256)]),
        "jpg" | "jpeg" => sauvegarder_jpeg(img, output, qualite, meta),
        "webp" if qualite < 100 => ecrire_webp_avec_perte(img, output, qualite, meta),
        "webp" => ecrire_avec(
            &DynamicImage::ImageRgba8(img.to_rgba8()),
            image::codecs::webp::WebPEncoder::new_lossless(creer()?),
            meta,
        ),
        "png" => ecrire_avec(img, image::codecs::png::PngEncoder::new(creer()?), meta),
        _ => match detecter_format_image(output) {
            Some(f) => img.save_with_format(output, f).map_err(|e| e.to_string()),
            None => img.save(output).map_err(|e| e.to_string()),
        },
    }
}

fn ajouter_meta(encoder: &mut impl ImageEncoder, meta: Meta) -> Result<(), String> {
    if let Some(exif) = meta.exif {
        encoder.set_exif_metadata(exif).map_err(|e| e.to_string())?;
    }
    if let Some(icc) = meta.icc {
        encoder.set_icc_profile(icc).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn ecrire_avec(
    img: &DynamicImage,
    mut encoder: impl ImageEncoder,
    meta: Meta,
) -> Result<(), String> {
    ajouter_meta(&mut encoder, meta)?;
    img.write_with_encoder(encoder).map_err(|e| e.to_string())
}

fn ecrire_webp_avec_perte(
    img: &DynamicImage,
    output: &Path,
    qualite: u8,
    meta: Meta,
) -> Result<(), String> {
    let mut encoder = webp_lossy::Encoder::new(webp_lossy::Config::new(f32::from(qualite)));
    if let Some(exif) = meta.exif {
        encoder.set_exif(exif);
    }
    if let Some(icc) = meta.icc {
        encoder.set_icc_profile(icc);
    }
    let data = encoder
        .encode_rgba(img.width(), img.height(), img.to_rgba8().as_raw())
        .map_err(|e| e.to_string())?;
    std::fs::write(output, data).map_err(|e| e.to_string())
}

fn webp_avec_perte(input: &Path) -> bool {
    std::fs::read(input).is_ok_and(|d| d.starts_with(b"RIFF") && d.windows(4).any(|w| w == b"VP8 "))
}

/// Edits keep a lossless source lossless when writing WebP
fn qualite_de_sortie(input: &Path, output: &Path, qualite: u8) -> u8 {
    if qualite == QUALITE_RETOUCHE && extension_de(output) == "webp" && !webp_avec_perte(input) {
        100
    } else {
        qualite
    }
}

/// Loads the input, applies the operation and saves; an animation keeps all its frames
fn transformer(
    input: &Path,
    output: &Path,
    qualite: u8,
    operation: impl Fn(DynamicImage) -> Result<DynamicImage, String>,
) -> Result<(), String> {
    let qualite = qualite_de_sortie(input, output, qualite);
    if let Some(images) = lire_animation(input, output)? {
        return ecrire_animation(images, output, qualite, metadonnees(input), operation);
    }
    enregistrer(
        &operation(charger(input)?)?,
        output,
        qualite,
        metadonnees(input),
    )
}

fn format_reel(input: &Path) -> Option<image::ImageFormat> {
    image::ImageReader::open(input)
        .and_then(|r| r.with_guessed_format())
        .ok()?
        .format()
}

/// The frames of an animated GIF, WebP or PNG, when the output can hold them too
fn lire_animation(input: &Path, output: &Path) -> Result<Option<Vec<image::Frame>>, String> {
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
fn ecrire_animation(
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

fn animation_gif(suite: Vec<(image::RgbaImage, u32)>) -> Result<Vec<u8>, String> {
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

fn animation_webp(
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

fn animation_png(suite: &[(image::RgbaImage, u32)]) -> Result<Vec<u8>, String> {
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
fn effacer_entre_images(gif: &mut [u8]) {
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

/// Flattens the transparency over white, for the formats without an alpha channel
fn sur_blanc(img: &DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let p = rgba.get_pixel(x, y).0;
        let alpha = u16::from(p[3]);
        image::Rgb([0, 1, 2].map(|i| ((u16::from(p[i]) * alpha + 255 * (255 - alpha)) / 255) as u8))
    })
}

/// Writes a single page PDF holding the image, one point per pixel, transparency over white.
fn ecrire_pdf(img: &image::DynamicImage, output: &Path) -> Result<(), String> {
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

fn sauvegarder_jpeg(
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
fn ecrire_ico(img: &DynamicImage, output: &Path, sizes: &[(u32, u32)]) -> Result<(), String> {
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
pub fn generer_ico_multi(input: &Path, output: &Path, sizes: &[(u32, u32)]) -> bool {
    crate::log_info(&format!(
        "pic::generer_ico_multi | sizes={:?} | {:?} -> {}",
        sizes,
        input,
        output.display()
    ));
    let res = charger(input).and_then(|img| ecrire_ico(&img, output, sizes));
    journaliser("generer_ico_multi", input, res)
}

/// Format conversion (e.g. PNG -> JPG, WEBP -> PNG)
pub fn convertir(input: &Path, output: &Path) -> bool {
    let res = transformer(input, output, 100, Ok);
    journaliser("convertir", input, res)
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

/// Removes the metadata. A JPEG is cleaned without re-encoding its pixels.
pub fn supprimer_exif(input: &Path, output: &Path) -> bool {
    let res = if matches!(extension_de(input).as_str(), "jpg" | "jpeg")
        && matches!(extension_de(output).as_str(), "jpg" | "jpeg")
        && format_reel(input) == Some(image::ImageFormat::Jpeg)
    {
        nettoyer_fichier_jpeg(input, output)
    } else {
        reecrire_sans_exif(input, output)
    };
    journaliser("supprimer_exif", input, res)
}

fn reecrire_sans_exif(input: &Path, output: &Path) -> Result<(), String> {
    let qualite = qualite_de_sortie(input, output, QUALITE_RETOUCHE);
    let meta = Meta {
        exif: None,
        ..metadonnees(input)
    };
    match lire_animation(input, output)? {
        Some(images) => ecrire_animation(images, output, qualite, meta, Ok),
        None => enregistrer(&charger(input)?, output, qualite, meta),
    }
}

fn nettoyer_fichier_jpeg(input: &Path, output: &Path) -> Result<(), String> {
    let orientation = image::ImageReader::open(input)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| e.to_string())?
        .into_decoder()
        .and_then(|mut d| d.orientation())
        .map_err(|e| e.to_string())?;
    let data = std::fs::read(input).map_err(|e| e.to_string())?;
    let propre = nettoyer_jpeg(&data, orientation.to_exif()).ok_or("malformed JPEG")?;
    std::fs::write(output, propre).map_err(|e| e.to_string())
}

/// Copies a JPEG without its metadata segments. The colour profile stays, and so does the
/// orientation, alone in a new EXIF block. Anything after the end of the image is dropped.
fn nettoyer_jpeg(data: &[u8], orientation: u8) -> Option<Vec<u8>> {
    let mut propre = data.get(..2).filter(|d| *d == [0xFF, 0xD8])?.to_vec();
    if orientation > 1 {
        propre.extend_from_slice(&[0xFF, 0xE1, 0x00, 0x22]);
        propre.extend_from_slice(b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01");
        propre.extend_from_slice(&[0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, orientation, 0, 0]);
        propre.extend_from_slice(&[0; 4]);
    }
    let mut pos = 2;
    loop {
        if *data.get(pos)? != 0xFF {
            return None;
        }
        let marker = *data.get(pos + 1)?;
        match marker {
            0xFF => {
                pos += 1;
                continue;
            }
            0xD9 => {
                propre.extend_from_slice(&[0xFF, 0xD9]);
                return Some(propre);
            }
            _ => {}
        }
        let longueur = usize::from(u16::from_be_bytes([
            *data.get(pos + 2)?,
            *data.get(pos + 3)?,
        ]));
        let fin = pos + 2 + longueur;
        let segment = data.get(pos..fin)?;
        let contenu = segment.get(4..)?;
        let garder = match marker {
            0xE0 => !contenu.starts_with(b"JFXX"),
            0xE2 => contenu.starts_with(b"ICC_PROFILE\0"),
            0xEE => true,
            0xE1..=0xEF | 0xFE => false,
            _ => true,
        };
        if garder {
            propre.extend_from_slice(segment);
        }
        pos = fin;
        if marker == 0xDA {
            // Entropy coded data runs up to the next marker that is not a restart
            let suite = data.get(pos..)?;
            let taille = suite
                .windows(2)
                .position(|w| w[0] == 0xFF && !matches!(w[1], 0x00 | 0xFF | 0xD0..=0xD7))?;
            propre.extend_from_slice(&suite[..taille]);
            pos += taille;
        }
    }
}

/// What an edited image takes from its source. The orientation is reset since the pixels
/// are already turned, and the thumbnail is erased since it still shows the original.
fn metadonnees(input: &Path) -> Meta {
    // The HEIC colours are converted to sRGB, so its profile no longer applies
    if matches!(extension_de(input).as_str(), "heic" | "heif") {
        let exif = File::open(input).ok().and_then(|f| {
            let exif = exif::Reader::new()
                .read_from_container(&mut BufReader::new(f))
                .ok()?;
            preparer_exif(exif.buf().to_vec())
        });
        return Meta { exif, icc: None };
    }
    let Some(mut decoder) = image::ImageReader::open(input)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.into_decoder().ok())
    else {
        return Meta::default();
    };
    Meta {
        exif: decoder
            .exif_metadata()
            .ok()
            .flatten()
            .and_then(preparer_exif),
        // A grey or CMYK profile would not match the RGB pixels written
        icc: decoder
            .icc_profile()
            .ok()
            .flatten()
            .filter(|p| p.get(16..20) == Some(b"RGB ")),
    }
}

fn preparer_exif(mut exif: Vec<u8>) -> Option<Vec<u8>> {
    let _ = image::metadata::Orientation::remove_from_exif_chunk(&mut exif);
    effacer_vignette(&mut exif)?;
    Some(exif)
}

/// Erases the second TIFF directory and the thumbnail it points to
fn effacer_vignette(exif: &mut [u8]) -> Option<()> {
    let petit_boutiste = exif.get(..2)? == b"II";
    let lire = |d: &[u8], pos: usize, taille: usize| -> Option<usize> {
        let octets = d.get(pos..pos.checked_add(taille)?)?;
        let ajouter = |total: usize, octet: &u8| (total << 8) | usize::from(*octet);
        Some(if petit_boutiste {
            octets.iter().rev().fold(0, ajouter)
        } else {
            octets.iter().fold(0, ajouter)
        })
    };
    let ifd0 = lire(exif, 4, 4)?;
    let pointeur = ifd0.checked_add(2 + 12 * lire(exif, ifd0, 2)?)?;
    let ifd1 = lire(exif, pointeur, 4)?;
    if ifd1 == 0 {
        return Some(());
    }
    let entrees = lire(exif, ifd1, 2)?;
    let (mut debut, mut taille) = (0, 0);
    for i in 0..entrees {
        let entree = ifd1 + 2 + 12 * i;
        match lire(exif, entree, 2)? {
            0x0201 => debut = lire(exif, entree + 8, 4)?,
            0x0202 => taille = lire(exif, entree + 8, 4)?,
            _ => {}
        }
    }
    for (from, len) in [(debut, taille), (ifd1, 2 + 12 * entrees), (pointeur, 4)] {
        let to = from.saturating_add(len).min(exif.len());
        exif.get_mut(from..to)?.fill(0);
    }
    Some(())
}

/// Simple rotation (90, 180, 270)
pub fn pivoter(input: &Path, output: &Path, angle: u32) -> bool {
    crate::log_info(&format!(
        "pic::pivoter | angle={} | {:?} -> {}",
        angle,
        input,
        output.display()
    ));
    if !matches!(angle, 90 | 180 | 270) {
        crate::log_warn(&format!(
            "pic::pivoter invalid angle {} for {:?}, image unchanged",
            angle, input
        ));
    }
    let res = transformer(input, output, QUALITE_RETOUCHE, |img| {
        Ok(match angle {
            90 => img.rotate90(),
            180 => img.rotate180(),
            270 => img.rotate270(),
            _ => img,
        })
    });
    journaliser("pivoter", input, res)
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
    let res = transformer(input, output, QUALITE_RETOUCHE, |img| {
        let (img_w, img_h) = (img.width(), img.height());

        // Convert percentages to pixels
        let x = (img_w * x_pct) / 100;
        let y = (img_h * y_pct) / 100;
        let width = (img_w * width_pct) / 100;
        let height = (img_h * height_pct) / 100;

        // Check bounds
        if x + width > img_w || y + height > img_h {
            return Err(format!(
                "crop out of bounds | image={img_w}x{img_h} | crop x={x} y={y} w={width} h={height}"
            ));
        }
        Ok(img.crop_imm(x, y, width, height))
    });
    journaliser("recadrer", input, res)
}

/// Target dimensions; a zero side follows the aspect ratio of the image
fn dimensions_cibles(img: &DynamicImage, width: u32, height: u32) -> (u32, u32) {
    let proportion = |cote: u32, de: u32, vers: u32| {
        let valeur = (u64::from(cote) * u64::from(vers) + u64::from(de) / 2) / u64::from(de.max(1));
        u32::try_from(valeur).unwrap_or(u32::MAX).max(1)
    };
    match (width, height) {
        (0, 0) => (img.width(), img.height()),
        (w, 0) => (w, proportion(img.height(), img.width(), w)),
        (0, h) => (proportion(img.width(), img.height(), h), h),
        (w, h) => (w, h),
    }
}

/// Resizes to a specific width/height in pixels; 0 keeps the aspect ratio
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
    let res = redimensionner(input, output, target_width, target_height, QUALITE_RETOUCHE);
    journaliser("redimensionner_pixels", input, res)
}

/// Resizes then saves with the given quality (1-10)
pub fn convertir_redimensionne(
    input: &Path,
    output: &Path,
    width: u32,
    height: u32,
    qualite: u32,
) -> bool {
    let res = redimensionner(input, output, width, height, pourcent_qualite(qualite));
    journaliser("convertir_redimensionne", input, res)
}

fn redimensionner(
    input: &Path,
    output: &Path,
    width: u32,
    height: u32,
    qualite: u8,
) -> Result<(), String> {
    transformer(input, output, qualite, |img| {
        let (w, h) = dimensions_cibles(&img, width, height);
        Ok(img.resize_exact(w, h, FilterType::Lanczos3))
    })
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
    let max_size_bytes = max_size_kb as u64 * 1024;
    let taille_fichier = |path: &Path| std::fs::metadata(path).map(|m| m.len()).unwrap_or(u64::MAX);

    // Already small enough in the right format: nothing to re-encode
    if extension_de(input) == extension_de(output) && taille_fichier(input) <= max_size_bytes {
        return journaliser(
            "redimensionner_poids",
            input,
            std::fs::copy(input, output)
                .map(drop)
                .map_err(|e| e.to_string()),
        );
    }

    let img = match charger(input) {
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
    let animation = match lire_animation(input, output) {
        Ok(a) => a,
        Err(e) => {
            crate::log_error(&format!(
                "pic::redimensionner_poids could not read {:?} : {}",
                input, e
            ));
            return false;
        }
    };
    let avec_perte =
        animation.is_none() && matches!(extension_de(output).as_str(), "jpg" | "jpeg" | "webp");
    let mut meta = metadonnees(input);
    // A large EXIF block would eat the whole budget
    meta.exif = meta.exif.filter(|e| (e.len() as u64) < max_size_bytes / 10);

    // Phase A (JPEG and WebP): lower the quality at unchanged dimensions
    // before touching the image size, which is usually enough
    // without ever visibly shrinking the image.
    if avec_perte {
        for qualite in (1..=10).rev() {
            if enregistrer(&img, output, pourcent_qualite(qualite), meta.clone()).is_ok() {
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
    // than necessary. A lossy format was already tried at full size in phase A.
    let depart = if avec_perte { 9 } else { 10 };
    for pourcent in (1..=depart).rev().map(|p| p * 10) {
        let new_w = (orig_w * pourcent) / 100;
        let new_h = (orig_h * pourcent) / 100;

        if pourcent < 100 && (new_w < 10 || new_h < 10) {
            crate::log_warn(&format!(
                "pic::redimensionner_poids too small at {}% ({}x{}) for {:?}",
                pourcent, new_w, new_h, input
            ));
            break;
        }

        let reduire = |i: DynamicImage| {
            Ok(if pourcent == 100 {
                i
            } else {
                i.resize(new_w, new_h, FilterType::Lanczos3)
            })
        };
        // 60% quality, reasonable once resized
        let sauvegarde = match &animation {
            Some(images) => ecrire_animation(images.clone(), output, 60, meta.clone(), reduire),
            None => reduire(img.clone()).and_then(|i| enregistrer(&i, output, 60, meta.clone())),
        };

        if sauvegarde.is_ok() {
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

/// Rasterizes a SVG, with the system fonts for its text
fn decoder_svg(input: &Path) -> Result<DynamicImage, String> {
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
fn rasteriser(tree: &resvg::usvg::Tree) -> Option<image::RgbaImage> {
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
fn encoder_jxl(img: &DynamicImage, output: &Path) -> Result<(), String> {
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
    std::fs::write(output, &buf).map_err(|e| e.to_string())
}

/// Decodes JXL to DynamicImage via jxl-oxide
fn decoder_jxl(input: &Path) -> Result<DynamicImage, String> {
    let data = std::fs::read(input).map_err(|e| e.to_string())?;
    let decoder = jxl_oxide::integration::JxlDecoder::new(std::io::Cursor::new(data))
        .map_err(|e| e.to_string())?;
    DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())
}

/// RAW decoding
fn decoder_raw(input: &Path) -> Result<DynamicImage, String> {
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

fn orientation_exif(orientation: rawloader::Orientation) -> u8 {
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
fn decoder_heic(input: &Path) -> Result<DynamicImage, String> {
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
fn decoder_psd(input: &Path) -> Result<DynamicImage, String> {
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

/// Source extensions for JXL conversion
fn est_source_jxl(ext: &str) -> bool {
    matches!(ext, "jpg" | "jpeg" | "png" | "webp")
}

/// Converts an image file to lossless JXL (in place, next to the source file).
/// Skips if the .jxl already exists. (oxyj.ps1)
pub fn convertir_jxl_lossless(input: &Path, stem: &str) -> Result<(), String> {
    let out = input.with_file_name(format!("{stem}.jxl"));
    if out.exists() {
        return Ok(()); // already converted
    }

    crate::log_info(&format!(
        "pic::convertir_jxl_lossless | {:?} -> {:?}",
        input, out
    ));

    let img = charger(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    encoder_jxl(&img, &out).map_err(|e| format!("{e} for {:?}", input))
}

/// Converts to JXL into a separate "{folder} jxl" folder.
/// Tries direct encoding first, then falls back to pixel mode. (oxyjf.ps1)
pub fn convertir_jxl_dossier(input: &Path, stem: &str) -> Result<(), String> {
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

    let out = jxl_dir.join(format!("{}.jxl", stem));

    if out.exists() {
        return Ok(());
    }

    crate::log_info(&format!(
        "pic::convertir_jxl_dossier | {:?} -> {:?}",
        input, out
    ));

    let img = charger(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    encoder_jxl(&img, &out).map_err(|e| format!("{e} for {:?}", input))
}

/// Converts to JXL through a PNG pivot (for problematic files). (oxyjp.ps1)
/// Decodes the image with the image crate (equivalent of System.Drawing in the PS1),
/// saves a temporary PNG, then encodes to JXL.
pub fn convertir_jxl_pivot(input: &Path, stem: &str) -> Result<(), String> {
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
    let img = charger(input).map_err(|e| format!("Could not open {:?}: {}", input, e))?;

    // Save as temporary PNG (clean pivot format)
    let temp_png = std::env::temp_dir().join(format!("oxytools_pivot_{}.png", stem));
    img.save(&temp_png)
        .map_err(|e| format!("Could not save pivot PNG: {}", e))?;

    // Reopen the clean PNG and encode to JXL
    let clean_img =
        image::open(&temp_png).map_err(|e| format!("Could not reopen pivot PNG: {}", e))?;

    let result = encoder_jxl(&clean_img, &out).map_err(|e| format!("{e} for {:?}", input));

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

    // Wide enough for the widest glyphs, the empty right side is trimmed afterwards
    let largeur = (texte.chars().count() as f32 * taille * 1.2)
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
    let img = rasteriser(&tree)?;
    let droite = img
        .enumerate_pixels()
        .filter(|(_, _, p)| p[3] > 0)
        .map(|(x, _, _)| x)
        .max()
        .unwrap_or(0);
    let largeur_utile = (droite + 6).min(img.width());
    Some(image::imageops::crop_imm(&img, 0, 0, largeur_utile, img.height()).to_image())
}

/// Renders the text, with a smaller size when it would be wider than `largeur_max`
fn rendre_texte_ajuste(
    texte: &str,
    taille: f32,
    couleur_hex: &str,
    largeur_max: u32,
) -> Option<image::RgbaImage> {
    let img = rendre_texte_svg(texte, taille, couleur_hex)?;
    if img.width() <= largeur_max {
        return Some(img);
    }
    // The 10 pixels of padding do not shrink with the text
    let rapport = largeur_max.saturating_sub(12) as f32 / img.width().saturating_sub(10) as f32;
    rendre_texte_svg(texte, (taille * rapport).max(1.0), couleur_hex)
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
    let res = transformer(input, output, QUALITE_RETOUCHE, |img| {
        filigraner(img, texte, taille, opacite)
    });
    journaliser("watermark", input, res)
}

fn filigraner(
    img: DynamicImage,
    texte: &str,
    taille: f32,
    opacite: f32,
) -> Result<DynamicImage, String> {
    let mut rgba = img.into_rgba8();
    let (w, h) = (rgba.width(), rgba.height());

    let texte_img =
        rendre_texte_ajuste(texte, taille, "#ffffff", w).ok_or("text rendering failed")?;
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

    Ok(DynamicImage::ImageRgba8(rgba))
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
    let res = transformer(input, output, QUALITE_RETOUCHE, |img| {
        Ok(composer_meme(&img, top_text, bottom_text))
    });
    journaliser("meme", input, res)
}

fn composer_meme(img: &DynamicImage, top_text: &str, bottom_text: &str) -> DynamicImage {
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

    DynamicImage::ImageRgba8(canvas)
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
    let texte_img = match rendre_texte_ajuste(text, taille, "#ffffff", width) {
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
    let res = transformer(input, output, QUALITE_RETOUCHE, |img| {
        let (new_w, new_h) = (img.width() * factor, img.height() * factor);
        Ok(img.resize_exact(new_w, new_h, FilterType::Lanczos3))
    });
    journaliser("upscale", input, res)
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
    let text = crate::modules::doc::html_vers_texte(&html);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();

    let scale = 2u32;
    let char_w = 6 * scale;
    let char_h = 7 * scale;
    let line_h = char_h + 4 * scale;
    let margin = 20u32;
    let max_chars = ((width - 2 * margin) / char_w) as usize;

    // Word-wrap the lines
    let wrapped: Vec<String> = lines
        .iter()
        .flat_map(|line| couper_ligne(line, max_chars))
        .collect();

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

/// Cuts a line at spaces so that no piece is longer than `max` characters
fn couper_ligne(ligne: &str, max: usize) -> Vec<String> {
    let max = max.max(1);
    let mut reste: Vec<char> = ligne.chars().collect();
    let mut morceaux = Vec::new();
    while reste.len() > max {
        let coupe = reste[..=max]
            .iter()
            .rposition(|c| *c == ' ')
            .filter(|p| *p > 0)
            .unwrap_or(max);
        morceaux.push(reste.drain(..coupe).collect());
        let espaces = reste.iter().take_while(|c| c.is_whitespace()).count();
        reste.drain(..espaces);
    }
    if !reste.is_empty() {
        morceaux.push(reste.into_iter().collect());
    }
    morceaux
}
