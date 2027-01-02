use super::*;
use lopdf::Dictionary;
use std::collections::HashMap;

// ════════════════════════════════════════════════════════════════════════
//  PDF READER — lines of text, headings guessed from font sizes, images
// ════════════════════════════════════════════════════════════════════════

const MAX_FORM_DEPTH: u32 = 8;
const MAX_OPERATIONS: usize = 2_000_000;

enum Piece {
    Line(String, f64),
    Image(Picture),
}

type Matrix = [f64; 6];

fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn number(object: &Object) -> f64 {
    match object {
        Object::Integer(i) => *i as f64,
        Object::Real(r) => *r,
        _ => 0.0,
    }
}

fn numbers<const N: usize>(operands: &[Object]) -> [f64; N] {
    let mut out = [0.0; N];
    for (slot, object) in out.iter_mut().zip(operands) {
        *slot = number(object);
    }
    out
}

fn resolved<'a>(doc: &'a Document, object: &'a Object) -> Option<&'a Dictionary> {
    match object {
        Object::Dictionary(d) => Some(d),
        Object::Reference(id) => doc.get_dictionary(*id).ok(),
        _ => None,
    }
}

fn entry<'a>(
    doc: &'a Document,
    resources: Option<&'a Dictionary>,
    kind: &[u8],
    name: &[u8],
) -> Option<&'a Object> {
    resolved(doc, resources?.get(kind).ok()?)?.get(name).ok()
}

#[derive(Default)]
struct Reading {
    pieces: Vec<Piece>,
    line: String,
    size: f64,
    y: f64,
    operations: usize,
}

impl Reading {
    fn flush(&mut self) {
        let line = std::mem::take(&mut self.line);
        if !line.trim().is_empty() {
            self.pieces
                .push(Piece::Line(line.trim().to_string(), self.size));
        }
        self.size = 0.0;
    }

    fn show(&mut self, text: &str, size: f64, y: f64) {
        if !self.line.is_empty() && (y - self.y).abs() > size * 0.5 {
            self.flush();
        }
        // A list marker is placed on its own, without a space before the text
        if is_marker(&self.line) && !text.starts_with(' ') {
            self.space();
        }
        self.y = y;
        self.size = self.size.max(size);
        self.line.push_str(text);
    }

    fn space(&mut self) {
        if !self.line.is_empty() && !self.line.ends_with(' ') {
            self.line.push(' ');
        }
    }

