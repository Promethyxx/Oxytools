use super::*;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

// ════════════════════════════════════════════════════════════════════════
//  DOCX, ODT, RTF AND EPUB WRITERS
// ════════════════════════════════════════════════════════════════════════

fn ecrire_zip(
    output: &Path,
    mimetype: Option<&str>,
    parts: &[(String, Vec<u8>)],
) -> Result<(), String> {
    let file = std::fs::File::create(output).map_err(|e| format!("File creation error: {}", e))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    // ODF and EPUB require "mimetype" first and uncompressed
    if let Some(mimetype) = mimetype {
        let stored = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        zip.start_file("mimetype", stored)
            .map_err(|e| format!("ZIP error: {}", e))?;
        zip.write_all(mimetype.as_bytes())
            .map_err(|e| format!("Write error: {}", e))?;
    }
    for (name, data) in parts {
        zip.start_file(name.as_str(), options)
            .map_err(|e| format!("ZIP error: {}", e))?;
        zip.write_all(data)
            .map_err(|e| format!("Write error: {}", e))?;
    }
    zip.finish()
        .map_err(|e| format!("ZIP finalization error: {}", e))?;
    Ok(())
}

const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

fn twips(points: f64) -> i64 {
    (points * 20.0).round() as i64
}

// ── DOCX ──────────────────────────────────────────────────────────────────

#[derive(Default)]
struct Docx {
    images: Vec<Picture>,
}

impl Docx {
    fn runs(&mut self, inlines: &[Inline], heading: Option<u32>) -> String {
        let mut xml = String::new();
        for inline in inlines {
            match inline {
                Inline::Text(text, style) => {
                    xml.push_str("<w:r><w:rPr>");
                    if style.bold || heading.is_some() {
                        xml.push_str("<w:b/>");
                    }
                    if style.italic {
                        xml.push_str("<w:i/>");
                    }
                    if style.strike {
                        xml.push_str("<w:strike/>");
                    }
                    if let Some(color) = style.color {
                        xml.push_str(&format!("<w:color w:val=\"{}\"/>", hex(color)));
                    }
                    xml.push_str(&format!("<w:sz w:val=\"{}\"/>", heading.unwrap_or(22)));
                    if style.underline {
                        xml.push_str("<w:u w:val=\"single\"/>");
                    }
                    xml.push_str("</w:rPr>");
                    for (i, line) in text.split('\n').enumerate() {
                        if i > 0 {
                            xml.push_str("<w:br/>");
                        }
                        for (j, part) in line.split('\t').enumerate() {
                            if j > 0 {
                                xml.push_str("<w:tab/>");
                            }
                            if !part.is_empty() {
                                xml.push_str(&format!(
                                    "<w:t xml:space=\"preserve\">{}</w:t>",
                                    xml_escape(part)
                                ));
                            }
                        }
                    }
                    xml.push_str("</w:r>");
                }
                Inline::Image(picture) => {
                    self.images.push(picture.clone());
                    let n = self.images.len();
                    let cx = (picture.width * 12700.0) as i64;
                    let cy = (picture.height * 12700.0) as i64;
                    xml.push_str(&format!(
                        "<w:r><w:drawing><wp:inline><wp:extent cx=\"{cx}\" cy=\"{cy}\"/>\
<wp:docPr id=\"{n}\" name=\"Image {n}\"/><a:graphic>\
<a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
<pic:pic><pic:nvPicPr><pic:cNvPr id=\"{n}\" name=\"Image {n}\"/><pic:cNvPicPr/></pic:nvPicPr>\
<pic:blipFill><a:blip r:embed=\"rIdImg{n}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
<pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
<a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>\
</a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
                    ));
                }
            }
        }
        xml
    }

