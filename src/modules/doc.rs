use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lopdf::content::{Content, Operation};
use lopdf::encryption::crypt_filters::{Aes128CryptFilter, CryptFilter};
use lopdf::encryption::{EncryptionState, EncryptionVersion, Permissions};
use lopdf::{Document, Object, ObjectId, SaveOptions, Stream, dictionary};

// ════════════════════════════════════════════════════════════════════════
//  ENUMS FORMATS
// ════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy)]
pub enum FormatEntree {
    Docx,
    Csv,
    Dotx,
    Json,
    Log,
    Md,
    Odt,
    Typst,
    Yaml,
    Html,
    Tex,
    Rst,
    Pdf,
    Txt,
}

#[derive(Debug, Clone, Copy)]
pub enum FormatSortie {
    Docx,
    Html,
    Md,
    Odt,
    Tex,
    Plain,
    Pdf,
    Rtf,
    Epub,
}

pub fn detecter_format_entree(path: &Path) -> Option<FormatEntree> {
    path.extension()?
        .to_str()
        .and_then(|ext| match ext.to_lowercase().as_str() {
            "docx" => Some(FormatEntree::Docx),
            "dotx" => Some(FormatEntree::Dotx),
            "csv" => Some(FormatEntree::Csv),
            "json" => Some(FormatEntree::Json),
            "log" => Some(FormatEntree::Log),
            "md" | "markdown" => Some(FormatEntree::Md),
            "odt" => Some(FormatEntree::Odt),
            "typst" | "typ" => Some(FormatEntree::Typst),
            "yaml" | "yml" => Some(FormatEntree::Yaml),
            "html" | "htm" => Some(FormatEntree::Html),
            "tex" => Some(FormatEntree::Tex),
            "rst" => Some(FormatEntree::Rst),
            "pdf" => Some(FormatEntree::Pdf),
            "txt" | "text" | "nfo" => Some(FormatEntree::Txt),
            _ => None,
        })
}

pub fn detecter_format_sortie(output: &Path) -> Option<FormatSortie> {
    output
        .extension()?
        .to_str()
        .and_then(|ext| match ext.to_lowercase().as_str() {
            "docx" => Some(FormatSortie::Docx),
            "html" | "htm" => Some(FormatSortie::Html),
            "md" | "markdown" => Some(FormatSortie::Md),
            "odt" => Some(FormatSortie::Odt),
            "tex" => Some(FormatSortie::Tex),
            "txt" => Some(FormatSortie::Plain),
            "rtf" => Some(FormatSortie::Rtf),
            "epub" => Some(FormatSortie::Epub),
            "pdf" => Some(FormatSortie::Pdf),
            _ => None,
        })
}

// ════════════════════════════════════════════════════════════════════════
//  FORMAT READERS (pure Rust)
// ════════════════════════════════════════════════════════════════════════

/// Reads a plain text file
fn lire_texte(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("Read error {:?}: {}", path, e))
}

/// Markdown → HTML via pulldown-cmark
fn md_vers_html(texte: &str) -> String {
    let mut opts = pulldown_cmark::Options::empty();
    opts.insert(pulldown_cmark::Options::ENABLE_TABLES);
    opts.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    opts.insert(pulldown_cmark::Options::ENABLE_TASKLISTS);
    let parser = pulldown_cmark::Parser::new_ext(texte, opts);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

/// HTML → Markdown via html2md
fn html_vers_md(html: &str) -> String {
    html2md::parse_html(html)
}

// ════════════════════════════════════════════════════════════════════════
//  STRUCTURED MARKDOWN — to keep bold/italic/headings when going to DOCX/ODT/RTF
// ════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone)]
enum Inline {
    Text(String),
    Bold(String),
    Italic(String),
    BoldItalic(String),
}

#[derive(Debug, Clone)]
enum Block {
    Heading(u8, Vec<Inline>),
    Paragraph(Vec<Inline>),
}

/// Parses Markdown into a list of formatted blocks (headings, bold, italic)
/// instead of flattening everything to plain text.
fn md_vers_blocs(texte: &str) -> Vec<Block> {
    use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    let parser = Parser::new_ext(texte, opts);

    let mut blocks = Vec::new();
    let mut current: Vec<Inline> = Vec::new();
    let mut heading_level: Option<u8> = None;
    let mut bold_depth = 0u32;
    let mut italic_depth = 0u32;

    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading_level = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
                current.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(level) = heading_level.take() {
                    blocks.push(Block::Heading(level, std::mem::take(&mut current)));
                }
            }
            Event::Start(Tag::Paragraph) => current.clear(),
            Event::End(TagEnd::Paragraph) => {
                if heading_level.is_none() && !current.is_empty() {
                    blocks.push(Block::Paragraph(std::mem::take(&mut current)));
                }
            }
            Event::Start(Tag::Item) => current.clear(),
            Event::End(TagEnd::Item) => {
                if !current.is_empty() {
                    current.insert(0, Inline::Text("• ".to_string()));
                    blocks.push(Block::Paragraph(std::mem::take(&mut current)));
                }
            }
            Event::Start(Tag::Strong) => bold_depth += 1,
            Event::End(TagEnd::Strong) => bold_depth = bold_depth.saturating_sub(1),
            Event::Start(Tag::Emphasis) => italic_depth += 1,
            Event::End(TagEnd::Emphasis) => italic_depth = italic_depth.saturating_sub(1),
            Event::Text(t) | Event::Code(t) => {
                let inline = match (bold_depth > 0, italic_depth > 0) {
                    (true, true) => Inline::BoldItalic(t.to_string()),
                    (true, false) => Inline::Bold(t.to_string()),
                    (false, true) => Inline::Italic(t.to_string()),
                    (false, false) => Inline::Text(t.to_string()),
                };
                current.push(inline);
            }
            Event::SoftBreak | Event::HardBreak => current.push(Inline::Text(" ".to_string())),
            _ => {}
        }
    }
    blocks
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Structured blocks → DOCX paragraphs (inner XML, to insert in <w:body>)
fn blocs_vers_docx_xml(blocks: &[Block]) -> String {
    let mut xml = String::new();
    for block in blocks {
        match block {
            Block::Heading(level, inlines) => {
                let taille = (44i32 - (*level as i32 - 1) * 6).max(20);
                xml.push_str("\n    <w:p><w:pPr><w:rPr><w:b/><w:sz w:val=\"");
                xml.push_str(&taille.to_string());
                xml.push_str("\"/></w:rPr></w:pPr>");
                for inline in inlines {
                    xml.push_str(&docx_run(inline, true, &taille.to_string()));
                }
                xml.push_str("</w:p>");
            }
            Block::Paragraph(inlines) => {
                xml.push_str("\n    <w:p>");
                for inline in inlines {
                    xml.push_str(&docx_run(inline, false, "22"));
                }
                xml.push_str("</w:p>");
            }
        }
    }
    xml
}

fn docx_run(inline: &Inline, force_bold: bool, taille: &str) -> String {
    let (texte, bold, italic) = match inline {
        Inline::Text(t) => (t, false, false),
        Inline::Bold(t) => (t, true, false),
        Inline::Italic(t) => (t, false, true),
        Inline::BoldItalic(t) => (t, true, true),
    };
    let bold = bold || force_bold;
    let mut rpr = String::from("<w:rPr>");
    if bold {
        rpr.push_str("<w:b/>");
    }
    if italic {
        rpr.push_str("<w:i/>");
    }
    rpr.push_str("<w:sz w:val=\"");
    rpr.push_str(taille);
    rpr.push_str("\"/>");
    rpr.push_str("</w:rPr>");
    format!(
        "<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>",
        rpr,
        xml_escape(texte)
    )
}

/// Structured blocks → ODT paragraphs (inner XML, to insert in <office:text>)
fn blocs_vers_odt_xml(blocks: &[Block]) -> String {
    let mut xml = String::new();
    for block in blocks {
        match block {
            Block::Heading(level, inlines) => {
                xml.push_str(&format!(
                    "\n      <text:h text:outline-level=\"{}\">",
                    level
                ));
                for inline in inlines {
                    xml.push_str(&odt_span(inline, true));
                }
                xml.push_str("</text:h>");
            }
            Block::Paragraph(inlines) => {
                xml.push_str("\n      <text:p>");
                for inline in inlines {
                    xml.push_str(&odt_span(inline, false));
                }
                xml.push_str("</text:p>");
            }
        }
    }
    xml
}

