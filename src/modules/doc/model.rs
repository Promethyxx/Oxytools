use super::*;
use std::collections::HashMap;

// ════════════════════════════════════════════════════════════════════════
//  DOCUMENT MODEL — what survives a conversion between rich formats
// ════════════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) struct Style {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub color: Option<[u8; 3]>,
}

/// An image, with the size it is displayed at in points
#[derive(Debug, Clone)]
pub(super) struct Picture {
    pub data: Vec<u8>,
    pub ext: &'static str,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone)]
pub(super) enum Inline {
    Text(String, Style),
    Image(Picture),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(super) enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

/// Membership of a list; items sharing `list` are numbered together
#[derive(Debug, Clone, Copy)]
pub(super) struct Item {
    pub list: u32,
    pub level: u8,
    pub ordered: bool,
}

#[derive(Debug, Clone, Default)]
pub(super) struct Para {
    pub inlines: Vec<Inline>,
    pub align: Align,
    pub item: Option<Item>,
}

pub(super) type Row = Vec<Vec<Inline>>;

#[derive(Debug, Clone)]
pub(super) enum Block {
    Heading(u8, Para),
    Paragraph(Para),
    Table(Vec<Row>),
}

/// Page size and margins in points
#[derive(Debug, Clone, Copy)]
pub(super) struct Page {
    pub width: f64,
    pub height: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

impl Default for Page {
    fn default() -> Self {
        Page {
            width: 595.3,
            height: 841.9,
            top: 70.85,
            right: 70.85,
            bottom: 70.85,
            left: 70.85,
        }
    }
}

impl Page {
    pub fn text_width(&self) -> f64 {
        (self.width - self.left - self.right).max(72.0)
    }
}

#[derive(Debug, Default)]
pub(super) struct Contenu {
    pub blocks: Vec<Block>,
    pub page: Page,
}

/// Appends text, merging it with the previous run when the style is the same
pub(super) fn push_text(inlines: &mut Vec<Inline>, text: &str, style: Style) {
    if text.is_empty() {
        return;
    }
    match inlines.last_mut() {
        Some(Inline::Text(previous, s)) if *s == style => previous.push_str(text),
        _ => inlines.push(Inline::Text(text.to_string(), style)),
    }
}

impl Picture {
    /// Recognizes the format and fits the picture in `max_width` points
    pub fn new(data: Vec<u8>, size: Option<(f64, f64)>, max_width: f64) -> Option<Picture> {
        use image::ImageFormat;
        let (data, ext) = match image::guess_format(&data) {
            Ok(ImageFormat::Png) => (data, "png"),
            Ok(ImageFormat::Jpeg) => (data, "jpg"),
            Ok(ImageFormat::Gif) => (data, "gif"),
            Ok(ImageFormat::Bmp) => (data, "bmp"),
            Ok(_) => (en_png(&image::load_from_memory(&data).ok()?)?, "png"),
            Err(_) => {
                crate::log_warn("doc::Picture | unsupported image format, image left out");
                return None;
            }
        };
        let (width, height) = match size.filter(|(w, h)| *w > 0.0 && *h > 0.0) {
            Some(size) => size,
            None => {
                let (w, h) = image::ImageReader::new(std::io::Cursor::new(&data))
                    .with_guessed_format()
                    .ok()?
                    .into_dimensions()
                    .ok()?;
                // 96 pixels per inch
                (f64::from(w) * 0.75, f64::from(h) * 0.75)
            }
        };
        let scale = (max_width / width).min(1.0);
        Some(Picture {
            data,
            ext,
            width: width * scale,
            height: height * scale,
        })
    }

    pub fn mime(&self) -> &'static str {
        match self.ext {
            "jpg" => "image/jpeg",
            "gif" => "image/gif",
            "bmp" => "image/bmp",
            _ => "image/png",
        }
    }

    pub fn data_uri(&self) -> String {
        format!("data:{};base64,{}", self.mime(), base64_encode(&self.data))
    }
}

pub(super) fn en_png(image: &image::DynamicImage) -> Option<Vec<u8>> {
    let mut sortie = std::io::Cursor::new(Vec::new());
    image.write_to(&mut sortie, image::ImageFormat::Png).ok()?;
    Some(sortie.into_inner())
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(super) fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, &b)| n | u32::from(b) << (16 - 8 * i));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(BASE64[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub(super) fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut n, mut bits) = (0u32, 0);
    for c in text
        .bytes()
        .filter(|c| !c.is_ascii_whitespace() && *c != b'=')
    {
        let value = BASE64.iter().position(|&b| b == c)?;
        n = (n << 6 | value as u32) & 0x00FF_FFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((n >> bits) as u8);
        }
    }
    Some(out)
}