    fn paragraph(&mut self, para: &Para, level: Option<u8>) -> String {
        let mut properties = String::new();
        if let Some(item) = para.item {
            properties.push_str(&format!(
                "<w:numPr><w:ilvl w:val=\"{}\"/><w:numId w:val=\"{}\"/></w:numPr>",
                item.level,
                item.list + 1
            ));
        }
        match para.align {
            Align::Left => {}
            Align::Center => properties.push_str("<w:jc w:val=\"center\"/>"),
            Align::Right => properties.push_str("<w:jc w:val=\"right\"/>"),
            Align::Justify => properties.push_str("<w:jc w:val=\"both\"/>"),
        }
        if let Some(level) = level {
            properties.push_str(&format!(
                "<w:outlineLvl w:val=\"{}\"/>",
                level.saturating_sub(1)
            ));
        }
        if !properties.is_empty() {
            properties = format!("<w:pPr>{properties}</w:pPr>");
        }
        let size = level.map(|l| (44 - (u32::from(l).saturating_sub(1)) * 6).max(20));
        format!(
            "\n<w:p>{properties}{}</w:p>",
            self.runs(&para.inlines, size)
        )
    }

    fn table(&mut self, rows: &[Row], width: f64) -> String {
        let columns = colonnes(rows);
        let column = twips(width) / columns as i64;
        let mut xml =
            String::from("\n<w:tbl><w:tblPr><w:tblW w:w=\"0\" w:type=\"auto\"/><w:tblBorders>");
        for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
            xml.push_str(&format!("<w:{side} w:val=\"single\" w:sz=\"4\"/>"));
        }
        xml.push_str("</w:tblBorders></w:tblPr><w:tblGrid>");
        xml.push_str(&format!("<w:gridCol w:w=\"{column}\"/>").repeat(columns));
        xml.push_str("</w:tblGrid>");
        for row in rows {
            xml.push_str("<w:tr>");
            for i in 0..columns {
                let runs = self.runs(row.get(i).map_or(&[][..], Vec::as_slice), None);
                xml.push_str(&format!("<w:tc><w:p>{runs}</w:p></w:tc>"));
            }
            xml.push_str("</w:tr>");
        }
        xml.push_str("</w:tbl>");
        xml
    }
}

/// Which levels of each list are numbered
fn niveaux_des_listes(blocks: &[Block]) -> BTreeMap<u32, [bool; 9]> {
    let mut lists: BTreeMap<u32, [bool; 9]> = BTreeMap::new();
    for block in blocks {
        if let Block::Paragraph(Para {
            item: Some(item), ..
        }) = block
        {
            lists.entry(item.list).or_default()[usize::from(item.level.min(8))] |= item.ordered;
        }
    }
    lists
}

fn numerotation_docx(lists: &BTreeMap<u32, [bool; 9]>) -> String {
    let mut xml = format!(
        "{XML}<w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">"
    );
    for (list, levels) in lists {
        let id = list + 1;
        xml.push_str(&format!("<w:abstractNum w:abstractNumId=\"{id}\">"));
        for (level, ordered) in levels.iter().enumerate() {
            let (format, text) = if *ordered {
                ("decimal", format!("%{}.", level + 1))
            } else {
                ("bullet", "•".to_string())
            };
            xml.push_str(&format!(
                "<w:lvl w:ilvl=\"{level}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{format}\"/>\
<w:lvlText w:val=\"{text}\"/><w:pPr><w:ind w:left=\"{}\" w:hanging=\"360\"/></w:pPr></w:lvl>",
                720 * (level + 1)
            ));
        }
        xml.push_str("</w:abstractNum>");
    }
    for list in lists.keys() {
        let id = list + 1;
        xml.push_str(&format!(
            "<w:num w:numId=\"{id}\"><w:abstractNumId w:val=\"{id}\"/></w:num>"
        ));
    }
    xml.push_str("</w:numbering>");
    xml
}

