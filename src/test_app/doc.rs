use super::*;

#[test]
fn documents_convert_between_every_pair_of_formats() -> Outcome {
    use crate::modules::doc;
    let dir = folder("doc_matrix")?;
    let md = dir.join("source.md");
    std::fs::write(
        &md,
        "# Title\n\n## Sub\n\n### Third\n\nSome **bold**, *italic* and ***both*** <tags> & {braces} \\ café.\n\n- one\n- two\n\n1. first\n\n> quote\n\n`code`\n\n```\nblock\n```\n\n[link](x)\n",
    )?;
    let inputs = ["md", "html", "docx", "odt", "pdf", "txt"];
    for ext in ["html", "docx", "odt", "pdf", "txt"] {
        let out = dir.join(format!("source.{ext}"));
        assert!(doc::convertir(&md, &out).is_ok(), "md -> {ext}");
    }
    for input in inputs {
        let source = dir.join(format!("source.{input}"));
        for output in [
            "html", "md", "txt", "docx", "odt", "rtf", "epub", "pdf", "tex",
        ] {
            let target = dir.join(format!("{input}_to.{output}"));
            assert!(
                doc::convertir(&source, &target).is_ok(),
                "{input} -> {output}"
            );
            assert!(std::fs::metadata(&target)?.len() > 0, "{input} -> {output}");
        }
        let text = dir.join(format!("{input}_text.txt"));
        assert!(doc::extraire_texte(&source, &text).is_ok(), "{input}");
        assert!(std::fs::read_to_string(&text)?.contains("Title"), "{input}");
    }
    let missing = dir.join("missing.docx");
    for output in [
        "html", "md", "txt", "docx", "odt", "rtf", "epub", "pdf", "tex",
    ] {
        assert!(doc::convertir(&missing, &dir.join(format!("no.{output}"))).is_err());
    }
    assert!(doc::extraire_texte(&missing, &dir.join("no.txt")).is_err());
    for output in ["docx", "odt", "rtf", "epub", "pdf", "html"] {
        let target = dir.join(format!("no/such/out.{output}"));
        assert!(doc::convertir(&md, &target).is_err(), "{output}");
    }
    let format = || crate::modules::doc::FormatSortie::Html;
    let made = |name: &str| dir.join(name);
    assert!(doc::convertir_csv(&md, &made("a.html"), format()).is_ok());
    assert!(doc::traiter_log(&md, &made("b.html")).is_ok());
    assert!(doc::convertir_yaml(&md, &made("c.html"), format()).is_ok());
    assert!(doc::convertir_typst(&md, &made("d.html"), format()).is_ok());
    assert!(doc::convertir_pdf(&md, &made("e.html"), format()).is_ok());
    assert!(doc::convertir_avec_formats(&md, &made("f.html"), None, None).is_ok());
    assert!(doc::convertir_vers_pdf(&md, None).is_ok());
    assert!(doc::convertir_vers_pdf(&missing, None).is_err());
    Ok(())
}

#[test]
fn unsupported_documents_fail_instead_of_being_copied() -> Outcome {
    use crate::modules::doc;
    let dir = folder("doc_unsupported")?;
    let pptx = dir.join("slides.pptx");
    std::fs::write(&pptx, b"PK\x03\x04\xff\xfe")?;
    for ext in [
        "docx", "epub", "html", "md", "odt", "pdf", "rtf", "txt", "tex",
    ] {
        let out = dir.join(format!("slides.{ext}"));
        assert!(doc::convertir(&pptx, &out).is_err(), "pptx -> {ext}");
        assert!(!out.exists(), "pptx -> {ext}");
    }

    let deck = dir.join("deck.pptx");
    minimal_pptx(&deck)?;
    let deck_pdf = dir.join("deck.pdf");
    assert!(doc::convertir(&deck, &deck_pdf).is_ok());
    assert!(std::fs::read(&deck_pdf)?.starts_with(b"%PDF"));
    let deck_txt = dir.join("deck.txt");
    assert!(doc::convertir(&deck, &deck_txt).is_err());
    assert!(!deck_txt.exists());

    let tex = dir.join("source.tex");
    std::fs::write(&tex, "Title")?;
    let pdf = dir.join("tex.pdf");
    assert!(doc::convertir(&tex, &pdf).is_ok());
    assert!(std::fs::read(&pdf)?.starts_with(b"%PDF"));

    let odt = dir.join("source.odt");
    assert!(doc::convertir(&tex, &odt).is_ok());
    let md = dir.join("odt.md");
    assert!(doc::convertir(&odt, &md).is_ok());
    assert!(std::fs::read_to_string(&md)?.contains("Title"));
    Ok(())
}