fn odt_span(inline: &Inline, force_bold: bool) -> String {
    let (texte, bold, italic) = match inline {
        Inline::Text(t) => (t, false, false),
        Inline::Bold(t) => (t, true, false),
        Inline::Italic(t) => (t, false, true),
        Inline::BoldItalic(t) => (t, true, true),
    };
    let bold = bold || force_bold;
    match (bold, italic) {
        (false, false) => xml_escape(texte),
        (true, false) => format!(
            "<text:span text:style-name=\"OxyBold\">{}</text:span>",
            xml_escape(texte)
        ),
        (false, true) => format!(
            "<text:span text:style-name=\"OxyItalic\">{}</text:span>",
            xml_escape(texte)
        ),
        (true, true) => format!(
            "<text:span text:style-name=\"OxyBoldItalic\">{}</text:span>",
            xml_escape(texte)
        ),
    }
}

/// Structured blocks → RTF
fn blocs_vers_rtf(blocks: &[Block]) -> String {
    let mut rtf = String::new();
    for block in blocks {
        match block {
            Block::Heading(level, inlines) => {
                let taille = (44i32 - (*level as i32 - 1) * 6).max(20);
                rtf.push_str(&format!(r"\fs{}\b ", taille));
                for inline in inlines {
                    rtf.push_str(&rtf_run(inline, true));
                }
                rtf.push_str(r"\b0\fs22\par");
            }
            Block::Paragraph(inlines) => {
                for inline in inlines {
                    rtf.push_str(&rtf_run(inline, false));
                }
                rtf.push_str(r"\par");
            }
        }
        rtf.push('\n');
    }
    rtf
}

fn rtf_escape(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str(r"\\"),
            '{' => out.push_str(r"\{"),
            '}' => out.push_str(r"\}"),
            c if c.is_ascii() && !c.is_control() => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!(r"\u{}?", *unit as i16));
                }
            }
        }
    }
    out
}

fn rtf_run(inline: &Inline, force_bold: bool) -> String {
    let (texte, bold, italic) = match inline {
        Inline::Text(t) => (t, false, false),
        Inline::Bold(t) => (t, true, false),
        Inline::Italic(t) => (t, false, true),
        Inline::BoldItalic(t) => (t, true, true),
    };
    let bold = bold || force_bold;
    let mut out = String::new();
    if bold {
        out.push_str(r"\b ");
    }
    if italic {
        out.push_str(r"\i ");
    }
    out.push_str(&rtf_escape(texte));
    if italic {
        out.push_str(r"\i0 ");
    }
    if bold {
        out.push_str(r"\b0 ");
    }
    out
}

/// HTML → plain text (strips tags)
fn html_vers_texte(html: &str) -> String {
    let mut result = String::new();
    let mut in_tag = false;
    let mut last_was_block = false;
    for ch in html.chars() {
        match ch {
            '<' => {
                in_tag = true;
            }
            '>' => {
                in_tag = false;
            }
            _ if !in_tag => {
                last_was_block = false;
                result.push(ch);
            }
            _ => {
                // inside a tag, detect block tags to add newlines
                if !last_was_block
                    && (ch == 'p' || ch == 'd' || ch == 'h' || ch == 'l' || ch == 'b')
                {
                    // simple heuristic, not perfect
                }
            }
        }
    }
    // Decode common HTML entities
    result
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

/// Plain text → HTML (wrap in pre/p)
fn texte_vers_html(texte: &str) -> String {
    let escaped = texte
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let paragraphs: Vec<String> = escaped
        .split("\n\n")
        .map(|p| format!("<p>{}</p>", p.replace('\n', "<br/>")))
        .collect();
    format!(
        "<!DOCTYPE html>\n<html><body>\n{}\n</body></html>",
        paragraphs.join("\n")
    )
}

/// Extracts the text of a DOCX file (zip containing word/document.xml)
fn lire_docx_texte(path: &Path) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("DOCX open error: {}", e))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("DOCX ZIP read error: {}", e))?;

    let mut xml_content = String::new();
    {
        let mut doc_file = archive
            .by_name("word/document.xml")
            .map_err(|e| format!("word/document.xml not found: {}", e))?;
        doc_file
            .read_to_string(&mut xml_content)
            .map_err(|e| format!("XML read error: {}", e))?;
    }

    extraire_texte_xml(&xml_content, &["w:t"])
}

/// Extracts the text of an ODT file (zip containing content.xml)
fn lire_odt_texte(path: &Path) -> Result<String, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("ODT open error: {}", e))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("ODT ZIP read error: {}", e))?;

    let mut xml_content = String::new();
    {
        let mut content_file = archive
            .by_name("content.xml")
            .map_err(|e| format!("content.xml not found: {}", e))?;
        content_file
            .read_to_string(&mut xml_content)
            .map_err(|e| format!("XML read error: {}", e))?;
    }

    extraire_texte_xml(&xml_content, &["text:p", "text:h", "text:span"])
}

/// Extracts the text of a PDF file via lopdf
fn lire_pdf_texte(path: &Path) -> Result<String, String> {
    let doc = Document::load(path).map_err(|e| format!("PDF load error: {}", e))?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    doc.extract_text(&pages)
        .map_err(|e| format!("PDF text extraction error: {}", e))
}