pub(super) fn ecrire_docx(content: &Contenu, output: &Path) -> Result<(), String> {
    let mut docx = Docx::default();
    let page = content.page;
    let mut body = String::new();
    for block in &content.blocks {
        let xml = match block {
            Block::Heading(level, para) => docx.paragraph(para, Some(*level)),
            Block::Paragraph(para) => docx.paragraph(para, None),
            Block::Table(rows) => docx.table(rows, page.text_width()),
        };
        body.push_str(&xml);
    }
    // Word wants a paragraph between a table and the end of the body
    if matches!(content.blocks.last(), Some(Block::Table(_))) {
        body.push_str("<w:p/>");
    }
    let orientation = if page.width > page.height {
        " w:orient=\"landscape\""
    } else {
        ""
    };
    // Without section properties Word reports the file as corrupted
    body.push_str(&format!(
        "\n<w:sectPr><w:pgSz w:w=\"{}\" w:h=\"{}\"{orientation}/>\
<w:pgMar w:top=\"{}\" w:right=\"{}\" w:bottom=\"{}\" w:left=\"{}\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr>",
        twips(page.width),
        twips(page.height),
        twips(page.top),
        twips(page.right),
        twips(page.bottom),
        twips(page.left),
    ));

    let document = format!(
        "{XML}<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" \
xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" \
xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\n<w:body>{body}\n</w:body></w:document>"
    );

    let lists = niveaux_des_listes(&content.blocks);
    let mut types = format!(
        "{XML}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Default Extension=\"png\" ContentType=\"image/png\"/>\
<Default Extension=\"jpg\" ContentType=\"image/jpeg\"/>\
<Default Extension=\"gif\" ContentType=\"image/gif\"/>\
<Default Extension=\"bmp\" ContentType=\"image/bmp\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>"
    );
    let relation = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let mut rels = format!(
        "{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">"
    );
    let mut parts = Vec::new();
    if !lists.is_empty() {
        types.push_str("<Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>");
        rels.push_str(&format!(
            "<Relationship Id=\"rIdNum\" Type=\"{relation}/numbering\" Target=\"numbering.xml\"/>"
        ));
        parts.push((
            "word/numbering.xml".to_string(),
            numerotation_docx(&lists).into_bytes(),
        ));
    }
    for (i, picture) in docx.images.iter().enumerate() {
        let n = i + 1;
        let name = format!("media/image{n}.{}", picture.ext);
        rels.push_str(&format!(
            "<Relationship Id=\"rIdImg{n}\" Type=\"{relation}/image\" Target=\"{name}\"/>"
        ));
        parts.push((format!("word/{name}"), picture.data.clone()));
    }
    types.push_str("</Types>");
    rels.push_str("</Relationships>");
    let root = format!(
        "{XML}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"{relation}/officeDocument\" Target=\"word/document.xml\"/></Relationships>"
    );
    parts.extend([
        ("[Content_Types].xml".to_string(), types.into_bytes()),
        ("_rels/.rels".to_string(), root.into_bytes()),
        (
            "word/_rels/document.xml.rels".to_string(),
            rels.into_bytes(),
        ),
        ("word/document.xml".to_string(), document.into_bytes()),
    ]);
    ecrire_zip(output, None, &parts)
}

// ── ODT ───────────────────────────────────────────────────────────────────

/// ODF collapses runs of spaces and drops leading ones unless they are `text:s`
fn texte_odt(text: &str, start: bool) -> String {
    let mut xml = String::new();
    let mut rest = text;
    while let Some(position) = rest.find([' ', '\t', '\n']) {
        let (before, after) = rest.split_at(position);
        let leading = start && xml.is_empty() && before.is_empty();
        xml.push_str(&xml_escape(before));
        if let Some(after) = after.strip_prefix('\t') {
            xml.push_str("<text:tab/>");
            rest = after;
        } else if let Some(after) = after.strip_prefix('\n') {
            xml.push_str("<text:line-break/>");
            rest = after;
        } else {
            let count = after.len() - after.trim_start_matches(' ').len();
            if count == 1 && !leading {
                xml.push(' ');
            } else {
                xml.push_str(&format!("<text:s text:c=\"{count}\"/>"));
            }
            rest = &after[count..];
        }
    }
    xml.push_str(&xml_escape(rest));
    xml
}

