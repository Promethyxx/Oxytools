use super::*;

#[test]
fn image_functions_report_every_kind_of_bad_input_and_output() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_errors")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let junk = dir.join("junk.jpg");
    std::fs::write(&junk, b"not an image")?;
    let missing = dir.join("missing.png");
    let nowhere = dir.join("no/such/out.png");
    let out = dir.join("out.png");
    for bad in [&junk, &missing] {
        assert!(pic::compresser(bad, &out, 5).is_err());
        assert!(pic::compresser(bad, &dir.join("out.pdf"), 5).is_err());
        assert!(pic::convertir(bad, &out).is_err());
        assert!(pic::supprimer_exif(bad, &out).is_err());
        assert!(pic::pivoter(bad, &out, 90).is_err());
        assert!(pic::recadrer(bad, &out, 0, 0, 50, 50).is_err());
        assert!(pic::redimensionner_pixels(bad, &out, 8, 8).is_err());
        assert!(pic::redimensionner_poids(bad, &out, 100).is_err());
        assert!(pic::watermark(bad, &out, "x", 12.0, 0.5).is_err());
        assert!(pic::meme(bad, &out, "a", "b").is_err());
        assert!(pic::upscale(bad, &out, 2).is_err());
    }
    for name in ["x.svg", "x.psd", "x.jxl", "x.dng"] {
        let broken = dir.join(name);
        for _ in 0..2 {
            assert!(pic::convertir(&broken, &out).is_err(), "{name}");
            assert!(pic::compresser(&broken, &out, 5).is_err(), "{name}");
            assert!(pic::generer_ico_multi(&broken, &dir.join("x.ico"), &[(16, 16)]).is_err());
            std::fs::write(&broken, b"broken")?;
        }
    }
    assert!(pic::html_to_image(&dir.join("none.html"), &out, 200).is_err());
    assert!(pic::compresser(&photo, &dir.join("no/such/out.pdf"), 5).is_err());
    for ext in ["png", "jpg", "webp", "ico", "jxl"] {
        let target = dir.join(format!("no/such/out.{ext}"));
        assert!(pic::compresser(&photo, &target, 5).is_err(), "{ext}");
        assert!(pic::convertir(&photo, &target).is_err(), "{ext}");
    }
    assert!(pic::pivoter(&photo, &nowhere, 90).is_err());
    assert!(pic::recadrer(&photo, &nowhere, 0, 0, 50, 50).is_err());
    assert!(pic::recadrer(&photo, &out, 60, 0, 60, 50).is_err());
    assert!(pic::redimensionner_pixels(&photo, &nowhere, 8, 8).is_err());
    assert!(pic::upscale(&photo, &nowhere, 2).is_err());
    assert!(pic::pivoter(&photo, &out, 45).is_ok());
    assert!(pic::lire_exif(&missing).is_empty());
    Ok(())
}

#[test]
fn image_conversions_cover_the_less_common_formats() -> Outcome {
    use crate::modules::pic::{self, ImageFormat};
    let dir = folder("pic_formats")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let jxl = dir.join("photo.jxl");
    assert!(pic::convertir(&photo, &jxl).is_ok());
    let size = image::image_dimensions(&photo)?;
    for ext in ["png", "jxl"] {
        let a = dir.join(format!("from_jxl_a.{ext}"));
        let b = dir.join(format!("from_jxl_b.{ext}"));
        assert!(pic::convertir(&jxl, &a).is_ok());
        assert!(pic::compresser(&jxl, &b, 5).is_ok());
    }
    assert_eq!(image::image_dimensions(dir.join("from_jxl_a.png"))?, size);
    for ext in ["jpg", "webp", "gif", "tiff", "bmp", "ico", "pdf", "jxl"] {
        assert!(
            pic::compresser(&photo, &dir.join(format!("c.{ext}")), 7).is_ok(),
            "{ext}"
        );
    }
    for source in [&photo, &jxl] {
        assert!(
            pic::generer_ico_multi(source, &dir.join("m.ico"), &[(16, 16), (300, 200)]).is_ok()
        );
    }
    let svg = dir.join("shape.svg");
    std::fs::write(
        &svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#,
    )?;
    assert!(pic::generer_ico_multi(&svg, &dir.join("s.ico"), &[(32, 32)]).is_ok());
    assert!(pic::generer_ico_multi(&photo, &dir.join("no/such.ico"), &[(16, 16)]).is_err());
    for format in [
        ImageFormat::Gif,
        ImageFormat::Jpg,
        ImageFormat::Png,
        ImageFormat::WebP,
        ImageFormat::Exr,
        ImageFormat::Jxl,
        ImageFormat::Tiff,
        ImageFormat::Ico,
        ImageFormat::Svg,
        ImageFormat::Raw,
        ImageFormat::Dng,
        ImageFormat::Psd,
    ] {
        assert!(!format.extension().is_empty());
    }
    Ok(())
}