/// The number of each ordered list item, in block order
pub(super) fn item_numbers(blocks: &[Block]) -> Vec<Option<u32>> {
    let mut counters: HashMap<u32, [u32; 9]> = HashMap::new();
    blocks
        .iter()
        .map(|block| {
            let Block::Paragraph(Para {
                item: Some(item), ..
            }) = block
            else {
                return None;
            };
            let levels = counters.entry(item.list).or_default();
            let level = usize::from(item.level.min(8));
            levels[level] += 1;
            levels[level + 1..].fill(0);
            item.ordered.then_some(levels[level])
        })
        .collect()
}

// ════════════════════════════════════════════════════════════════════════
//  TEXT, MARKDOWN AND HTML WRITERS
// ════════════════════════════════════════════════════════════════════════

fn plain(inlines: &[Inline]) -> String {
    inlines
        .iter()
        .filter_map(|i| match i {
            Inline::Text(t, _) => Some(t.as_str()),
            Inline::Image(_) => None,
        })
        .collect()
}

pub(super) fn blocs_vers_texte(blocks: &[Block]) -> String {
    let numbers = item_numbers(blocks);
    let lines: Vec<String> = blocks
        .iter()
        .zip(numbers)
        .map(|(block, number)| match block {
            Block::Heading(_, para) => plain(&para.inlines),
            Block::Paragraph(para) => match para.item {
                Some(item) => {
                    let marker = number.map_or("• ".to_string(), |n| format!("{n}. "));
                    let indent = "  ".repeat(usize::from(item.level));
                    format!("{indent}{marker}{}", plain(&para.inlines))
                }
                None => plain(&para.inlines),
            },
            Block::Table(rows) => rows
                .iter()
                .map(|r| r.iter().map(|c| plain(c)).collect::<Vec<_>>().join(" | "))
                .collect::<Vec<_>>()
                .join("\n"),
        })
        .collect();
    lines.join("\n").trim_matches('\n').trim_end().to_string()
}

fn inlines_md(inlines: &[Inline], heading: bool) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Image(picture) => format!("![]({})", picture.data_uri()),
            Inline::Text(text, style) => {
                let core = text.trim();
                if core.is_empty() {
                    return text.replace('\n', "  \n");
                }
                let mut marked = core.to_string();
                let bold = style.bold && !heading;
                match (bold, style.italic) {
                    (true, true) => marked = format!("***{marked}***"),
                    (true, false) => marked = format!("**{marked}**"),
                    (false, true) => marked = format!("*{marked}*"),
                    (false, false) => {}
                }
                if style.strike {
                    marked = format!("~~{marked}~~");
                }
                if style.underline {
                    marked = format!("<u>{marked}</u>");
                }
                // Markers must touch the text, spaces stay outside
                text.replacen(core, &marked, 1).replace('\n', "  \n")
            }
        })
        .collect()
}

pub(super) fn blocs_vers_md(blocks: &[Block]) -> String {
    let numbers = item_numbers(blocks);
    let mut md = String::new();
    let mut in_list = false;
    for (block, number) in blocks.iter().zip(numbers) {
        let mut is_item = false;
        let piece = match block {
            Block::Heading(level, para) => format!(
                "{} {}",
                "#".repeat(usize::from(*level)),
                inlines_md(&para.inlines, true)
            ),
            Block::Paragraph(para) => match para.item {
                Some(item) => {
                    is_item = true;
                    let marker = number.map_or("- ".to_string(), |n| format!("{n}. "));
                    let indent = "    ".repeat(usize::from(item.level));
                    format!("{indent}{marker}{}", inlines_md(&para.inlines, false))
                }
                None => inlines_md(&para.inlines, false),
            },
            Block::Table(rows) => {
                let columns = colonnes(rows);
                let mut lines: Vec<String> = rows
                    .iter()
                    .map(|row| {
                        let cells: String = (0..columns)
                            .map(|i| {
                                let cell = row.get(i).map_or(String::new(), |c| {
                                    inlines_md(c, false).replace('|', "\\|").replace('\n', " ")
                                });
                                format!(" {cell} |")
                            })
                            .collect();
                        format!("|{cells}")
                    })
                    .collect();
                if !lines.is_empty() {
                    lines.insert(1, format!("|{}", "---|".repeat(columns)));
                }
                lines.join("\n")
            }
        };
        if piece.is_empty() {
            continue;
        }
        if !md.is_empty() {
            md.push_str(if in_list && is_item { "\n" } else { "\n\n" });
        }
        in_list = is_item;
        md.push_str(&piece);
    }
    md.push('\n');
    md
}