#[derive(Default)]
struct Odt {
    styles: HashMap<Style, usize>,
    automatic: String,
    images: Vec<Picture>,
}

impl Odt {
    fn text_style(&mut self, style: Style) -> usize {
        if let Some(&n) = self.styles.get(&style) {
            return n;
        }
        let n = self.styles.len() + 1;
        self.styles.insert(style, n);
        let mut properties = String::new();
        if style.bold {
            properties.push_str(" fo:font-weight=\"bold\"");
        }
        if style.italic {
            properties.push_str(" fo:font-style=\"italic\"");
        }
        if style.underline {
            properties.push_str(" style:text-underline-style=\"solid\"");
        }
        if style.strike {
            properties.push_str(" style:text-line-through-style=\"solid\"");
        }
        if let Some(color) = style.color {
            properties.push_str(&format!(" fo:color=\"#{}\"", hex(color)));
        }
        self.automatic.push_str(&format!(
            "<style:style style:name=\"T{n}\" style:family=\"text\"><style:text-properties{properties}/></style:style>"
        ));
        n
    }

    fn inlines(&mut self, inlines: &[Inline], heading: bool) -> String {
        let mut xml = String::new();
        for inline in inlines {
            match inline {
                Inline::Text(text, style) => {
                    let mut style = *style;
                    style.bold |= heading;
                    let content = texte_odt(text, xml.is_empty());
                    if style == Style::default() {
                        xml.push_str(&content);
                    } else {
                        let n = self.text_style(style);
                        xml.push_str(&format!(
                            "<text:span text:style-name=\"T{n}\">{content}</text:span>"
                        ));
                    }
                }
                Inline::Image(picture) => {
                    self.images.push(picture.clone());
                    let n = self.images.len();
                    xml.push_str(&format!(
                        "<draw:frame draw:name=\"Image{n}\" text:anchor-type=\"as-char\" svg:width=\"{:.2}pt\" svg:height=\"{:.2}pt\">\
<draw:image xlink:href=\"Pictures/image{n}.{}\" xlink:type=\"simple\" xlink:show=\"embed\" xlink:actuate=\"onLoad\"/></draw:frame>",
                        picture.width, picture.height, picture.ext
                    ));
                }
            }
        }
        xml
    }

    fn paragraph(&mut self, para: &Para, level: Option<u8>) -> String {
        let style = match para.align {
            Align::Left => "",
            Align::Center => " text:style-name=\"PCenter\"",
            Align::Right => " text:style-name=\"PRight\"",
            Align::Justify => " text:style-name=\"PJustify\"",
        };
        let content = self.inlines(&para.inlines, level.is_some());
        match level {
            Some(level) => {
                format!("\n<text:h{style} text:outline-level=\"{level}\">{content}</text:h>")
            }
            None => format!("\n<text:p{style}>{content}</text:p>"),
        }
    }

    fn table(&mut self, rows: &[Row]) -> String {
        let columns = colonnes(rows);
        let mut xml = format!(
            "\n<table:table><table:table-column table:number-columns-repeated=\"{columns}\"/>"
        );
        for row in rows {
            xml.push_str("<table:table-row>");
            for i in 0..columns {
                let content = self.inlines(row.get(i).map_or(&[][..], Vec::as_slice), false);
                xml.push_str(&format!(
                    "<table:table-cell table:style-name=\"OxyCell\"><text:p>{content}</text:p></table:table-cell>"
                ));
            }
            xml.push_str("</table:table-row>");
        }
        xml.push_str("</table:table>");
        xml
    }
}

const ODF_NAMESPACES: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" \
xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" \
xmlns:xlink=\"http://www.w3.org/1999/xlink\" office:version=\"1.2\"";

