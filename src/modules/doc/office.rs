use super::*;
use quick_xml::events::{BytesStart, Event};
use quick_xml::reader::Reader;
use std::collections::HashMap;

// ════════════════════════════════════════════════════════════════════════
//  DOCX / ODT READERS
// ════════════════════════════════════════════════════════════════════════

/// Deeper elements are dropped, so that the recursive walks stay bounded
const MAX_DEPTH: usize = 200;
/// Largest part read from a document: a few kilobytes of ZIP can unpack to gigabytes.
const MAX_PART: u64 = 256 * 1024 * 1024;

#[derive(Default)]
struct Node {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Xml>,
}

enum Xml {
    Element(Node),
    Text(String),
}

impl Node {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn elements(&self) -> impl Iterator<Item = &Node> {
        self.children.iter().filter_map(|c| match c {
            Xml::Element(e) => Some(e),
            Xml::Text(_) => None,
        })
    }

    fn child(&self, name: &str) -> Option<&Node> {
        self.elements().find(|e| e.name == name)
    }

    /// The first descendant of that name
    fn find(&self, name: &str) -> Option<&Node> {
        self.elements().find_map(|e| {
            if e.name == name {
                Some(e)
            } else {
                e.find(name)
            }
        })
    }

    fn val(&self, name: &str) -> Option<&str> {
        self.child(name).and_then(|c| c.attr("w:val"))
    }

    fn add_text(&mut self, text: &str) {
        match self.children.last_mut() {
            Some(Xml::Text(previous)) => previous.push_str(text),
            _ => self.children.push(Xml::Text(text.to_string())),
        }
    }
}

fn element(start: &BytesStart) -> Node {
    let attributes = start
        .attributes()
        .flatten()
        .map(|a| {
            let value = quick_xml::escape::unescape(&a.value)
                .map_or_else(|_| a.value.to_string(), |v| v.into_owned());
            (a.key.into_inner().to_string(), value)
        })
        .collect();
    Node {
        name: start.name().into_inner().to_string(),
        attributes,
        children: Vec::new(),
    }
}

