use crate::modules::binaries;
use crate::utils::{CANCELLED, get_duration_secs, release_pid};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

/// Fingerprint of the original samples, kept by FLAC in its first metadata block.
struct Fingerprint {
    codec: &'static str,
    md5: String,
}

fn fingerprint(input: &Path) -> Option<Fingerprint> {
    let mut header = [0u8; 42];
    std::fs::File::open(input)
        .and_then(|mut f| f.read_exact(&mut header))
        .ok()?;
    // `fLaC`, then the block header of STREAMINFO, always first.
    if !header.starts_with(b"fLaC") || header[4] & 0x7F != 0 {
        return None;
    }
    let bits = ((header[20] & 1) << 4 | header[21] >> 4) + 1;
    let codec = match bits {
        16 => "pcm_s16le",
        24 => "pcm_s24le",
        _ => return None,
    };
    let md5: String = header[26..].iter().map(|b| format!("{b:02x}")).collect();
    // Zeros mean that the encoder did not compute it.
    md5.bytes()
        .any(|c| c != b'0')
        .then_some(Fingerprint { codec, md5 })
}

/// An Ogg stream announces its duration from its last page, so a cut file looks
/// complete: only the end-of-stream flag of that page tells.
fn ogg_is_cut(input: &Path) -> bool {
    let tail = || -> std::io::Result<Vec<u8>> {
        let mut file = std::fs::File::open(input)?;
        let mut magic = [0u8; 4];
        file.read_exact(&mut magic)?;
        if &magic != b"OggS" {
            return Ok(Vec::new());
        }
        let length = file.metadata()?.len();
        // A page holds at most 65 307 bytes.
        file.seek(SeekFrom::Start(length.saturating_sub(70_000)))?;
        let mut tail = Vec::new();
        file.read_to_end(&mut tail)?;
        Ok(tail)
    };
    let Ok(tail) = tail() else {
        return false;
    };
    !tail.is_empty()
        && tail
            .windows(6)
            .rev()
            .find(|w| w.starts_with(b"OggS\0"))
            .is_none_or(|page| page[5] & 0x04 == 0)
}

/// Decodes every audio track, and the video when `video` is set, from start to end without
/// writing anything. The file is damaged when the decoder reports an error, it stops before the announced end,
/// or the samples of a FLAC file differ from its fingerprint.
pub fn check(
    input: &Path,
    video: bool,
    active_pids: &Arc<Mutex<Vec<u32>>>,
) -> Result<(), String> {
    let expected = fingerprint(input).filter(|_| !video);
    let mut command = binaries::silent_cmd(binaries::get_ffmpeg());
    command
        .args([
            "-nostdin",
            "-hide_banner",
            "-nostats",
            "-v",
            "level+warning",
        ])
        .args(["-progress", "pipe:1"])
        .args(["-err_detect", "crccheck+bitstream+buffer", "-i"])
        .arg(input);
    match &expected {
        Some(f) => command.args(["-map", "0:a:0", "-c:a", f.codec, "-f", "md5", "pipe:1"]),
        None if video => command.args(["-map", "0:V", "-map", "0:a?", "-f", "null", "-"]),
        None => command.args(["-map", "0:a", "-f", "null", "-"]),
    };
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to start ffmpeg: {e}"))?;
    let pid = child.id();
    active_pids
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(pid);
    let output = child.wait_with_output();
    if release_pid(pid, active_pids) {
        return Err(CANCELLED.into());
    }
    let output = output.map_err(|e| format!("wait error: {e}"))?;
    let progress = String::from_utf8_lossy(&output.stdout);
    verdict(
        output.status.success(),
        &String::from_utf8_lossy(&output.stderr),
        &progress,
        get_duration_secs(input),
    )?;
    if ogg_is_cut(input) {
        return Err("truncated: the end of the Ogg stream is missing".into());
    }
    match expected {
        Some(f) if !progress.contains(&format!("MD5={}", f.md5)) => {
            Err("the decoded audio does not match the FLAC fingerprint".into())
        }
        _ => Ok(()),
    }
}

fn verdict(success: bool, log: &str, progress: &str, announced: Option<f64>) -> Result<(), String> {
    let errors: Vec<&str> = log
        .lines()
        .filter(|l| l.contains("[error]") || l.contains("[fatal]") || l.contains("[panic]"))
        .collect();
    if let Some(first) = errors.first() {
        return Err(format!("{} decoding error(s): {first}", errors.len()));
    }
    if !success {
        return Err(log.lines().last().unwrap_or("ffmpeg failed").to_string());
    }
    // A duration guessed from the bit rate says nothing about missing data.
    if log.contains("Estimating duration from bitrate") {
        return Ok(());
    }
    let decoded = progress
        .lines()
        .rev()
        .find_map(|l| l.strip_prefix("out_time_us=")?.parse::<f64>().ok())
        .map(|us| us / 1_000_000.0);
    match (announced, decoded) {
        (Some(announced), Some(decoded)) if announced - decoded > (announced * 0.01).max(1.0) => {
            Err(format!(
                "truncated: {decoded:.1} s decoded out of {announced:.1} s"
            ))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
#[path = "integrity_tests.rs"]
mod tests;