pub(super) fn ecrire_odt(content: &Contenu, output: &Path) -> Result<(), String> {
    let mut odt = Odt::default();
    let lists = niveaux_des_listes(&content.blocks);
    let mut body = String::new();
    // Depth of the list elements currently open
    let mut depth = 0usize;
    let mut current: Option<u32> = None;
    let mut seen = std::collections::HashSet::new();
    let close = |body: &mut String, depth: &mut usize, target: usize| {
        while *depth > target {
            body.push_str("</text:list-item></text:list>");
            *depth -= 1;
        }
    };
    for block in &content.blocks {
        if let Block::Paragraph(para) = block
            && let Some(item) = para.item
        {
            let target = usize::from(item.level) + 1;
            if current != Some(item.list) {
                close(&mut body, &mut depth, 0);
                current = Some(item.list);
            }
            close(&mut body, &mut depth, target);
            if depth == target {
                body.push_str("</text:list-item><text:list-item>");
            }
            while depth < target {
                if depth == 0 {
                    let resume = if seen.insert(item.list) {
                        ""
                    } else {
                        " text:continue-numbering=\"true\""
                    };
                    body.push_str(&format!(
                        "\n<text:list text:style-name=\"L{}\"{resume}><text:list-item>",
                        item.list
                    ));
                } else {
                    body.push_str("<text:list><text:list-item>");
                }
                depth += 1;
            }
            body.push_str(&odt.paragraph(para, None));
            continue;
        }
        close(&mut body, &mut depth, 0);
        current = None;
        let xml = match block {
            Block::Heading(level, para) => odt.paragraph(para, Some(*level)),
            Block::Paragraph(para) => odt.paragraph(para, None),
            Block::Table(rows) => odt.table(rows),
        };
        body.push_str(&xml);
    }
    close(&mut body, &mut depth, 0);

    let mut automatic = std::mem::take(&mut odt.automatic);
    for (name, align) in [
        ("PCenter", "center"),
        ("PRight", "end"),
        ("PJustify", "justify"),
    ] {
        automatic.push_str(&format!(
            "<style:style style:name=\"{name}\" style:family=\"paragraph\"><style:paragraph-properties fo:text-align=\"{align}\"/></style:style>"
        ));
    }
    automatic.push_str("<style:style style:name=\"OxyCell\" style:family=\"table-cell\"><style:table-cell-properties fo:border=\"0.5pt solid #000000\" fo:padding=\"0.1cm\"/></style:style>");
    for (list, levels) in &lists {
        automatic.push_str(&format!("<text:list-style style:name=\"L{list}\">"));
        for (level, ordered) in levels.iter().enumerate() {
            let n = level + 1;
            let position = format!(
                "<style:list-level-properties text:space-before=\"{}pt\" text:min-label-width=\"18pt\"/>",
                18 * level
            );
            if *ordered {
                automatic.push_str(&format!(
                    "<text:list-level-style-number text:level=\"{n}\" style:num-format=\"1\" style:num-suffix=\".\">{position}</text:list-level-style-number>"
                ));
            } else {
                automatic.push_str(&format!(
                    "<text:list-level-style-bullet text:level=\"{n}\" text:bullet-char=\"•\">{position}</text:list-level-style-bullet>"
                ));
            }
        }
        automatic.push_str("</text:list-style>");
    }

    let page = content.page;
    let document = format!(
        "{XML}<office:document-content {ODF_NAMESPACES}><office:automatic-styles>{automatic}</office:automatic-styles>\
<office:body><office:text>{body}\n</office:text></office:body></office:document-content>"
    );
    let styles = format!(
        "{XML}<office:document-styles {ODF_NAMESPACES}><office:automatic-styles><style:page-layout style:name=\"pm1\">\
<style:page-layout-properties fo:page-width=\"{:.2}pt\" fo:page-height=\"{:.2}pt\" fo:margin-top=\"{:.2}pt\" fo:margin-right=\"{:.2}pt\" fo:margin-bottom=\"{:.2}pt\" fo:margin-left=\"{:.2}pt\"/>\
</style:page-layout></office:automatic-styles><office:master-styles>\
<style:master-page style:name=\"Standard\" style:page-layout-name=\"pm1\"/></office:master-styles></office:document-styles>",
        page.width, page.height, page.top, page.right, page.bottom, page.left
    );

    let mut manifest = format!(
        "{XML}<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.2\">\
<manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.2\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/>\
<manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
<manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/>"
    );
    let mut parts = Vec::new();
    for (i, picture) in odt.images.iter().enumerate() {
        let name = format!("Pictures/image{}.{}", i + 1, picture.ext);
        manifest.push_str(&format!(
            "<manifest:file-entry manifest:full-path=\"{name}\" manifest:media-type=\"{}\"/>",
            picture.mime()
        ));
        parts.push((name, picture.data.clone()));
    }
    manifest.push_str("</manifest:manifest>");
    parts.extend([
        ("META-INF/manifest.xml".to_string(), manifest.into_bytes()),
        ("content.xml".to_string(), document.into_bytes()),
        ("styles.xml".to_string(), styles.into_bytes()),
    ]);
    ecrire_zip(
        output,
        Some("application/vnd.oasis.opendocument.text"),
        &parts,
    )
}