#[test]
fn image_batch_conversions_skip_what_is_already_done() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_batch")?;
    let album = dir.join("album");
    std::fs::create_dir_all(album.join("sub"))?;
    std::fs::create_dir_all(album.join("old jxl"))?;
    let photo = copy("pic/jpg.jpg", &album, "photo.jpg")?;
    copy("pic/jpg.jpg", &album.join("sub"), "inner.JPG")?;
    copy("pic/jpg.jpg", &album.join("old jxl"), "skipped.jpg")?;
    assert_eq!(pic::collecter_sources_jxl(&album).len(), 2);
    for _ in 0..2 {
        pic::convertir_jxl_lossless(&photo, "photo")?;
        pic::convertir_jxl_dossier(&photo, "photo")?;
        pic::convertir_jxl_pivot(&photo, "photo")?;
    }
    assert!(album.join("photo.jxl").exists());
    assert!(dir.join("album jxl/photo.jxl").exists());
    assert!(album.join("photo_pivot.jxl").exists());
    pic::convertir_jxl_dossier(&album.join("old jxl/skipped.jpg"), "skipped")?;
    let missing = album.join("missing.jpg");
    assert!(pic::convertir_jxl_lossless(&missing, "missing").is_err());
    assert!(pic::convertir_jxl_dossier(&missing, "missing").is_err());
    assert!(pic::convertir_jxl_pivot(&missing, "missing").is_err());
    Ok(())
}

#[test]
fn text_drawn_on_images_changes_the_pixels() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_text")?;
    let base = dir.join("base.png");
    image::RgbImage::new(200, 120).save(&base)?;
    let out = dir.join("out.png");
    assert!(pic::watermark(&base, &out, "<A&B>", 30.0, 1.0).is_ok());
    assert!(image::open(&out)?.to_rgb8().pixels().any(|p| p.0 != [0; 3]));
    for (top, bottom, height) in [("up", "", 160), ("", "down", 160), ("up", "down", 200)] {
        assert!(pic::meme(&base, &out, top, bottom).is_ok());
        assert_eq!(image::image_dimensions(&out)?, (200, height));
    }
    let html = dir.join("page.html");
    let long = "word ".repeat(80);
    std::fs::write(&html, format!("<h1>T &amp; U</h1><p>{long}</p>"))?;
    assert!(pic::html_to_image(&html, &out, 240).is_ok());
    let (width, height) = image::image_dimensions(&out)?;
    assert_eq!(width, 240);
    assert!(height > 100);
    Ok(())
}

