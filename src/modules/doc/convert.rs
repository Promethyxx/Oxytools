use super::*;

// ════════════════════════════════════════════════════════════════════════
//  MAIN CONVERSION (pure Rust — without pandoc)
// ════════════════════════════════════════════════════════════════════════

/// General conversion: detects input/output formats and converts
pub fn convertir(input: &Path, output: &Path) -> bool {
    crate::log_info(&format!(
        "doc::convertir | {:?} -> {}",
        input,
        output.display()
    ));

    let fmt_in = detecter_format_entree(input);
    let fmt_out = detecter_format_sortie(output);

    let result = match (fmt_in, fmt_out) {
        // ── To PDF ────
        (Some(FormatEntree::Md), Some(FormatSortie::Pdf)) => {
            lire_texte(input).and_then(|t| {
                let html = md_vers_html(&t);
                let texte = html_vers_texte(&html);
                texte_vers_pdf(&texte, output)
            })
        }
        (Some(FormatEntree::Html), Some(FormatSortie::Pdf)) => {
            lire_texte(input).and_then(|html| {
                let texte = html_vers_texte(&html);
                texte_vers_pdf(&texte, output)
            })
        }
        (Some(FormatEntree::Txt) | Some(FormatEntree::Log) | Some(FormatEntree::Csv) |
         Some(FormatEntree::Json) | Some(FormatEntree::Yaml) | Some(FormatEntree::Tex) |
         Some(FormatEntree::Rst) | Some(FormatEntree::Typst), Some(FormatSortie::Pdf)) => {
            lire_texte(input).and_then(|t| texte_vers_pdf(&t, output))
        }
        // ── From DOCX / ODT, keeping formatting ────
        (Some(entree @ (FormatEntree::Docx | FormatEntree::Dotx | FormatEntree::Odt)), Some(sortie)) => {
            convertir_bureautique(input, output, entree, sortie)
        }
        (Some(FormatEntree::Pptx), Some(FormatSortie::Pdf)) => {
            office_vers_pdf(input, output, office2pdf::config::Format::Pptx)
        }

        // ── To HTML ────
        (Some(FormatEntree::Md), Some(FormatSortie::Html)) => {
            lire_texte(input).map(|t| {
                let html = md_vers_html(&t);
                let full = format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"></head><body>\n{}\n</body></html>", html);
                std::fs::write(output, full)
                    .map_err(|e| format!("Write error: {}", e))
            }).and_then(|r| r)
        }
        (Some(FormatEntree::Txt) | Some(FormatEntree::Log) | Some(FormatEntree::Csv) |
         Some(FormatEntree::Json) | Some(FormatEntree::Yaml) | Some(FormatEntree::Tex) |
         Some(FormatEntree::Rst) | Some(FormatEntree::Typst), Some(FormatSortie::Html)) => {
            lire_texte(input).and_then(|t| {
                let html = texte_vers_html(&t);
                std::fs::write(output, html).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Pdf), Some(FormatSortie::Html)) => {
            lire_pdf_texte(input).and_then(|t| {
                let html = texte_vers_html(&t);
                std::fs::write(output, html).map_err(|e| format!("Write error: {}", e))
            })
        }

        // ── To Markdown ────
        (Some(FormatEntree::Html), Some(FormatSortie::Md)) => {
            lire_texte(input).and_then(|html| {
                let md = html_vers_md(&html)?;
                std::fs::write(output, md).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Pdf), Some(FormatSortie::Md)) => {
            lire_pdf_texte(input).and_then(|t| {
                std::fs::write(output, t).map_err(|e| format!("Write error: {}", e))
            })
        }

        // ── To plain text ────
        (Some(FormatEntree::Html), Some(FormatSortie::Plain)) => {
            lire_texte(input).and_then(|html| {
                let texte = html_vers_texte(&html);
                std::fs::write(output, texte).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Md), Some(FormatSortie::Plain)) => {
            lire_texte(input).and_then(|md| {
                let html = md_vers_html(&md);
                let texte = html_vers_texte(&html);
                std::fs::write(output, texte).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Pdf), Some(FormatSortie::Plain | FormatSortie::Tex)) => {
            lire_pdf_texte(input).and_then(|t| {
                std::fs::write(output, t).map_err(|e| format!("Write error: {}", e))
            })
        }

        // ── From Markdown, keeping formatting (bold/italic/headings) ──────────────
        (Some(FormatEntree::Md), Some(FormatSortie::Docx)) => {
            lire_texte(input).map(|t| md_vers_blocs(&t)).and_then(|b| ecrire_docx_riche(&b, output))
        }
        (Some(FormatEntree::Md), Some(FormatSortie::Odt)) => {
            lire_texte(input).map(|t| md_vers_blocs(&t)).and_then(|b| ecrire_odt_riche(&b, output))
        }
        (Some(FormatEntree::Md), Some(FormatSortie::Rtf)) => {
            lire_texte(input).map(|t| md_vers_blocs(&t)).and_then(|b| ecrire_rtf_riche(&b, output))
        }

        (Some(FormatEntree::Pptx), _) => Err(format!("PPTX can only be converted to PDF: {:?}", input)),

        // ── To DOCX (basic: text in a minimal docx) ───────────
        (_, Some(FormatSortie::Docx)) => {
            let texte = match fmt_in {
                Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
                Some(FormatEntree::Pdf) => lire_pdf_texte(input),
                _ => lire_texte(input),
            };
            texte.and_then(|t| ecrire_docx_simple(&t, output))
        }

        // ── To ODT (basic: text in a minimal odt) ───────────
        (_, Some(FormatSortie::Odt)) => {
            let texte = match fmt_in {
                Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
                Some(FormatEntree::Pdf) => lire_pdf_texte(input),
                _ => lire_texte(input),
            };
            texte.and_then(|t| ecrire_odt_simple(&t, output))
        }

        // ── To RTF (basic: text in a minimal rtf) ───────────
        (_, Some(FormatSortie::Rtf)) => {
            let texte = match fmt_in {
                Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
                Some(FormatEntree::Pdf) => lire_pdf_texte(input),
                _ => lire_texte(input),
            };
            texte.and_then(|t| ecrire_rtf_simple(&t, output))
        }

        // ── To EPUB (basic: a single XHTML chapter) ───────
        (_, Some(FormatSortie::Epub)) => {
            let texte = match fmt_in {
                Some(FormatEntree::Md) => lire_texte(input).map(|t| { let h = md_vers_html(&t); html_vers_texte(&h) }),
                Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
                Some(FormatEntree::Pdf) => lire_pdf_texte(input),
                _ => lire_texte(input),
            };
            texte.and_then(|t| ecrire_epub_simple(&t, output))
        }

        // ── Direct copy: same format, or text to a text format ────
        (Some(FormatEntree::Pdf), Some(FormatSortie::Pdf))
        | (Some(FormatEntree::Html), Some(FormatSortie::Html))
        | (
            Some(
                FormatEntree::Txt
                | FormatEntree::Log
                | FormatEntree::Csv
                | FormatEntree::Json
                | FormatEntree::Yaml
                | FormatEntree::Md
                | FormatEntree::Html
                | FormatEntree::Tex
                | FormatEntree::Rst
                | FormatEntree::Typst,
            ),
            Some(FormatSortie::Md | FormatSortie::Plain | FormatSortie::Tex),
        ) => copier(input, output),

        _ => Err(format!("Unsupported conversion: {:?} -> {}", input, output.display())),
    };

    match result {
        Ok(()) => {
            crate::log_info(&format!(
                "doc::convertir OK | {:?} -> {}",
                input,
                output.display()
            ));
            true
        }
        Err(e) => {
            crate::log_error(&format!("doc::convertir FAILED | {}", e));
            false
        }
    }
}

/// PPTX or DOCX → PDF with layout, images, tables and charts (office2pdf)
fn office_vers_pdf(
    input: &Path,
    output: &Path,
    format: office2pdf::config::Format,
) -> Result<(), String> {
    let data = std::fs::read(input).map_err(|e| format!("Read error {:?}: {}", input, e))?;
    // A malformed file must not take the job thread down with it
    let converted = std::panic::catch_unwind(|| {
        office2pdf::convert_bytes(
            &data,
            format,
            &office2pdf::config::ConvertOptions::default(),
        )
    })
    .map_err(|_| format!("Office conversion crashed: {:?}", input))?
    .map_err(|e| format!("Office conversion failed: {}", e))?;
    for warning in &converted.warnings {
        crate::log_warn(&format!("doc::office_vers_pdf | {:?}", warning));
    }
    std::fs::write(output, converted.pdf).map_err(|e| format!("Write error: {}", e))
}

fn convertir_bureautique(
    input: &Path,
    output: &Path,
    entree: FormatEntree,
    sortie: FormatSortie,
) -> Result<(), String> {
    let odt = matches!(entree, FormatEntree::Odt);
    let blocs = || {
        if odt {
            lire_odt_blocs(input)
        } else {
            lire_docx_blocs(input)
        }
    };
    let ecrire = |contenu: String| {
        std::fs::write(output, contenu).map_err(|e| format!("Write error: {}", e))
    };
    match sortie {
        FormatSortie::Pdf if !odt => {
            office_vers_pdf(input, output, office2pdf::config::Format::Docx)
        }
        // office2pdf does not read ODT: it goes through a temporary DOCX
        FormatSortie::Pdf => {
            let tmp = chemin_temporaire(input, "docx");
            let result = blocs()
                .and_then(|b| ecrire_docx_riche(&b, &tmp))
                .and_then(|()| office_vers_pdf(&tmp, output, office2pdf::config::Format::Docx));
            nettoyer_temp(&tmp);
            result
        }
        FormatSortie::Docx if !odt => copier(input, output),
        FormatSortie::Odt if odt => copier(input, output),
        FormatSortie::Docx => ecrire_docx_riche(&blocs()?, output),
        FormatSortie::Odt => ecrire_odt_riche(&blocs()?, output),
        FormatSortie::Rtf => ecrire_rtf_riche(&blocs()?, output),
        FormatSortie::Epub => ecrire_epub(&blocs_vers_html(&blocs()?), output),
        FormatSortie::Html => ecrire(format!(
            "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"></head><body>\n{}</body></html>",
            blocs_vers_html(&blocs()?)
        )),
        FormatSortie::Md => ecrire(blocs_vers_md(&blocs()?)),
        FormatSortie::Plain | FormatSortie::Tex => ecrire(blocs_vers_texte(&blocs()?)),
    }
}

fn copier(input: &Path, output: &Path) -> Result<(), String> {
    std::fs::copy(input, output)
        .map(|_| ())
        .map_err(|e| format!("Copy error: {}", e))
}

/// Conversion with explicit formats
pub fn convertir_avec_formats(
    input: &Path,
    output: &Path,
    _format_entree: Option<FormatEntree>,
    _format_sortie: Option<FormatSortie>,
) -> bool {
    // Delegates to convertir(), which detects formats from extensions
    convertir(input, output)
}

/// Extracts the plain text of a document
pub fn extraire_texte(input: &Path, output: &Path) -> bool {
    let result = match detecter_format_entree(input) {
        Some(FormatEntree::Docx) | Some(FormatEntree::Dotx) => {
            lire_docx_blocs(input).map(|b| blocs_vers_texte(&b))
        }
        Some(FormatEntree::Odt) => lire_odt_blocs(input).map(|b| blocs_vers_texte(&b)),
        Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
        Some(FormatEntree::Md) => lire_texte(input).map(|t| {
            let html = md_vers_html(&t);
            html_vers_texte(&html)
        }),
        Some(FormatEntree::Pdf) => lire_pdf_texte(input),
        _ => lire_texte(input),
    };
    match result {
        Ok(texte) => std::fs::write(output, texte).is_ok(),
        Err(e) => {
            crate::log_error(&format!("doc::extraire_texte FAILED | {}", e));
            false
        }
    }
}

/// Writes a minimal DOCX (a single text paragraph)
pub(super) fn ecrire_docx_simple(texte: &str, output: &Path) -> Result<(), String> {
    let mut corps = String::new();
    for ligne in texte.lines() {
        corps.push_str(&format!(
            "\n    <w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
            xml_escape(ligne)
        ));
    }
    ecrire_docx_avec_corps(&corps, output)
}

pub(super) fn ecrire_docx_riche(blocks: &[Block], output: &Path) -> Result<(), String> {
    ecrire_docx_avec_corps(&blocs_vers_docx_xml(blocks), output)
}

pub(super) fn ecrire_docx_avec_corps(corps_xml: &str, output: &Path) -> Result<(), String> {
    use std::io::Write;
    let file = std::fs::File::create(output).map_err(|e| format!("DOCX creation error: {}", e))?;
    let mut zip_writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    // [Content_Types].xml
    zip_writer
        .start_file("[Content_Types].xml", options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
</Types>"#).map_err(|e| format!("Write error: {}", e))?;

    // _rels/.rels
    zip_writer
        .start_file("_rels/.rels", options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer.write_all(br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
</Relationships>"#).map_err(|e| format!("Write error: {}", e))?;

    // word/_rels/document.xml.rels
    zip_writer
        .start_file("word/_rels/document.xml.rels", options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer
        .write_all(
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
</Relationships>"#,
        )
        .map_err(|e| format!("Write error: {}", e))?;

    // word/document.xml
    zip_writer
        .start_file("word/document.xml", options)
        .map_err(|e| format!("ZIP error: {}", e))?;

    let mut doc_xml = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>"#,
    );

    doc_xml.push_str(corps_xml);

    // Word requires a section properties element (page size, margins) directly
    // in <w:body>, without it the file is structurally invalid and Word
    // reports it as corrupted (or refuses to open it).
    doc_xml.push_str(
        "\n    <w:sectPr>\
         \n      <w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
         \n      <w:pgMar w:top=\"1417\" w:right=\"1417\" w:bottom=\"1417\" w:left=\"1417\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/>\
         \n    </w:sectPr>"
    );
    doc_xml.push_str("\n  </w:body>\n</w:document>");

    zip_writer
        .write_all(doc_xml.as_bytes())
        .map_err(|e| format!("Write error: {}", e))?;

    zip_writer
        .finish()
        .map_err(|e| format!("ZIP finalization error: {}", e))?;

    Ok(())
}

/// Writes a minimal ODT (one text paragraph per line)
pub(super) fn ecrire_odt_simple(texte: &str, output: &Path) -> Result<(), String> {
    let mut corps = String::new();
    for ligne in texte.lines() {
        corps.push_str(&format!("\n      <text:p>{}</text:p>", xml_escape(ligne)));
    }
    ecrire_odt_avec_corps(&corps, "", output)
}

pub(super) fn ecrire_odt_riche(blocks: &[Block], output: &Path) -> Result<(), String> {
    let styles = r#"
    <style:style style:name="OxyBold" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
    <style:style style:name="OxyItalic" style:family="text"><style:text-properties fo:font-style="italic"/></style:style>
    <style:style style:name="OxyBoldItalic" style:family="text"><style:text-properties fo:font-weight="bold" fo:font-style="italic"/></style:style>
    <style:style style:name="OxyCell" style:family="table-cell"><style:table-cell-properties fo:border="0.5pt solid #000000" fo:padding="0.1cm"/></style:style>"#;
    ecrire_odt_avec_corps(&blocs_vers_odt_xml(blocks), styles, output)
}

pub(super) fn ecrire_odt_avec_corps(
    corps_xml: &str,
    styles_xml: &str,
    output: &Path,
) -> Result<(), String> {
    use std::io::Write;
    let file = std::fs::File::create(output).map_err(|e| format!("ODT creation error: {}", e))?;
    let mut zip_writer = zip::ZipWriter::new(file);

    // The "mimetype" file must be first in the archive and NOT compressed
    // (ODF format requirement, otherwise some readers reject it).
    let stored_options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip_writer
        .start_file("mimetype", stored_options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer
        .write_all(b"application/vnd.oasis.opendocument.text")
        .map_err(|e| format!("Write error: {}", e))?;

    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    // META-INF/manifest.xml
    zip_writer
        .start_file("META-INF/manifest.xml", options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer.write_all(br#"<?xml version="1.0" encoding="UTF-8"?>
<manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.2">
  <manifest:file-entry manifest:full-path="/" manifest:version="1.2" manifest:media-type="application/vnd.oasis.opendocument.text"/>
  <manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/>
</manifest:manifest>"#).map_err(|e| format!("Write error: {}", e))?;

    // content.xml
    zip_writer
        .start_file("content.xml", options)
        .map_err(|e| format!("ZIP error: {}", e))?;

    let mut content_xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <office:document-content xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
         xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
         xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
         xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
         xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
         office:version=\"1.2\">",
    );
    if !styles_xml.is_empty() {
        content_xml.push_str("\n  <office:automatic-styles>");
        content_xml.push_str(styles_xml);
        content_xml.push_str("\n  </office:automatic-styles>");
    }
    content_xml.push_str("\n  <office:body>\n    <office:text>");
    content_xml.push_str(corps_xml);
    content_xml.push_str("\n    </office:text>\n  </office:body>\n</office:document-content>");

    zip_writer
        .write_all(content_xml.as_bytes())
        .map_err(|e| format!("Write error: {}", e))?;

    zip_writer
        .finish()
        .map_err(|e| format!("ZIP finalization error: {}", e))?;

    Ok(())
}

/// Writes a minimal RTF (plain text with Unicode escaping)
pub(super) fn ecrire_rtf_simple(texte: &str, output: &Path) -> Result<(), String> {
    let mut rtf = String::from(r"{\rtf1\ansi\deff0{\fonttbl{\f0 Calibri;}}\f0\fs22");
    for ligne in texte.lines() {
        rtf.push('\n');
        rtf.push_str(&rtf_escape(ligne));
        rtf.push_str(r"\par");
    }
    rtf.push('}');

    std::fs::write(output, rtf).map_err(|e| format!("RTF write error: {}", e))
}

pub(super) fn ecrire_rtf_riche(blocks: &[Block], output: &Path) -> Result<(), String> {
    let mut rtf = String::from(r"{\rtf1\ansi\deff0{\fonttbl{\f0 Calibri;}}\f0\fs22");
    rtf.push('\n');
    rtf.push_str(&blocs_vers_rtf(blocks));
    rtf.push('}');

    std::fs::write(output, rtf).map_err(|e| format!("RTF write error: {}", e))
}

/// Writes a minimal EPUB (a single XHTML chapter)
pub(super) fn ecrire_epub_simple(texte: &str, output: &Path) -> Result<(), String> {
    let corps: String = texte
        .lines()
        .map(|ligne| format!("\n  <p>{}</p>", xml_escape(ligne)))
        .collect();
    ecrire_epub(&corps, output)
}

fn ecrire_epub(corps: &str, output: &Path) -> Result<(), String> {
    use std::io::Write;
    let file = std::fs::File::create(output).map_err(|e| format!("EPUB creation error: {}", e))?;
    let mut zip_writer = zip::ZipWriter::new(file);

    // "mimetype" must be the first file in the archive and NOT compressed.
    let stored_options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip_writer
        .start_file("mimetype", stored_options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer
        .write_all(b"application/epub+zip")
        .map_err(|e| format!("Write error: {}", e))?;

    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    // META-INF/container.xml — points to the OPF package
    zip_writer
        .start_file("META-INF/container.xml", options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer
        .write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#,
        )
        .map_err(|e| format!("Write error: {}", e))?;

    // OEBPS/content.opf — metadata + manifest + spine
    zip_writer
        .start_file("OEBPS/content.opf", options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer
        .write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">urn:oxytools:generated</dc:identifier>
    <dc:title>Document</dc:title>
    <dc:language>fr</dc:language>
    <meta property="dcterms:modified">2024-01-01T00:00:00Z</meta>
  </metadata>
  <manifest>
    <item id="content" href="content.xhtml" media-type="application/xhtml+xml"/>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
  </manifest>
  <spine>
    <itemref idref="content"/>
  </spine>
</package>"#,
        )
        .map_err(|e| format!("Write error: {}", e))?;

    // OEBPS/nav.xhtml — minimal table of contents, required by EPUB 3
    zip_writer
        .start_file("OEBPS/nav.xhtml", options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    zip_writer
        .write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Navigation</title></head>
<body>
  <nav epub:type="toc" id="toc">
    <ol><li><a href="content.xhtml">Document</a></li></ol>
  </nav>
</body>
</html>"#,
        )
        .map_err(|e| format!("Write error: {}", e))?;

    // OEBPS/content.xhtml — the actual content
    zip_writer
        .start_file("OEBPS/content.xhtml", options)
        .map_err(|e| format!("ZIP error: {}", e))?;
    let mut xhtml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE html>\n\
         <html xmlns=\"http://www.w3.org/1999/xhtml\">\n\
         <head><title>Document</title><meta charset=\"utf-8\"/></head>\n<body>",
    );
    xhtml.push_str(corps);
    xhtml.push_str("\n</body>\n</html>");
    zip_writer
        .write_all(xhtml.as_bytes())
        .map_err(|e| format!("Write error: {}", e))?;

    zip_writer
        .finish()
        .map_err(|e| format!("ZIP finalization error: {}", e))?;

    Ok(())
}

// Compatibility functions (dead code but kept for the API)
pub fn convertir_csv(input: &Path, output: &Path, _fmt: FormatSortie) -> bool {
    convertir(input, output)
}
pub fn traiter_log(input: &Path, output: &Path) -> bool {
    convertir(input, output)
}
pub fn convertir_yaml(input: &Path, output: &Path, _fmt: FormatSortie) -> bool {
    convertir(input, output)
}
pub fn convertir_typst(input: &Path, output: &Path, _fmt: FormatSortie) -> bool {
    convertir(input, output)
}
pub fn convertir_pdf(input: &Path, output: &Path, _fmt: FormatSortie) -> bool {
    convertir(input, output)
}
pub fn convertir_vers_pdf(
    input: &Path,
    _format_entree: Option<FormatEntree>,
) -> Result<String, String> {
    let output = input.with_extension("pdf");
    if convertir(input, &output) {
        Ok(output.to_string_lossy().to_string())
    } else {
        Err("Conversion to PDF failed".into())
    }
}