// ── RTF ───────────────────────────────────────────────────────────────────

fn rtf_runs(inlines: &[Inline], heading: bool, colors: &mut Vec<[u8; 3]>) -> String {
    let mut rtf = String::new();
    for inline in inlines {
        match inline {
            Inline::Text(text, style) => {
                let mut on = String::new();
                let mut off = String::new();
                for (wanted, start, end) in [
                    (style.bold && !heading, r"\b", r"\b0"),
                    (style.italic, r"\i", r"\i0"),
                    (style.underline, r"\ul", r"\ulnone"),
                    (style.strike, r"\strike", r"\strike0"),
                ] {
                    if wanted {
                        on.push_str(start);
                        off.push_str(end);
                    }
                }
                if let Some(color) = style.color {
                    let index = colors.iter().position(|c| *c == color).unwrap_or_else(|| {
                        colors.push(color);
                        colors.len() - 1
                    });
                    on.push_str(&format!(r"\cf{}", index + 1));
                    off.push_str(r"\cf0");
                }
                if !on.is_empty() {
                    on.push(' ');
                    off.push(' ');
                }
                let lines: Vec<String> = text
                    .split('\n')
                    .map(|line| {
                        let parts: Vec<String> = line.split('\t').map(rtf_escape).collect();
                        parts.join(r"\tab ")
                    })
                    .collect();
                rtf.push_str(&on);
                rtf.push_str(&lines.join(r"\line "));
                rtf.push_str(&off);
            }
            Inline::Image(picture) => {
                // RTF only knows PNG and JPEG
                let (data, blip) = match picture.ext {
                    "jpg" => (picture.data.clone(), "jpegblip"),
                    "png" => (picture.data.clone(), "pngblip"),
                    _ => match image::load_from_memory(&picture.data)
                        .ok()
                        .and_then(|i| en_png(&i))
                    {
                        Some(png) => (png, "pngblip"),
                        None => continue,
                    },
                };
                rtf.push_str(&format!(
                    r"{{\pict\{blip}\picwgoal{}\pichgoal{} ",
                    twips(picture.width),
                    twips(picture.height)
                ));
                for byte in data {
                    rtf.push_str(&format!("{byte:02x}"));
                }
                rtf.push('}');
            }
        }
    }
    rtf
}

fn rtf_align(align: Align) -> &'static str {
    match align {
        Align::Left => "",
        Align::Center => r"\qc",
        Align::Right => r"\qr",
        Align::Justify => r"\qj",
    }
}