#[test]
fn the_image_tab_keeps_its_options() -> Outcome {
    let dir = folder("image_tab")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let mut app = app(&dir);
    app.core.selection.module_actif = ModuleType::Image;
    app.core.image.action = crate::choices::ImageAction::Convert;
    app.core.selection.format_choisi = "jpg".into();
    app.core.selection.current_files = vec![photo];
    let lang = app.core.lang;
    let mut screen = Screen::new(&mut app);
    for label in [lang.save_format, lang.keep_quality] {
        screen.click(&mut app, label)?;
    }
    assert!(app.core.image.save_format);
    assert!(app.core.image.keep_quality);
    for (format, mode) in [("jxl", "lossless"), ("jxl", "folder"), ("jxl", "pivot")] {
        app.core.selection.format_choisi = format.into();
        crate::choices::Choice::set_id(&mut app.core.image.jxl_mode, mode);
        screen.step(&mut app, Vec::new());
    }
    app.core.selection.format_choisi = "ico".into();
    screen.step(&mut app, Vec::new());
    let before = app.core.image.ico_size_16;
    screen.click(&mut app, "16×16")?;
    assert_ne!(app.core.image.ico_size_16, before);
    for label in [
        "32×32",
        "64×64",
        "128×128",
        "256×256",
        "512×512",
        lang.img_ico_custom,
    ] {
        screen.click(&mut app, label)?;
    }
    assert!(app.core.image.ico_size_custom);
    app.core.image.action = crate::choices::ImageAction::Resize;
    screen.step(&mut app, Vec::new());
    let before = app.core.image.save_format;
    screen.click(&mut app, lang.save_format)?;
    assert_ne!(app.core.image.save_format, before);
    Ok(())
}

#[test]
fn image_outputs_hold_the_expected_pixels() -> Outcome {
    use crate::modules::pic;
    use image::{GenericImageView, Rgba, RgbaImage};
    let dir = folder("pic_content")?;
    let path = |name: &str| dir.join(name);

    let clear = path("clear.png");
    RgbaImage::from_pixel(20, 10, Rgba([0, 0, 0, 0])).save(&clear)?;
    assert!(pic::convertir(&clear, &path("clear.jpg")).is_ok());
    assert!(image::open(path("clear.jpg"))?.get_pixel(5, 5).0[0] > 250);

    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg).encode_image(&image::RgbImage::new(80, 40))?;
    let mut exif = vec![0xFF, 0xE1, 0x00, 0x22];
    exif.extend_from_slice(b"Exif\0\0MM\0\x2A\0\0\0\x08");
    exif.extend_from_slice(b"\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
    jpeg.splice(2..2, exif);
    let turned = path("turned.jpg");
    std::fs::write(&turned, jpeg)?;
    assert!(pic::convertir(&turned, &path("turned.png")).is_ok());
    assert_eq!(image::image_dimensions(path("turned.png"))?, (40, 80));

    let svg = path("shape.svg");
    std::fs::write(
        &svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="40"><rect width="20" height="20" fill="red" fill-opacity="0.5"/><text x="40" y="30" font-size="30">HELLO</text></svg>"#,
    )?;
    assert!(pic::convertir(&svg, &path("shape.png")).is_ok());
    let shape = image::open(path("shape.png"))?;
    assert_eq!(shape.get_pixel(5, 5).0, [255, 0, 0, 128]);
    let written = shape.pixels().any(|(x, _, p)| x >= 40 && p.0[3] > 0);
    assert!(written, "SVG text");
    assert!(pic::compresser(&svg, &path("shape.pdf"), 5).is_ok());
    pic::convertir_jxl_lossless(&svg, "shape")?;
    assert!(pic::pivoter(&path("shape.jxl"), &path("back.jxl"), 90).is_ok());

    let deep = path("deep.png");
    let color = image::Rgb([1000u16, 30000, 60000]);
    image::ImageBuffer::from_pixel(16, 16, color).save(&deep)?;
    pic::convertir_jxl_lossless(&deep, "deep")?;
    assert!(pic::convertir(&path("deep.jxl"), &path("deep_back.png")).is_ok());
    let back = image::open(path("deep_back.png"))?.into_rgb16();
    assert_eq!(*back.get_pixel(3, 3), color);

    let gif = path("moving.gif");
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(std::fs::File::create(&gif)?);
        for x in [0, 1] {
            let mut frame = RgbaImage::new(16, 8);
            frame.put_pixel(x * 8, 0, Rgba([200, 0, 0, 255]));
            encoder.encode_frame(image::Frame::new(frame))?;
        }
    }
    assert!(pic::pivoter(&gif, &path("moved.gif"), 180).is_ok());
    let reader = std::io::BufReader::new(std::fs::File::open(path("moved.gif"))?);
    let frames = image::AnimationDecoder::into_frames(image::codecs::gif::GifDecoder::new(reader)?)
        .collect_frames()?;
    assert_eq!(frames.len(), 2);
    let second = frames[1].buffer();
    assert_eq!(second.get_pixel(7, 7).0[3], 255);
    assert_eq!(second.get_pixel(15, 7).0[3], 0, "first frame left behind");

    assert!(pic::redimensionner_pixels(&clear, &path("wide.png"), 60, 0).is_ok());
    assert_eq!(image::image_dimensions(path("wide.png"))?, (60, 30));
    assert!(pic::redimensionner_poids(&clear, &path("fits.png"), 1000).is_ok());
    assert_eq!(image::image_dimensions(path("fits.png"))?, (20, 10));

    let html = path("page.html");
    let long = format!("<style>p {{ }}</style><p>a{}</p>", "é".repeat(200));
    std::fs::write(&html, long)?;
    assert!(pic::html_to_image(&html, &path("page.png"), 1024).is_ok());

    let black = path("black.png");
    RgbaImage::from_pixel(300, 160, Rgba([0, 0, 0, 255])).save(&black)?;
    assert!(pic::meme(&black, &path("meme.png"), &"W".repeat(40), "").is_ok());
    let meme = image::open(path("meme.png"))?;
    let edge = (0..meme.height()).any(|y| meme.get_pixel(299, y).0[0] > 0);
    assert!(!edge, "meme text cut off");
    Ok(())
}