/// A presentation with one empty slide.
fn minimal_pptx(path: &std::path::Path) -> Outcome {
    use std::io::Write;
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const NS: &str = "xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"";
    let rels = |kind: &str, target: &str| {
        format!(
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/{kind}\" Target=\"{target}\"/></Relationships>"
        )
    };
    let parts = [
        (
            "[Content_Types].xml",
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/></Types>".to_string(),
        ),
        ("_rels/.rels", rels("officeDocument", "ppt/presentation.xml")),
        (
            "ppt/presentation.xml",
            format!("<p:presentation {NS} xmlns:r=\"{REL}\"><p:sldIdLst><p:sldId id=\"256\" r:id=\"rId1\"/></p:sldIdLst><p:sldSz cx=\"9144000\" cy=\"6858000\"/></p:presentation>"),
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            rels("slide", "slides/slide1.xml"),
        ),
        (
            "ppt/slides/slide1.xml",
            format!("<p:sld {NS}><p:cSld><p:spTree/></p:cSld></p:sld>"),
        ),
    ];
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
    for (name, content) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(content.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

/// A one page PDF that draws one image, `side` pixels wide, on 72 points.
fn pdf_with_image(path: &Path, side: u32, color: &str, components: usize, jpeg: bool) -> Outcome {
    use lopdf::content::{Content, Operation};
    use lopdf::{Document, Object, Stream, dictionary};
    let mut seed = 7u32;
    let pixels: Vec<u8> = (0..(side * side) as usize * components)
        .map(|_| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 24) as u8 & 0x3f
        })
        .collect();
    let mut image = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(side),
            "Height" => i64::from(side),
            "ColorSpace" => color,
            "BitsPerComponent" => 8,
        },
        pixels.clone(),
    );
    if jpeg {
        let mut encoded = Vec::new();
        let kind = if components == 1 {
            image::ExtendedColorType::L8
        } else {
            image::ExtendedColorType::Rgb8
        };
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, 100)
            .encode(&pixels, side, side, kind)?;
        image.dict.set("Filter", "DCTDecode");
        image.set_content(encoded);
        image.dict.set("Filter", "DCTDecode");
    } else {
        image.compress()?;
    }
    let mut doc = Document::with_version("1.5");
    let pages = doc.new_object_id();
    let image_id = doc.add_object(image);
    let draw = |name: &str| Operation::new("Do", vec![name.into()]);
    let cm = Operation::new(
        "cm",
        vec![72.into(), 0.into(), 0.into(), 72.into(), 0.into(), 0.into()],
    );
    let form = Content {
        operations: vec![draw("Im0")],
    };
    let form_id = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 1.into(), 1.into()],
            "Matrix" => vec![1.into(), 0.into(), 0.into(), 1.into(), 0.into(), 0.into()],
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
        },
        form.encode()?,
    ));
    let content = Content {
        operations: vec![
            Operation::new("q", vec![]),
            cm,
            draw("Fm0"),
            Operation::new("Q", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode()?));
    let page = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages,
        "Contents" => content_id,
        "Resources" => dictionary! { "XObject" => dictionary! { "Fm0" => form_id } },
        "MediaBox" => vec![0.into(), 0.into(), 72.into(), 72.into()],
    });
    doc.objects.insert(
        pages,
        Object::Dictionary(
            dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 },
        ),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    doc.save(path)?;
    Ok(())
}

