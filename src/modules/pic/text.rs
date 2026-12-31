use super::*;

/// Adds a diagonal text watermark at the center of the image.
/// taille = text size in pixels, opacite = 0.0..1.0
/// Renders text through resvg with a real system font (accents/Unicode handled
/// natively, unlike a homemade bitmap font) and returns an RGBA image with a
/// transparent background, just large enough to hold the text.
/// System font database, loaded only once for the whole process:
/// reloading it on every rendre_texte_svg() call was needlessly slow
/// (and the slowness could add up on each watermark/meme/html_to_image).
pub(super) static FONT_RESOLVER: std::sync::OnceLock<resvg::usvg::FontdbResolver> =
    std::sync::OnceLock::new();

pub(super) fn font_resolver() -> &'static resvg::usvg::FontdbResolver {
    FONT_RESOLVER.get_or_init(|| {
        resvg::usvg::FontdbResolver::new(|| {
            let mut db = resvg::usvg::fontdb::Database::new();
            db.load_system_fonts();
            completer_familles(&mut db);
            db
        })
    })
}

fn completer_familles(db: &mut resvg::usvg::fontdb::Database) {
    use resvg::usvg::fontdb::{Family, Query};
    let installee = |famille: Family| {
        db.query(&Query {
            families: &[famille],
            ..Default::default()
        })
        .is_some()
    };
    let serif = installee(Family::Serif);
    let sans_serif = installee(Family::SansSerif);
    let repli = ["DejaVu Sans", "Liberation Sans", "Noto Sans"]
        .into_iter()
        .find(|nom| installee(Family::Name(nom)))
        .map(str::to_owned)
        .or_else(|| {
            db.faces()
                .find(|face| !face.monospaced)
                .and_then(|face| face.families.first())
                .map(|(nom, _)| nom.clone())
        });
    let Some(repli) = repli else {
        return;
    };
    if !serif {
        db.set_serif_family(repli.clone());
    }
    if !sans_serif {
        db.set_sans_serif_family(repli);
    }
}

pub(super) fn rendre_texte_svg(
    texte: &str,
    taille: f32,
    couleur_hex: &str,
) -> Option<image::RgbaImage> {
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
pub(super) fn rendre_texte_ajuste(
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
pub(super) fn composer_texte(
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

pub fn watermark(
    input: &Path,
    output: &Path,
    texte: &str,
    taille: f32,
    opacite: f32,
) -> Result<(), String> {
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

pub(super) fn filigraner(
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

pub(super) fn blend_channel(bg: u8, fg: u8, alpha: u8) -> u8 {
    let a = alpha as u16;
    let result = (fg as u16 * a + bg as u16 * (255 - a)) / 255;
    result as u8
}

// ════════════════════════════════════════════════════════════════════════
//  MEME GENERATOR — text at the top and bottom of an image
// ════════════════════════════════════════════════════════════════════════

/// Adds meme-style text (top + bottom) on the image.
/// Black bar with white text, classic style.
pub fn meme(input: &Path, output: &Path, top_text: &str, bottom_text: &str) -> Result<(), String> {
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

pub(super) fn composer_meme(img: &DynamicImage, top_text: &str, bottom_text: &str) -> DynamicImage {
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
pub(super) fn draw_meme_text(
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

/// Converts an HTML file to a PNG image by rendering the HTML as styled text.
/// Simple approach without a browser: extracts the text and renders it on a canvas.
pub fn html_to_image(input: &Path, output: &Path, width: u32) -> Result<(), String> {
    crate::log_info(&format!(
        "pic::html_to_image | width={} | {:?} -> {}",
        width,
        input,
        output.display()
    ));

    let html = match std::fs::read_to_string(input) {
        Ok(h) => h,
        Err(e) => {
            return journaliser(
                "html_to_image",
                input,
                Err(format!("could not read the file: {e}")),
            );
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

    let res = image::DynamicImage::ImageRgba8(canvas)
        .save(output)
        .map_err(|e| e.to_string());
    journaliser("html_to_image", input, res)
}

/// Cuts a line at spaces so that no piece is longer than `max` characters
pub(super) fn couper_ligne(ligne: &str, max: usize) -> Vec<String> {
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
