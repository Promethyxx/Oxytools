use crate::modules::binaries;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::LazyLock;

pub const FORMATS: [&str; 3] = ["ass", "srt", "vtt"];

/// `HH:MM:SS,mmm` (SRT), `MM:SS.mmm` (VTT) or `H:MM:SS.cc` (ASS).
static RE_TIME: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?:(\d+):)?(\d{1,2}):(\d{2})([,.])(\d{2,3})").expect("valid time regex")
});

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Subtitle files are often not UTF-8: UTF-16 is recognised by its mark, and
/// anything else is read as Windows-1252.
fn decode(bytes: &[u8]) -> String {
    let utf16 = |data: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|c| unit(*c)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        _ => {
            let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
            std::str::from_utf8(bytes).map_or_else(
                |_| bytes.iter().map(|&b| windows_1252(b)).collect(),
                String::from,
            )
        }
    }
}

fn windows_1252(byte: u8) -> char {
    const HIGH: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";
    match byte {
        0x80..=0x9F => HIGH
            .chars()
            .nth(usize::from(byte - 0x80))
            .unwrap_or(char::REPLACEMENT_CHARACTER),
        _ => char::from(byte),
    }
}

/// Moves one timestamp, keeping the way it was written. Times stop at zero.
fn shift_time(time: &regex::Captures, offset_ms: i64) -> String {
    let number = |i: usize| {
        time.get(i)
            .and_then(|m| m.as_str().parse::<i64>().ok())
            .unwrap_or_default()
    };
    let digits = time.get(5).map_or(3, |m| m.as_str().len());
    let scale = if digits == 2 { 10 } else { 1 };
    let ms = ((number(1) * 3600 + number(2) * 60 + number(3)) * 1000 + number(5) * scale)
        .saturating_add(offset_ms)
        .max(0);
    let (hours, minutes, seconds) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
    let hours = match time.get(1) {
        Some(written) => format!("{hours:0width$}:", width = written.len()),
        None if hours > 0 => format!("{hours:02}:"),
        None => String::new(),
    };
    format!(
        "{hours}{minutes:02}:{seconds:02}{}{:0digits$}",
        &time[4],
        ms % 1000 / scale
    )
}

/// Shifts the timing lines only: the text of the cues is never touched.
fn shift(text: &str, ext: &str, offset_ms: i64) -> String {
    let replace = |part: &str, count: usize| {
        RE_TIME
            .replacen(part, count, |time: &regex::Captures| {
                shift_time(time, offset_ms)
            })
            .into_owned()
    };
    text.split_inclusive('\n')
        .map(|line| {
            if matches!(ext, "ass" | "ssa") {
                if !line.starts_with("Dialogue:") && !line.starts_with("Comment:") {
                    return line.to_string();
                }
                // Start and end are the second and third fields; the text comes last.
                let mut fields: Vec<String> = line.splitn(4, ',').map(String::from).collect();
                for field in fields.iter_mut().skip(1).take(2) {
                    *field = replace(field, 1);
                }
                fields.join(",")
            } else if line.contains("-->") && RE_TIME.is_match(line) {
                replace(line, 2)
            } else {
                line.to_string()
            }
        })
        .collect()
}

/// A running format conversion and the temporary file it reads.
pub struct Conversion {
    pub child: Child,
    pub temporary: PathBuf,
}

/// Shifts `input` by `offset_ms` and writes it as UTF-8 in the format of `output`.
/// The same format is written at once; another one is left to ffmpeg.
pub fn convert(input: &Path, output: &Path, offset_ms: i64) -> Result<Option<Conversion>, String> {
    let (from, to) = (extension(input), extension(output));
    if !FORMATS.contains(&from.as_str()) && from != "ssa" {
        return Err(format!("not a SRT, ASS or VTT subtitle file: {input:?}"));
    }
    let bytes = std::fs::read(input).map_err(|e| format!("cannot read {input:?}: {e}"))?;
    let text = shift(&decode(&bytes), &from, offset_ms);
    if from == to {
        std::fs::write(output, text).map_err(|e| format!("cannot write {output:?}: {e}"))?;
        return Ok(None);
    }
    let name = output.file_name().unwrap_or_default().to_string_lossy();
    let temporary =
        crate::utils::temp_dir().join(format!("oxytools_{}_{name}.{from}", std::process::id()));
    std::fs::write(&temporary, text).map_err(|e| format!("cannot write {temporary:?}: {e}"))?;
    let child = binaries::silent_cmd(binaries::get_ffmpeg())
        .args(["-nostdin", "-i"])
        .arg(&temporary)
        .arg("-y")
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to start ffmpeg: {e}"))?;
    Ok(Some(Conversion { child, temporary }))
}

#[cfg(test)]
#[path = "subtitle_tests.rs"]
mod tests;