fn image_widths(path: &Path) -> Result<Vec<i64>, lopdf::Error> {
    let doc = lopdf::Document::load(path)?;
    Ok(doc
        .objects
        .values()
        .filter_map(|object| object.as_stream().ok())
        .filter_map(|stream| stream.dict.get(b"Width").and_then(|w| w.as_i64()).ok())
        .collect())
}

#[test]
fn oversized_pdf_images_are_downsampled_only_when_asked() -> Outcome {
    use crate::modules::doc;
    let dir = folder("pdf_images")?;
    for (name, color, components, jpeg) in [
        ("rgb_flate", "DeviceRGB", 3, false),
        ("gray_flate", "DeviceGray", 1, false),
        ("rgb_jpeg", "DeviceRGB", 3, true),
        ("gray_jpeg", "DeviceGray", 1, true),
    ] {
        let big = dir.join(format!("{name}.pdf"));
        pdf_with_image(&big, 600, color, components, jpeg)?;
        let kept = dir.join(format!("{name}_kept.pdf"));
        doc::pdf_compresser(&big, &kept, 9)?;
        assert_eq!(image_widths(&kept)?, [600], "{name}");
        let smaller = dir.join(format!("{name}_small.pdf"));
        doc::pdf_compresser_images(&big, &smaller, 9)?;
        assert_eq!(image_widths(&smaller)?, [150], "{name}");
    }
    let low = dir.join("low.pdf");
    pdf_with_image(&low, 100, "DeviceRGB", 3, false)?;
    let same = dir.join("low_out.pdf");
    doc::pdf_compresser_images(&low, &same, 5)?;
    assert_eq!(image_widths(&same)?, [100]);
    let odd = dir.join("cmyk.pdf");
    pdf_with_image(&odd, 600, "DeviceCMYK", 4, false)?;
    doc::pdf_compresser_images(&odd, &same, 5)?;
    assert_eq!(image_widths(&same)?, [600]);
    Ok(())
}

#[test]
fn pdf_tools_fail_cleanly_on_a_broken_file_and_accept_other_documents() -> Outcome {
    use crate::modules::doc::{self, PositionNumero, RectPct};
    let dir = folder("pdf_errors")?;
    let broken = dir.join("broken.pdf");
    std::fs::write(&broken, b"%PDF-1.5 nothing")?;
    let text = dir.join("notes.txt");
    std::fs::write(&text, "hello")?;
    let out = dir.join("out.pdf");
    for input in [&broken, &text] {
        let good = input == &text;
        let results = [
            doc::pdf_rotate(input, &out, 90, None).is_ok(),
            doc::pdf_compresser(input, &out, 5).is_ok(),
            doc::pdf_crop(input, &out, 0.1, 0.1, 0.8, 0.8, Some(&[1])).is_ok(),
            doc::pdf_organiser(input, &out, &[1]).is_ok(),
            doc::pdf_numeroter(input, &out, 1, PositionNumero::BasCentre, 10.0).is_ok(),
            doc::pdf_watermark(input, &out, "w", 20.0, 0.5, None).is_ok(),
            doc::pdf_annoter(
                input,
                &out,
                "a",
                RectPct {
                    x: 0.1,
                    y: 0.1,
                    largeur: 0.2,
                    hauteur: 0.2,
                },
                None,
            )
            .is_ok(),
            doc::pdf_signer(input, &out, "s", PositionNumero::BasCentre, 10.0, None).is_ok(),
            doc::pdf_reparer(input, &out).is_ok(),
            doc::pdf_split(input, &dir.join("pages")).is_ok(),
            doc::pdf_merge(&[input, input], &out).is_ok(),
            doc::pdf_proteger(input, &out, "o", "u", true, true).is_ok(),
        ];
        assert!(
            results.iter().all(|ok| *ok == good),
            "{input:?} {results:?}"
        );
    }
    Ok(())
}
