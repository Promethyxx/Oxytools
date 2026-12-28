use super::*;

// ════════════════════════════════════════════════════════════════════════
//  FORMAT READERS (pure Rust)
// ════════════════════════════════════════════════════════════════════════

/// Reads a plain text file
pub(super) fn lire_texte(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("Read error {:?}: {}", path, e))
}

/// Markdown → HTML via pulldown-cmark
pub(super) fn md_vers_html(texte: &str) -> String {
    let mut opts = pulldown_cmark::Options::empty();
    opts.insert(pulldown_cmark::Options::ENABLE_TABLES);
    opts.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    opts.insert(pulldown_cmark::Options::ENABLE_TASKLISTS);
    let parser = pulldown_cmark::Parser::new_ext(texte, opts);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

/// HTML → Markdown via htmd
pub(super) fn html_vers_md(html: &str) -> Result<String, String> {
    htmd::HtmlToMarkdown::builder()
        .skip_tags(vec!["head", "script", "style"])
        .add_handler(
            vec!["del", "s", "strike"],
            |handlers: &dyn htmd::element_handler::Handlers, element: &htmd::Element| {
                let content = handlers
                    .walk_children(element.node, element.context)
                    .content;
                Some(format!("~~{content}~~").into())
            },
        )
        .build()
        .convert(html)
        .map_err(|e| format!("HTML conversion error: {}", e))
}

// ════════════════════════════════════════════════════════════════════════
//  STRUCTURED MARKDOWN — to keep bold/italic/headings when going to DOCX/ODT/RTF
// ════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone)]
pub(super) enum Inline {
    Text(String),
    Bold(String),
    Italic(String),
    BoldItalic(String),
}

#[derive(Debug, Clone)]
pub(super) enum Block {
    Heading(u8, Vec<Inline>),
    Paragraph(Vec<Inline>),
}

/// Parses Markdown into a list of formatted blocks (headings, bold, italic)
/// instead of flattening everything to plain text.
pub(super) fn md_vers_blocs(texte: &str) -> Vec<Block> {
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
    let mut puce = false;
    let mut code: Option<String> = None;
    let mut cellule = 0usize;

    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                vider_paragraphe(&mut blocks, &mut current, &mut puce);
                heading_level = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(level) = heading_level.take() {
                    blocks.push(Block::Heading(level, std::mem::take(&mut current)));
                }
            }
            Event::Start(Tag::Paragraph | Tag::List(_) | Tag::BlockQuote(_) | Tag::Table(_))
            | Event::End(TagEnd::Paragraph | TagEnd::Item) => {
                vider_paragraphe(&mut blocks, &mut current, &mut puce);
            }
            Event::Start(Tag::Item) => puce = true,
            Event::Start(Tag::CodeBlock(_)) => {
                vider_paragraphe(&mut blocks, &mut current, &mut puce);
                code = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(contenu) = code.take() {
                    for ligne in contenu.lines() {
                        let ligne = ligne.replace('\t', "    ");
                        blocks.push(Block::Paragraph(vec![Inline::Text(ligne)]));
                    }
                }
            }
            Event::Start(Tag::TableHead | Tag::TableRow) => cellule = 0,
            Event::Start(Tag::TableCell) => {
                if cellule > 0 {
                    current.push(Inline::Text(" | ".to_string()));
                }
                cellule += 1;
            }
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                blocks.push(Block::Paragraph(std::mem::take(&mut current)));
            }
            Event::Start(Tag::Strong) => bold_depth += 1,
            Event::End(TagEnd::Strong) => bold_depth = bold_depth.saturating_sub(1),
            Event::Start(Tag::Emphasis) => italic_depth += 1,
            Event::End(TagEnd::Emphasis) => italic_depth = italic_depth.saturating_sub(1),
            Event::Text(t) | Event::Code(t) => {
                if let Some(contenu) = code.as_mut() {
                    contenu.push_str(&t);
                    continue;
                }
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
    vider_paragraphe(&mut blocks, &mut current, &mut puce);
    blocks
}

fn vider_paragraphe(blocks: &mut Vec<Block>, current: &mut Vec<Inline>, puce: &mut bool) {
    if current.is_empty() {
        return;
    }
    if std::mem::take(puce) {
        current.insert(0, Inline::Text("• ".to_string()));
    }
    blocks.push(Block::Paragraph(std::mem::take(current)));
}