fn parse(xml: &str) -> Result<Node, String> {
    let mut reader = Reader::from_str(xml);
    let mut stack = vec![Node::default()];
    let mut ignored = 0usize;
    loop {
        match reader
            .read_event()
            .map_err(|e| format!("XML parsing error: {}", e))?
        {
            Event::Start(e) => {
                if stack.len() >= MAX_DEPTH {
                    ignored += 1;
                } else {
                    stack.push(element(&e));
                }
            }
            Event::Empty(e) => {
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(Xml::Element(element(&e)));
                }
            }
            Event::End(_) => {
                if ignored > 0 {
                    ignored -= 1;
                } else if stack.len() > 1
                    && let Some(node) = stack.pop()
                    && let Some(parent) = stack.last_mut()
                {
                    parent.children.push(Xml::Element(node));
                }
            }
            Event::Text(t) => {
                let raw = t.into_inner();
                let text = quick_xml::escape::unescape(&raw).unwrap_or(raw.clone());
                if let Some(parent) = stack.last_mut() {
                    parent.add_text(&text);
                }
            }
            Event::GeneralRef(r) => {
                let raw = format!("&{};", &*r);
                let text = quick_xml::escape::unescape(&raw)
                    .map_or_else(|_| raw.clone(), |v| v.into_owned());
                if let Some(parent) = stack.last_mut() {
                    parent.add_text(&text);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return Err("XML parsing error: unclosed element".into());
    }
    stack.pop().ok_or_else(|| "Empty XML".to_string())
}

/// `None` when the content is unreadable or larger than `limit`.
fn read_capped(source: impl Read, limit: u64) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    source.take(limit + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= limit).then_some(data)
}

struct Package(zip::ZipArchive<std::fs::File>);

impl Package {
    fn open(path: &Path) -> Result<Package, String> {
        let file =
            std::fs::File::open(path).map_err(|e| format!("Open error {:?}: {}", path, e))?;
        zip::ZipArchive::new(file)
            .map(Package)
            .map_err(|e| format!("ZIP read error {:?}: {}", path, e))
    }

    fn bytes(&mut self, name: &str) -> Option<Vec<u8>> {
        let part = self.0.by_name(name).ok()?;
        read_capped(part, MAX_PART)
    }

    fn xml(&mut self, name: &str) -> Result<Node, String> {
        let data = self
            .bytes(name)
            .ok_or_else(|| format!("{name} not found"))?;
        parse(&String::from_utf8_lossy(&data))
    }
}

/// `2.5cm`, `1in`, `12pt`... in points
fn length(value: &str) -> Option<f64> {
    let split = value.find(|c: char| c.is_ascii_alphabetic())?;
    let number: f64 = value[..split].parse().ok()?;
    let factor = match &value[split..] {
        "pt" => 1.0,
        "cm" => 28.3465,
        "mm" => 2.83465,
        "in" => 72.0,
        "pc" => 12.0,
        "px" => 0.75,
        _ => return None,
    };
    Some(number * factor)
}

fn color(value: &str) -> Option<[u8; 3]> {
    let value = value.trim_start_matches('#');
    if value.len() != 6 || !value.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&value[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// Formatting that a style or a run changes, `None` leaving it as it is
#[derive(Clone, Copy, Default)]
struct Patch {
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
    color: Option<Option<[u8; 3]>>,
}

impl Patch {
    fn over(self, mut style: Style) -> Style {
        style.bold = self.bold.unwrap_or(style.bold);
        style.italic = self.italic.unwrap_or(style.italic);
        style.underline = self.underline.unwrap_or(style.underline);
        style.strike = self.strike.unwrap_or(style.strike);
        style.color = self.color.unwrap_or(style.color);
        style
    }

    /// `self` where it says something, `parent` elsewhere
    fn inherit(self, parent: Patch) -> Patch {
        Patch {
            bold: self.bold.or(parent.bold),
            italic: self.italic.or(parent.italic),
            underline: self.underline.or(parent.underline),
            strike: self.strike.or(parent.strike),
            color: self.color.or(parent.color),
        }
    }
}

// ── DOCX ──────────────────────────────────────────────────────────────────

fn docx_patch(properties: Option<&Node>) -> Patch {
    let Some(rpr) = properties else {
        return Patch::default();
    };
    let toggle = |name: &str| {
        rpr.child(name)
            .map(|n| !matches!(n.attr("w:val"), Some("0" | "false" | "none" | "off")))
    };
    Patch {
        bold: toggle("w:b"),
        italic: toggle("w:i"),
        underline: toggle("w:u"),
        strike: toggle("w:strike"),
        color: rpr.val("w:color").map(color),
    }
}

#[derive(Clone, Copy, Default)]
struct DocxStyle {
    patch: Patch,
    align: Option<Align>,
    number: Option<u32>,
    level: Option<u8>,
    outline: Option<u8>,
}

fn docx_align(value: &str) -> Align {
    match value {
        "center" => Align::Center,
        "right" | "end" => Align::Right,
        "both" | "distribute" => Align::Justify,
        _ => Align::Left,
    }
}

fn docx_paragraph_style(ppr: Option<&Node>) -> DocxStyle {
    let Some(ppr) = ppr else {
        return DocxStyle::default();
    };
    let num = ppr.child("w:numPr");
    DocxStyle {
        patch: Patch::default(),
        align: ppr.val("w:jc").map(docx_align),
        number: num.and_then(|n| n.val("w:numId")?.parse().ok()),
        level: num.and_then(|n| n.val("w:ilvl")?.parse().ok()),
        outline: ppr.val("w:outlineLvl").and_then(|v| v.parse().ok()),
    }
}

fn niveau_de_style(style: &str) -> Option<u8> {
    let style = style.to_ascii_lowercase();
    if style == "title" || style == "titre" {
        return Some(1);
    }
    let level = ["heading", "titre"]
        .iter()
        .find_map(|prefix| style.strip_prefix(prefix))?;
    level.parse().ok().filter(|n| (1..=6).contains(n))
}

struct Docx {
    package: Package,
    styles: HashMap<String, (Option<String>, DocxStyle)>,
    /// Numbered or not, for each (numId, level)
    ordered: HashMap<(u32, u8), bool>,
    relations: HashMap<String, String>,
    page: Page,
}

impl Docx {
    fn style(&self, id: &str) -> DocxStyle {
        let mut result = DocxStyle::default();
        let mut current = Some(id.to_string());
        // Follows basedOn, a bounded number of times in case styles loop
        for _ in 0..10 {
            let Some((parent, style)) = current.and_then(|c| self.styles.get(&c)) else {
                break;
            };
            result.patch = result.patch.inherit(style.patch);
            result.align = result.align.or(style.align);
            result.number = result.number.or(style.number);
            result.level = result.level.or(style.level);
            result.outline = result.outline.or(style.outline);
            current = parent.clone();
        }
        result
    }

    fn picture(&mut self, id: &str, size: Option<(f64, f64)>) -> Option<Picture> {
        let target = self.relations.get(id)?;
        let path = match target.strip_prefix('/') {
            Some(absolute) => absolute.to_string(),
            None => format!("word/{target}"),
        };
        let data = self.package.bytes(&path)?;
        Picture::new(data, size, self.page.text_width())
    }

    /// Runs of a paragraph or of anything wrapping runs
    fn runs(&mut self, node: &Node, base: Style, out: &mut Vec<Inline>, boxes: &mut Vec<Block>) {
        for child in node.elements() {
            match child.name.as_str() {
                "w:r" => {
                    let rpr = child.child("w:rPr");
                    let mut style = base;
                    if let Some(id) = rpr.and_then(|r| r.val("w:rStyle")) {
                        style = self.style(id).patch.over(style);
                    }
                    style = docx_patch(rpr).over(style);
                    self.run(child, style, out, boxes);
                }
                "w:pPr" | "w:del" | "w:moveFrom" | "mc:Fallback" => {}
                _ => self.runs(child, base, out, boxes),
            }
        }
    }

    fn run(&mut self, run: &Node, style: Style, out: &mut Vec<Inline>, boxes: &mut Vec<Block>) {
        for child in run.elements() {
            match child.name.as_str() {
                "w:t" => {
                    for part in &child.children {
                        if let Xml::Text(text) = part {
                            push_text(out, text, style);
                        }
                    }
                }
                "w:tab" => push_text(out, "\t", style),
                "w:br" | "w:cr" => push_text(out, "\n", style),
                "w:drawing" | "w:pict" | "w:object" => self.drawing(child, out, boxes),
                "mc:AlternateContent" => {
                    if let Some(choice) = child.child("mc:Choice") {
                        self.run(choice, style, out, boxes);
                    }
                }
                _ => {}
            }
        }
    }

    fn drawing(&mut self, node: &Node, out: &mut Vec<Inline>, boxes: &mut Vec<Block>) {
        if let Some(content) = node.find("w:txbxContent") {
            self.body(content, boxes);
            return;
        }
        let size = node.find("wp:extent").and_then(|e| {
            let emu = |name: &str| e.attr(name)?.parse::<f64>().ok().map(|v| v / 12700.0);
            Some((emu("cx")?, emu("cy")?))
        });
        let id = node
            .find("a:blip")
            .and_then(|b| b.attr("r:embed"))
            .or_else(|| node.find("v:imagedata").and_then(|i| i.attr("r:id")));
        if let Some(picture) = id.and_then(|id| self.picture(id, size)) {
            out.push(Inline::Image(picture));
        }
    }

    fn paragraph(&mut self, node: &Node, blocks: &mut Vec<Block>) {
        let ppr = node.child("w:pPr");
        let id = ppr.and_then(|p| p.val("w:pStyle"));
        let style = id.map(|id| self.style(id)).unwrap_or_default();
        let direct = docx_paragraph_style(ppr);

        let mut inlines = Vec::new();
        let mut boxes = Vec::new();
        self.runs(
            node,
            style.patch.over(Style::default()),
            &mut inlines,
            &mut boxes,
        );

        let heading = direct
            .outline
            .or(style.outline)
            .filter(|l| *l < 6)
            .map(|l| l + 1)
            .or_else(|| id.and_then(niveau_de_style));
        let number = direct.number.or(style.number).filter(|n| *n > 0);
        let level = direct.level.or(style.level).unwrap_or(0).min(8);
        let item = number.filter(|_| heading.is_none()).map(|list| Item {
            list,
            level,
            ordered: self.ordered.get(&(list, level)).copied().unwrap_or(false),
        });
        let para = Para {
            inlines,
            align: direct.align.or(style.align).unwrap_or_default(),
            item,
        };
        blocks.push(match heading {
            Some(level) => Block::Heading(level, para),
            None => Block::Paragraph(para),
        });
        blocks.append(&mut boxes);
    }

    fn body(&mut self, node: &Node, blocks: &mut Vec<Block>) {
        for child in node.elements() {
            match child.name.as_str() {
                "w:p" => self.paragraph(child, blocks),
                "w:tbl" => {
                    let rows: Vec<Row> = child
                        .elements()
                        .filter(|r| r.name == "w:tr")
                        .map(|row| {
                            row.elements()
                                .filter(|c| c.name == "w:tc")
                                .map(|cell| {
                                    let mut inside = Vec::new();
                                    self.body(cell, &mut inside);
                                    aplatir(inside)
                                })
                                .collect()
                        })
                        .collect();
                    if !rows.is_empty() {
                        blocks.push(Block::Table(rows));
                    }
                }
                "w:sectPr" => {}
                _ => self.body(child, blocks),
            }
        }
    }
}

/// The content of a table cell on a single line of inlines
fn aplatir(blocks: Vec<Block>) -> Vec<Inline> {
    let mut out = Vec::new();
    for block in blocks {
        let inlines = match block {
            Block::Heading(_, para) | Block::Paragraph(para) => para.inlines,
            Block::Table(rows) => rows.into_iter().flatten().flatten().collect(),
        };
        if !inlines.is_empty() && !out.is_empty() {
            push_text(&mut out, " ", Style::default());
        }
        out.extend(inlines);
    }
    out
}

fn docx_page(body: &Node) -> Page {
    let mut page = Page::default();
    let Some(section) = body.child("w:sectPr") else {
        return page;
    };
    let points = |node: Option<&Node>, name: &str, default: f64| {
        node.and_then(|n| n.attr(name)?.parse::<f64>().ok())
            .map_or(default, |v| v / 20.0)
    };
    let size = section.child("w:pgSz");
    let margins = section.child("w:pgMar");
    page.width = points(size, "w:w", page.width);
    page.height = points(size, "w:h", page.height);
    page.top = points(margins, "w:top", page.top);
    page.right = points(margins, "w:right", page.right);
    page.bottom = points(margins, "w:bottom", page.bottom);
    page.left = points(margins, "w:left", page.left);
    page
}

fn docx_numbering(numbering: &Node) -> HashMap<(u32, u8), bool> {
    let mut abstracts: HashMap<&str, Vec<(u8, bool)>> = HashMap::new();
    let Some(root) = numbering.child("w:numbering") else {
        return HashMap::new();
    };
    for node in root.elements().filter(|n| n.name == "w:abstractNum") {
        let levels = node
            .elements()
            .filter(|l| l.name == "w:lvl")
            .filter_map(|level| {
                let index = level.attr("w:ilvl")?.parse().ok()?;
                let format = level.val("w:numFmt").unwrap_or("decimal");
                Some((index, !matches!(format, "bullet" | "none")))
            })
            .collect();
        if let Some(id) = node.attr("w:abstractNumId") {
            abstracts.insert(id, levels);
        }
    }
    let mut ordered = HashMap::new();
    for node in root.elements().filter(|n| n.name == "w:num") {
        let Some(id) = node.attr("w:numId").and_then(|v| v.parse::<u32>().ok()) else {
            continue;
        };
        for &(level, numbered) in node
            .val("w:abstractNumId")
            .and_then(|a| abstracts.get(a))
            .into_iter()
            .flatten()
        {
            ordered.insert((id, level), numbered);
        }
    }
    ordered
}

pub(super) fn lire_docx(path: &Path) -> Result<Contenu, String> {
    let mut package = Package::open(path)?;
    let document = package.xml("word/document.xml")?;
    let body = document
        .find("w:body")
        .ok_or_else(|| format!("No body in {:?}", path))?;

    let mut styles = HashMap::new();
    if let Ok(xml) = package.xml("word/styles.xml")
        && let Some(root) = xml.child("w:styles")
    {
        for node in root.elements().filter(|n| n.name == "w:style") {
            let Some(id) = node.attr("w:styleId") else {
                continue;
            };
            let mut style = docx_paragraph_style(node.child("w:pPr"));
            style.patch = docx_patch(node.child("w:rPr"));
            let parent = node.val("w:basedOn").map(str::to_string);
            styles.insert(id.to_string(), (parent, style));
        }
    }
    let ordered = package
        .xml("word/numbering.xml")
        .map(|n| docx_numbering(&n))
        .unwrap_or_default();
    let mut relations = HashMap::new();
    if let Ok(xml) = package.xml("word/_rels/document.xml.rels")
        && let Some(root) = xml.child("Relationships")
    {
        for node in root.elements() {
            if let (Some(id), Some(target)) = (node.attr("Id"), node.attr("Target")) {
                relations.insert(id.to_string(), target.to_string());
            }
        }
    }

    let mut docx = Docx {
        package,
        styles,
        ordered,
        relations,
        page: docx_page(body),
    };
    let mut blocks = Vec::new();
    docx.body(body, &mut blocks);
    Ok(Contenu {
        blocks,
        page: docx.page,
    })
}

// ── ODT ───────────────────────────────────────────────────────────────────

#[derive(Clone, Default)]
struct OdtStyle {
    parent: Option<String>,
    patch: Patch,
    align: Option<Align>,
}

fn odt_patch(properties: Option<&Node>) -> Patch {
    let Some(node) = properties else {
        return Patch::default();
    };
    let line = |name: &str| node.attr(name).map(|v| v != "none");
    Patch {
        bold: node.attr("fo:font-weight").map(|v| v == "bold"),
        italic: node.attr("fo:font-style").map(|v| v == "italic"),
        underline: line("style:text-underline-style"),
        strike: line("style:text-line-through-style"),
        color: node.attr("fo:color").map(color),
    }
}

struct Odt {
    package: Package,
    styles: HashMap<String, OdtStyle>,
    /// Numbered or not, for each (list style, level)
    ordered: HashMap<(String, u8), bool>,
    page: Page,
    lists: u32,
    /// The last list of each list style, to resume its numbering
    previous: HashMap<String, u32>,
}

impl Odt {
    fn collect_styles(&mut self, node: &Node) {
        for child in node.elements() {
            match child.name.as_str() {
                "style:style" => {
                    let Some(name) = child.attr("style:name") else {
                        continue;
                    };
                    let align = child
                        .child("style:paragraph-properties")
                        .and_then(|p| p.attr("fo:text-align"))
                        .map(|v| match v {
                            "center" => Align::Center,
                            "end" | "right" => Align::Right,
                            "justify" => Align::Justify,
                            _ => Align::Left,
                        });
                    let style = OdtStyle {
                        parent: child.attr("style:parent-style-name").map(str::to_string),
                        patch: odt_patch(child.child("style:text-properties")),
                        align,
                    };
                    self.styles.insert(name.to_string(), style);
                }
                "text:list-style" => {
                    let Some(name) = child.attr("style:name") else {
                        continue;
                    };
                    for level in child.elements() {
                        if let Some(index) = level
                            .attr("text:level")
                            .and_then(|v| v.parse::<u8>().ok())
                            .filter(|l| *l >= 1)
                        {
                            let numbered = level.name == "text:list-level-style-number"
                                && level.attr("style:num-format") != Some("");
                            self.ordered.insert((name.to_string(), index - 1), numbered);
                        }
                    }
                }
                "style:page-layout-properties" => {
                    let value = |name: &str, default: f64| {
                        child.attr(name).and_then(length).unwrap_or(default)
                    };
                    let all = child.attr("fo:margin").and_then(length);
                    self.page = Page {
                        width: value("fo:page-width", self.page.width),
                        height: value("fo:page-height", self.page.height),
                        top: value("fo:margin-top", all.unwrap_or(self.page.top)),
                        right: value("fo:margin-right", all.unwrap_or(self.page.right)),
                        bottom: value("fo:margin-bottom", all.unwrap_or(self.page.bottom)),
                        left: value("fo:margin-left", all.unwrap_or(self.page.left)),
                    };
                }
                _ => self.collect_styles(child),
            }
        }
    }

    fn style(&self, name: Option<&str>) -> (Patch, Option<Align>) {
        let mut patch = Patch::default();
        let mut align = None;
        let mut current = name;
        for _ in 0..10 {
            let Some(style) = current.and_then(|n| self.styles.get(n)) else {
                break;
            };
            patch = patch.inherit(style.patch);
            align = align.or(style.align);
            current = style.parent.as_deref();
        }
        (patch, align)
    }

    fn inlines(
        &mut self,
        node: &Node,
        style: Style,
        out: &mut Vec<Inline>,
        boxes: &mut Vec<Block>,
    ) {
        for child in &node.children {
            let child = match child {
                Xml::Text(text) => {
                    push_text(out, text, style);
                    continue;
                }
                Xml::Element(e) => e,
            };
            match child.name.as_str() {
                "text:span" => {
                    let patch = self.style(child.attr("text:style-name")).0;
                    self.inlines(child, patch.over(style), out, boxes);
                }
                "text:s" => {
                    let count = child
                        .attr("text:c")
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(1);
                    push_text(out, &" ".repeat(count.min(1000)), style);
                }
                "text:tab" => push_text(out, "\t", style),
                "text:line-break" => push_text(out, "\n", style),
                "draw:frame" => {
                    if let Some(content) = child.find("draw:text-box") {
                        self.body(content, boxes);
                        continue;
                    }
                    let size = child
                        .attr("svg:width")
                        .and_then(length)
                        .zip(child.attr("svg:height").and_then(length));
                    let picture = child
                        .child("draw:image")
                        .and_then(|i| i.attr("xlink:href"))
                        .and_then(|href| self.package.bytes(href.trim_start_matches("./")))
                        .and_then(|data| Picture::new(data, size, self.page.text_width()));
                    if let Some(picture) = picture {
                        out.push(Inline::Image(picture));
                    }
                }
                "office:annotation" | "text:note" => {}
                _ => self.inlines(child, style, out, boxes),
            }
        }
    }

    fn paragraph(&mut self, node: &Node, item: Option<Item>, blocks: &mut Vec<Block>) {
        let (patch, align) = self.style(node.attr("text:style-name"));
        let mut inlines = Vec::new();
        let mut boxes = Vec::new();
        self.inlines(node, patch.over(Style::default()), &mut inlines, &mut boxes);
        let para = Para {
            inlines,
            align: align.unwrap_or_default(),
            item,
        };
        if node.name == "text:h" {
            let level = node
                .attr("text:outline-level")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(1);
            let para = Para { item: None, ..para };
            blocks.push(Block::Heading(level.clamp(1, 6), para));
        } else {
            blocks.push(Block::Paragraph(para));
        }
        blocks.append(&mut boxes);
    }

    fn list(&mut self, node: &Node, style: &str, id: u32, level: u8, blocks: &mut Vec<Block>) {
        for entry in node.elements() {
            // Only the first paragraph of an item carries its marker
            let mut marker = entry.name == "text:list-item";
            for child in entry.elements() {
                match child.name.as_str() {
                    "text:p" | "text:h" => {
                        let item = std::mem::take(&mut marker).then(|| Item {
                            list: id,
                            level,
                            ordered: self
                                .ordered
                                .get(&(style.to_string(), level))
                                .copied()
                                .unwrap_or(false),
                        });
                        self.paragraph(child, item, blocks);
                    }
                    "text:list" => {
                        let style = child.attr("text:style-name").unwrap_or(style);
                        self.list(child, style, id, (level + 1).min(8), blocks);
                    }
                    _ => {}
                }
            }
        }
    }

    fn body(&mut self, node: &Node, blocks: &mut Vec<Block>) {
        for child in node.elements() {
            match child.name.as_str() {
                "text:p" | "text:h" => self.paragraph(child, None, blocks),
                "text:list" => {
                    let style = child.attr("text:style-name").unwrap_or_default();
                    let resumed = child.attr("text:continue-numbering") == Some("true");
                    let id = match self.previous.get(style) {
                        Some(&id) if resumed => id,
                        _ => {
                            self.lists += 1;
                            self.lists
                        }
                    };
                    self.previous.insert(style.to_string(), id);
                    self.list(child, style, id, 0, blocks);
                }
                "table:table" => {
                    let mut rows = Vec::new();
                    self.rows(child, &mut rows);
                    if !rows.is_empty() {
                        blocks.push(Block::Table(rows));
                    }
                }
                "text:tracked-changes" | "office:annotation" => {}
                _ => self.body(child, blocks),
            }
        }
    }

    fn rows(&mut self, node: &Node, rows: &mut Vec<Row>) {
        for child in node.elements() {
            match child.name.as_str() {
                "table:table-row" => {
                    let row = child
                        .elements()
                        .filter(|c| {
                            matches!(
                                c.name.as_str(),
                                "table:table-cell" | "table:covered-table-cell"
                            )
                        })
                        .map(|cell| {
                            let mut inside = Vec::new();
                            self.body(cell, &mut inside);
                            aplatir(inside)
                        })
                        .collect();
                    rows.push(row);
                }
                _ => self.rows(child, rows),
            }
        }
    }
}

pub(super) fn lire_odt(path: &Path) -> Result<Contenu, String> {
    let mut package = Package::open(path)?;
    let content = package.xml("content.xml")?;
    let styles = package.xml("styles.xml").ok();
    let mut odt = Odt {
        package,
        styles: HashMap::new(),
        ordered: HashMap::new(),
        page: Page::default(),
        lists: 0,
        previous: HashMap::new(),
    };
    if let Some(styles) = &styles {
        odt.collect_styles(styles);
    }
    odt.collect_styles(&content);
    let body = content
        .find("office:text")
        .ok_or_else(|| format!("No text in {:?}", path))?;
    let mut blocks = Vec::new();
    odt.body(body, &mut blocks);
    Ok(Contenu {
        blocks,
        page: odt.page,
    })
}

#[cfg(test)]
mod tests {
    use super::read_capped;

    #[test]
    fn a_part_over_the_limit_is_refused() {
        assert_eq!(read_capped(&b"abcd"[..], 4), Some(b"abcd".to_vec()));
        assert_eq!(read_capped(&b"abcde"[..], 4), None);
    }
}
