use super::*;

// ═══════════════════════════════════════════════════════════════
//  DOC — conversion (result structure checked according to format)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_doc_convertir_md_vers_pdf() {
    let out_dir = setup("test_doc_convertir_md_vers_pdf");
    let output = format!("{out_dir}/doc_md2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(Path::new(&format!("{TEST_DOC}/md.md")), Path::new(&output))
            .is_ok(),
        "MD→PDF failed"
    );
    assert_output(&output, "MD→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL MD→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_convertir_md_vers_html() {
    let out_dir = setup("test_doc_convertir_md_vers_html");
    let output = format!("{out_dir}/doc_md2html.html");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(Path::new(&format!("{TEST_DOC}/md.md")), Path::new(&output))
            .is_ok(),
        "MD→HTML failed"
    );
    assert_output(&output, "MD→HTML");
    assert_contient_texte(&output, "<", "MD→HTML");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_md_vers_docx() {
    let out_dir = setup("test_doc_convertir_md_vers_docx");
    let output = format!("{out_dir}/doc_md2docx.docx");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(Path::new(&format!("{TEST_DOC}/md.md")), Path::new(&output))
            .is_ok(),
        "MD→DOCX failed"
    );
    assert_output(&output, "MD→DOCX");
    assert_zip_contient(&output, "word/document.xml", "MD→DOCX");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_docx_vers_pdf() {
    let out_dir = setup("test_doc_convertir_docx_vers_pdf");
    let output = format!("{out_dir}/doc_docx2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/docx.docx")),
            Path::new(&output)
        )
        .is_ok(),
        "DOCX→PDF failed"
    );
    assert_output(&output, "DOCX→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL DOCX→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_convertir_docx_vers_html() {
    let out_dir = setup("test_doc_convertir_docx_vers_html");
    let output = format!("{out_dir}/doc_docx2html.html");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/docx.docx")),
            Path::new(&output)
        )
        .is_ok(),
        "DOCX→HTML failed"
    );
    assert_output(&output, "DOCX→HTML");
    assert_contient_texte(&output, "<", "DOCX→HTML");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_html_vers_pdf() {
    let out_dir = setup("test_doc_convertir_html_vers_pdf");
    let output = format!("{out_dir}/doc_html2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/html.html")),
            Path::new(&output)
        )
        .is_ok(),
        "HTML→PDF failed"
    );
    assert_output(&output, "HTML→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL HTML→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_html_vers_md_keeps_struck_text_and_drops_code() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_htmd_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (input, output) = (dir.join("page.html"), dir.join("page.md"));
    std::fs::write(
        &input,
        "<head><title>T</title><style>p{}</style></head><h1>A</h1><p><s>old</s></p><script>x()</script>",
    )
    .map_err(|e| e.to_string())?;
    assert!(crate::modules::doc::convertir(&input, &output).is_ok());
    let md = std::fs::read_to_string(&output).map_err(|e| e.to_string())?;
    assert_eq!(md.trim(), "# A\n\n~~old~~");
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

fn doc_round_trip(name: &str, source: &str, via: &str) -> Result<String, String> {
    let dir = std::env::temp_dir().join(format!("oxytools_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let input = dir.join(source.split_once('\n').map_or("", |(file, _)| file));
    std::fs::write(&input, source.split_once('\n').map_or("", |(_, body)| body))
        .map_err(|e| e.to_string())?;
    let middle = dir.join(format!("middle.{via}"));
    let output = dir.join("output.txt");
    assert!(crate::modules::doc::convertir(&input, &middle).is_ok());
    assert!(crate::modules::doc::extraire_texte(&middle, &output).is_ok());
    let text = std::fs::read_to_string(&output).map_err(|e| e.to_string())?;
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    Ok(text)
}

#[test]
fn test_doc_docx_and_odt_keep_escaped_characters() -> Result<(), String> {
    for via in ["docx", "odt"] {
        let text = doc_round_trip("entities", "in.txt\nR&D <b> \"q\" 'a' &amp;", via)?;
        assert_eq!(text.trim(), "R&D <b> \"q\" 'a' &amp;", "{via}");
    }
    Ok(())
}

#[test]
fn test_doc_markdown_keeps_tables_code_and_nested_lists() -> Result<(), String> {
    let source = "in.md\n- parent\n    - child\n- last\n\n| a | b |\n|---|---|\n|   | 2 |\n\n```\nfn x() {\n    a  &  b\n}\n```\n";
    let expected = "• parent\n  • child\n• last\na | b\n | 2\nfn x() {\n    a  &  b\n}";
    for via in ["docx", "odt"] {
        let text = doc_round_trip("blocks", source, via)?;
        assert_eq!(text.trim(), expected, "{via}");
    }
    let rtf = doc_round_trip("blocks_rtf", source, "rtf")?;
    for part in [
        "parent",
        "child",
        "\\trowd",
        "\\intbl a\\cell",
        "    a  &  b",
    ] {
        assert!(rtf.contains(part), "rtf lost {part:?}");
    }
    Ok(())
}

#[test]
fn test_doc_html_to_text_drops_code_and_separates_blocks() -> Result<(), String> {
    let source = "in.html\n<head><title>T</title><style>p { x: 1 }</style></head><!-- <p>no</p> --><h1>A</h1><p title=\"x>y\">B<br>C</p>\n<p>1 < 2 &amp;lt;</p><SCRIPT>if (a<b) x()</SCRIPT><table><tr><td>d</td><td>e</td></tr></table>";
    let text = doc_round_trip("html_text", source, "txt")?;
    assert_eq!(text.trim(), "A\nB\nC\n1 < 2 &lt;\nd\te");
    Ok(())
}

#[test]
fn test_doc_html_to_text_decodes_entities() -> Result<(), String> {
    let source = "in.html\n<p>&eacute;&#233;&#xE9; &copy;&euro;&#146; a&nbsp;b R & D &amp;eacute; &nope; &#0;</p>";
    let text = doc_round_trip("entities_html", source, "txt")?;
    assert_eq!(text.trim(), "ééé ©€’ a b R & D &eacute; &nope; &#0;");
    Ok(())
}

#[test]
fn test_doc_pdf_tools_follow_rotation_and_keep_annotations() -> Result<(), String> {
    use crate::modules::doc::{self, RectPct};
    use lopdf::{Object, dictionary};
    let dir = std::env::temp_dir().join(format!("oxytools_rotated_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = |name: &str| dir.join(name);
    let mut doc = lopdf::Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let old = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Text" });
    let list = doc.add_object(vec![Object::Reference(old)]);
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Annots" => list,
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![Object::Reference(page)], "Count" => 1,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 400.into()], "Rotate" => 90,
        }),
    );
    let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", root);
    doc.save(file("in.pdf")).map_err(|e| e.to_string())?;

    let page_of = |name: &str| -> Result<lopdf::Dictionary, String> {
        let doc = lopdf::Document::load(file(name)).map_err(|e| e.to_string())?;
        let id = *doc.get_pages().get(&1).ok_or("no page")?;
        doc.get_dictionary(id).cloned().map_err(|e| e.to_string())
    };
    let numbers = |dict: &lopdf::Dictionary, key: &[u8]| -> Result<Vec<f32>, String> {
        let array = dict
            .get(key)
            .and_then(Object::as_array)
            .map_err(|e| e.to_string())?;
        array
            .iter()
            .map(|o| o.as_float().map_err(|e| e.to_string()))
            .collect()
    };

    doc::pdf_rotate(&file("in.pdf"), &file("turned.pdf"), 90, None)?;
    let turned = page_of("turned.pdf")?;
    assert_eq!(
        turned.get(b"Rotate").and_then(Object::as_i64).ok(),
        Some(180)
    );

    // Displayed page is 400 x 200: the left half is the bottom half of the sheet
    doc::pdf_crop(
        &file("in.pdf"),
        &file("cropped.pdf"),
        0.0,
        0.0,
        50.0,
        100.0,
        None,
    )?;
    assert_eq!(
        numbers(&page_of("cropped.pdf")?, b"CropBox")?,
        [0.0, 0.0, 200.0, 200.0]
    );

    let rect = RectPct {
        x: 0.0,
        y: 0.0,
        largeur: 50.0,
        hauteur: 10.0,
    };
    doc::pdf_annoter(&file("in.pdf"), &file("noted.pdf"), "n", rect, None)?;
    let noted = page_of("noted.pdf")?;
    let annots = noted
        .get(b"Annots")
        .and_then(Object::as_array)
        .map_err(|e| e.to_string())?;
    assert_eq!(annots.len(), 2);
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

#[test]
fn test_doc_docx_and_odt_keep_formatting() -> Result<(), String> {
    use crate::modules::doc::convertir;
    let dir = std::env::temp_dir().join(format!("oxytools_office_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = |name: &str| dir.join(name);
    let source = "# Title\n\nSome **bold** and *italic* & more.\n\n- one\n- two\n\n| a | b |\n|---|---|\n| 1 | **2** |\n\n<div>kept</div>\n";
    let expected = "# Title\n\nSome **bold** and *italic* & more.\n\n- one\n- two\n\n| a | b |\n|---|---|\n| 1 | **2** |\n\nkept\n";
    std::fs::write(file("in.md"), source).map_err(|e| e.to_string())?;
    let read = |name: &str| std::fs::read_to_string(file(name)).map_err(|e| e.to_string());

    for (from, via) in [("docx", "odt"), ("odt", "docx")] {
        let first = file(&format!("first.{from}"));
        let second = file(&format!("second.{via}"));
        assert!(convertir(&file("in.md"), &first).is_ok());
        assert!(convertir(&first, &second).is_ok());
        assert!(convertir(&second, &file("out.md")).is_ok());
        assert_eq!(read("out.md")?, expected, "{from} -> {via}");
        assert!(convertir(&first, &file("out.html")).is_ok());
        let html = read("out.html")?;
        for part in [
            "<h1>Title</h1>",
            "<strong>bold</strong>",
            "<li>one</li>",
            "<td>a</td>",
        ] {
            assert!(html.contains(part), "{from}: {part}");
        }
        assert!(convertir(&first, &file("out.pdf")).is_ok(), "{from} -> pdf");
        assert!(pdf_page_count(file("out.pdf").to_str().ok_or("path")?) > 0);
    }
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

#[test]
fn test_doc_rich_formats_keep_lists_images_and_styles() -> Result<(), String> {
    use crate::modules::doc::convertir;
    let dir = std::env::temp_dir().join(format!("oxytools_rich_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = |name: &str| dir.join(name);
    let read = |name: &str| std::fs::read_to_string(file(name)).map_err(|e| e.to_string());
    image::RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 30]))
        .save(file("red.png"))
        .map_err(|e| e.to_string())?;
    let source = "# Title\n\n1. one\n2. two\n    - inner\n3. three\n\n<u>under</u> and ~~gone~~\n\n![alt](red.png)\n";
    std::fs::write(file("in.md"), source).map_err(|e| e.to_string())?;

    for (from, via) in [("docx", "odt"), ("odt", "docx")] {
        let first = file(&format!("first.{from}"));
        let second = file(&format!("second.{via}"));
        assert!(convertir(&file("in.md"), &first).is_ok());
        assert!(convertir(&first, &second).is_ok());
        assert!(convertir(&second, &file("out.md")).is_ok());
        let md = read("out.md")?;
        for part in [
            "# Title",
            "1. one\n2. two\n    - inner\n3. three",
            "<u>under</u> and ~~gone~~",
            "![](data:image/png;base64,",
        ] {
            assert!(md.contains(part), "{from} -> {via}: {part:?} not in {md}");
        }
        for target in ["html", "rtf", "epub", "pdf"] {
            assert!(
                convertir(&second, &file(&format!("out.{target}"))).is_ok(),
                "{via} -> {target}"
            );
        }
        let html = read("out.html")?;
        for part in ["<ol><li>one", "<ul><li>inner", "<img src=\"data:image/png"] {
            assert!(html.contains(part), "{via}: {part:?} not in {html}");
        }
        assert!(read("out.rtf")?.contains(r"\pict\pngblip"));
    }

    // Colour, alignment and page size survive between DOCX and ODT
    let rtf_of = |input: &std::path::Path| -> Result<String, String> {
        assert!(convertir(input, &file("style.rtf")).is_ok());
        read("style.rtf")
    };
    let mut bytes = Vec::new();
    {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        zip.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .map_err(|e| e.to_string())?;
        zip.write_all(
            br#"<w:document xmlns:w="w"><w:body><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:color w:val="FF0000"/></w:rPr><w:t>red</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="16838" w:h="11906"/></w:sectPr></w:body></w:document>"#,
        )
        .map_err(|e| e.to_string())?;
        zip.finish().map_err(|e| e.to_string())?;
    }
    std::fs::write(file("style.docx"), bytes).map_err(|e| e.to_string())?;
    assert!(convertir(&file("style.docx"), &file("style.odt")).is_ok());
    for input in ["style.docx", "style.odt"] {
        let rtf = rtf_of(&file(input))?;
        for part in [
            r"\red255\green0\blue0",
            r"\qc",
            r"\paperw16838",
            r"\cf1 red",
        ] {
            assert!(rtf.contains(part), "{input}: {part} not in {rtf}");
        }
    }

    // PDF input: the large line becomes a heading and the image is kept
    assert!(convertir(&file("first.docx"), &file("source.pdf")).is_ok());
    assert!(convertir(&file("source.pdf"), &file("from_pdf.md")).is_ok());
    let md = read("from_pdf.md")?;
    assert!(md.contains("# Title"), "{md}");
    assert!(md.contains("data:image/"), "no image in {md}");
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

#[test]
fn test_doc_convertir_html_vers_md() {
    let out_dir = setup("test_doc_convertir_html_vers_md");
    let output = format!("{out_dir}/doc_html2md.md");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/html.html")),
            Path::new(&output)
        )
        .is_ok(),
        "HTML→MD failed"
    );
    assert_output(&output, "HTML→MD");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_txt_vers_pdf() {
    let out_dir = setup("test_doc_convertir_txt_vers_pdf");
    let output = format!("{out_dir}/doc_txt2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/txt.txt")),
            Path::new(&output)
        )
        .is_ok(),
        "TXT→PDF failed"
    );
    assert_output(&output, "TXT→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL TXT→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_convertir_txt_vers_html() {
    let out_dir = setup("test_doc_convertir_txt_vers_html");
    let output = format!("{out_dir}/doc_txt2html.html");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/txt.txt")),
            Path::new(&output)
        )
        .is_ok(),
        "TXT→HTML failed"
    );
    assert_output(&output, "TXT→HTML");
    assert_contient_texte(&output, "<", "TXT→HTML");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_odt_vers_pdf() {
    let out_dir = setup("test_doc_convertir_odt_vers_pdf");
    let output = format!("{out_dir}/doc_odt2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/odt.odt")),
            Path::new(&output)
        )
        .is_ok(),
        "ODT→PDF failed"
    );
    assert_output(&output, "ODT→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL ODT→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_convertir_odt_vers_html() {
    let out_dir = setup("test_doc_convertir_odt_vers_html");
    let output = format!("{out_dir}/doc_odt2html.html");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/odt.odt")),
            Path::new(&output)
        )
        .is_ok(),
        "ODT→HTML failed"
    );
    assert_output(&output, "ODT→HTML");
    assert_contient_texte(&output, "<", "ODT→HTML");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  DOC — format detection
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_doc_detecter_format_entree_md() {
    setup_tools();
    let fmt = crate::modules::doc::detecter_format_entree(Path::new(&format!("{TEST_DOC}/md.md")));
    println!("  format entree MD: {:?}", fmt);
}