pub(super) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Structured blocks → DOCX paragraphs (inner XML, to insert in <w:body>)
pub(super) fn blocs_vers_docx_xml(blocks: &[Block]) -> String {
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

pub(super) fn docx_run(inline: &Inline, force_bold: bool, taille: &str) -> String {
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
pub(super) fn blocs_vers_odt_xml(blocks: &[Block]) -> String {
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

pub(super) fn odt_span(inline: &Inline, force_bold: bool) -> String {
    let (texte, bold, italic) = match inline {
        Inline::Text(t) => (t, false, false),
        Inline::Bold(t) => (t, true, false),
        Inline::Italic(t) => (t, false, true),
        Inline::BoldItalic(t) => (t, true, true),
    };
    let bold = bold || force_bold;
    let texte = odt_texte(texte);
    match (bold, italic) {
        (false, false) => texte,
        (true, false) => format!(
            "<text:span text:style-name=\"OxyBold\">{}</text:span>",
            texte
        ),
        (false, true) => format!(
            "<text:span text:style-name=\"OxyItalic\">{}</text:span>",
            texte
        ),
        (true, true) => format!(
            "<text:span text:style-name=\"OxyBoldItalic\">{}</text:span>",
            texte
        ),
    }
}

/// ODF collapses runs of spaces and drops leading ones unless they are `text:s`
fn odt_texte(texte: &str) -> String {
    let mut xml = String::new();
    let mut reste = texte;
    while let Some(position) = reste.find(' ') {
        let (avant, apres) = reste.split_at(position);
        let nombre = apres.len() - apres.trim_start_matches(' ').len();
        let en_tete = xml.is_empty() && avant.is_empty();
        xml.push_str(&xml_escape(avant));
        if nombre == 1 && !en_tete {
            xml.push(' ');
        } else {
            xml.push_str(&format!("<text:s text:c=\"{}\"/>", nombre));
        }
        reste = &apres[nombre..];
    }
    xml.push_str(&xml_escape(reste));
    xml
}

/// Structured blocks → RTF
pub(super) fn blocs_vers_rtf(blocks: &[Block]) -> String {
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

pub(super) fn rtf_escape(s: &str) -> String {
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

pub(super) fn rtf_run(inline: &Inline, force_bold: bool) -> String {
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

/// HTML → plain text: drops tags, scripts and styles, breaks lines at block elements
pub(super) fn html_vers_texte(html: &str) -> String {
    let mut result = String::new();
    let mut saut_ajoute = false;
    let mut reste = html;

    while let Some(ch) = reste.chars().next() {
        if let Some(commentaire) = reste.strip_prefix("<!--") {
            reste = commentaire.split_once("-->").map_or("", |(_, apres)| apres);
            continue;
        }
        let suite = &reste[ch.len_utf8()..];
        let est_balise = ch == '<'
            && suite.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'));
        if !est_balise {
            if ch == '\n' && saut_ajoute {
                saut_ajoute = false;
            } else if ch != '\r' {
                saut_ajoute &= ch.is_whitespace();
                result.push(ch);
            }
            reste = suite;
            continue;
        }

        let fin = fin_de_balise(suite);
        let balise = &suite[..fin];
        reste = suite.get(fin + 1..).unwrap_or("");
        let fermante = balise.starts_with('/');
        let nom: String = balise
            .trim_start_matches('/')
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();

        match nom.as_str() {
            "script" | "style" | "title" if !fermante && !balise.ends_with('/') => {
                reste = apres_fermeture(reste, &nom);
            }
            "br" => {
                result.push('\n');
                saut_ajoute = true;
            }
            "td" | "th" => {
                if !fermante && !result.is_empty() && !result.ends_with(char::is_whitespace) {
                    result.push('\t');
                }
            }
            "address" | "article" | "aside" | "blockquote" | "caption" | "dd" | "div" | "dl"
            | "dt" | "figure" | "footer" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "header"
            | "hr" | "li" | "main" | "nav" | "ol" | "p" | "pre" | "section" | "table" | "tr"
            | "ul"
                if !result.is_empty() && !result.ends_with('\n') =>
            {
                result.push('\n');
                saut_ajoute = true;
            }
            _ => {}
        }
    }

    decoder_entites(&result)
}

/// Decodes named and numeric HTML entities in one pass; anything else is left as written
fn decoder_entites(texte: &str) -> String {
    let mut sortie = String::with_capacity(texte.len());
    let mut reste = texte;
    while let Some(position) = reste.find('&') {
        sortie.push_str(&reste[..position]);
        reste = &reste[position + 1..];
        let longueur = reste
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '#')
            .unwrap_or(reste.len());
        let (nom, suite) = reste.split_at(longueur);
        if let Some(apres) = suite.strip_prefix(';') {
            if let Some(numero) = nom.strip_prefix('#') {
                if let Some(c) = caractere_numerique(numero) {
                    sortie.push(c);
                    reste = apres;
                    continue;
                }
            } else if let Some(valeur) = quick_xml::escape::resolve_html5_entity(nom) {
                sortie.push_str(if nom == "nbsp" { " " } else { valeur });
                reste = apres;
                continue;
            }
        }
        sortie.push('&');
    }
    sortie.push_str(reste);
    sortie
}

/// `233` or `xE9`; 0x80-0x9F mean Windows-1252 in HTML, not control characters
fn caractere_numerique(numero: &str) -> Option<char> {
    const CP1252: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    let code = match numero.strip_prefix(['x', 'X']) {
        Some(hexa) => u32::from_str_radix(hexa, 16).ok()?,
        None => numero.parse().ok()?,
    };
    match code {
        0 => None,
        0x80..=0x9F => CP1252.chars().nth(code as usize - 0x80),
        _ => char::from_u32(code),
    }
}

/// Position of the `>` closing a tag, ignoring those inside quoted attribute values
fn fin_de_balise(balise: &str) -> usize {
    let mut guillemet = None;
    let mut apres_egal = false;
    for (i, c) in balise.char_indices() {
        match guillemet {
            Some(ouvrant) if c == ouvrant => guillemet = None,
            Some(_) => {}
            None if c == '>' => return i,
            None if apres_egal && (c == '"' || c == '\'') => guillemet = Some(c),
            None => {}
        }
        if !c.is_whitespace() {
            apres_egal = c == '=';
        }
    }
    balise.len()
}

/// What follows the closing tag of a raw text element
fn apres_fermeture<'a>(html: &'a str, nom: &str) -> &'a str {
    let minuscules = html.to_ascii_lowercase();
    let Some(position) = minuscules.find(&format!("</{nom}")) else {
        return "";
    };
    html[position..]
        .split_once('>')
        .map_or("", |(_, apres)| apres)
}

/// Plain text → HTML (wrap in pre/p)
pub(super) fn texte_vers_html(texte: &str) -> String {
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
pub(super) fn lire_docx_texte(path: &Path) -> Result<String, String> {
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
pub(super) fn lire_odt_texte(path: &Path) -> Result<String, String> {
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
pub(super) fn lire_pdf_texte(path: &Path) -> Result<String, String> {
    let doc = Document::load(path).map_err(|e| format!("PDF load error: {}", e))?;
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    if pages.is_empty() {
        return Err("PDF has no pages".into());
    }
    let mut texte = String::new();
    let mut echecs = 0usize;
    let mut derniere_erreur = String::new();
    for num in &pages {
        match doc.extract_text(&[*num]) {
            Ok(t) => {
                if !texte.is_empty() && !texte.ends_with('\n') {
                    texte.push('\n');
                }
                texte.push_str(t.trim_end());
                texte.push('\n');
            }
            Err(e) => {
                echecs += 1;
                derniere_erreur = e.to_string();
                crate::log_warn(&format!("lire_pdf_texte | page {} skipped: {}", num, e));
            }
        }
    }
    if echecs == pages.len() {
        return Err(format!("PDF text extraction error: {}", derniere_erreur));
    }
    Ok(texte)
}

/// Extracts text from XML by looking for the given tags
pub(super) fn extraire_texte_xml(xml: &str, balises_texte: &[&str]) -> Result<String, String> {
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
            Ok(Event::GeneralRef(e)) => {
                if dans_balise_texte || profondeur_para > 0 {
                    let brut = format!("&{};", &*e);
                    match quick_xml::escape::unescape(&brut) {
                        Ok(u) => texte.push_str(&u),
                        Err(_) => texte.push_str(&brut),
                    }
                }
            }
            Ok(Event::Empty(ref e)) => {
                if profondeur_para > 0 && e.name().into_inner() == "text:s" {
                    let nombre = e
                        .try_get_attribute("text:c")
                        .ok()
                        .flatten()
                        .and_then(|a| a.value.parse::<usize>().ok())
                        .unwrap_or(1);
                    texte.extend(std::iter::repeat_n(' ', nombre.min(1000)));
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML parsing error: {}", e)),
            _ => {}
        }
    }

    Ok(texte.trim().to_string())
}
