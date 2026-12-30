use crate::modules::binaries;
use crate::modules::loudness::{self, Loudness};
use crate::utils::{MediaStream, OPUS_LAYOUTS, probe_streams};
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

/// Loudness change, in percent of the source: 100 leaves it untouched.
#[derive(Clone, Copy)]
pub struct Volume {
    pub percent: u32,
    /// Holds the peaks back when the sound is amplified.
    pub limiter: bool,
    /// Brings the loudness to a common target instead of applying `percent`.
    pub normalize: Option<i32>,
}

impl Volume {
    pub const UNCHANGED: Volume = Volume {
        percent: 100,
        limiter: false,
        normalize: None,
    };

    /// Audio filters applying this volume; `sample_fmt` keeps the limiter from
    /// widening the samples of lossless codecs.
    fn filters(
        self,
        sample_fmt: &str,
        measured: Option<&Loudness>,
        sample_rate: &str,
    ) -> Vec<String> {
        if let Some(target) = self.normalize {
            let mut filters = loudness::filters(target, measured, sample_rate);
            if !sample_fmt.is_empty() {
                filters.push(format!("aformat=sample_fmts={sample_fmt}"));
            }
            return filters;
        }
        if self.percent == 100 {
            return Vec::new();
        }
        let mut filters = vec![format!("volume={}", f64::from(self.percent) / 100.0)];
        if self.limiter && self.percent > 100 {
            filters.push("alimiter=limit=0.98:level=false".into());
            if !sample_fmt.is_empty() {
                filters.push(format!("aformat=sample_fmts={sample_fmt}"));
            }
        }
        filters
    }
}

/// Conversion & Compression
/// qualite: VBR 0 (best quality) to 9 (smallest), mapped according to the output codec
pub fn convertir(
    input: &Path,
    output: &Path,
    qualite: u32,
    volume: Volume,
) -> std::io::Result<std::process::Child> {
    convertir_mesure(input, output, qualite, volume, &[])
}