#[test]
fn test_doc_detecter_format_entree_docx() {
    setup_tools();
    let fmt =
        crate::modules::doc::detecter_format_entree(Path::new(&format!("{TEST_DOC}/docx.docx")));
    println!("  format entree DOCX: {:?}", fmt);
}

#[test]
fn test_doc_detecter_format_entree_html() {
    setup_tools();
    let fmt =
        crate::modules::doc::detecter_format_entree(Path::new(&format!("{TEST_DOC}/html.html")));
    println!("  format entree HTML: {:?}", fmt);
}

#[test]
fn test_doc_detecter_format_sortie_pdf() {
    setup_tools();
    let fmt = crate::modules::doc::detecter_format_sortie(Path::new("output.pdf"));
    println!("  output format pdf: {:?}", fmt);
}

#[test]
fn test_doc_detecter_format_sortie_html() {
    setup_tools();
    let fmt = crate::modules::doc::detecter_format_sortie(Path::new("output.html"));
    println!("  output format html: {:?}", fmt);
}

// ═══════════════════════════════════════════════════════════════
//  DOC — PDF operations (page count checked at each step)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_doc_pdf_split() {
    let out_dir = setup("test_doc_pdf_split");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output_dir = format!("{out_dir}/pdf_split_pages");
    let _ = fs::remove_dir_all(&output_dir);
    let _ = fs::create_dir_all(&output_dir);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_split(Path::new(&input), Path::new(&output_dir));
    assert!(result.is_ok(), "pdf_split failed : {:?}", result);
    let fichiers: Vec<_> = fs::read_dir(&output_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert_eq!(
        fichiers.len(),
        pages_source,
        "FAIL pdf_split — {} files produced, {} pages expected (one per source page)",
        fichiers.len(),
        pages_source
    );
    for f in &fichiers {
        let p = f.path();
        let n = pdf_page_count(p.to_str().unwrap());
        assert_eq!(
            n, 1,
            "FAIL pdf_split — {:?} contains {n} pages instead of one",
            p
        );
    }
    let _ = fs::remove_dir_all(&output_dir);
}