pub(super) fn ecrire_rtf(content: &Contenu, output: &Path) -> Result<(), String> {
    let mut colors = Vec::new();
    let mut body = String::new();
    for (block, number) in content.blocks.iter().zip(item_numbers(&content.blocks)) {
        match block {
            Block::Heading(level, para) => {
                let size = (44 - (u32::from(*level).saturating_sub(1)) * 6).max(20);
                body.push_str(&format!(
                    r"\pard{}\fs{size}\b {}\b0\fs22\par",
                    rtf_align(para.align),
                    rtf_runs(&para.inlines, true, &mut colors)
                ));
            }
            Block::Paragraph(para) => {
                body.push_str(r"\pard");
                body.push_str(rtf_align(para.align));
                if let Some(item) = para.item {
                    body.push_str(&format!(
                        r"\fi-360\li{} ",
                        720 * (u32::from(item.level) + 1)
                    ));
                    match number {
                        Some(n) => body.push_str(&format!(r"{n}.\tab ")),
                        None => body.push_str(r"\bullet\tab "),
                    }
                } else {
                    body.push(' ');
                }
                body.push_str(&rtf_runs(&para.inlines, false, &mut colors));
                body.push_str(r"\par");
            }
            Block::Table(rows) => {
                let columns = colonnes(rows);
                let width = twips(content.page.text_width());
                for row in rows {
                    body.push_str(r"\trowd");
                    for i in 1..=columns {
                        body.push_str(r"\clbrdrt\brdrs\clbrdrl\brdrs\clbrdrb\brdrs\clbrdrr\brdrs");
                        body.push_str(&format!(r"\cellx{}", width * i as i64 / columns as i64));
                    }
                    body.push(' ');
                    for i in 0..columns {
                        let cell = row.get(i).map_or(&[][..], Vec::as_slice);
                        body.push_str(r"\intbl ");
                        body.push_str(&rtf_runs(cell, false, &mut colors));
                        body.push_str(r"\cell ");
                    }
                    body.push_str(r"\row");
                }
                body.push_str(r"\pard");
            }
        }
        body.push('\n');
    }

    let page = content.page;
    let table: String = colors
        .iter()
        .map(|c| format!(r"\red{}\green{}\blue{};", c[0], c[1], c[2]))
        .collect();
    let rtf = format!(
        "{{\\rtf1\\ansi\\deff0{{\\fonttbl{{\\f0 Calibri;}}}}{{\\colortbl;{table}}}\
\\paperw{}\\paperh{}\\margt{}\\margr{}\\margb{}\\margl{}\\f0\\fs22\n{body}}}",
        twips(page.width),
        twips(page.height),
        twips(page.top),
        twips(page.right),
        twips(page.bottom),
        twips(page.left),
    );
    std::fs::write(output, rtf).map_err(|e| format!("RTF write error: {}", e))
}

// ── EPUB ──────────────────────────────────────────────────────────────────

/// A minimal EPUB: a single XHTML chapter
pub(super) fn ecrire_epub(content: &Contenu, output: &Path) -> Result<(), String> {
    let container = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#;
    let package = r#"<?xml version="1.0" encoding="UTF-8"?>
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
</package>"#;
    let navigation = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>Navigation</title></head>
<body>
  <nav epub:type="toc" id="toc">
    <ol><li><a href="content.xhtml">Document</a></li></ol>
  </nav>
</body>
</html>"#;
    let chapter = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n\
<html xmlns=\"http://www.w3.org/1999/xhtml\">\n<head><title>Document</title><meta charset=\"utf-8\"/></head>\n\
<body>\n{}</body>\n</html>",
        blocs_vers_html(&content.blocks)
    );
    let parts: Vec<(String, Vec<u8>)> = [
        ("META-INF/container.xml", container.to_string()),
        ("OEBPS/content.opf", package.to_string()),
        ("OEBPS/nav.xhtml", navigation.to_string()),
        ("OEBPS/content.xhtml", chapter),
    ]
    .into_iter()
    .map(|(name, data)| (name.to_string(), data.into_bytes()))
    .collect();
    ecrire_zip(output, Some("application/epub+zip"), &parts)
}
