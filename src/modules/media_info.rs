use std::fmt::Write as _;
use std::io::Read;
use std::path::{Path, PathBuf};

/// What the properties of a file are read with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    #[cfg(feature = "full")]
    Media,
    Image,
    Document,
}

/// Properties of one file, in display order.
#[derive(Debug)]
pub struct Report {
    pub file: PathBuf,
    pub rows: Vec<(String, String)>,
}

/// Longest text read from a file or from a part of an office document.
const TEXT_LIMIT: u64 = 20 * 1024 * 1024;

type Rows = Vec<(String, String)>;

fn push(rows: &mut Rows, name: impl Into<String>, value: impl Into<String>) {
    let value = value.into();
    let value = value.trim();
    if !value.is_empty() {
        rows.push((name.into(), value.chars().take(300).collect()));
    }
}

pub fn read(file: &Path, kind: Kind) -> Report {
    let mut rows = Rows::new();
    match std::fs::metadata(file) {
        Ok(meta) => {
            push(&mut rows, "Size", size(meta.len()));
            if let Some(date) = meta
                .modified()
                .ok()
                .and_then(|t| jiff::ZonedDateTime::try_from(t).ok())
            {
                push(&mut rows, "Modified", date.strftime("%F %R").to_string());
            }
            match kind {
                #[cfg(feature = "full")]
                Kind::Media => media(file, &mut rows),
                Kind::Image => image_rows(file, &mut rows),
                Kind::Document => document(file, &mut rows),
            }
        }
        Err(e) => push(&mut rows, "Error", e.to_string()),
    }
    Report {
        file: file.to_path_buf(),
        rows,
    }
}

pub(crate) fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1000.0;
    let mut unit = 0;
    while value >= 1000.0 && unit + 1 < UNITS.len() {
        value /= 1000.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(feature = "full")]
fn media(file: &Path, rows: &mut Rows) {
    use crate::modules::binaries;
    let out = binaries::silent_cmd(binaries::get_ffprobe())
        .stdin(std::process::Stdio::null())
        .args(["-v", "error", "-print_format", "json"])
        .args(["-show_format", "-show_streams"])
        .arg(file)
        .output();
    match out {
        Ok(out) if out.status.success() => {
            match serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                Ok(json) => probe_rows(&json, rows),
                Err(e) => push(rows, "Error", e.to_string()),
            }
        }
        Ok(out) => push(rows, "Error", String::from_utf8_lossy(&out.stderr)),
        Err(e) => push(rows, "Error", e.to_string()),
    }
}

#[cfg(feature = "full")]
fn probe_rows(json: &serde_json::Value, rows: &mut Rows) {
    use std::collections::HashMap;
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let number = |v: &serde_json::Value| v.as_str().and_then(|s| s.parse::<f64>().ok());
    let format = &json["format"];
    push(rows, "Container", text(&format["format_long_name"]));
    if let Some(seconds) = number(&format["duration"]) {
        let s = seconds.round() as u64;
        push(
            rows,
            "Duration",
            format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60),
        );
    }
    if let Some(rate) = number(&format["bit_rate"]) {
        push(rows, "Bit rate", format!("{:.0} kb/s", rate / 1000.0));
    }
    for tag in ["title", "artist", "album", "date", "genre", "track"] {
        let value = format["tags"]
            .as_object()
            .and_then(|tags| tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(tag)))
            .map(|(_, v)| text(v))
            .unwrap_or_default();
        let mut name = tag.to_string();
        name[..1].make_ascii_uppercase();
        push(rows, name, value);
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for stream in json["streams"].as_array().into_iter().flatten() {
        let kind = if stream["disposition"]["attached_pic"] == 1 {
            "Cover"
        } else {
            match stream["codec_type"].as_str() {
                Some("video") => "Video",
                Some("audio") => "Audio",
                Some("subtitle") => "Subtitle",
                Some("attachment") => "Attachment",
                _ => "Data",
            }
        };
        let count = counts.entry(kind).or_default();
        *count += 1;
        let mut parts = vec![text(&stream["codec_name"])];
        if let (Some(w), Some(h)) = (stream["width"].as_u64(), stream["height"].as_u64()) {
            parts.push(format!("{w}x{h}"));
        }
        if kind == "Video" {
            let rate = text(&stream["avg_frame_rate"]);
            if let Some((n, d)) = rate.split_once('/')
                && let (Ok(n), Ok(d)) = (n.parse::<f64>(), d.parse::<f64>())
                && n > 0.0
                && d > 0.0
            {
                parts.push(format!("{} fps", (n / d * 1000.0).round() / 1000.0));
            }
            parts.push(text(&stream["pix_fmt"]));
        }
        if kind == "Audio" {
            if let Some(rate) = number(&stream["sample_rate"]) {
                parts.push(format!("{rate:.0} Hz"));
            }
            parts.push(text(&stream["channel_layout"]));
        }
        if let Some(rate) = number(&stream["bit_rate"]) {
            parts.push(format!("{:.0} kb/s", rate / 1000.0));
        }
        parts.push(text(&stream["tags"]["language"]));
        parts.push(text(&stream["tags"]["title"]));
        parts.retain(|p| !p.is_empty());
        push(rows, format!("{kind} {count}"), parts.join(", "));
    }
}