#[test]
fn image_jobs_never_overwrite_and_keep_their_format() -> Outcome {
    let dir = folder("image_names")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let mut app = app(&dir);
    app.core.selection.module_actif = ModuleType::Image;
    app.core.selection.format_choisi = String::new();
    app.core.image.action = crate::choices::ImageAction::Rotate;
    for _ in 0..2 {
        app.core.selection.current_files = vec![photo.clone()];
        assert_eq!(run(&mut app)?, 0);
    }
    assert!(dir.join("photo_oxytools.jpg").exists());
    assert!(dir.join("photo_oxytools_2.jpg").exists());

    app.core.image.action = crate::choices::ImageAction::Convert;
    app.core.selection.format_choisi = "ico".into();
    app.core.image.ico_size_256 = false;
    app.core.image.ico_size_custom = true;
    app.core.image.ico_custom_w = "40".into();
    app.core.image.ico_custom_h = "20".into();
    app.core.selection.current_files = vec![photo.clone()];
    assert_eq!(run(&mut app)?, 0);
    assert!(dir.join("photo_40x20.ico").exists());

    app.core.image.action = crate::choices::ImageAction::Resize;
    app.core.selection.format_choisi = "png".into();
    app.core.selection.current_files = vec![photo.clone()];
    assert_eq!(run(&mut app)?, 0, "no size given");
    let size = image::image_dimensions(dir.join("photo.jpg"))?;
    assert_eq!(
        image::image_dimensions(dir.join("photo_oxytools.png"))?,
        size
    );
    Ok(())
}

