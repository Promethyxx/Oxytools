use crate::modules::binaries;
use std::path::Path;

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
    let mut cmd = binaries::silent_cmd(ffmpeg);
    cmd.arg("-i").arg(input);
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
            cmd.args([
                "-map",
                "0:a:0",
                "-codec:a",
                "aac",
                "-b:a",
                &format!("{}k", bitrate),
                "-f",
                "mp4",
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
        _ => {
            let bitrate = 320u32.saturating_sub(qualite * 28).max(64);
            cmd.args(["-b:a", &format!("{}k", bitrate)]);
        }
    }
    cmd.arg("-y").arg(output);
    cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let child = cmd.spawn();
    if let Err(ref e) = child {
        crate::log_error(&format!("audio::convertir failed to start ffmpeg: {}", e));
    }
    child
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

    match codec.as_str() {
        "vorbis" => "ogg".into(),
        "opus" => "opus".into(),
        _ => codec,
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
        .arg("-vn")
        .arg("-c:a")
        .arg("copy")
        .arg("-y")
        .arg(output)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn();
    if let Err(ref e) = child {
        crate::log_error(&format!("audio::extraire failed to start ffmpeg: {}", e));
    }
    child
}
