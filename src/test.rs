// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Tests
// ═══════════════════════════════════════════════════════════════
//
// These tests check the actual result of each operation (codec,
// duration, dimensions, page count, content) rather than only the
// existence of the output file. Expected values are computed
// dynamically from the source file properties rather than hardcoded,
// so they do not depend on the exact content of the fixtures
// in tests/.

use std::fs;
use std::path::Path;
use std::sync::Once;

mod archive_rename;
mod audio;
mod doc;
mod media_regressions;
mod pic;
mod video;
mod workflow;

const TEST_AUDIO: &str = "tests/audio";
const TEST_DOC: &str = "tests/doc";
const TEST_PIC: &str = "tests/pic";
const TEST_VIDEO: &str = "tests/video";
const OUT: &str = "tests/_output";

static INIT: Once = Once::new();

pub(crate) fn setup_tools() {
    INIT.call_once(|| {
        let _ = crate::modules::binaries::extraire_deps();
    });
}

/// Returns a clean output directory that belongs to a single test,
/// so tests never share files and can run in parallel.
fn setup(name: &str) -> String {
    setup_tools();
    let dir = format!("{OUT}/{name}");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("cannot create the test output directory");
    dir
}

/// Spawns the process and waits for it to finish
fn run_ffmpeg<F>(spawn_fn: F, context: &str)
where
    F: FnOnce() -> Result<std::process::Child, std::io::Error>,
{
    let mut child = spawn_fn().unwrap_or_else(|e| panic!("{context} spawn failed : {e:?}"));
    let status = child
        .wait()
        .unwrap_or_else(|e| panic!("{context} wait failed : {e:?}"));
    assert!(status.success(), "{context} code={:?}", status.code());
}

fn assert_output(path: &str, context: &str) {
    let p = Path::new(path);
    assert!(p.exists(), "FAIL {context} — missing file: {path}");
    let size = fs::metadata(p).unwrap().len();
    assert!(size > 0, "FAIL {context} — empty file: {path}");
    println!("  OK {context} — {} bytes", size);
}

fn cleanup(path: &str) {
    let _ = fs::remove_file(path);
}

// ───────────────────────────────────────────────────────────────
//  Real verification helpers (ffprobe, image, lopdf, zip)
// ───────────────────────────────────────────────────────────────

/// Queries ffprobe for a field of a given stream (e.g. "a:0", "codec_name").
fn probe_stream_field(path: &str, stream: &str, field: &str) -> Option<String> {
    let out = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffprobe())
        .args([
            "-v",
            "error",
            "-select_streams",
            stream,
            "-show_entries",
            &format!("stream={field}"),
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

/// Total container duration in seconds.
fn probe_duration(path: &str) -> f64 {
    let out = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffprobe())
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output();
    out.ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<f64>()
                .ok()
        })
        .unwrap_or(0.0)
}

fn assert_audio_codec(path: &str, codec_attendu: &str, context: &str) {
    let codec = probe_stream_field(path, "a:0", "codec_name");
    assert_eq!(
        codec.as_deref(),
        Some(codec_attendu),
        "FAIL {context} — expected audio codec '{codec_attendu}', got {codec:?}"
    );
}

fn assert_video_codec(path: &str, codec_attendu: &str, context: &str) {
    let codec = probe_stream_field(path, "v:0", "codec_name");
    assert_eq!(
        codec.as_deref(),
        Some(codec_attendu),
        "FAIL {context} — expected video codec '{codec_attendu}', got {codec:?}"
    );
}

/// Checks that the output duration is close to the input duration (±1s, tolerates container rounding).
fn assert_duree_preservee(input: &str, output: &str, context: &str) {
    let d_in = probe_duration(input);
    let d_out = probe_duration(output);
    assert!(
        d_in > 0.0,
        "FAIL {context} — unreadable source duration (missing or corrupted fixture?)"
    );
    assert!(
        (d_in - d_out).abs() < 1.0,
        "FAIL {context} — duration changed: source {d_in:.2}s, output {d_out:.2}s"
    );
}

fn image_dims(path: &str) -> (u32, u32) {
    let img = image::open(path).unwrap_or_else(|e| panic!("image illisible {path} : {e}"));
    (img.width(), img.height())
}

fn assert_image_dims(path: &str, largeur: u32, hauteur: u32, context: &str) {
    let (w, h) = image_dims(path);
    assert_eq!(
        (w, h),
        (largeur, hauteur),
        "FAIL {context} — dimensions {w}x{h}, expected {largeur}x{hauteur}"
    );
}

fn assert_dims_preservees(input: &str, output: &str, context: &str) {
    let (w_in, h_in) = image_dims(input);
    let (w_out, h_out) = image_dims(output);
    assert_eq!(
        (w_in, h_in),
        (w_out, h_out),
        "FAIL {context} — dimensions changed: source {w_in}x{h_in}, output {w_out}x{h_out}"
    );
}

/// Checks that width/height were swapped (90°/270° rotation).
fn assert_dims_permutees(input: &str, output: &str, context: &str) {
    let (w_in, h_in) = image_dims(input);
    let (w_out, h_out) = image_dims(output);
    assert_eq!(
        (w_out, h_out),
        (h_in, w_in),
        "FAIL {context} — dimensions not swapped: source {w_in}x{h_in}, output {w_out}x{h_out}"
    );
}

fn pdf_page_count(path: &str) -> usize {
    lopdf::Document::load(path)
        .unwrap_or_else(|e| panic!("PDF illisible {path} : {e}"))
        .get_pages()
        .len()
}

fn assert_pdf_pages(path: &str, attendu: usize, context: &str) {
    let n = pdf_page_count(path);
    assert_eq!(n, attendu, "FAIL {context} — {n} pages, {attendu} expected");
}

/// Checks that a file is a valid ZIP (OOXML structure of .docx) containing a given entry.
fn assert_zip_contient(path: &str, entree: &str, context: &str) {
    let file =
        fs::File::open(path).unwrap_or_else(|e| panic!("FAIL {context} — could not open: {e}"));
    let mut archive = zip::ZipArchive::new(file)
        .unwrap_or_else(|e| panic!("FAIL {context} — not a valid zip/docx: {e}"));
    assert!(
        archive.by_name(entree).is_ok(),
        "FAIL {context} — entry '{entree}' missing, invalid docx structure"
    );
}

/// Checks that a text file (HTML/MD) contains a given substring.
fn assert_contient_texte(path: &str, sous_chaine: &str, context: &str) {
    let content =
        fs::read_to_string(path).unwrap_or_else(|e| panic!("FAIL {context} — could not read: {e}"));
    assert!(
        content.contains(sous_chaine),
        "FAIL {context} — expected content '{sous_chaine}' missing from the result"
    );
}