#[test]
fn image_metadata_is_kept_by_edits_and_removed_on_demand() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_exif")?;
    // Orientation 6 and a camera name, then a thumbnail directory
    let mut tiff = b"MM\0\x2A\0\0\0\x08\0\x02".to_vec();
    tiff.extend_from_slice(b"\x01\x10\0\x02\0\0\0\x04Cam\0");
    tiff.extend_from_slice(b"\x01\x12\0\x03\0\0\0\x01\0\x06\0\0");
    tiff.extend_from_slice(b"\0\0\0\x26\0\x02");
    tiff.extend_from_slice(b"\x02\x01\0\x04\0\0\0\x01\0\0\0\x44");
    tiff.extend_from_slice(b"\x02\x02\0\x04\0\0\0\x01\0\0\0\x05");
    tiff.extend_from_slice(b"\0\0\0\0THUMB");
    let mut plain = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut plain)
        .encode_image(&image::RgbImage::new(80, 40))?;
    let mut jpeg = plain.clone();
    let mut app1 = vec![0xFF, 0xE1];
    app1.extend_from_slice(&u16::try_from(tiff.len() + 8)?.to_be_bytes());
    app1.extend_from_slice(b"Exif\0\0");
    app1.extend_from_slice(&tiff);
    jpeg.splice(2..2, app1);
    jpeg.extend_from_slice(b"TRAILER");
    let photo = dir.join("photo.jpg");
    std::fs::write(&photo, &jpeg)?;
    let holds = |path: &Path, wanted: &[u8]| -> std::io::Result<bool> {
        Ok(std::fs::read(path)?
            .windows(wanted.len())
            .any(|w| w == wanted))
    };

    for name in ["kept.jpg", "kept.png", "kept.webp"] {
        let out = dir.join(name);
        assert!(pic::convertir(&photo, &out).is_ok(), "{name}");
        assert_eq!(image::image_dimensions(&out)?, (40, 80), "{name}");
        let tags = pic::lire_exif(&out).join("\n");
        assert!(tags.contains("Cam"), "{name}: {tags}");
        assert!(!holds(&out, b"THUMB")?, "{name} keeps the thumbnail");
    }
    assert!(pic::convertir(&dir.join("kept.jpg"), &dir.join("again.jpg")).is_ok());
    assert_eq!(image::image_dimensions(dir.join("again.jpg"))?, (40, 80));

    let clean = dir.join("clean.jpg");
    assert!(pic::supprimer_exif(&photo, &clean).is_ok());
    let tags = pic::lire_exif(&clean);
    assert_eq!(tags.len(), 1, "only the orientation: {tags:?}");
    for leftover in [&b"Cam\0"[..], b"THUMB", b"TRAILER"] {
        assert!(!holds(&clean, leftover)?);
    }
    assert_eq!(
        image::open(&clean)?.into_rgb8(),
        image::load_from_memory(&plain)?.into_rgb8()
    );

    assert!(pic::supprimer_exif(&dir.join("kept.png"), &dir.join("clean.png")).is_ok());
    assert!(pic::lire_exif(&dir.join("clean.png")).is_empty());
    Ok(())
}

#[test]
fn image_edits_work_on_layered_and_raw_files() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_special")?;
    for name in ["psd.psd", "dng.dng", "svg.svg", "jxl.jxl"] {
        let source = copy(&format!("pic/{name}"), &dir, name)?;
        let out = dir.join(format!("{name}.png"));
        assert!(pic::pivoter(&source, &out, 90).is_ok(), "{name} rotate");
        assert!(
            pic::recadrer(&source, &out, 0, 0, 50, 50).is_ok(),
            "{name} crop"
        );
        assert!(
            pic::redimensionner_pixels(&source, &out, 64, 0).is_ok(),
            "{name} resize"
        );
        assert!(
            pic::watermark(&source, &out, "x", 12.0, 0.5).is_ok(),
            "{name} watermark"
        );
        assert!(pic::meme(&source, &out, "a", "b").is_ok(), "{name} meme");
        assert!(pic::supprimer_exif(&source, &out).is_ok(), "{name} exif");
    }
    Ok(())
}