/// Extracts text from XML by looking for the given tags
fn extraire_texte_xml(xml: &str, balises_texte: &[&str]) -> Result<String, String> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;

    let mut reader = Reader::from_str(xml);
    let mut texte = String::new();
    let mut dans_balise_texte = false;
    let mut profondeur_para: u32 = 0;

    loop {
        match reader.read_event() {
            Ok(Event::Start(ref e)) => {
                // quick-xml 0.42+: QName is now backed by &str,
                // no more need to go through bytes/from_utf8.
                let nom = e.name().into_inner();
                if balises_texte.contains(&nom) {
                    dans_balise_texte = true;
                }
                // Detect paragraphs to add line breaks
                if nom == "w:p" || nom == "text:p" || nom == "text:h" {
                    profondeur_para += 1;
                    if !texte.is_empty() && !texte.ends_with('\n') {
                        texte.push('\n');
                    }
                }
            }
            Ok(Event::End(ref e)) => {
                let nom = e.name().into_inner();
                if balises_texte.contains(&nom) {
                    dans_balise_texte = false;
                }
                if nom == "w:p" || nom == "text:p" || nom == "text:h" {
                    profondeur_para = profondeur_para.saturating_sub(1);
                    if !texte.ends_with('\n') {
                        texte.push('\n');
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if dans_balise_texte || profondeur_para > 0 {
                    // BytesText is now backed by &str (content still escaped);
                    // XML entities (&amp; etc.) are resolved via unescape().
                    let brut = e.into_inner();
                    let t = match quick_xml::escape::unescape(&brut) {
                        Ok(u) => u,
                        Err(_) => brut,
                    };
                    texte.push_str(&t);
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parsing error: {}", e)),
            _ => {}
        }
    }

    Ok(texte.trim().to_string())
}

// ════════════════════════════════════════════════════════════════════════
//  PDF GENERATOR (pure lopdf — builtin fonts)
// ════════════════════════════════════════════════════════════════════════

/// Generates a PDF from plain text, with line wrapping and pagination
fn texte_vers_pdf(texte: &str, output: &Path) -> Result<(), String> {
    let mut doc = Document::with_version("1.5");

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });

    let font_bold_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
        "Encoding" => "WinAnsiEncoding",
    });

    // A4 dimensions in points
    let page_w = 595.0_f64;
    let page_h = 842.0_f64;
    let marge_gauche = 50.0_f64;
    let marge_droite = 50.0_f64;
    let marge_haut = 50.0_f64;
    let marge_bas = 50.0_f64;
    let taille_police = 11.0_f64;
    let interligne = taille_police * 1.4;
    let largeur_utile = page_w - marge_gauche - marge_droite;
    // Approximation: ~0.5 * font_size per character in Helvetica
    let chars_par_ligne = (largeur_utile / (taille_police * 0.5)) as usize;

    let lignes = decouper_texte(texte, chars_par_ligne);
    let lignes_par_page = ((page_h - marge_haut - marge_bas) / interligne) as usize;

    let pages_contenu: Vec<Vec<&str>> = lignes
        .chunks(lignes_par_page)
        .map(|c| c.iter().map(|s| s.as_str()).collect())
        .collect();

    if pages_contenu.is_empty() {
        // Empty document: one blank page
        let content = Content { operations: vec![] };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Encoding error: {}", e))?;
        let stream_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));
        let resources = dictionary! {
            "Font" => dictionary! {
                "F1" => Object::Reference(font_id),
            },
        };
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => resources,
            "Contents" => Object::Reference(stream_id),
        });
        let pages_id = doc.add_object(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(page_id)],
            "Count" => Object::Integer(1),
        });
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            dict.set("Parent", Object::Reference(pages_id));
        }
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => Object::Reference(pages_id),
        });
        doc.trailer.set("Root", catalog_id);
        return sauvegarder(&mut doc, output);
    }

    let mut page_ids = Vec::new();
    for page_lignes in &pages_contenu {
        let mut ops = vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), taille_police.into()]),
            Operation::new("TL", vec![interligne.into()]),
            Operation::new(
                "Td",
                vec![marge_gauche.into(), (page_h - marge_haut).into()],
            ),
        ];

        for ligne in page_lignes {
            // Encode to WinAnsi (replace unsupported characters)
            let encoded = encoder_winansi(ligne);
            ops.push(Operation::new("Tj", vec![Object::string_literal(encoded)]));
            ops.push(Operation::new("T*", vec![]));
        }

        ops.push(Operation::new("ET", vec![]));

        let content = Content { operations: ops };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Encoding error: {}", e))?;
        let stream_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));

        let resources = dictionary! {
            "Font" => dictionary! {
                "F1" => Object::Reference(font_id),
                "F2" => Object::Reference(font_bold_id),
            },
        };

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "MediaBox" => vec![0.into(), 0.into(), page_w.into(), page_h.into()],
            "Resources" => resources,
            "Contents" => Object::Reference(stream_id),
        });
        page_ids.push(page_id);
    }

    let pages_id = doc.add_object(dictionary! {
        "Type" => "Pages",
        "Kids" => page_ids.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>(),
        "Count" => Object::Integer(page_ids.len() as i64),
    });

    for &pid in &page_ids {
        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(pid) {
            dict.set("Parent", Object::Reference(pages_id));
        }
    }

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => Object::Reference(pages_id),
    });
    doc.trailer.set("Root", catalog_id);
    doc.compress();

    sauvegarder(&mut doc, output)
}

/// Splits text into lines respecting a max width in characters
fn decouper_texte(texte: &str, max_chars: usize) -> Vec<String> {
    let mut lignes = Vec::new();
    for ligne_brute in texte.lines() {
        if ligne_brute.is_empty() {
            lignes.push(String::new());
            continue;
        }
        let mut restant = ligne_brute;
        while !restant.is_empty() {
            if restant.len() <= max_chars {
                lignes.push(restant.to_string());
                break;
            }
            // Look for the last space before the limit
            let point_coupe = restant[..max_chars].rfind(' ').unwrap_or(max_chars);
            lignes.push(restant[..point_coupe].to_string());
            restant = restant[point_coupe..].trim_start();
        }
    }
    lignes
}