/// `convertir` with the measures of a first loudness pass.
pub fn convertir_mesure(
    input: &Path,
    output: &Path,
    qualite: u32,
    volume: Volume,
    measured: &[Loudness],
) -> std::io::Result<std::process::Child> {
    let ffmpeg = binaries::get_ffmpeg();
    crate::log_info(&format!(
        "audio::convertir | ffmpeg={:?} | quality={} || {:?} -> {:?}",
        ffmpeg, qualite, input, output
    ));
    let ext = output
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let streams = probe_streams(input);
    let pictures: Vec<&MediaStream> = streams.iter().filter(|s| s.attached_pic).collect();
    // The Ogg muxer takes no picture stream: the cover travels as a tag, fed on stdin.
    let tag = match pictures.first() {
        Some(picture) if matches!(ext.as_str(), "ogg" | "opus") => cover_tag(input, picture),
        _ => None,
    };

    let mut cmd = binaries::silent_cmd(binaries::get_ffmpeg());
    cmd.arg("-i").arg(input);
    if tag.is_some() {
        cmd.args(["-f", "ffmetadata", "-i", "pipe:0"]);
    }
    if matches!(
        ext.as_str(),
        "mp3" | "ogg" | "opus" | "aac" | "m4a" | "flac" | "wav"
    ) {
        cmd.args(["-map", "0:a:0"]);
    }
    if matches!(ext.as_str(), "mp3" | "m4a" | "flac") && !pictures.is_empty() {
        for picture in &pictures {
            cmd.args(["-map", &format!("0:{}", picture.index)]);
        }
        cmd.args(["-c:v", "copy", "-disposition:v", "attached_pic"]);
    }
    if tag.is_some() {
        cmd.args(["-map_metadata", "0"]);
        cmd.args(["-map_metadata:s:a:0", "0:s:a:0"]);
        cmd.args(["-map_metadata:s:a:0", "1:g"]);
    }
    match ext.as_str() {
        "mp3" => {
            cmd.args(["-codec:a", "libmp3lame", "-q:a", &qualite.to_string()]);
        }
        "ogg" => {
            let q = (9u32.saturating_sub(qualite) + 1).min(10);
            cmd.args(["-codec:a", "libvorbis", "-q:a", &q.to_string()]);
        }
        "opus" => {
            let bitrate = 128u32.saturating_sub(qualite * 10).max(32);
            cmd.args(["-codec:a", "libopus", "-b:a", &format!("{}k", bitrate)]);
        }
        "aac" | "m4a" => {
            let bitrate = 256u32.saturating_sub(qualite * 24).max(64);
            // .aac is a raw ADTS stream, .m4a an MP4 container.
            let muxer = if ext == "aac" { "adts" } else { "mp4" };
            cmd.args([
                "-codec:a",
                "aac",
                "-b:a",
                &format!("{}k", bitrate),
                "-f",
                muxer,
            ]);
        }
        "flac" => {
            cmd.args([
                "-codec:a",
                "flac",
                "-compression_level",
                &qualite.to_string(),
            ]);
        }
        "wav" => {
            cmd.args(["-codec:a", pcm_codec(&streams)]);
        }
        _ => {
            let bitrate = 320u32.saturating_sub(qualite * 28).max(64);
            cmd.args(["-b:a", &format!("{}k", bitrate)]);
        }
    }
    let sample_fmt = streams
        .iter()
        .find(|s| s.kind == "audio" && ext == "flac")
        .map_or("", |s| s.sample_fmt.as_str());
    let track = streams.iter().find(|s| s.kind == "audio");
    let mut filters = volume.filters(
        sample_fmt,
        track.and_then(|t| measured.iter().find(|m| m.index == t.index)),
        track.map_or("", |t| t.sample_rate.as_str()),
    );
    if ext == "opus" {
        filters.push(OPUS_LAYOUTS.into());
    }
    if !filters.is_empty() {
        cmd.args(["-filter:a", &filters.join(",")]);
    }
    lancer(cmd, output, tag)
}

/// Changes the volume of every audio track, keeping the container and the codecs;
/// video, subtitles and attachments are copied as they are.
pub fn regler_volume(
    input: &Path,
    output: &Path,
    volume: Volume,
) -> Result<std::process::Child, String> {
    regler_volume_mesure(input, output, volume, &[])
}

