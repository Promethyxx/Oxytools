use image::imageops::FilterType;
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageEncoder};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use zune_core::bit_depth::BitDepth;
use zune_core::colorspace::ColorSpace;
use zune_core::options::EncoderOptions;
use zune_jpegxl::JxlSimpleEncoder;

mod animation;
use animation::*;
mod writers;
pub use writers::*;
mod metadata;
pub use metadata::*;
mod transform;
pub use transform::*;
mod decode;
use decode::*;
mod jxl_batch;
pub use jxl_batch::*;
mod text;
pub use text::*;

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

/// Format conversion (e.g. PNG -> JPG, WEBP -> PNG)
pub fn convertir(input: &Path, output: &Path) -> bool {
    let res = transformer(input, output, 100, Ok);
    journaliser("convertir", input, res)
}
