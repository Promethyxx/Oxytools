use super::*;

// ═══════════════════════════════════════════════════════════════
//  PIC — compress (size actually reduced or at least valid)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_compresser_jpg() {
    let out_dir = setup("test_pic_compresser_jpg");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_jpg_c.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(Path::new(&input), Path::new(&output), 2).is_ok());
    assert_output(&output, "compress JPG");
    assert_dims_preservees(&input, &output, "compress JPG");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_png() {
    let out_dir = setup("test_pic_compresser_png");
    let input = format!("{TEST_PIC}/png.png");
    let output = format!("{out_dir}/pic_png_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(Path::new(&input), Path::new(&output), 2).is_ok());
    assert_output(&output, "compress PNG");
    assert_dims_preservees(&input, &output, "compress PNG");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_webp() {
    let out_dir = setup("test_pic_compresser_webp");
    let input = format!("{TEST_PIC}/webp.webp");
    let output = format!("{out_dir}/pic_webp_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(Path::new(&input), Path::new(&output), 2).is_ok());
    assert_output(&output, "compress WEBP");
    assert_dims_preservees(&input, &output, "compress WEBP");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_gif() {
    let out_dir = setup("test_pic_compresser_gif");
    let input = format!("{TEST_PIC}/gif.gif");
    let output = format!("{out_dir}/pic_gif_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(Path::new(&input), Path::new(&output), 2).is_ok());
    assert_output(&output, "compress GIF");
    assert_dims_preservees(&input, &output, "compress GIF");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_svg() {
    let out_dir = setup("test_pic_compresser_svg");
    let output = format!("{out_dir}/pic_svg_c.png");
    cleanup(&output);
    assert!(
        crate::modules::pic::compresser(
            Path::new(&format!("{TEST_PIC}/svg.svg")),
            Path::new(&output),
            1
        )
        .is_ok()
    );
    assert_output(&output, "compress SVG");
    // The source SVG is vector (no fixed pixel dimensions expected on the source side),
    // only check that the produced PNG has non-zero dimensions.
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL compress SVG — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_raw_vers_png() {
    let out_dir = setup("test_pic_convertir_raw_vers_png");
    let output = format!("{out_dir}/pic_raw2png.png");
    cleanup(&output);
    // Checks the real public path (convertir), not the internal function
    // directly: this is the path that was short-circuited before the fix
    // ("unsupported RAW format" returned without ever demosaicing).
    assert!(
        crate::modules::pic::convertir(
            Path::new(&format!("{TEST_PIC}/dng.dng")),
            Path::new(&output)
        )
        .is_ok(),
        "FAIL convert RAW→PNG — RAW conversion failed"
    );
    assert_output(&output, "RAW→PNG");
    let (w, h) = image_dims(&output);
    assert!(
        w > 1 && h > 1,
        "FAIL RAW→PNG — suspicious dimensions ({w}x{h}), demosaicing probably failed"
    );
    cleanup(&output);
}

#[test]
fn test_pic_compresser_raw() {
    let out_dir = setup("test_pic_compresser_raw");
    let output = format!("{out_dir}/pic_raw_c.png");
    cleanup(&output);
    assert!(
        crate::modules::pic::compresser(
            Path::new(&format!("{TEST_PIC}/dng.dng")),
            Path::new(&output),
            2
        )
        .is_ok(),
        "FAIL compress RAW — RAW compression failed"
    );
    assert_output(&output, "compress RAW");
    let (w, h) = image_dims(&output);
    assert!(
        w > 1 && h > 1,
        "FAIL compress RAW — suspicious dimensions ({w}x{h})"
    );
    cleanup(&output);
}

#[test]
fn test_pic_compresser_psd() {
    let out_dir = setup("test_pic_compresser_psd");
    let output = format!("{out_dir}/pic_psd_c.png");
    cleanup(&output);
    assert!(
        crate::modules::pic::compresser(
            Path::new(&format!("{TEST_PIC}/psd.psd")),
            Path::new(&output),
            1
        )
        .is_ok()
    );
    assert_output(&output, "compress PSD");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL compress PSD — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_ico() {
    let out_dir = setup("test_pic_compresser_ico");
    let output = format!("{out_dir}/pic_ico_c.png");
    cleanup(&output);
    assert!(
        crate::modules::pic::compresser(
            Path::new(&format!("{TEST_PIC}/ico.ico")),
            Path::new(&output),
            2
        )
        .is_ok()
    );
    assert_output(&output, "compress ICO");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL compress ICO — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_tiff() {
    let out_dir = setup("test_pic_compresser_tiff");
    let input = format!("{TEST_PIC}/tiff.tiff");
    let output = format!("{out_dir}/pic_tiff_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(Path::new(&input), Path::new(&output), 2).is_ok());
    assert_output(&output, "compress TIFF");
    assert_dims_preservees(&input, &output, "compress TIFF");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  PIC — rotate (dimensions swapped at 90°/270°, preserved at 180°)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_pivoter_90() {
    let out_dir = setup("test_pic_pivoter_90");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_rot90.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::pivoter(Path::new(&input), Path::new(&output), 90).is_ok());
    assert_output(&output, "rotate 90°");
    assert_dims_permutees(&input, &output, "rotate 90°");
    cleanup(&output);
}

#[test]
fn test_pic_pivoter_180() {
    let out_dir = setup("test_pic_pivoter_180");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_rot180.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::pivoter(Path::new(&input), Path::new(&output), 180).is_ok());
    assert_output(&output, "rotate 180°");
    assert_dims_preservees(&input, &output, "rotate 180°");
    cleanup(&output);
}

#[test]
fn test_pic_pivoter_270() {
    let out_dir = setup("test_pic_pivoter_270");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_rot270.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::pivoter(Path::new(&input), Path::new(&output), 270).is_ok());
    assert_output(&output, "rotate 270°");
    assert_dims_permutees(&input, &output, "rotate 270°");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  PIC — crop, resize (dimensions computed exactly, not guessed)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_recadrer() {
    let out_dir = setup("test_pic_recadrer");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_crop.jpg");
    cleanup(&output);
    let (w_in, h_in) = image_dims(&input);
    assert!(
        crate::modules::pic::recadrer(Path::new(&input), Path::new(&output), 10, 10, 50, 50)
            .is_ok()
    );
    assert_output(&output, "crop");
    // Same formula as pic::recadrer (integer division) to avoid guessing a number.
    let attendu_w = (w_in * 50) / 100;
    let attendu_h = (h_in * 50) / 100;
    assert_image_dims(&output, attendu_w, attendu_h, "crop");
    cleanup(&output);
}

#[test]
fn test_pic_redimensionner_pixels() {
    let out_dir = setup("test_pic_redimensionner_pixels");
    let output = format!("{out_dir}/pic_resize_px.jpg");
    cleanup(&output);
    assert!(
        crate::modules::pic::redimensionner_pixels(
            Path::new(&format!("{TEST_PIC}/jpg.jpg")),
            Path::new(&output),
            200,
            150
        )
        .is_ok()
    );
    assert_output(&output, "resize 200x150");
    assert_image_dims(&output, 200, 150, "resize 200x150");
    cleanup(&output);
}

#[test]
fn test_pic_redimensionner_poids() {
    let out_dir = setup("test_pic_redimensionner_poids");
    let output = format!("{out_dir}/pic_resize_kb.jpg");
    cleanup(&output);
    assert!(
        crate::modules::pic::redimensionner_poids(
            Path::new(&format!("{TEST_PIC}/jpg.jpg")),
            Path::new(&output),
            50
        )
        .is_ok()
    );
    assert_output(&output, "resize max 50KB");
    let taille = fs::metadata(&output).unwrap().len();
    assert!(
        taille <= 55 * 1024,
        "FAIL resize max 50KB — file is {} bytes, far above the target",
        taille
    );
    cleanup(&output);
}

#[test]
fn test_pic_redimensionner_poids_echec_nettoie() {
    let out_dir = setup("test_pic_redimensionner_poids_echec_nettoie");
    let output = format!("{out_dir}/pic_resize_impossible.jpg");
    cleanup(&output);
    // Deliberately unrealistic target (0KB) to force a total failure and
    // check that the file is not left on disk despite the `false`.
    let result = crate::modules::pic::redimensionner_poids(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&output),
        0,
    );
    assert!(
        result.is_err(),
        "redimensionner_poids should have failed with a 0KB target"
    );
    assert!(
        !Path::new(&output).exists(),
        "FAIL cleanup — the output file still exists after a total failure"
    );
}

// ═══════════════════════════════════════════════════════════════
//  PIC — conversions (dimensions preserved across format change)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_convertir_jpg_vers_png() {
    let out_dir = setup("test_pic_convertir_jpg_vers_png");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_jpg2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "JPG→PNG");
    assert_dims_preservees(&input, &output, "JPG→PNG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_png_vers_jpg() {
    let out_dir = setup("test_pic_convertir_png_vers_jpg");
    let input = format!("{TEST_PIC}/png.png");
    let output = format!("{out_dir}/pic_png2jpg.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "PNG→JPG");
    assert_dims_preservees(&input, &output, "PNG→JPG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_svg_vers_png() {
    let out_dir = setup("test_pic_convertir_svg_vers_png");
    let output = format!("{out_dir}/pic_svg2png.png");
    cleanup(&output);
    assert!(
        crate::modules::pic::convertir(
            Path::new(&format!("{TEST_PIC}/svg.svg")),
            Path::new(&output)
        )
        .is_ok()
    );
    assert_output(&output, "SVG→PNG");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL SVG→PNG — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_jpg_vers_webp() {
    let out_dir = setup("test_pic_convertir_jpg_vers_webp");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_jpg2webp.webp");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "JPG→WEBP");
    assert_dims_preservees(&input, &output, "JPG→WEBP");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_png_vers_webp() {
    let out_dir = setup("test_pic_convertir_png_vers_webp");
    let input = format!("{TEST_PIC}/png.png");
    let output = format!("{out_dir}/pic_png2webp.webp");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "PNG→WEBP");
    assert_dims_preservees(&input, &output, "PNG→WEBP");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_webp_vers_png() {
    let out_dir = setup("test_pic_convertir_webp_vers_png");
    let input = format!("{TEST_PIC}/webp.webp");
    let output = format!("{out_dir}/pic_webp2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "WEBP→PNG");
    assert_dims_preservees(&input, &output, "WEBP→PNG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_gif_vers_png() {
    let out_dir = setup("test_pic_convertir_gif_vers_png");
    let input = format!("{TEST_PIC}/gif.gif");
    let output = format!("{out_dir}/pic_gif2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "GIF→PNG");
    assert_dims_preservees(&input, &output, "GIF→PNG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_tiff_vers_jpg() {
    let out_dir = setup("test_pic_convertir_tiff_vers_jpg");
    let input = format!("{TEST_PIC}/tiff.tiff");
    let output = format!("{out_dir}/pic_tiff2jpg.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "TIFF→JPG");
    assert_dims_preservees(&input, &output, "TIFF→JPG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_jpg_vers_jxl() {
    let out_dir = setup("test_pic_convertir_jpg_vers_jxl");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_jpg2jxl.jxl");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "JPG→JXL");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_png_vers_jxl() {
    let out_dir = setup("test_pic_convertir_png_vers_jxl");
    let input = format!("{TEST_PIC}/png.png");
    let output = format!("{out_dir}/pic_png2jxl.jxl");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "PNG→JXL");
    cleanup(&output);
}

#[test]
fn test_pic_jxl_png_nomme_jpg() {
    let out_dir = setup("test_pic_jxl_png_nomme_jpg");
    let input = format!("{out_dir}/disguised.jpg");
    let output = format!("{out_dir}/disguised.jxl");
    cleanup(&output);
    image::RgbImage::new(4, 4)
        .save_with_format(&input, image::ImageFormat::Png)
        .unwrap();
    crate::modules::pic::convertir_jxl_lossless(Path::new(&input), "disguised").unwrap();
    assert_output(&output, "PNG named .jpg→JXL");
    cleanup(&input);
    cleanup(&output);
}

#[test]
fn test_output_stems_doublons() {
    let files: Vec<std::path::PathBuf> = [
        "a/photo.png",
        "a/photo.jpg",
        "a/Photo.webp",
        "a/photo_png.gif",
        "b/photo.png",
    ]
    .iter()
    .map(Into::into)
    .collect();
    let stems = crate::utils::output_stems(&files);
    let mut got: Vec<&str> = files.iter().map(|f| stems[f].as_str()).collect();
    assert_eq!(got[4], "photo");
    assert_eq!(got[3], "photo_png");
    got.truncate(3);
    let unique: std::collections::HashSet<String> = got.iter().map(|s| s.to_lowercase()).collect();
    assert_eq!(unique.len(), 3, "{got:?}");
}

#[test]
fn test_pic_convertir_jxl_vers_jpg() {
    let out_dir = setup("test_pic_convertir_jxl_vers_jpg");
    let input = format!("{TEST_PIC}/jxl.jxl");
    let output = format!("{out_dir}/pic_jxl2jpg.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "JXL→JPG");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL JXL→JPG — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_jxl_vers_png() {
    let out_dir = setup("test_pic_convertir_jxl_vers_png");
    let input = format!("{TEST_PIC}/jxl.jxl");
    let output = format!("{out_dir}/pic_jxl2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "JXL→PNG");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL JXL→PNG — zero dimensions");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  PIC — EXIF
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_lire_exif() {
    setup_tools();
    let tags = crate::modules::pic::lire_exif(Path::new(&format!("{TEST_PIC}/jpg.jpg")));
    println!("  EXIF JPG: {} entries", tags.len());
}

#[test]
fn test_pic_supprimer_exif() {
    let out_dir = setup("test_pic_supprimer_exif");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_no_exif.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::supprimer_exif(Path::new(&input), Path::new(&output)).is_ok());
    assert_output(&output, "remove EXIF");
    // Real check: the EXIF tags must be gone from the result.
    let tags_apres = crate::modules::pic::lire_exif(Path::new(&output));
    assert!(
        tags_apres.is_empty(),
        "FAIL remove EXIF — {} tags still present after removal",
        tags_apres.len()
    );
    assert_dims_preservees(&input, &output, "remove EXIF");
    cleanup(&output);
}

#[test]
fn test_pic_watermark_accents() {
    let out_dir = setup("test_pic_watermark_accents");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_watermark.jpg");
    cleanup(&output);
    // Deliberately accented text: exactly the case the homemade bitmap
    // font failed on (rendered as solid squares before moving to resvg).
    assert!(
        crate::modules::pic::watermark(
            Path::new(&input),
            Path::new(&output),
            "Été à Montréal",
            40.0,
            0.5
        )
        .is_ok()
    );
    assert_output(&output, "watermark accents");
    assert_dims_preservees(&input, &output, "watermark accents");
    // Real check: the watermark must have changed pixels, otherwise the
    // function silently drew nothing at all.
    let avant = image::open(&input).unwrap().to_rgba8();
    let apres = image::open(&output).unwrap().to_rgba8();
    let pixels_differents = avant
        .pixels()
        .zip(apres.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        pixels_differents > 0,
        "FAIL watermark — no pixel changed, the text was probably not drawn"
    );
    cleanup(&output);
}

#[test]
fn test_pic_meme_accents() {
    let out_dir = setup("test_pic_meme_accents");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_meme.jpg");
    cleanup(&output);
    let (w_in, h_in) = image_dims(&input);
    assert!(
        crate::modules::pic::meme(
            Path::new(&input),
            Path::new(&output),
            "En haut à gauche",
            "Légende du bas"
        )
        .is_ok()
    );
    assert_output(&output, "meme accents");
    let (w_out, h_out) = image_dims(&output);
    assert_eq!(
        w_out, w_in,
        "FAIL meme — width changed although it should not"
    );
    // A band (top + bottom) is added, each of height max(h/8, 40).
    let bar_h = (h_in / 8).max(40);
    assert_eq!(
        h_out,
        h_in + 2 * bar_h,
        "FAIL meme — wrong text band height"
    );
    cleanup(&output);
}

#[test]
fn test_pic_upscale() {
    let out_dir = setup("test_pic_upscale");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_upscale.jpg");
    cleanup(&output);
    let (w_in, h_in) = image_dims(&input);
    assert!(crate::modules::pic::upscale(Path::new(&input), Path::new(&output), 2).is_ok());
    assert_output(&output, "upscale 2x");
    assert_image_dims(&output, w_in * 2, h_in * 2, "upscale 2x");
    cleanup(&output);
}

#[test]
fn test_pic_html_to_image() {
    let out_dir = setup("test_pic_html_to_image");
    let output = format!("{out_dir}/pic_html2img.png");
    cleanup(&output);
    assert!(
        crate::modules::pic::html_to_image(
            Path::new(&format!("{TEST_DOC}/html.html")),
            Path::new(&output),
            600
        )
        .is_ok()
    );
    assert_output(&output, "html_to_image");
    let (w, h) = image_dims(&output);
    assert_eq!(
        w, 600,
        "FAIL html_to_image — width differs from the requested one"
    );
    assert!(h > 0, "FAIL html_to_image — zero height");
    cleanup(&output);
}