/// `regler_volume` with the measures of a first loudness pass.
pub fn regler_volume_mesure(
    input: &Path,
    output: &Path,
    volume: Volume,
    measured: &[Loudness],
) -> Result<std::process::Child, String> {
    if volume.percent == 100 && volume.normalize.is_none() {
        return Err("the volume is at 100 %: there is nothing to change".into());
    }
    let ext = output
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let streams = probe_streams(input);
    let tracks: Vec<&MediaStream> = streams.iter().filter(|s| s.kind == "audio").collect();
    if tracks.is_empty() {
        return Err("no audio track found".into());
    }
    let pictures: Vec<&MediaStream> = streams.iter().filter(|s| s.attached_pic).collect();
    let ogg = matches!(ext.as_str(), "ogg" | "opus");
    let tag = match pictures.first() {
        Some(picture) if ogg => cover_tag(input, picture),
        _ => None,
    };

    let mut cmd = binaries::silent_cmd(binaries::get_ffmpeg());
    cmd.arg("-i").arg(input);
    if tag.is_some() {
        cmd.args(["-f", "ffmetadata", "-i", "pipe:0"]);
    }
    cmd.args(["-map", if ogg { "0:a" } else { "0" }, "-dn", "-c", "copy"]);
    if matches!(ext.as_str(), "mp3" | "m4a" | "flac") && !pictures.is_empty() {
        cmd.args(["-disposition:v", "attached_pic"]);
    }
    if tag.is_some() {
        cmd.args(["-map_metadata", "0"]);
        cmd.args(["-map_metadata:s:a:0", "0:s:a:0"]);
        cmd.args(["-map_metadata:s:a:0", "1:g"]);
    }
    for (i, track) in tracks.iter().enumerate() {
        let matroska = matches!(ext.as_str(), "mkv" | "mka");
        let encoder = match track.codec.as_str() {
            "mp3" => "libmp3lame",
            "opus" => "libopus",
            "vorbis" => "libvorbis",
            "aac" | "mp2" | "flac" | "alac" | "ac3" | "eac3" | "wmav2" => &track.codec,
            pcm if pcm.starts_with("pcm_") => pcm,
            _ if matroska => "flac",
            other => return Err(format!("the {other} codec cannot be written back")),
        };
        cmd.arg(format!("-c:a:{i}")).arg(encoder);
        let lossless = matches!(encoder, "flac" | "alac") || encoder.starts_with("pcm_");
        if !lossless {
            if track.bit_rate > 0 {
                cmd.arg(format!("-b:a:{i}")).arg(track.bit_rate.to_string());
            } else if encoder == "libvorbis" {
                cmd.arg(format!("-q:a:{i}")).arg("6");
            } else if encoder == "libopus" {
                cmd.arg(format!("-b:a:{i}"))
                    .arg(format!("{}k", 64 * track.channels.max(2)));
            }
        }
        let sample_fmt = if lossless { &track.sample_fmt } else { "" };
        let mut filters = volume.filters(
            sample_fmt,
            measured.iter().find(|m| m.index == track.index),
            &track.sample_rate,
        );
        if encoder == "libopus" {
            filters.push(OPUS_LAYOUTS.into());
        }
        cmd.arg(format!("-filter:a:{i}")).arg(filters.join(","));
    }
    if ext == "aac" {
        cmd.args(["-f", "adts"]);
    }
    lancer(cmd, output, tag).map_err(|e| format!("failed to start ffmpeg: {e}"))
}

/// Starts ffmpeg, feeding it the cover tag on stdin when there is one.
fn lancer(
    mut cmd: std::process::Command,
    output: &Path,
    tag: Option<String>,
) -> std::io::Result<std::process::Child> {
    cmd.arg("-y").arg(output);
    cmd.stdin(if tag.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::null())
    .stderr(Stdio::piped());
    let mut child = cmd.spawn();
    match &mut child {
        Ok(child) => {
            if let (Some(tag), Some(mut stdin)) = (tag, child.stdin.take()) {
                std::thread::spawn(move || {
                    if let Err(e) = stdin.write_all(tag.as_bytes()) {
                        crate::log_warn(&format!("audio: cover not sent: {}", e));
                    }
                });
            }
        }
        Err(e) => crate::log_error(&format!("audio: failed to start ffmpeg: {}", e)),
    }
    child
}

/// WAV keeps the bit depth of the source instead of ffmpeg's 16 bit default.
fn pcm_codec(streams: &[MediaStream]) -> &'static str {
    let Some(audio) = streams.iter().find(|s| s.kind == "audio") else {
        return "pcm_s16le";
    };
    if audio.codec.starts_with("pcm_f64") {
        "pcm_f64le"
    } else if audio.codec.starts_with("pcm_f") {
        "pcm_f32le"
    } else if audio.codec.starts_with("pcm_s24") {
        "pcm_s24le"
    } else if audio.sample_fmt.starts_with("s32") {
        if audio.bits_per_raw_sample == 24 {
            "pcm_s24le"
        } else {
            "pcm_s32le"
        }
    } else {
        "pcm_s16le"
    }
}

