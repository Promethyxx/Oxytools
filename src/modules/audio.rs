use crate::modules::binaries;
use crate::utils::{MediaStream, OPUS_LAYOUTS, probe_streams};
use std::io::Write;
use std::path::Path;
use std::process::Stdio;

/// Conversion & Compression
/// qualite: VBR 0 (best quality) to 9 (smallest), mapped according to the output codec
pub fn convertir(
    input: &Path,
    output: &Path,
    qualite: u32,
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
            cmd.args(["-filter:a", OPUS_LAYOUTS]);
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
                        crate::log_warn(&format!("audio::convertir cover not sent: {}", e));
                    }
                });
            }
        }
        Err(e) => crate::log_error(&format!("audio::convertir failed to start ffmpeg: {}", e)),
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