#[test]
fn test_doc_pdf_merge() {
    let out_dir = setup("test_doc_pdf_merge");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_merged.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let p = Path::new(&input);
    let result = crate::modules::doc::pdf_merge(&[p, p], Path::new(&output));
    assert!(result.is_ok(), "pdf_merge failed : {:?}", result);
    assert_output(&output, "pdf merge");
    assert_pdf_pages(&output, pages_source * 2, "pdf merge (2 copies)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_rotate() {
    let out_dir = setup("test_doc_pdf_rotate");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_rot90.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_rotate(Path::new(&input), Path::new(&output), 90, None);
    assert!(result.is_ok(), "pdf_rotate 90 failed : {:?}", result);
    assert_output(&output, "pdf rotate 90°");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf rotate 90° (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_rotate_180() {
    let out_dir = setup("test_doc_pdf_rotate_180");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_rot180.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_rotate(Path::new(&input), Path::new(&output), 180, None);
    assert!(result.is_ok(), "pdf_rotate 180 failed : {:?}", result);
    assert_output(&output, "pdf rotate 180°");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf rotate 180° (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_rotate_pages_specifiques() {
    let out_dir = setup("test_doc_pdf_rotate_pages_specifiques");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_rot_p1.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let pages = vec![1u32];
    let result =
        crate::modules::doc::pdf_rotate(Path::new(&input), Path::new(&output), 90, Some(&pages));
    assert!(result.is_ok(), "pdf_rotate page 1 failed : {:?}", result);
    assert_output(&output, "pdf rotate page 1");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf rotate page 1 (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_compress() {
    let out_dir = setup("test_doc_pdf_compress");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_comp.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_compresser(Path::new(&input), Path::new(&output), 9);
    assert!(result.is_ok(), "pdf_compresser failed : {:?}", result);
    assert_output(&output, "pdf compress");
    assert_pdf_pages(&output, pages_source, "pdf compress (page count unchanged)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_crop() {
    let out_dir = setup("test_doc_pdf_crop");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_crop.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_crop(
        Path::new(&input),
        Path::new(&output),
        10.0,
        10.0,
        80.0,
        80.0,
        None,
    );
    assert!(result.is_ok(), "pdf_crop failed : {:?}", result);
    assert_output(&output, "pdf crop");
    assert_pdf_pages(&output, pages_source, "pdf crop (page count unchanged)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_organiser() {
    let out_dir = setup("test_doc_pdf_organiser");
    let output = format!("{out_dir}/doc_pdf_org.pdf");
    cleanup(&output);
    let result = crate::modules::doc::pdf_organiser(
        Path::new(&format!("{TEST_DOC}/pdf.pdf")),
        Path::new(&output),
        &[1],
    );
    assert!(result.is_ok(), "pdf_organiser failed : {:?}", result);
    assert_output(&output, "pdf organiser");
    assert_pdf_pages(&output, 1, "pdf organize (a single page selected)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_supprimer_pages() {
    let out_dir = setup("test_doc_pdf_supprimer_pages");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let merged = format!("{out_dir}/doc_pdf_for_del.pdf");
    cleanup(&merged);
    let p = Path::new(&input);
    let _ = crate::modules::doc::pdf_merge(&[p, p, p], Path::new(&merged));
    let pages_avant = pdf_page_count(&merged);

    let output = format!("{out_dir}/doc_pdf_del.pdf");
    cleanup(&output);
    let result =
        crate::modules::doc::pdf_supprimer_pages(Path::new(&merged), Path::new(&output), &[2]);
    assert!(result.is_ok(), "pdf_supprimer_pages failed : {:?}", result);
    assert_output(&output, "pdf supprimer page");
    assert_pdf_pages(&output, pages_avant - 1, "pdf delete page (one page fewer)");
    cleanup(&output);
    cleanup(&merged);
}

#[test]
fn test_doc_pdf_numeroter() {
    let out_dir = setup("test_doc_pdf_numeroter");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_num.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_numeroter(
        Path::new(&input),
        Path::new(&output),
        1,
        crate::modules::doc::PositionNumero::BasCentre,
        10.0,
    );
    assert!(result.is_ok(), "pdf_numeroter failed : {:?}", result);
    assert_output(&output, "pdf numbering");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf numbering (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_watermark() {
    let out_dir = setup("test_doc_pdf_watermark");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_wm.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_watermark(
        Path::new(&input),
        Path::new(&output),
        "TEST",
        40.0,
        0.3,
        None,
    );
    assert!(result.is_ok(), "pdf_watermark failed : {:?}", result);
    assert_output(&output, "pdf watermark");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf watermark (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_repair() {
    let out_dir = setup("test_doc_pdf_repair");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_rep.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_reparer(Path::new(&input), Path::new(&output));
    assert!(result.is_ok(), "pdf_reparer failed : {:?}", result);
    assert_output(&output, "pdf repair");
    assert_pdf_pages(&output, pages_source, "pdf repair (page count unchanged)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_protect_unlock() {
    let out_dir = setup("test_doc_pdf_protect_unlock");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let protected = format!("{out_dir}/doc_pdf_prot.pdf");
    let unlocked = format!("{out_dir}/doc_pdf_unlk.pdf");
    cleanup(&protected);
    cleanup(&unlocked);
    let pages_source = pdf_page_count(&input);

    let result = crate::modules::doc::pdf_proteger(
        Path::new(&input),
        Path::new(&protected),
        "owner123",
        "user123",
        true,
        false,
    );
    assert!(result.is_ok(), "pdf_proteger failed : {:?}", result);
    assert_output(&protected, "pdf protect");

    let result = crate::modules::doc::pdf_dechiffrer(
        Path::new(&protected),
        Path::new(&unlocked),
        "owner123",
    );
    assert!(result.is_ok(), "pdf_dechiffrer failed : {:?}", result);
    assert_output(&unlocked, "pdf unlock");
    assert_pdf_pages(
        &unlocked,
        pages_source,
        "pdf protect+unlock (page count unchanged)",
    );

    cleanup(&protected);
    cleanup(&unlocked);
}

// ═══════════════════════════════════════════════════════════════
//  DOC — PDF regressions (content checked, not only page counts)
// ═══════════════════════════════════════════════════════════════
fn pdf_page_text(path: &str, page: u32) -> String {
    lopdf::Document::load(path)
        .unwrap_or_else(|e| panic!("PDF unreadable {path} : {e}"))
        .extract_text(&[page])
        .unwrap_or_else(|e| panic!("text extraction failed {path} page {page} : {e}"))
}

fn text_to_pdf(dir: &str, name: &str, content: &str) -> String {
    fs::create_dir_all(dir).expect("cannot create directory");
    let txt = format!("{dir}/{name}.txt");
    let pdf = format!("{dir}/{name}.pdf");
    fs::write(&txt, content).expect("cannot write text file");
    assert!(
        crate::modules::doc::convertir(Path::new(&txt), Path::new(&pdf)).is_ok(),
        "FAIL txt to pdf conversion for {txt}"
    );
    pdf
}

#[test]
fn test_doc_txt_to_pdf_accents_and_page_breaks() {
    let out_dir = setup("test_doc_txt_to_pdf_accents_and_page_breaks");
    let long_word = "é".repeat(300);
    let content = format!("Première page {long_word}\x0cDeuxième page\x0cTroisième page");
    let pdf = text_to_pdf(&out_dir, "accents", &content);
    assert!(
        pdf_page_count(&pdf) >= 3,
        "FAIL form feeds must start new pages"
    );
    assert!(
        pdf_page_text(&pdf, 1).contains("Premi"),
        "FAIL first page text missing"
    );
}

#[test]
fn test_doc_pdf_split_pages_keep_their_own_text() {
    let out_dir = setup("test_doc_pdf_split_pages_keep_their_own_text");
    let pdf = text_to_pdf(&out_dir, "three", "alpha\x0cbravo\x0ccharlie");
    let split_dir = format!("{out_dir}/split");
    let _ = fs::create_dir_all(&split_dir);
    let files = crate::modules::doc::pdf_split(Path::new(&pdf), Path::new(&split_dir))
        .expect("pdf_split failed");
    assert_eq!(files.len(), 3, "FAIL one file per page expected");
    let mut sorted = fs::read_dir(&split_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect::<Vec<_>>();
    sorted.sort();
    for (path, mot) in sorted.iter().zip(["alpha", "bravo", "charlie"]) {
        let p = path.to_str().unwrap();
        assert_eq!(pdf_page_count(p), 1, "FAIL split file must hold one page");
        assert!(
            pdf_page_text(p, 1).contains(mot),
            "FAIL split page {p} does not contain {mot}"
        );
    }
}

#[test]
fn test_doc_pdf_merge_keeps_order_and_same_stem_inputs() {
    let out_dir = setup("test_doc_pdf_merge_keeps_order_and_same_stem_inputs");
    let a = text_to_pdf(&format!("{out_dir}/a"), "same", "first\x0csecond");
    let b = text_to_pdf(&format!("{out_dir}/b"), "same", "third");
    let output = format!("{out_dir}/merged.pdf");
    crate::modules::doc::pdf_merge(&[Path::new(&a), Path::new(&b)], Path::new(&output))
        .expect("pdf_merge failed");
    assert_pdf_pages(&output, 3, "merge page count");
    for (page, mot) in [(1, "first"), (2, "second"), (3, "third")] {
        assert!(
            pdf_page_text(&output, page).contains(mot),
            "FAIL merged page {page} must contain {mot}"
        );
    }
}

#[test]
fn test_doc_pdf_protect_uses_aes256() {
    let out_dir = setup("test_doc_pdf_protect_uses_aes256");
    let pdf = text_to_pdf(&out_dir, "secret", "confidential");
    let protected = format!("{out_dir}/protected.pdf");
    crate::modules::doc::pdf_proteger(
        Path::new(&pdf),
        Path::new(&protected),
        "owner123",
        "user123",
        true,
        false,
    )
    .expect("pdf_proteger failed");
    let octets = fs::read(&protected).unwrap();
    let contient = |motif: &[u8]| octets.windows(motif.len()).any(|w| w == motif);
    assert!(
        contient(b"/V 5") && contient(b"/R 6"),
        "FAIL expected AES-256 (V5, R6)"
    );
    assert!(!contient(b"confidential"), "FAIL content must be encrypted");
}

#[test]
fn test_doc_pdf_overlay_wraps_original_content() {
    let out_dir = setup("test_doc_pdf_overlay_wraps_original_content");
    let pdf = text_to_pdf(&out_dir, "plain", "body");
    let output = format!("{out_dir}/numbered.pdf");
    crate::modules::doc::pdf_numeroter(
        Path::new(&pdf),
        Path::new(&output),
        1,
        crate::modules::doc::PositionNumero::BasCentre,
        12.0,
    )
    .expect("pdf_numeroter failed");
    let doc = lopdf::Document::load(&output).unwrap();
    let page_id = *doc.get_pages().get(&1).unwrap();
    let contenu = doc.get_page_content(page_id);
    let texte = String::from_utf8_lossy(&contenu);
    let q = texte.matches("\nq\n").count() + usize::from(texte.starts_with("q\n"));
    let big_q = texte.matches("\nQ\n").count();
    assert!(
        q >= 2 && q == big_q,
        "FAIL q/Q must be balanced and isolate the page content"
    );
}