/// Encodes a string for WinAnsi (PDF Type1 builtin)
/// Replaces unsupported UTF-8 characters with '?'
fn encoder_winansi(texte: &str) -> Vec<u8> {
    texte
        .chars()
        .map(|c| {
            match c as u32 {
                // Standard ASCII
                0x20..=0x7E => c as u8,
                // WinAnsi 0x80-0x9F (cp1252 specific)
                0x20AC => 0x80, // €
                0x201A => 0x82, // ‚
                0x0192 => 0x83, // ƒ
                0x201E => 0x84, // „
                0x2026 => 0x85, // …
                0x2020 => 0x86, // †
                0x2021 => 0x87, // ‡
                0x02C6 => 0x88, // ˆ
                0x2030 => 0x89, // ‰
                0x0160 => 0x8A, // Š
                0x2039 => 0x8B, // ‹
                0x0152 => 0x8C, // Œ
                0x017D => 0x8E, // Ž
                0x2018 => 0x91, // '
                0x2019 => 0x92, // '
                0x201C => 0x93, // "
                0x201D => 0x94, // "
                0x2022 => 0x95, // •
                0x2013 => 0x96, // –
                0x2014 => 0x97, // —
                0x02DC => 0x98, // ˜
                0x2122 => 0x99, // ™
                0x0161 => 0x9A, // š
                0x203A => 0x9B, // ›
                0x0153 => 0x9C, // œ
                0x017E => 0x9E, // ž
                0x0178 => 0x9F, // Ÿ
                // Latin-1 0xA0-0xFF (identical in WinAnsi and Unicode)
                0xA0..=0xFF => c as u8,
                // Tab → space
                0x09 => 0x20,
                // Everything else
                _ => b'?',
            }
        })
        .collect()
}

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
         Some(FormatEntree::Json) | Some(FormatEntree::Yaml), Some(FormatSortie::Pdf)) => {
            lire_texte(input).and_then(|t| texte_vers_pdf(&t, output))
        }
        (Some(FormatEntree::Docx) | Some(FormatEntree::Dotx), Some(FormatSortie::Pdf)) => {
            lire_docx_texte(input).and_then(|t| texte_vers_pdf(&t, output))
        }
        (Some(FormatEntree::Odt), Some(FormatSortie::Pdf)) => {
            lire_odt_texte(input).and_then(|t| texte_vers_pdf(&t, output))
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
         Some(FormatEntree::Json) | Some(FormatEntree::Yaml), Some(FormatSortie::Html)) => {
            lire_texte(input).and_then(|t| {
                let html = texte_vers_html(&t);
                std::fs::write(output, html).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Docx) | Some(FormatEntree::Dotx), Some(FormatSortie::Html)) => {
            lire_docx_texte(input).and_then(|t| {
                let html = texte_vers_html(&t);
                std::fs::write(output, html).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Odt), Some(FormatSortie::Html)) => {
            lire_odt_texte(input).and_then(|t| {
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
                let md = html_vers_md(&html);
                std::fs::write(output, md).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Docx) | Some(FormatEntree::Dotx), Some(FormatSortie::Md)) => {
            lire_docx_texte(input).and_then(|t| {
                std::fs::write(output, t).map_err(|e| format!("Write error: {}", e))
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
        (Some(FormatEntree::Docx) | Some(FormatEntree::Dotx), Some(FormatSortie::Plain)) => {
            lire_docx_texte(input).and_then(|t| {
                std::fs::write(output, t).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Odt), Some(FormatSortie::Plain)) => {
            lire_odt_texte(input).and_then(|t| {
                std::fs::write(output, t).map_err(|e| format!("Write error: {}", e))
            })
        }
        (Some(FormatEntree::Pdf), Some(FormatSortie::Plain)) => {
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

        // ── To DOCX (basic: text in a minimal docx) ───────────
        (_, Some(FormatSortie::Docx)) => {
            let texte = match fmt_in {
                Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
                Some(FormatEntree::Docx) | Some(FormatEntree::Dotx) => lire_docx_texte(input),
                Some(FormatEntree::Odt) => lire_odt_texte(input),
                Some(FormatEntree::Pdf) => lire_pdf_texte(input),
                _ => lire_texte(input),
            };
            texte.and_then(|t| ecrire_docx_simple(&t, output))
        }

        // ── To ODT (basic: text in a minimal odt) ───────────
        (_, Some(FormatSortie::Odt)) => {
            let texte = match fmt_in {
                Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
                Some(FormatEntree::Docx) | Some(FormatEntree::Dotx) => lire_docx_texte(input),
                Some(FormatEntree::Odt) => lire_odt_texte(input),
                Some(FormatEntree::Pdf) => lire_pdf_texte(input),
                _ => lire_texte(input),
            };
            texte.and_then(|t| ecrire_odt_simple(&t, output))
        }

        // ── To RTF (basic: text in a minimal rtf) ───────────
        (_, Some(FormatSortie::Rtf)) => {
            let texte = match fmt_in {
                Some(FormatEntree::Html) => lire_texte(input).map(|h| html_vers_texte(&h)),
                Some(FormatEntree::Docx) | Some(FormatEntree::Dotx) => lire_docx_texte(input),
                Some(FormatEntree::Odt) => lire_odt_texte(input),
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
                Some(FormatEntree::Docx) | Some(FormatEntree::Dotx) => lire_docx_texte(input),
                Some(FormatEntree::Odt) => lire_odt_texte(input),
                Some(FormatEntree::Pdf) => lire_pdf_texte(input),
                _ => lire_texte(input),
            };
            texte.and_then(|t| ecrire_epub_simple(&t, output))
        }

        // ── Direct copy if same or unknown format ────
        _ => {
            crate::log_warn(&format!("doc::convertir | unsupported conversion {:?} -> {:?}, direct copy", fmt_in, fmt_out));
            std::fs::copy(input, output)
                .map(|_| ())
                .map_err(|e| format!("Copy error: {}", e))
        }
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
        Some(FormatEntree::Docx) | Some(FormatEntree::Dotx) => lire_docx_texte(input),
        Some(FormatEntree::Odt) => lire_odt_texte(input),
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
fn ecrire_docx_simple(texte: &str, output: &Path) -> Result<(), String> {
    let mut corps = String::new();
    for ligne in texte.lines() {
        corps.push_str(&format!(
            "\n    <w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
            xml_escape(ligne)
        ));
    }
    ecrire_docx_avec_corps(&corps, output)
}

fn ecrire_docx_riche(blocks: &[Block], output: &Path) -> Result<(), String> {
    ecrire_docx_avec_corps(&blocs_vers_docx_xml(blocks), output)
}

fn ecrire_docx_avec_corps(corps_xml: &str, output: &Path) -> Result<(), String> {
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
fn ecrire_odt_simple(texte: &str, output: &Path) -> Result<(), String> {
    let mut corps = String::new();
    for ligne in texte.lines() {
        corps.push_str(&format!("\n      <text:p>{}</text:p>", xml_escape(ligne)));
    }
    ecrire_odt_avec_corps(&corps, "", output)
}

fn ecrire_odt_riche(blocks: &[Block], output: &Path) -> Result<(), String> {
    let styles = r#"
    <style:style style:name="OxyBold" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
    <style:style style:name="OxyItalic" style:family="text"><style:text-properties fo:font-style="italic"/></style:style>
    <style:style style:name="OxyBoldItalic" style:family="text"><style:text-properties fo:font-weight="bold" fo:font-style="italic"/></style:style>"#;
    ecrire_odt_avec_corps(&blocs_vers_odt_xml(blocks), styles, output)
}

fn ecrire_odt_avec_corps(corps_xml: &str, styles_xml: &str, output: &Path) -> Result<(), String> {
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
fn ecrire_rtf_simple(texte: &str, output: &Path) -> Result<(), String> {
    let mut rtf = String::from(r"{\rtf1\ansi\deff0{\fonttbl{\f0 Calibri;}}\f0\fs22");
    for ligne in texte.lines() {
        rtf.push('\n');
        rtf.push_str(&rtf_escape(ligne));
        rtf.push_str(r"\par");
    }
    rtf.push('}');

    std::fs::write(output, rtf).map_err(|e| format!("RTF write error: {}", e))
}

fn ecrire_rtf_riche(blocks: &[Block], output: &Path) -> Result<(), String> {
    let mut rtf = String::from(r"{\rtf1\ansi\deff0{\fonttbl{\f0 Calibri;}}\f0\fs22");
    rtf.push('\n');
    rtf.push_str(&blocs_vers_rtf(blocks));
    rtf.push('}');

    std::fs::write(output, rtf).map_err(|e| format!("RTF write error: {}", e))
}

/// Writes a minimal EPUB (a single XHTML chapter)
fn ecrire_epub_simple(texte: &str, output: &Path) -> Result<(), String> {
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
    for ligne in texte.lines() {
        let escaped = ligne
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        xhtml.push_str(&format!("\n  <p>{}</p>", escaped));
    }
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

// ════════════════════════════════════════════════════════════════════════
//  HELPERS — intermediate conversion for PDF operations
// ════════════════════════════════════════════════════════════════════════

fn est_pdf(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("pdf"))
        .unwrap_or(false)
}

/// Converts a non-PDF file to a temporary PDF (pure Rust)
fn vers_pdf_temp(input: &Path) -> Result<PathBuf, String> {
    let tmp = std::env::temp_dir().join(format!(
        "oxytools_tmp_{}.pdf",
        input.file_stem().unwrap_or_default().to_string_lossy()
    ));
    crate::log_info(&format!("vers_pdf_temp | {:?} -> {}", input, tmp.display()));
    if convertir(input, &tmp) {
        Ok(tmp)
    } else {
        Err(format!(
            "Conversion to temporary PDF failed for {}",
            input.display()
        ))
    }
}

/// Converts a temporary PDF back to the original format
fn depuis_pdf_temp(pdf_path: &Path, output: &Path) -> Result<(), String> {
    let fmt_out = detecter_format_sortie(output);
    if fmt_out.is_none() || matches!(fmt_out, Some(FormatSortie::Pdf)) {
        std::fs::copy(pdf_path, output).map_err(|e| {
            format!(
                "Copy error {} → {}: {}",
                pdf_path.display(),
                output.display(),
                e
            )
        })?;
        return Ok(());
    }
    if convertir(pdf_path, output) {
        Ok(())
    } else {
        Err(format!(
            "Conversion back from PDF failed for {}",
            output.display()
        ))
    }
}

fn nettoyer_temp(path: &Path) {
    let _ = std::fs::remove_file(path);
}

fn appliquer_operation_doc<F>(input: &Path, output: &Path, op_pdf: F) -> Result<(), String>
where
    F: FnOnce(&Path, &Path) -> Result<(), String>,
{
    if est_pdf(input) {
        crate::log_info(&format!(
            "appliquer_operation_doc | PDF direct | {:?} -> {}",
            input,
            output.display()
        ));
        return op_pdf(input, output);
    }
    crate::log_info(&format!(
        "appliquer_operation_doc | non-PDF, intermediate conversion | {:?}",
        input
    ));
    let pdf_in = vers_pdf_temp(input)?;
    let stem = pdf_in
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let pdf_out = pdf_in.with_file_name(format!("{}_out.pdf", stem));
    let result = op_pdf(&pdf_in, &pdf_out);
    nettoyer_temp(&pdf_in);
    if result.is_err() {
        nettoyer_temp(&pdf_out);
        return result;
    }
    let reconvert = depuis_pdf_temp(&pdf_out, output);
    nettoyer_temp(&pdf_out);
    reconvert
}

// ════════════════════════════════════════════════════════════════════════
//  INTERNAL PDF HELPERS
// ════════════════════════════════════════════════════════════════════════

fn obtenir_pages_ordonnees(doc: &Document) -> Vec<ObjectId> {
    let pages = doc.get_pages();
    let mut page_list: Vec<(u32, ObjectId)> = pages.into_iter().collect();
    page_list.sort_by_key(|(num, _)| *num);
    page_list.into_iter().map(|(_, id)| id).collect()
}

fn obtenir_mediabox(doc: &Document, page_id: ObjectId) -> Option<[f64; 4]> {
    let page_dict = doc.get_dictionary(page_id).ok()?;

    let mediabox_obj = if let Ok(mb) = page_dict.get(b"MediaBox") {
        mb.clone()
    } else if let Ok(Object::Reference(parent_id)) = page_dict.get(b"Parent") {
        let parent_dict = doc.get_dictionary(*parent_id).ok()?;
        parent_dict.get(b"MediaBox").ok()?.clone()
    } else {
        return None;
    };

    if let Object::Array(ref arr) = mediabox_obj
        && arr.len() == 4
    {
        let vals: Vec<f64> = arr
            .iter()
            .filter_map(|o| match o {
                Object::Integer(i) => Some(*i as f64),
                Object::Real(r) => Some(*r),
                _ => None,
            })
            .collect();
        if vals.len() == 4 {
            return Some([vals[0], vals[1], vals[2], vals[3]]);
        }
    }
    None
}

fn collecter_references(doc: &Document, obj: &Object, ids: &mut Vec<ObjectId>) {
    match obj {
        Object::Reference(id) => {
            if !ids.contains(id) {
                ids.push(*id);
                if let Ok(referenced) = doc.get_object(*id) {
                    collecter_references(doc, referenced, ids);
                }
            }
        }
        Object::Array(arr) => {
            for item in arr {
                collecter_references(doc, item, ids);
            }
        }
        Object::Dictionary(dict) => {
            for (_, val) in dict.iter() {
                collecter_references(doc, val, ids);
            }
        }
        Object::Stream(stream) => {
            for (_, val) in stream.dict.iter() {
                collecter_references(doc, val, ids);
            }
        }
        _ => {}
    }
}

/// Helper: adds an overlay (content + font + optional graphic state) to a page
fn ajouter_overlay_page(
    doc: &mut Document,
    page_id: ObjectId,
    content_bytes: Vec<u8>,
    font_name: &str,
    font_id: ObjectId,
    extra_gs: Option<(&str, ObjectId)>,
) -> Result<(), String> {
    let stream_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));

    // Phase 1: read resources and contents (immutable borrow via get_object)
    let (res_dict, font_ref_id, existing_contents) = {
        let page_obj = doc
            .get_object(page_id)
            .map_err(|e| format!("Page not found: {}", e))?;
        let dict = match page_obj {
            Object::Dictionary(d) => d,
            _ => return Err("The page object is not a dictionary".into()),
        };

        let res = match dict.get(b"Resources") {
            Ok(Object::Dictionary(r)) => r.clone(),
            Ok(Object::Reference(_id)) => lopdf::Dictionary::default(), // placeholder: resolved later
            _ => lopdf::Dictionary::default(),
        };
        let res_ref = match dict.get(b"Resources") {
            Ok(Object::Reference(id)) => Some(*id),
            _ => None,
        };

        let contents = match dict.get(b"Contents") {
            Ok(Object::Array(arr)) => {
                let mut arr = arr.clone();
                arr.push(Object::Reference(stream_id));
                Object::Array(arr)
            }
            Ok(Object::Reference(ref_id)) => Object::Array(vec![
                Object::Reference(*ref_id),
                Object::Reference(stream_id),
            ]),
            _ => Object::Reference(stream_id),
        };

        (res, res_ref, contents)
    };

    // Resolve Resources if it was a reference
    let mut resources = if let Some(ref_id) = font_ref_id {
        doc.get_dictionary(ref_id).cloned().unwrap_or(res_dict)
    } else {
        res_dict
    };

    // Resolve Font
    let font_ref = match resources.get(b"Font") {
        Ok(Object::Reference(id)) => Some(*id),
        _ => None,
    };
    let mut fonts = match resources.get(b"Font") {
        Ok(Object::Dictionary(f)) => f.clone(),
        _ => lopdf::Dictionary::default(),
    };
    if let Some(fid) = font_ref {
        fonts = doc.get_dictionary(fid).cloned().unwrap_or(fonts);
    }
    fonts.set(font_name, Object::Reference(font_id));
    resources.set("Font", Object::Dictionary(fonts));

    // Resolve ExtGState if needed
    if let Some((gs_name, gs_id)) = extra_gs {
        let gs_ref = match resources.get(b"ExtGState") {
            Ok(Object::Reference(id)) => Some(*id),
            _ => None,
        };
        let mut ext_gstate = match resources.get(b"ExtGState") {
            Ok(Object::Dictionary(g)) => g.clone(),
            _ => lopdf::Dictionary::default(),
        };
        if let Some(gid) = gs_ref {
            ext_gstate = doc.get_dictionary(gid).cloned().unwrap_or(ext_gstate);
        }
        ext_gstate.set(gs_name, Object::Reference(gs_id));
        resources.set("ExtGState", Object::Dictionary(ext_gstate));
    }

    // Phase 2: write (mutable borrow)
    if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
        dict.set("Resources", Object::Dictionary(resources));
        dict.set("Contents", existing_contents);
    }

    Ok(())
}

/// Helper: doc.save() returns Result<File, _> in 0.38, mapped to Result<(), _>
fn sauvegarder(doc: &mut Document, output: &Path) -> Result<(), String> {
    doc.save(output)
        .map(|_| ())
        .map_err(|e| format!("Save error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  PDF SPLIT
// ════════════════════════════════════════════════════════════════════════

fn pdf_split_interne(input: &Path, output_dir: &Path) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(output_dir)
        .map_err(|e| format!("Could not create the folder: {}", e))?;

    let doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;
    let pages = obtenir_pages_ordonnees(&doc);

    if pages.is_empty() {
        return Err("The PDF contains no pages".into());
    }

    crate::log_info(&format!(
        "pdf_split_interne | {:?} | {} pages -> {}",
        input,
        pages.len(),
        output_dir.display()
    ));

    let base_name = input.file_stem().unwrap_or_default().to_string_lossy();
    let mut fichiers = Vec::new();

    for (i, &page_id) in pages.iter().enumerate() {
        let mut new_doc = Document::with_version(&doc.version);

        let mut objets = vec![page_id];
        if let Ok(page_obj) = doc.get_object(page_id) {
            collecter_references(&doc, page_obj, &mut objets);
        }

        let mut id_map: BTreeMap<ObjectId, ObjectId> = BTreeMap::new();
        for &old_id in &objets {
            if !id_map.contains_key(&old_id)
                && let Ok(obj) = doc.get_object(old_id)
            {
                let new_id = new_doc.add_object(obj.clone());
                id_map.insert(old_id, new_id);
            }
        }

        let new_page_id = id_map.get(&page_id).copied().unwrap_or(page_id);
        let pages_id = new_doc.new_object_id();

        if let Ok(Object::Dictionary(dict)) = new_doc.get_object_mut(new_page_id) {
            dict.set("Parent", Object::Reference(pages_id));
        }

        let pages_dict = dictionary! {
            "Type" => "Pages",
            "Kids" => vec![Object::Reference(new_page_id)],
            "Count" => Object::Integer(1),
        };
        new_doc
            .objects
            .insert(pages_id, Object::Dictionary(pages_dict));

        let catalog_id = new_doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        new_doc.trailer.set("Root", catalog_id);
        new_doc.compress();

        let output_path = output_dir.join(format!("{}_page_{:04}.pdf", base_name, i + 1));
        sauvegarder(&mut new_doc, &output_path)?;
        fichiers.push(output_path.to_string_lossy().to_string());
    }

    Ok(fichiers)
}

/// Split: works on PDF and other formats (converts to PDF first)
pub fn pdf_split(input: &Path, output_dir: &Path) -> Result<Vec<String>, String> {
    if est_pdf(input) {
        return pdf_split_interne(input, output_dir);
    }
    // Non-PDF: convert first
    let pdf_tmp = vers_pdf_temp(input)?;
    let result = pdf_split_interne(&pdf_tmp, output_dir);
    nettoyer_temp(&pdf_tmp);
    result
}

// ════════════════════════════════════════════════════════════════════════
//  PDF MERGE
// ════════════════════════════════════════════════════════════════════════

pub fn pdf_merge(inputs: &[&Path], output: &Path) -> Result<(), String> {
    if inputs.is_empty() {
        return Err("No files to merge".into());
    }
    crate::log_info(&format!(
        "pdf_merge | {} file(s) -> {}",
        inputs.len(),
        output.display()
    ));
    for (i, p) in inputs.iter().enumerate() {
        crate::log_info(&format!("  [{}] {:?}", i + 1, p));
    }

    // Convert non-PDF files to temporary PDF
    let mut documents: Vec<Document> = Vec::new();
    let mut temps: Vec<PathBuf> = Vec::new();
    for path in inputs {
        if est_pdf(path) {
            documents.push(
                Document::load(path)
                    .map_err(|e| format!("Load error {}: {}", path.display(), e))?,
            );
        } else {
            let tmp = vers_pdf_temp(path)?;
            documents.push(
                Document::load(&tmp)
                    .map_err(|e| format!("Temp load error {}: {}", tmp.display(), e))?,
            );
            temps.push(tmp);
        }
    }

    let mut max_id = 1;
    let mut documents_pages = BTreeMap::new();
    let mut documents_objects = BTreeMap::new();
    let mut merged = Document::with_version("1.5");

    for mut doc in documents {
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        for object_id in doc.get_pages().into_values() {
            match doc.get_object(object_id) {
                Ok(object) => {
                    documents_pages.insert(object_id, object.to_owned());
                }
                Err(e) => {
                    for t in &temps {
                        nettoyer_temp(t);
                    }
                    return Err(format!("Page object error: {}", e));
                }
            }
        }
        documents_objects.extend(doc.objects);
    }

    let mut catalog_object: Option<(ObjectId, Object)> = None;
    let mut pages_object: Option<(ObjectId, Object)> = None;

    for (object_id, object) in documents_objects.iter() {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => {
                catalog_object = Some((
                    catalog_object.map_or(*object_id, |(id, _)| id),
                    object.clone(),
                ));
            }
            b"Pages" => {
                if let Ok(dict) = object.as_dict() {
                    let mut dict = dict.clone();
                    if let Some((_, ref old)) = pages_object
                        && let Ok(old_dict) = old.as_dict()
                    {
                        dict.extend(old_dict);
                    }
                    pages_object = Some((
                        pages_object.map_or(*object_id, |(id, _)| id),
                        Object::Dictionary(dict),
                    ));
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                merged.objects.insert(*object_id, object.clone());
            }
        }
    }

    let pages_obj = pages_object.ok_or("Pages node not found")?;
    let catalog_obj = catalog_object.ok_or("Catalog not found")?;

    for (object_id, object) in documents_pages.iter() {
        if let Ok(dict) = object.as_dict() {
            let mut dict = dict.clone();
            dict.set("Parent", pages_obj.0);
            merged.objects.insert(*object_id, Object::Dictionary(dict));
        }
    }

    if let Ok(dict) = pages_obj.1.as_dict() {
        let mut dict = dict.clone();
        dict.set("Count", documents_pages.len() as u32);
        dict.set(
            "Kids",
            documents_pages
                .keys()
                .map(|id| Object::Reference(*id))
                .collect::<Vec<_>>(),
        );
        merged.objects.insert(pages_obj.0, Object::Dictionary(dict));
    }

    if let Ok(dict) = catalog_obj.1.as_dict() {
        let mut dict = dict.clone();
        dict.set("Pages", pages_obj.0);
        dict.remove(b"Outlines");
        merged
            .objects
            .insert(catalog_obj.0, Object::Dictionary(dict));
    }

    merged.trailer.set("Root", catalog_obj.0);
    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();
    merged.compress();

    let result = sauvegarder(&mut merged, output);
    for t in &temps {
        nettoyer_temp(t);
    }
    result
}

// ════════════════════════════════════════════════════════════════════════
//  PDF ROTATE
// ════════════════════════════════════════════════════════════════════════

fn pdf_rotate_interne(
    input: &Path,
    output: &Path,
    rotation: u16,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    if !matches!(rotation, 90 | 180 | 270) {
        return Err(format!(
            "Invalid rotation: {}. Use 90, 180 or 270.",
            rotation
        ));
    }

    let pages = obtenir_pages_ordonnees(&doc);
    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            let actuel = dict
                .get(b"Rotate")
                .ok()
                .and_then(|r| {
                    if let Object::Integer(i) = r {
                        Some(*i)
                    } else {
                        None
                    }
                })
                .unwrap_or(0);
            dict.set("Rotate", Object::Integer((actuel + rotation as i64) % 360));
        }
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_rotate(
    input: &Path,
    output: &Path,
    rotation: u16,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_rotate_interne(pdf_in, pdf_out, rotation, pages_cibles)
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF COMPRESS
// ════════════════════════════════════════════════════════════════════════

fn pdf_compresser_interne(input: &Path, output: &Path, niveau: u32) -> Result<u64, String> {
    let taille_avant = std::fs::metadata(input).map(|m| m.len()).unwrap_or(0);

    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    doc.delete_zero_length_streams();
    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();

    let options = SaveOptions::builder()
        .use_object_streams(true)
        .use_xref_streams(true)
        .compression_level(niveau.min(9))
        .build();

    let mut file =
        std::fs::File::create(output).map_err(|e| format!("File creation error: {}", e))?;
    doc.save_with_options(&mut file, options)
        .map_err(|e| format!("Save error: {}", e))?;

    let taille_apres = std::fs::metadata(output).map(|m| m.len()).unwrap_or(0);
    Ok(taille_avant.saturating_sub(taille_apres))
}

pub fn pdf_compresser(input: &Path, output: &Path, niveau: u32) -> Result<u64, String> {
    crate::log_info(&format!(
        "pdf_compresser | level={} | {:?} -> {}",
        niveau,
        input,
        output.display()
    ));
    if est_pdf(input) {
        let result = pdf_compresser_interne(input, output, niveau);
        if let Ok(bytes_gagnés) = &result {
            crate::log_info(&format!("pdf_compresser OK | {} bytes saved", bytes_gagnés));
        }
        return result;
    }
    let pdf_tmp = vers_pdf_temp(input)?;
    let result = pdf_compresser_interne(&pdf_tmp, output, niveau);
    nettoyer_temp(&pdf_tmp);
    result
}

// ════════════════════════════════════════════════════════════════════════
//  PDF CROP
// ════════════════════════════════════════════════════════════════════════

fn pdf_crop_interne(
    input: &Path,
    output: &Path,
    x_pct: f64,
    y_pct: f64,
    w_pct: f64,
    h_pct: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let pages = obtenir_pages_ordonnees(&doc);
    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        let [mb_x, mb_y, mb_w, mb_h] = obtenir_mediabox(&doc, page_id)
            .ok_or_else(|| format!("MediaBox not found on page {}", page_num))?;

        let largeur = mb_w - mb_x;
        let hauteur = mb_h - mb_y;

        let new_llx = mb_x + (largeur * x_pct / 100.0);
        let new_lly = mb_y + (hauteur * y_pct / 100.0);
        let new_urx = new_llx + (largeur * w_pct / 100.0);
        let new_ury = new_lly + (hauteur * h_pct / 100.0);

        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            dict.set(
                "CropBox",
                Object::Array(vec![
                    Object::Real(format!("{:.2}", new_llx).parse().unwrap_or(0.0)),
                    Object::Real(format!("{:.2}", new_lly).parse().unwrap_or(0.0)),
                    Object::Real(format!("{:.2}", new_urx).parse().unwrap_or(0.0)),
                    Object::Real(format!("{:.2}", new_ury).parse().unwrap_or(0.0)),
                ]),
            );
        }
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_crop(
    input: &Path,
    output: &Path,
    x_pct: f64,
    y_pct: f64,
    w_pct: f64,
    h_pct: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_crop_interne(pdf_in, pdf_out, x_pct, y_pct, w_pct, h_pct, pages_cibles)
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF ORGANIZE — reorders / deletes pages
// ════════════════════════════════════════════════════════════════════════

fn pdf_organiser_interne(input: &Path, output: &Path, nouvel_ordre: &[u32]) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let pages = obtenir_pages_ordonnees(&doc);
    let total = pages.len() as u32;

    for &num in nouvel_ordre {
        if num == 0 || num > total {
            return Err(format!(
                "Invalid page: {}. The PDF has {} pages.",
                num, total
            ));
        }
    }

    let new_kids: Vec<Object> = nouvel_ordre
        .iter()
        .map(|&n| Object::Reference(pages[n as usize - 1]))
        .collect();
    let new_count = new_kids.len() as i64;

    let catalog = doc
        .catalog()
        .map_err(|e| format!("Catalog not found: {}", e))?;
    let pages_id = match catalog.get(b"Pages") {
        Ok(Object::Reference(id)) => *id,
        _ => return Err("Pages reference not found".into()),
    };

    if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(pages_id) {
        dict.set("Kids", Object::Array(new_kids));
        dict.set("Count", Object::Integer(new_count));
    }

    // Pages removed from Kids remain orphaned in the object table
    // (content streams, images, fonts) unless they are pruned,
    // otherwise the file keeps its original size despite fewer pages.
    doc.prune_objects();
    doc.renumber_objects();

    sauvegarder(&mut doc, output)
}

pub fn pdf_organiser(input: &Path, output: &Path, nouvel_ordre: &[u32]) -> Result<(), String> {
    let ordre = nouvel_ordre.to_vec();
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_organiser_interne(pdf_in, pdf_out, &ordre)
    })
}

pub fn pdf_supprimer_pages(
    input: &Path,
    output: &Path,
    pages_a_supprimer: &[u32],
) -> Result<(), String> {
    // The total page count is needed → load first
    let total = if est_pdf(input) {
        let doc = Document::load(input).map_err(|e| format!("Error: {}", e))?;
        doc.get_pages().len() as u32
    } else {
        let pdf_tmp = vers_pdf_temp(input)?;
        let doc = Document::load(&pdf_tmp).map_err(|e| format!("Error: {}", e))?;
        let total = doc.get_pages().len() as u32;
        nettoyer_temp(&pdf_tmp);
        total
    };

    let pages_a_garder: Vec<u32> = (1..=total)
        .filter(|n| !pages_a_supprimer.contains(n))
        .collect();

    if pages_a_garder.is_empty() {
        return Err("Cannot delete all pages".into());
    }

    pdf_organiser(input, output, &pages_a_garder)
}

// ════════════════════════════════════════════════════════════════════════
//  PDF PAGE NUMBERS
// ════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy)]
pub enum PositionNumero {
    BasCentre,
    BasGauche,
    BasDroite,
    HautCentre,
    HautGauche,
    HautDroite,
}

fn pdf_numeroter_interne(
    input: &Path,
    output: &Path,
    debut: u32,
    position: PositionNumero,
    taille_police: f64,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let font_dict = dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    };
    let font_id = doc.add_object(font_dict);

    let pages = obtenir_pages_ordonnees(&doc);

    for (i, &page_id) in pages.iter().enumerate() {
        let numero = format!("{}", debut + i as u32);
        let mediabox = obtenir_mediabox(&doc, page_id).unwrap_or([0.0, 0.0, 595.0, 842.0]);
        let largeur = mediabox[2] - mediabox[0];
        let hauteur = mediabox[3] - mediabox[1];

        let (x, y) = match position {
            PositionNumero::BasCentre => (largeur / 2.0 - 10.0, 30.0),
            PositionNumero::BasGauche => (40.0, 30.0),
            PositionNumero::BasDroite => (largeur - 60.0, 30.0),
            PositionNumero::HautCentre => (largeur / 2.0 - 10.0, hauteur - 30.0),
            PositionNumero::HautGauche => (40.0, hauteur - 30.0),
            PositionNumero::HautDroite => (largeur - 60.0, hauteur - 30.0),
        };

        let content = Content {
            operations: vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["Fnum".into(), taille_police.into()]),
                Operation::new("Td", vec![x.into(), y.into()]),
                Operation::new("Tj", vec![Object::string_literal(numero)]),
                Operation::new("ET", vec![]),
            ],
        };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Content encoding error: {}", e))?;

        ajouter_overlay_page(&mut doc, page_id, content_bytes, "Fnum", font_id, None)?;
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_numeroter(
    input: &Path,
    output: &Path,
    debut: u32,
    position: PositionNumero,
    taille_police: f64,
) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_numeroter_interne(pdf_in, pdf_out, debut, position, taille_police)
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF PROTECT — AES-128, V4
// ════════════════════════════════════════════════════════════════════════

fn pdf_proteger_interne(
    input: &Path,
    output: &Path,
    mot_de_passe_owner: &str,
    mot_de_passe_user: &str,
    autoriser_impression: bool,
    autoriser_copie: bool,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let mut perms = Permissions::empty();
    if autoriser_impression {
        perms |= Permissions::PRINTABLE;
        perms |= Permissions::PRINTABLE_IN_HIGH_QUALITY;
    }
    if autoriser_copie {
        perms |= Permissions::COPYABLE;
        perms |= Permissions::COPYABLE_FOR_ACCESSIBILITY;
    }

    let crypt_filter: Arc<dyn CryptFilter> = Arc::new(Aes128CryptFilter);
    let version = EncryptionVersion::V4 {
        document: &doc,
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), crypt_filter)]),
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: mot_de_passe_owner,
        user_password: mot_de_passe_user,
        permissions: perms,
    };

    let state =
        EncryptionState::try_from(version).map_err(|e| format!("Encryption setup error: {}", e))?;

    doc.encrypt(&state)
        .map_err(|e| format!("Encryption error: {}", e))?;

    sauvegarder(&mut doc, output)
}

pub fn pdf_proteger(
    input: &Path,
    output: &Path,
    mot_de_passe_owner: &str,
    mot_de_passe_user: &str,
    autoriser_impression: bool,
    autoriser_copie: bool,
) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_proteger_interne(
            pdf_in,
            pdf_out,
            mot_de_passe_owner,
            mot_de_passe_user,
            autoriser_impression,
            autoriser_copie,
        )
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF UNLOCK
// ════════════════════════════════════════════════════════════════════════

pub fn pdf_dechiffrer(input: &Path, output: &Path, mot_de_passe: &str) -> Result<(), String> {
    // Document::load() alone does not work here: its automatic attempt to
    // decrypt with an empty password fails on a PDF protected by a real
    // password, and almost none of the objects get loaded, so a later
    // decrypt() has almost nothing left to decrypt.
    // load_with_password() loads and decrypts in one pass with the right password.
    let mut doc = Document::load_with_password(input, mot_de_passe)
        .map_err(|e| format!("Wrong password or load/decryption error: {}", e))?;

    doc.trailer.remove(b"Encrypt");

    sauvegarder(&mut doc, output)
}

// ════════════════════════════════════════════════════════════════════════
//  PDF REPAIR
// ════════════════════════════════════════════════════════════════════════

fn pdf_reparer_interne(input: &Path, output: &Path) -> Result<(), String> {
    let mut doc = Document::load(input)
        .map_err(|e| format!("PDF load error (file too corrupted?): {}", e))?;

    doc.delete_zero_length_streams();
    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();

    sauvegarder(&mut doc, output)
}

pub fn pdf_reparer(input: &Path, output: &Path) -> Result<(), String> {
    appliquer_operation_doc(input, output, |pdf_in, pdf_out| {
        pdf_reparer_interne(pdf_in, pdf_out)
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF WATERMARK
// ════════════════════════════════════════════════════════════════════════

fn pdf_watermark_interne(
    input: &Path,
    output: &Path,
    texte: &str,
    taille_police: f64,
    opacite: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let gs_dict = dictionary! {
        "Type" => "ExtGState",
        "CA"  => opacite,
        "ca"  => opacite,
    };
    let gs_id = doc.add_object(gs_dict);

    let font_dict = dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
    };
    let font_id = doc.add_object(font_dict);

    let pages = obtenir_pages_ordonnees(&doc);

    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        let mediabox = obtenir_mediabox(&doc, page_id).unwrap_or([0.0, 0.0, 595.0, 842.0]);
        let cx = (mediabox[2] - mediabox[0]) / 2.0;
        let cy = (mediabox[3] - mediabox[1]) / 2.0;

        let angle: f64 = 45.0_f64.to_radians();
        let cos_a = angle.cos();
        let sin_a = angle.sin();

        let content = Content {
            operations: vec![
                Operation::new("q", vec![]),
                Operation::new("gs", vec!["GSwm".into()]),
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["Fwm".into(), taille_police.into()]),
                Operation::new("rg", vec![0.5.into(), 0.5.into(), 0.5.into()]),
                Operation::new(
                    "Tm",
                    vec![
                        cos_a.into(),
                        sin_a.into(),
                        (-sin_a).into(),
                        cos_a.into(),
                        cx.into(),
                        cy.into(),
                    ],
                ),
                Operation::new("Tj", vec![Object::string_literal(texte.to_string())]),
                Operation::new("ET", vec![]),
                Operation::new("Q", vec![]),
            ],
        };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Watermark encoding error: {}", e))?;

        ajouter_overlay_page(
            &mut doc,
            page_id,
            content_bytes,
            "Fwm",
            font_id,
            Some(("GSwm", gs_id)),
        )?;
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_watermark(
    input: &Path,
    output: &Path,
    texte: &str,
    taille_police: f64,
    opacite: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let texte = texte.to_string();
    let taille = taille_police;
    let pages = pages_cibles.map(|p| p.to_vec());
    appliquer_operation_doc(input, output, move |pdf_in, pdf_out| {
        pdf_watermark_interne(pdf_in, pdf_out, &texte, taille, opacite, pages.as_deref())
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF ANNOTATE — adds a text note (annotation) on pages
// ════════════════════════════════════════════════════════════════════════

/// Rectangle expressed as page percentages (0-100), used to
/// position a PDF annotation.
#[derive(Debug, Clone, Copy)]
pub struct RectPct {
    pub x: f64,
    pub y: f64,
    pub largeur: f64,
    pub hauteur: f64,
}

fn pdf_annoter_interne(
    input: &Path,
    output: &Path,
    texte: &str,
    rect: RectPct,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let pages = obtenir_pages_ordonnees(&doc);

    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        let mediabox = obtenir_mediabox(&doc, page_id).unwrap_or([0.0, 0.0, 595.0, 842.0]);
        let page_w = mediabox[2] - mediabox[0];
        let page_h = mediabox[3] - mediabox[1];

        // Convert percentages to points
        let abs_x = mediabox[0] + (page_w * rect.x / 100.0);
        let abs_y = mediabox[1] + (page_h * rect.y / 100.0);
        let abs_w = page_w * rect.largeur / 100.0;
        let abs_h = page_h * rect.hauteur / 100.0;

        let annot_dict = dictionary! {
            "Type" => "Annot",
            "Subtype" => "FreeText",
            "Rect" => vec![
                Object::Real(abs_x),
                Object::Real(abs_y),
                Object::Real(abs_x + abs_w),
                Object::Real(abs_y + abs_h),
            ],
            "Contents" => Object::string_literal(texte.to_string()),
            "DA" => Object::string_literal("/Helv 12 Tf 0 0 0 rg".to_string()),
            "C" => vec![Object::Real(1.0), Object::Real(1.0), Object::Real(0.8)],
            "Border" => vec![0.into(), 0.into(), 1.into()],
        };
        let annot_id = doc.add_object(annot_dict);

        if let Ok(Object::Dictionary(dict)) = doc.get_object_mut(page_id) {
            let annots = match dict.get(b"Annots") {
                Ok(Object::Array(arr)) => {
                    let mut arr = arr.clone();
                    arr.push(Object::Reference(annot_id));
                    arr
                }
                Ok(Object::Reference(ref_id)) => {
                    vec![Object::Reference(*ref_id), Object::Reference(annot_id)]
                }
                _ => vec![Object::Reference(annot_id)],
            };
            dict.set("Annots", Object::Array(annots));
        }
    }

    sauvegarder(&mut doc, output)
}

pub fn pdf_annoter(
    input: &Path,
    output: &Path,
    texte: &str,
    rect: RectPct,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let texte = texte.to_string();
    let pages = pages_cibles.map(|p| p.to_vec());
    appliquer_operation_doc(input, output, move |pdf_in, pdf_out| {
        pdf_annoter_interne(pdf_in, pdf_out, &texte, rect, pages.as_deref())
    })
}

// ════════════════════════════════════════════════════════════════════════
//  PDF SIGN — adds a signature text (name + date) at the bottom of the page
// ════════════════════════════════════════════════════════════════════════

fn pdf_signer_interne(
    input: &Path,
    output: &Path,
    nom_signataire: &str,
    position: PositionNumero,
    taille_police: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let mut doc = Document::load(input).map_err(|e| format!("PDF load error: {}", e))?;

    let font_dict = dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Oblique",
        "Encoding" => "WinAnsiEncoding",
    };
    let font_id = doc.add_object(font_dict);

    // Generate the date in YYYY-MM-DD format
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs();
    let days = secs / 86400;
    // Simple approximation: days since epoch → date
    let (year, month, day) = jours_vers_date(days);
    let date_str = format!("{:04}-{:02}-{:02}", year, month, day);
    let texte_sign = format!("Signed: {} - {}", nom_signataire, date_str);
    let encoded = encoder_winansi(&texte_sign);

    let pages = obtenir_pages_ordonnees(&doc);

    for (i, &page_id) in pages.iter().enumerate() {
        let page_num = (i + 1) as u32;
        if !pages_cibles.is_none_or(|c| c.contains(&page_num)) {
            continue;
        }

        let mediabox = obtenir_mediabox(&doc, page_id).unwrap_or([0.0, 0.0, 595.0, 842.0]);
        let largeur = mediabox[2] - mediabox[0];
        let hauteur = mediabox[3] - mediabox[1];

        let (x, y) = match position {
            PositionNumero::BasCentre => (largeur / 2.0 - 80.0, 40.0),
            PositionNumero::BasGauche => (40.0, 40.0),
            PositionNumero::BasDroite => (largeur - 200.0, 40.0),
            PositionNumero::HautCentre => (largeur / 2.0 - 80.0, hauteur - 40.0),
            PositionNumero::HautGauche => (40.0, hauteur - 40.0),
            PositionNumero::HautDroite => (largeur - 200.0, hauteur - 40.0),
        };

        // Signature line + text
        let content = Content {
            operations: vec![
                // Horizontal line
                Operation::new("q", vec![]),
                Operation::new("w", vec![0.5.into()]),
                Operation::new("m", vec![x.into(), (y + taille_police + 2.0).into()]),
                Operation::new(
                    "l",
                    vec![(x + 160.0).into(), (y + taille_police + 2.0).into()],
                ),
                Operation::new("S", vec![]),
                Operation::new("Q", vec![]),
                // Text
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["Fsig".into(), taille_police.into()]),
                Operation::new("rg", vec![0.2.into(), 0.2.into(), 0.2.into()]),
                Operation::new("Td", vec![x.into(), y.into()]),
                Operation::new(
                    "Tj",
                    vec![Object::String(
                        encoded.clone(),
                        lopdf::StringFormat::Literal,
                    )],
                ),
                Operation::new("ET", vec![]),
            ],
        };
        let content_bytes = content
            .encode()
            .map_err(|e| format!("Signature encoding error: {}", e))?;

        ajouter_overlay_page(&mut doc, page_id, content_bytes, "Fsig", font_id, None)?;
    }

    sauvegarder(&mut doc, output)
}

/// Converts a number of days since the Unix epoch into (year, month, day)
fn jours_vers_date(jours_epoch: u64) -> (u64, u64, u64) {
    // Simplified algorithm from Unix days
    let z = jours_epoch + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

pub fn pdf_signer(
    input: &Path,
    output: &Path,
    nom_signataire: &str,
    position: PositionNumero,
    taille_police: f64,
    pages_cibles: Option<&[u32]>,
) -> Result<(), String> {
    let nom = nom_signataire.to_string();
    let taille = taille_police;
    let pages = pages_cibles.map(|p| p.to_vec());
    appliquer_operation_doc(input, output, move |pdf_in, pdf_out| {
        pdf_signer_interne(pdf_in, pdf_out, &nom, position, taille, pages.as_deref())
    })
}