pub(super) fn colonnes(rows: &[Row]) -> usize {
    rows.iter().map(Vec::len).max().unwrap_or(0).max(1)
}

pub(super) fn hex(color: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

fn inlines_html(inlines: &[Inline], heading: bool) -> String {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Image(p) => format!(
                "<img src=\"{}\" width=\"{:.0}\" height=\"{:.0}\" alt=\"\"/>",
                p.data_uri(),
                p.width / 0.75,
                p.height / 0.75
            ),
            Inline::Text(text, style) => {
                let mut html = xml_escape(text).replace('\n', "<br/>");
                if style.italic {
                    html = format!("<em>{html}</em>");
                }
                if style.bold && !heading {
                    html = format!("<strong>{html}</strong>");
                }
                if style.underline {
                    html = format!("<u>{html}</u>");
                }
                if style.strike {
                    html = format!("<s>{html}</s>");
                }
                if let Some(color) = style.color {
                    html = format!("<span style=\"color:#{}\">{html}</span>", hex(color));
                }
                html
            }
        })
        .collect()
}

fn attribut_alignement(align: Align) -> &'static str {
    match align {
        Align::Left => "",
        Align::Center => " style=\"text-align:center\"",
        Align::Right => " style=\"text-align:right\"",
        Align::Justify => " style=\"text-align:justify\"",
    }
}

fn fermer_listes(html: &mut String, open: &mut Vec<bool>, depth: usize) {
    while open.len() > depth {
        let ordered = open.pop().unwrap_or_default();
        html.push_str(if ordered {
            "</li></ol>\n"
        } else {
            "</li></ul>\n"
        });
    }
}

/// The body of an XHTML page
pub(super) fn blocs_vers_html(blocks: &[Block]) -> String {
    let mut html = String::new();
    // One entry per open list: whether it is ordered
    let mut open: Vec<bool> = Vec::new();
    for (block, number) in blocks.iter().zip(item_numbers(blocks)) {
        if let Block::Paragraph(para) = block
            && let Some(item) = para.item
        {
            let depth = usize::from(item.level) + 1;
            fermer_listes(&mut html, &mut open, depth);
            if open.len() == depth && open.last() != Some(&item.ordered) {
                fermer_listes(&mut html, &mut open, depth - 1);
            }
            if open.len() == depth {
                html.push_str("</li>\n");
            }
            while open.len() < depth {
                match (item.ordered, number) {
                    (true, Some(n)) if n > 1 => html.push_str(&format!("<ol start=\"{n}\">")),
                    (true, _) => html.push_str("<ol>"),
                    (false, _) => html.push_str("<ul>"),
                }
                open.push(item.ordered);
                if open.len() < depth {
                    html.push_str("<li>");
                }
            }
            html.push_str(&format!("<li>{}", inlines_html(&para.inlines, false)));
            continue;
        }
        fermer_listes(&mut html, &mut open, 0);
        match block {
            Block::Heading(level, para) => html.push_str(&format!(
                "<h{level}{}>{}</h{level}>\n",
                attribut_alignement(para.align),
                inlines_html(&para.inlines, true)
            )),
            Block::Paragraph(para) if !para.inlines.is_empty() => html.push_str(&format!(
                "<p{}>{}</p>\n",
                attribut_alignement(para.align),
                inlines_html(&para.inlines, false)
            )),
            Block::Paragraph(_) => {}
            Block::Table(rows) => {
                html.push_str("<table border=\"1\">\n");
                for row in rows {
                    html.push_str("<tr>");
                    for cell in row {
                        html.push_str(&format!("<td>{}</td>", inlines_html(cell, false)));
                    }
                    html.push_str("</tr>\n");
                }
                html.push_str("</table>\n");
            }
        }
    }
    fermer_listes(&mut html, &mut open, 0);
    html
}