/// ffmetadata document holding the cover as a METADATA_BLOCK_PICTURE tag.
fn cover_tag(input: &Path, picture: &MediaStream) -> Option<String> {
    let out = binaries::silent_cmd(binaries::get_ffmpeg())
        .stdin(Stdio::null())
        .args(["-v", "error", "-i"])
        .arg(input)
        .args(["-map", &format!("0:{}", picture.index)])
        .args(["-c", "copy", "-f", "image2pipe", "-"])
        .output()
        .ok()
        .filter(|o| o.status.success() && !o.stdout.is_empty())?;
    let mime: &[u8] = if picture.codec == "png" {
        b"image/png"
    } else {
        b"image/jpeg"
    };
    // FLAC picture block: type 3 is the front cover, the description is empty.
    let mut block = Vec::new();
    block.extend(3u32.to_be_bytes());
    block.extend((mime.len() as u32).to_be_bytes());
    block.extend(mime);
    for field in [0, picture.width as u32, picture.height as u32, 0, 0] {
        block.extend(field.to_be_bytes());
    }
    block.extend((out.stdout.len() as u32).to_be_bytes());
    block.extend(&out.stdout);
    Some(format!(
        ";FFMETADATA1\nMETADATA_BLOCK_PICTURE={}\n",
        base64(&block).replace('=', "\\=")
    ))
}

fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut group = [0u8; 3];
        group[..chunk.len()].copy_from_slice(chunk);
        let bits = u32::from_be_bytes([0, group[0], group[1], group[2]]);
        for i in 0..4 {
            if i <= chunk.len() {
                text.push(ALPHABET[(bits >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// Detect the codec via ffprobe
pub fn detecter_extension(input: &Path) -> String {
    let result = binaries::silent_cmd(binaries::get_ffprobe())
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=codec_name",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(input)
        .output();

    let codec = match result {
        Ok(output) => String::from_utf8_lossy(&output.stdout).trim().to_string(),
        Err(e) => {
            crate::log_warn(&format!("audio::detecter_extension ffprobe failed: {}", e));
            return String::new();
        }
    };

    extension_pour_codec(&codec).into()
}

/// Extension of a file able to hold this codec untouched; Matroska takes the rest.
fn extension_pour_codec(codec: &str) -> &str {
    match codec {
        "" => "",
        "vorbis" => "ogg",
        "alac" => "m4a",
        "aac" | "mp3" | "mp2" | "ac3" | "eac3" | "dts" | "flac" | "opus" => codec,
        _ if codec.starts_with("pcm_") && (codec.ends_with("le") || codec == "pcm_u8") => "wav",
        _ => "mka",
    }
}

/// Returns the compatible output formats according to the source codec
pub fn formats_compatibles(codec_source: &str) -> Vec<&'static str> {
    // ffmpeg handles almost all conversions, but known problematic
    // cases are filtered out
    match codec_source {
        "pcm_s16le" | "pcm_s24le" | "pcm_s32le" | "pcm_f32le" | "flac" | "alac" => {
            vec!["mp3", "aac", "flac", "ogg", "opus", "wav", "m4a"]
        }
        "vorbis" => vec!["mp3", "aac", "flac", "ogg", "opus", "wav", "m4a"],
        "opus" => vec!["mp3", "aac", "flac", "ogg", "opus", "wav", "m4a"],
        "aac" => vec!["mp3", "aac", "flac", "ogg", "opus", "wav", "m4a"],
        "mp3" => vec!["mp3", "aac", "flac", "ogg", "opus", "wav", "m4a"],
        // Unknown or empty codec → offer everything, ffmpeg will try
        _ => vec!["mp3", "aac", "flac", "ogg", "opus", "wav", "m4a"],
    }
}

/// Extraction: gets the audio from a video
pub fn extraire(input: &Path, output: &Path) -> std::io::Result<std::process::Child> {
    crate::log_info(&format!("audio::extraire | {:?} -> {:?}", input, output));
    let child = binaries::silent_cmd(binaries::get_ffmpeg())
        .arg("-i")
        .arg(input)
        .args(["-vn", "-map", "0:a:0"])
        .arg("-c:a")
        .arg("copy")
        .arg("-y")
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn();
    if let Err(ref e) = child {
        crate::log_error(&format!("audio::extraire failed to start ffmpeg: {}", e));
    }
    child
}
