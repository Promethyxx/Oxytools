use crate::modules::binaries;
use crate::utils::{CANCELLED, release_pid};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

/// Common level of streaming services, in LUFS.
pub const STREAMING: i32 = -16;
/// EBU R128 level of broadcasting, in LUFS.
pub const BROADCAST: i32 = -23;

pub fn target(broadcast: bool) -> i32 {
    if broadcast { BROADCAST } else { STREAMING }
}

fn loudnorm(target: i32) -> String {
    format!("loudnorm=I={target}:TP=-1.5:LRA=11")
}

/// Loudness of one audio stream, as measured by the first `loudnorm` pass.
#[derive(Clone, Debug, PartialEq)]
pub struct Loudness {
    pub index: u32,
    integrated: f64,
    true_peak: f64,
    range: f64,
    threshold: f64,
    offset: f64,
}

/// Filters bringing a stream to the target. Without a measure, `loudnorm` works
/// in one pass. It outputs 192 kHz, hence the resampling to the source rate.
pub fn filters(target: i32, measured: Option<&Loudness>, sample_rate: &str) -> Vec<String> {
    let base = loudnorm(target);
    let loudnorm = measured.map_or_else(
        || base.clone(),
        |m| {
            format!(
                "{base}:measured_I={}:measured_TP={}:measured_LRA={}:measured_thresh={}:offset={}:linear=true",
                m.integrated, m.true_peak, m.range, m.threshold, m.offset
            )
        },
    );
    let rate = if sample_rate.is_empty() {
        "48000"
    } else {
        sample_rate
    };
    vec![loudnorm, format!("aresample={rate}")]
}

/// Reads the report ending the log. A silent stream has no usable measure.
fn parse(index: u32, log: &str) -> Option<Loudness> {
    let report = log.get(log.rfind('{')?..=log.rfind('}')?)?;
    let json: serde_json::Value = serde_json::from_str(report).ok()?;
    let number = |key: &str| {
        json[key]
            .as_str()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
    };
    Some(Loudness {
        index,
        integrated: number("input_i")?,
        true_peak: number("input_tp")?,
        range: number("input_lra")?,
        threshold: number("input_thresh")?,
        offset: number("target_offset")?,
    })
}

/// First pass over the given streams; Cancel stops it like any conversion.
pub fn measure(
    input: &Path,
    streams: &[u32],
    target: i32,
    active_pids: &Arc<Mutex<Vec<u32>>>,
) -> Result<Vec<Loudness>, String> {
    let mut measured = Vec::new();
    for &index in streams {
        let child = binaries::silent_cmd(binaries::get_ffmpeg())
            .args(["-nostdin", "-hide_banner", "-nostats", "-i"])
            .arg(input)
            .args(["-map", &format!("0:{index}")])
            .args(["-af", &format!("{}:print_format=json", loudnorm(target))])
            .args(["-f", "null", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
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
        let log = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            let last = log.lines().last().unwrap_or_default();
            return Err(format!("loudness measure failed: {last}"));
        }
        measured.extend(parse(index, &log));
    }
    Ok(measured)
}

#[cfg(test)]
#[path = "loudness_tests.rs"]
mod tests;