#[test]
fn image_formats_keep_frames_profile_and_quality() -> Outcome {
    use crate::modules::pic;
    use image::{AnimationDecoder, ImageDecoder, ImageEncoder, Rgba, RgbaImage};
    let dir = folder("pic_modern")?;
    let path = |name: &str| dir.join(name);

    let heic = copy("pic/heic.heic", &dir, "photo.heic")?;
    assert!(pic::convertir(&heic, &path("heic.png")).is_ok());
    let red = image::open(path("heic.png"))?.into_rgb8();
    assert_eq!(red.dimensions(), (64, 64));
    let pixel = red.get_pixel(32, 32).0;
    assert!(
        pixel[0] > 200 && pixel[1] < 60 && pixel[2] < 60,
        "{pixel:?}"
    );
    assert!(pic::pivoter(&heic, &path("turned.jpg"), 90).is_ok());
    assert_eq!(pic::format_conserve(&heic), "jpg");

    let noise = path("noise.png");
    image::RgbImage::from_fn(200, 150, |x, y| {
        image::Rgb([((x * 7) ^ (y * 13)) as u8, (x * y) as u8, (x + y * 3) as u8])
    })
    .save(&noise)?;
    for (name, quality) in [("low.webp", 2), ("high.webp", 8), ("exact.webp", 10)] {
        assert!(
            pic::compresser(&noise, &path(name), quality).is_ok(),
            "{name}"
        );
    }
    let size = |name: &str| std::fs::metadata(path(name)).map(|m| m.len());
    assert!(size("low.webp")? < size("high.webp")?);
    assert!(size("high.webp")? < size("exact.webp")?);
    assert_eq!(
        image::open(path("exact.webp"))?.into_rgb8(),
        image::open(&noise)?.into_rgb8()
    );

    let mut profile = vec![0u8; 132];
    profile[..4].copy_from_slice(&132u32.to_be_bytes());
    profile[16..20].copy_from_slice(b"RGB ");
    let tagged = path("tagged.png");
    {
        let mut encoder = image::codecs::png::PngEncoder::new(std::fs::File::create(&tagged)?);
        encoder.set_icc_profile(profile.clone())?;
        encoder.write_image(&[9; 48], 4, 4, image::ExtendedColorType::Rgb8)?;
    }
    for (name, quality) in [
        ("icc.jpg", 8),
        ("icc.png", 8),
        ("a.webp", 8),
        ("b.webp", 10),
    ] {
        assert!(
            pic::compresser(&tagged, &path(name), quality).is_ok(),
            "{name}"
        );
        let kept = image::ImageReader::open(path(name))?
            .into_decoder()?
            .icc_profile()?;
        assert_eq!(kept.as_ref(), Some(&profile), "{name}");
    }

    let gif = path("moving.gif");
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(std::fs::File::create(&gif)?);
        for x in [0, 1] {
            let mut frame = RgbaImage::new(16, 8);
            frame.put_pixel(x * 8, 0, Rgba([200, 0, 0, 255]));
            encoder.encode_frame(image::Frame::new(frame))?;
        }
    }
    let webp_frames = |name: &str| -> Result<usize, Box<dyn std::error::Error>> {
        let file = std::io::BufReader::new(std::fs::File::open(path(name))?);
        let decoder = image::codecs::webp::WebPDecoder::new(file)?;
        Ok(decoder.into_frames().collect_frames()?.len())
    };
    let png_frames = |name: &str| -> Result<usize, Box<dyn std::error::Error>> {
        let file = std::io::BufReader::new(std::fs::File::open(path(name))?);
        let decoder = image::codecs::png::PngDecoder::new(file)?;
        Ok(decoder.apng()?.into_frames().collect_frames()?.len())
    };
    assert!(pic::convertir(&gif, &path("moving.webp")).is_ok());
    assert_eq!(webp_frames("moving.webp")?, 2);
    assert!(pic::pivoter(&path("moving.webp"), &path("turned.webp"), 90).is_ok());
    assert_eq!(webp_frames("turned.webp")?, 2);
    assert!(pic::compresser(&gif, &path("lossy.webp"), 5).is_ok());
    assert_eq!(webp_frames("lossy.webp")?, 2);
    assert!(pic::convertir(&gif, &path("moving.png")).is_ok());
    assert_eq!(png_frames("moving.png")?, 2);
    assert!(pic::upscale(&path("moving.png"), &path("big.png"), 2).is_ok());
    assert_eq!(png_frames("big.png")?, 2);
    assert!(pic::supprimer_exif(&path("moving.webp"), &path("clean.webp")).is_ok());
    assert_eq!(webp_frames("clean.webp")?, 2);
    Ok(())
}