    fn content(
        &mut self,
        doc: &Document,
        data: &[u8],
        resources: Option<&Dictionary>,
        start: Matrix,
        depth: u32,
    ) {
        let Ok(content) = Content::decode(data) else {
            crate::log_warn("doc::lire_pdf | unreadable page content skipped");
            return;
        };
        let mut ctm = start;
        let mut stack = Vec::new();
        let mut font: Option<&Dictionary> = None;
        let (mut size, mut leading) = (0.0, 0.0);
        let mut matrix: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

        for op in &content.operations {
            self.operations += 1;
            if self.operations > MAX_OPERATIONS {
                return;
            }
            let operands = &op.operands;
            match op.operator.as_str() {
                "q" => stack.push(ctm),
                "Q" => ctm = stack.pop().unwrap_or(ctm),
                "cm" => ctm = multiply(&numbers::<6>(operands), &ctm),
                "BT" => matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                "Tm" => matrix = numbers::<6>(operands),
                "TL" => leading = numbers::<1>(operands)[0],
                "Td" | "TD" => {
                    let [x, y] = numbers::<2>(operands);
                    if op.operator == "TD" {
                        leading = -y;
                    }
                    if y.abs() < f64::EPSILON && x > 0.0 {
                        self.space();
                    }
                    matrix = multiply(&[1.0, 0.0, 0.0, 1.0, x, y], &matrix);
                }
                "T*" => matrix = multiply(&[1.0, 0.0, 0.0, 1.0, 0.0, -leading], &matrix),
                "Tf" => {
                    font = operands
                        .first()
                        .and_then(|n| n.as_name().ok())
                        .and_then(|name| entry(doc, resources, b"Font", name))
                        .and_then(|o| resolved(doc, o));
                    size = operands.get(1).map_or(0.0, number);
                }
                "Tj" | "TJ" | "'" | "\"" => {
                    if matches!(op.operator.as_str(), "'" | "\"") {
                        matrix = multiply(&[1.0, 0.0, 0.0, 1.0, 0.0, -leading], &matrix);
                    }
                    let Some(encoding) = font.and_then(|f| f.get_font_encoding(doc).ok()) else {
                        continue;
                    };
                    let shown = multiply(&matrix, &ctm);
                    let height = (size * shown[2].hypot(shown[3])).abs();
                    let mut text = String::new();
                    let parts: &[Object] = match operands.last() {
                        Some(Object::Array(a)) => a,
                        Some(other) => std::slice::from_ref(other),
                        None => &[],
                    };
                    for part in parts {
                        match part {
                            Object::String(bytes, _) => {
                                if let Ok(t) = Document::decode_text(&encoding, bytes) {
                                    text.push_str(&t);
                                }
                            }
                            // A large negative adjustment is a gap between words
                            other if number(other) < -120.0 => text.push(' '),
                            _ => {}
                        }
                    }
                    self.show(&text, height, shown[5]);
                }
                "Do" => {
                    let Some(Object::Reference(id)) = operands
                        .first()
                        .and_then(|n| n.as_name().ok())
                        .and_then(|name| entry(doc, resources, b"XObject", name))
                    else {
                        continue;
                    };
                    let Ok(Object::Stream(stream)) = doc.get_object(*id) else {
                        continue;
                    };
                    match stream.dict.get(b"Subtype").and_then(Object::as_name) {
                        Ok(b"Image") => {
                            let shown = (ctm[0].hypot(ctm[1]), ctm[2].hypot(ctm[3]));
                            if let Some(picture) = pdf_picture(doc, stream, shown) {
                                self.flush();
                                self.pieces.push(Piece::Image(picture));
                            }
                        }
                        Ok(b"Form") if depth < MAX_FORM_DEPTH => {
                            let Ok(inner) = stream
                                .decompressed_content_with_limit(crate::modules::doc::MAX_STREAM)
                            else {
                                continue;
                            };
                            let own = stream
                                .dict
                                .get(b"Matrix")
                                .and_then(Object::as_array)
                                .map_or([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], |a| numbers::<6>(a));
                            let own_resources = stream
                                .dict
                                .get(b"Resources")
                                .ok()
                                .and_then(|o| resolved(doc, o))
                                .or(resources);
                            self.content(
                                doc,
                                &inner,
                                own_resources,
                                multiply(&own, &ctm),
                                depth + 1,
                            );
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

fn is_marker(line: &str) -> bool {
    line == "•"
        || line
            .strip_suffix('.')
            .is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// JPEG images are kept as they are, raw 8-bit gray and RGB ones become PNG
fn pdf_picture(doc: &Document, stream: &Stream, size: (f64, f64)) -> Option<Picture> {
    let filters = stream.filters().unwrap_or_default();
    let width = u32::try_from(stream.dict.get(b"Width").and_then(Object::as_i64).ok()?).ok()?;
    let height = u32::try_from(stream.dict.get(b"Height").and_then(Object::as_i64).ok()?).ok()?;
    let data = match filters.as_slice() {
        [b"DCTDecode" | b"DCT"] => stream.content.clone(),
        [] | [b"FlateDecode" | b"Fl"] => {
            let raw = if filters.is_empty() {
                stream.content.clone()
            } else {
                stream
                    .decompressed_content_with_limit(crate::modules::doc::MAX_STREAM)
                    .ok()?
            };
            let components = composantes(doc, &stream.dict)?;
            let image = match components {
                1 => image::GrayImage::from_raw(width, height, raw).map(Into::into),
                3 => image::RgbImage::from_raw(width, height, raw).map(Into::into),
                _ => None,
            };
            en_png(&image?)?
        }
        _ => return None,
    };
    Picture::new(data, Some(size), Page::default().text_width())
}

/// The size most characters are written in
fn body_size(pieces: &[Piece]) -> f64 {
    let mut counts: HashMap<i64, usize> = HashMap::new();
    for piece in pieces {
        if let Piece::Line(text, size) = piece {
            *counts.entry((size * 2.0).round() as i64).or_default() += text.chars().count();
        }
    }
    counts
        .into_iter()
        .max_by_key(|&(size, count)| (count, -size))
        .map_or(0.0, |(size, _)| size as f64 / 2.0)
}

fn block(piece: Piece, body: f64) -> Block {
    let mut para = Para::default();
    match piece {
        Piece::Image(picture) => para.inlines.push(Inline::Image(picture)),
        Piece::Line(text, size) => {
            let ratio = if body > 0.0 { size / body } else { 1.0 };
            let heading = ratio >= 1.2 && text.chars().count() < 200;
            push_text(&mut para.inlines, &text, Style::default());
            if heading {
                let level = if ratio >= 1.7 {
                    1
                } else if ratio >= 1.4 {
                    2
                } else {
                    3
                };
                return Block::Heading(level, para);
            }
        }
    }
    Block::Paragraph(para)
}

pub(super) fn lire_pdf(path: &Path) -> Result<Contenu, String> {
    let doc = Document::load(path).map_err(|e| format!("PDF load error: {}", e))?;
    let pages = obtenir_pages_ordonnees(&doc);
    if pages.is_empty() {
        return Err("PDF has no pages".into());
    }
    let mut reading = Reading::default();
    for &page_id in &pages {
        let Some(page) = page_aplatie(&doc, page_id) else {
            continue;
        };
        let resources = page.get(b"Resources").ok().and_then(|o| resolved(&doc, o));
        let data = doc.get_page_content(page_id);
        reading.content(&doc, &data, resources, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0);
        reading.flush();
    }

    let mut format = Page::default();
    let geometry = geometrie_page(&doc, pages[0]);
    format.width = geometry.largeur;
    format.height = geometry.hauteur;

    let body = body_size(&reading.pieces);
    let mut blocks: Vec<Block> = reading.pieces.into_iter().map(|p| block(p, body)).collect();
    // Fonts this reader cannot decode are still handled by the plain extraction
    if !blocks.iter().any(|b| match b {
        Block::Heading(..) => true,
        Block::Paragraph(p) => p.inlines.iter().any(|i| matches!(i, Inline::Text(..))),
        Block::Table(_) => false,
    }) {
        let text = lire_pdf_texte(path)?;
        blocks.extend(text.lines().map(|line| {
            let mut para = Para::default();
            push_text(&mut para.inlines, line, Style::default());
            Block::Paragraph(para)
        }));
    }
    Ok(Contenu {
        blocks,
        page: format,
    })
}
