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
    assainir_html(&html)
}

/// Removes scripts, event handlers and dangerous links from the HTML of a Markdown file.
fn assainir_html(html: &str) -> String {
    ammonia::Builder::default()
        .add_tags(["input"])
        .add_tag_attributes("input", ["type", "checked", "disabled"])
        .add_tag_attributes("code", ["class"])
        .add_tag_attributes("td", ["style"])
        .add_tag_attributes("th", ["style"])
        .filter_style_properties(["text-align"].into())
        .add_url_schemes(["data"])
        .attribute_filter(|element, _, value| {
            let data = value.trim_start().to_ascii_lowercase().starts_with("data:");
            let picture = element == "img" && value.trim_start().starts_with("data:image/");
            (!data || picture).then_some(value.into())
        })
        .clean(html)
        .to_string()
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
//  STRUCTURED MARKDOWN — to keep the formatting in the rich formats
// ════════════════════════════════════════════════════════════════════════

/// An image named by a Markdown file: a data URI, or a file next to it or below
fn image_markdown(url: &str, folder: &Path) -> Option<Picture> {
    let data = if let Some(uri) = url.strip_prefix("data:") {
        base64_decode(uri.split_once("base64,")?.1)?
    } else {
        let relative = Path::new(url);
        let inside = relative.components().all(|c| {
            matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        });
        if !inside {
            return None;
        }
        std::fs::read(folder.join(relative)).ok()?
    };
    Picture::new(data, None, Page::default().text_width())
}

#[derive(Default)]
struct Markdown {
    blocks: Vec<Block>,
    current: Vec<Inline>,
    /// One entry per open list: whether it is ordered
    lists: Vec<bool>,
    list: u32,
    marker: bool,
}

impl Markdown {
    fn para(&mut self) -> Para {
        let item = std::mem::take(&mut self.marker).then(|| Item {
            list: self.list,
            level: self.lists.len().saturating_sub(1).min(8) as u8,
            ordered: self.lists.last().copied().unwrap_or(false),
        });
        Para {
            inlines: std::mem::take(&mut self.current),
            align: Align::Left,
            item,
        }
    }

    fn flush(&mut self) {
        if !self.current.is_empty() {
            let para = self.para();
            self.blocks.push(Block::Paragraph(para));
        }
    }

    fn line(&mut self, text: String) {
        let mut inlines = Vec::new();
        push_text(&mut inlines, &text, Style::default());
        self.blocks.push(Block::Paragraph(Para {
            inlines,
            ..Para::default()
        }));
    }
}

/// Parses Markdown into blocks; `folder` is where relative image paths start
pub(super) fn md_vers_blocs(texte: &str, folder: &Path) -> Vec<Block> {
    use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);
    let parser = Parser::new_ext(texte, opts);

    let mut md = Markdown::default();
    let mut heading: Option<u8> = None;
    let (mut bold, mut italic, mut strike, mut underline) = (0u32, 0u32, 0u32, 0u32);
    let mut code: Option<String> = None;
    let mut html: Option<String> = None;
    let mut table: Vec<Row> = Vec::new();
    let mut row: Row = Vec::new();
    // Set while inside an image that was loaded, to skip its alternative text
    let mut image = false;

    for event in parser {
        let style = Style {
            bold: bold > 0,
            italic: italic > 0,
            underline: underline > 0,
            strike: strike > 0,
            color: None,
        };
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                md.flush();
                heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(level) = heading.take() {
                    let para = md.para();
                    md.blocks.push(Block::Heading(level, para));
                }
            }
            Event::Start(Tag::Paragraph | Tag::BlockQuote(_) | Tag::Table(_))
            | Event::End(TagEnd::Paragraph | TagEnd::Item) => md.flush(),
            Event::Start(Tag::List(start)) => {
                md.flush();
                if md.lists.is_empty() {
                    md.list += 1;
                }
                md.lists.push(start.is_some());
            }
            Event::End(TagEnd::List(_)) => {
                md.lists.pop();
            }
            Event::Start(Tag::Item) => md.marker = true,
            Event::Start(Tag::CodeBlock(_)) => {
                md.flush();
                code = Some(String::new());
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some(content) = code.take() {
                    for line in content.lines() {
                        md.line(line.replace('\t', "    "));
                    }
                }
            }
            Event::Start(Tag::TableCell) => md.current.clear(),
            Event::End(TagEnd::TableCell) => row.push(std::mem::take(&mut md.current)),
            Event::End(TagEnd::TableHead | TagEnd::TableRow) => {
                table.push(std::mem::take(&mut row));
            }
            Event::End(TagEnd::Table) => md.blocks.push(Block::Table(std::mem::take(&mut table))),
            Event::Start(Tag::HtmlBlock) => {
                md.flush();
                html = Some(String::new());
            }
            Event::Html(t) => {
                if let Some(content) = html.as_mut() {
                    content.push_str(&t);
                }
            }
            Event::End(TagEnd::HtmlBlock) => {
                if let Some(content) = html.take() {
                    for line in html_vers_texte(&content).lines() {
                        if !line.trim().is_empty() {
                            md.line(line.trim().to_string());
                        }
                    }
                }
            }
            Event::InlineHtml(t) => match t.to_ascii_lowercase().as_str() {
                "<u>" => underline += 1,
                "</u>" => underline = underline.saturating_sub(1),
                tag if tag.starts_with("<br") => push_text(&mut md.current, "\n", style),
                _ => {}
            },
            Event::Start(Tag::Image { dest_url, .. }) => {
                if let Some(picture) = image_markdown(&dest_url, folder) {
                    md.current.push(Inline::Image(picture));
                    image = true;
                }
            }
            Event::End(TagEnd::Image) => image = false,
            Event::Start(Tag::Strong) => bold += 1,
            Event::End(TagEnd::Strong) => bold = bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => italic += 1,
            Event::End(TagEnd::Emphasis) => italic = italic.saturating_sub(1),
            Event::Start(Tag::Strikethrough) => strike += 1,
            Event::End(TagEnd::Strikethrough) => strike = strike.saturating_sub(1),
            Event::Text(t) | Event::Code(t) => {
                if let Some(content) = code.as_mut() {
                    content.push_str(&t);
                } else if !image {
                    push_text(&mut md.current, &t, style);
                }
            }
            Event::SoftBreak => push_text(&mut md.current, " ", style),
            Event::HardBreak => push_text(&mut md.current, "\n", style),
            _ => {}
        }
    }
    md.flush();
    md.blocks
}

pub(super) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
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

/// HTML → plain text: drops tags, scripts and styles, breaks lines at block elements
pub(crate) fn html_vers_texte(html: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::md_vers_html;

    #[test]
    fn markdown_cannot_carry_a_script() {
        let html = md_vers_html(
            "<script>x()</script><img src=a.png onerror=x()>\n\n[a](javascript:x()) [b](data:text/html,x)\n\n- [x] done\n",
        );
        for gone in ["script", "onerror", "javascript:", "data:text"] {
            assert!(!html.contains(gone), "{gone}: {html}");
        }
        assert!(
            html.contains("checkbox") && html.contains("a.png"),
            "{html}"
        );
    }
}