fn extension(file: &Path) -> String {
    file.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn image_rows(file: &Path, rows: &mut Rows) {
    use image::ImageDecoder;
    let ext = extension(file);
    push(rows, "Format", ext.to_ascii_uppercase());
    let dimensions = match ext.as_str() {
        "jxl" => jxl_oxide::JxlImage::builder()
            .open(file)
            .ok()
            .map(|i| (i.width(), i.height())),
        "psd" => std::fs::read(file)
            .ok()
            .and_then(|b| psd::Psd::from_bytes(&b).ok())
            .map(|i| (i.width(), i.height())),
        "svg" => std::fs::read(file)
            .ok()
            .and_then(|b| {
                resvg::usvg::Tree::from_data(&b, &Default::default(), &Default::default()).ok()
            })
            .map(|t| (t.size().width() as u32, t.size().height() as u32)),
        _ => image::ImageReader::open(file)
            .ok()
            .and_then(|r| r.with_guessed_format().ok())
            .and_then(|r| r.into_decoder().ok())
            .map(|d| {
                push(rows, "Colour", format!("{:?}", d.original_color_type()));
                d.dimensions()
            }),
    };
    if let Some((width, height)) = dimensions {
        push(rows, "Dimensions", format!("{width}x{height}"));
    }
    for line in crate::modules::pic::lire_exif(file) {
        if let Some((name, value)) = line.split_once(": ") {
            push(rows, name, value);
        }
    }
}

fn document(file: &Path, rows: &mut Rows) {
    let ext = extension(file);
    push(rows, "Format", ext.to_ascii_uppercase());
    let result = match ext.as_str() {
        "pdf" => pdf(file, rows),
        "docx" | "pptx" | "xlsx" | "odt" | "ods" | "odp" | "epub" => package(file, rows),
        "txt" | "md" | "html" | "htm" | "csv" | "log" | "yaml" | "yml" | "json" | "xml" | "tex"
        | "typ" | "rtf" => plain_text(file, rows),
        _ => Ok(()),
    };
    if let Err(e) = result {
        push(rows, "Error", e);
    }
}

fn pdf(file: &Path, rows: &mut Rows) -> Result<(), String> {
    let doc = lopdf::Document::load(file).map_err(|e| e.to_string())?;
    push(rows, "PDF version", doc.version.clone());
    push(
        rows,
        "Encrypted",
        if doc.is_encrypted() { "yes" } else { "no" },
    );
    let pages = doc.get_pages();
    push(rows, "Pages", pages.len().to_string());
    if let Some(&first) = pages.values().next()
        && let Some((width, height)) = page_size(&doc, first)
    {
        // PDF units are points, 72 to the inch.
        let mm = |points: f32| (points * 25.4 / 72.0).round();
        push(
            rows,
            "Page size",
            format!("{}x{} mm", mm(width), mm(height)),
        );
    }
    let info = doc
        .trailer
        .get(b"Info")
        .and_then(|o| doc.dereference(o))
        .and_then(|(_, o)| o.as_dict());
    if let Ok(info) = info {
        for key in ["Title", "Author", "Subject", "Creator", "Producer"] {
            if let Ok(value) = info.get(key.as_bytes())
                && let Ok(text) = lopdf::decode_text_string(value)
            {
                push(rows, key, text);
            }
        }
    }
    Ok(())
}

/// The media box can be inherited from a parent of the page.
fn page_size(doc: &lopdf::Document, page: lopdf::ObjectId) -> Option<(f32, f32)> {
    let mut node = doc.get_dictionary(page).ok()?;
    for _ in 0..32 {
        if let Ok(value) = node.get(b"MediaBox") {
            let (_, value) = doc.dereference(value).ok()?;
            let corners: Vec<f32> = value
                .as_array()
                .ok()?
                .iter()
                .filter_map(|v| v.as_float().ok())
                .collect();
            let &[x0, y0, x1, y1] = corners.as_slice() else {
                return None;
            };
            return Some(((x1 - x0).abs(), (y1 - y0).abs()));
        }
        let parent = node.get(b"Parent").and_then(|o| o.as_reference()).ok()?;
        node = doc.get_dictionary(parent).ok()?;
    }
    None
}

/// Office and EPUB files are ZIP packages holding their properties in XML.
fn package(file: &Path, rows: &mut Rows) -> Result<(), String> {
    let source = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(source).map_err(|e| e.to_string())?;
    let mut xml = String::new();
    let names: Vec<String> = archive
        .file_names()
        .filter_map(Result::ok)
        .filter(|n| {
            matches!(&**n, "docProps/core.xml" | "docProps/app.xml" | "meta.xml")
                || n.ends_with(".opf")
        })
        .map(|n| n.into_owned())
        .collect();
    for name in names {
        let part = archive.by_name(&name).map_err(|e| e.to_string())?;
        part.take(TEXT_LIMIT)
            .read_to_string(&mut xml)
            .map_err(|e| e.to_string())?;
    }
    for (name, tags) in [
        ("Title", &["dc:title"][..]),
        ("Author", &["dc:creator", "meta:initial-creator"]),
        ("Created", &["dcterms:created", "meta:creation-date"]),
        ("Language", &["dc:language"]),
        ("Pages", &["Pages"]),
        ("Words", &["Words"]),
        ("Slides", &["Slides"]),
        ("Application", &["Application", "meta:generator"]),
    ] {
        if let Some(value) = tags.iter().find_map(|tag| element(&xml, tag)) {
            push(rows, name, value);
        }
    }
    // OpenDocument keeps its counts in the attributes of one element.
    for (name, attribute) in [("Pages", "meta:page-count"), ("Words", "meta:word-count")] {
        if let Some((_, rest)) = xml.split_once(&format!("{attribute}=\""))
            && let Some((value, _)) = rest.split_once('"')
        {
            push(rows, name, value);
        }
    }
    Ok(())
}

/// Text of the first `<tag>` element.
fn element(xml: &str, tag: &str) -> Option<String> {
    let mut rest = xml;
    loop {
        let (_, after) = rest.split_once(&format!("<{tag}"))?;
        rest = after;
        // `<Pages` must not match `<PagesPerSheet`.
        if !after.starts_with(['>', ' ']) {
            continue;
        }
        let (_, content) = after.split_once('>')?;
        let (value, _) = content.split_once('<')?;
        return quick_xml::escape::unescape(value)
            .ok()
            .map(|v| v.into_owned())
            .filter(|v| !v.trim().is_empty());
    }
}

fn plain_text(file: &Path, rows: &mut Rows) -> Result<(), String> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(TEXT_LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > TEXT_LIMIT {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&bytes);
    let utf8 = std::str::from_utf8(&bytes).is_ok();
    push(rows, "Encoding", if utf8 { "UTF-8" } else { "not UTF-8" });
    push(rows, "Lines", text.lines().count().to_string());
    push(rows, "Words", text.split_whitespace().count().to_string());
    push(rows, "Characters", text.chars().count().to_string());
    Ok(())
}

/// One line per file and one column per property, separated by semicolons.
pub fn csv(reports: &[Report]) -> String {
    let mut columns: Vec<&str> = Vec::new();
    for (name, _) in reports.iter().flat_map(|r| &r.rows) {
        if !columns.contains(&name.as_str()) {
            columns.push(name);
        }
    }
    let cell = |value: &str| {
        // A spreadsheet must not run what a file carries in its metadata.
        let formula = value.starts_with(['=', '+', '@', '\t', '\r'])
            || (value.starts_with('-') && value.parse::<f64>().is_err());
        let guard = if formula { "'" } else { "" };
        format!("\"{guard}{}\"", value.replace('"', "\"\""))
    };
    // The byte order mark makes Excel read the file as UTF-8.
    let mut out = String::from("\u{feff}\"File\"");
    for column in &columns {
        let _ = write!(out, ";{}", cell(column));
    }
    out.push_str("\r\n");
    for report in reports {
        out.push_str(&cell(&report.file.to_string_lossy()));
        for column in &columns {
            let value = report
                .rows
                .iter()
                .find(|(name, _)| name == column)
                .map_or("", |(_, value)| value);
            let _ = write!(out, ";{}", cell(value));
        }
        out.push_str("\r\n");
    }
    out
}

#[cfg(test)]
#[path = "media_info_tests.rs"]
mod tests;
