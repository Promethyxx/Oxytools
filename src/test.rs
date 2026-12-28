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

// ═══════════════════════════════════════════════════════════════
//  AUDIO — conversion (codec + duration actually verified)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_audio_mp3_vers_wav() {
    let out_dir = setup("test_audio_mp3_vers_wav");
    let input = format!("{TEST_AUDIO}/mp3.mp3");
    let output = format!("{out_dir}/audio_mp3_to_wav.wav");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 1),
        "audio mp3→wav",
    );
    assert_output(&output, "audio mp3→wav");
    assert_audio_codec(&output, "pcm_s16le", "audio mp3→wav");
    assert_duree_preservee(&input, &output, "audio mp3→wav");
    cleanup(&output);
}

#[test]
fn test_audio_wav_vers_flac() {
    let out_dir = setup("test_audio_wav_vers_flac");
    let input = format!("{TEST_AUDIO}/wav.wav");
    let output = format!("{out_dir}/audio_wav_to_flac.flac");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 1),
        "audio wav→flac",
    );
    assert_output(&output, "audio wav→flac");
    assert_audio_codec(&output, "flac", "audio wav→flac");
    assert_duree_preservee(&input, &output, "audio wav→flac");
    cleanup(&output);
}

#[test]
fn test_audio_ogg_vers_mp3() {
    let out_dir = setup("test_audio_ogg_vers_mp3");
    let input = format!("{TEST_AUDIO}/ogg.ogg");
    let output = format!("{out_dir}/audio_ogg_to_mp3.mp3");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 1),
        "audio ogg→mp3",
    );
    assert_output(&output, "audio ogg→mp3");
    assert_audio_codec(&output, "mp3", "audio ogg→mp3");
    assert_duree_preservee(&input, &output, "audio ogg→mp3");
    cleanup(&output);
}

#[test]
fn test_audio_aac_vers_mp3() {
    let out_dir = setup("test_audio_aac_vers_mp3");
    let input = format!("{TEST_AUDIO}/aac.aac");
    let output = format!("{out_dir}/audio_aac_to_mp3.mp3");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 1),
        "audio aac→mp3",
    );
    assert_output(&output, "audio aac→mp3");
    assert_audio_codec(&output, "mp3", "audio aac→mp3");
    assert_duree_preservee(&input, &output, "audio aac→mp3");
    cleanup(&output);
}

#[test]
fn test_audio_flac_vers_mp3() {
    let out_dir = setup("test_audio_flac_vers_mp3");
    let input = format!("{TEST_AUDIO}/flac.flac");
    let output = format!("{out_dir}/audio_flac_to_mp3.mp3");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 1),
        "audio flac→mp3",
    );
    assert_output(&output, "audio flac→mp3");
    assert_audio_codec(&output, "mp3", "audio flac→mp3");
    assert_duree_preservee(&input, &output, "audio flac→mp3");
    cleanup(&output);
}

#[test]
fn test_audio_wav_vers_mp3() {
    let out_dir = setup("test_audio_wav_vers_mp3");
    let input = format!("{TEST_AUDIO}/wav.wav");
    let output = format!("{out_dir}/audio_wav_to_mp3.mp3");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 1),
        "audio wav→mp3",
    );
    assert_output(&output, "audio wav→mp3");
    assert_audio_codec(&output, "mp3", "audio wav→mp3");
    assert_duree_preservee(&input, &output, "audio wav→mp3");
    cleanup(&output);
}

#[test]
fn test_audio_mp3_vers_ogg() {
    let out_dir = setup("test_audio_mp3_vers_ogg");
    let input = format!("{TEST_AUDIO}/mp3.mp3");
    let output = format!("{out_dir}/audio_mp3_to_ogg.ogg");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 1),
        "audio mp3→ogg",
    );
    assert_output(&output, "audio mp3→ogg");
    assert_audio_codec(&output, "vorbis", "audio mp3→ogg");
    assert_duree_preservee(&input, &output, "audio mp3→ogg");
    cleanup(&output);
}

#[test]
fn test_audio_mp3_vers_aac() {
    let out_dir = setup("test_audio_mp3_vers_aac");
    let input = format!("{TEST_AUDIO}/mp3.mp3");
    let output = format!("{out_dir}/audio_mp3_to_aac.aac");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 1),
        "audio mp3→aac",
    );
    assert_output(&output, "audio mp3→aac");
    assert_audio_codec(&output, "aac", "audio mp3→aac");
    // Raw ADTS stores no duration: decode it into a container which does.
    let decoded = format!("{out_dir}/audio_mp3_to_aac.wav");
    ffmpeg_fixture(&["-i", &output, &decoded]);
    assert_duree_preservee(&input, &decoded, "audio mp3→aac");
    cleanup(&output);
}

#[test]
fn test_audio_detecter_extension_ogg() {
    setup_tools();
    let ext =
        crate::modules::audio::detecter_extension(Path::new(&format!("{TEST_AUDIO}/ogg.ogg")));
    println!("  codec OGG: '{}'", ext);
    assert!(!ext.is_empty(), "detecter_extension empty for OGG");
}

#[test]
fn test_audio_detecter_extension_mp3() {
    setup_tools();
    let ext =
        crate::modules::audio::detecter_extension(Path::new(&format!("{TEST_AUDIO}/mp3.mp3")));
    println!("  codec MP3: '{}'", ext);
    assert!(!ext.is_empty(), "detecter_extension empty for MP3");
}

#[test]
fn test_audio_detecter_extension_flac() {
    setup_tools();
    let ext =
        crate::modules::audio::detecter_extension(Path::new(&format!("{TEST_AUDIO}/flac.flac")));
    println!("  codec FLAC: '{}'", ext);
    assert!(!ext.is_empty(), "detecter_extension empty for FLAC");
}

#[test]
fn test_audio_formats_compatibles() {
    let fmts = crate::modules::audio::formats_compatibles("mp3");
    assert!(!fmts.is_empty(), "formats_compatibles mp3 is empty");
    assert!(fmts.contains(&"wav"), "mp3 should be convertible to wav");
    println!("  formats compatibles mp3: {:?}", fmts);
}

// ═══════════════════════════════════════════════════════════════
//  PIC — compress (size actually reduced or at least valid)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_compresser_jpg() {
    let out_dir = setup("test_pic_compresser_jpg");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_jpg_c.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(
        Path::new(&input),
        Path::new(&output),
        2
    ));
    assert_output(&output, "compress JPG");
    assert_dims_preservees(&input, &output, "compress JPG");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_png() {
    let out_dir = setup("test_pic_compresser_png");
    let input = format!("{TEST_PIC}/png.png");
    let output = format!("{out_dir}/pic_png_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(
        Path::new(&input),
        Path::new(&output),
        2
    ));
    assert_output(&output, "compress PNG");
    assert_dims_preservees(&input, &output, "compress PNG");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_webp() {
    let out_dir = setup("test_pic_compresser_webp");
    let input = format!("{TEST_PIC}/webp.webp");
    let output = format!("{out_dir}/pic_webp_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(
        Path::new(&input),
        Path::new(&output),
        2
    ));
    assert_output(&output, "compress WEBP");
    assert_dims_preservees(&input, &output, "compress WEBP");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_gif() {
    let out_dir = setup("test_pic_compresser_gif");
    let input = format!("{TEST_PIC}/gif.gif");
    let output = format!("{out_dir}/pic_gif_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(
        Path::new(&input),
        Path::new(&output),
        2
    ));
    assert_output(&output, "compress GIF");
    assert_dims_preservees(&input, &output, "compress GIF");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_svg() {
    let out_dir = setup("test_pic_compresser_svg");
    let output = format!("{out_dir}/pic_svg_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(
        Path::new(&format!("{TEST_PIC}/svg.svg")),
        Path::new(&output),
        1
    ));
    assert_output(&output, "compress SVG");
    // The source SVG is vector (no fixed pixel dimensions expected on the source side),
    // only check that the produced PNG has non-zero dimensions.
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL compress SVG — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_raw_vers_png() {
    let out_dir = setup("test_pic_convertir_raw_vers_png");
    let output = format!("{out_dir}/pic_raw2png.png");
    cleanup(&output);
    // Checks the real public path (convertir), not the internal function
    // directly: this is the path that was short-circuited before the fix
    // ("unsupported RAW format" returned without ever demosaicing).
    assert!(
        crate::modules::pic::convertir(
            Path::new(&format!("{TEST_PIC}/dng.dng")),
            Path::new(&output)
        ),
        "FAIL convert RAW→PNG — RAW conversion failed"
    );
    assert_output(&output, "RAW→PNG");
    let (w, h) = image_dims(&output);
    assert!(
        w > 1 && h > 1,
        "FAIL RAW→PNG — suspicious dimensions ({w}x{h}), demosaicing probably failed"
    );
    cleanup(&output);
}

#[test]
fn test_pic_compresser_raw() {
    let out_dir = setup("test_pic_compresser_raw");
    let output = format!("{out_dir}/pic_raw_c.png");
    cleanup(&output);
    assert!(
        crate::modules::pic::compresser(
            Path::new(&format!("{TEST_PIC}/dng.dng")),
            Path::new(&output),
            2
        ),
        "FAIL compress RAW — RAW compression failed"
    );
    assert_output(&output, "compress RAW");
    let (w, h) = image_dims(&output);
    assert!(
        w > 1 && h > 1,
        "FAIL compress RAW — suspicious dimensions ({w}x{h})"
    );
    cleanup(&output);
}

#[test]
fn test_pic_compresser_psd() {
    let out_dir = setup("test_pic_compresser_psd");
    let output = format!("{out_dir}/pic_psd_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(
        Path::new(&format!("{TEST_PIC}/psd.psd")),
        Path::new(&output),
        1
    ));
    assert_output(&output, "compress PSD");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL compress PSD — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_ico() {
    let out_dir = setup("test_pic_compresser_ico");
    let output = format!("{out_dir}/pic_ico_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(
        Path::new(&format!("{TEST_PIC}/ico.ico")),
        Path::new(&output),
        2
    ));
    assert_output(&output, "compress ICO");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL compress ICO — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_compresser_tiff() {
    let out_dir = setup("test_pic_compresser_tiff");
    let input = format!("{TEST_PIC}/tiff.tiff");
    let output = format!("{out_dir}/pic_tiff_c.png");
    cleanup(&output);
    assert!(crate::modules::pic::compresser(
        Path::new(&input),
        Path::new(&output),
        2
    ));
    assert_output(&output, "compress TIFF");
    assert_dims_preservees(&input, &output, "compress TIFF");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  PIC — rotate (dimensions swapped at 90°/270°, preserved at 180°)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_pivoter_90() {
    let out_dir = setup("test_pic_pivoter_90");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_rot90.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::pivoter(
        Path::new(&input),
        Path::new(&output),
        90
    ));
    assert_output(&output, "rotate 90°");
    assert_dims_permutees(&input, &output, "rotate 90°");
    cleanup(&output);
}

#[test]
fn test_pic_pivoter_180() {
    let out_dir = setup("test_pic_pivoter_180");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_rot180.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::pivoter(
        Path::new(&input),
        Path::new(&output),
        180
    ));
    assert_output(&output, "rotate 180°");
    assert_dims_preservees(&input, &output, "rotate 180°");
    cleanup(&output);
}

#[test]
fn test_pic_pivoter_270() {
    let out_dir = setup("test_pic_pivoter_270");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_rot270.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::pivoter(
        Path::new(&input),
        Path::new(&output),
        270
    ));
    assert_output(&output, "rotate 270°");
    assert_dims_permutees(&input, &output, "rotate 270°");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  PIC — crop, resize (dimensions computed exactly, not guessed)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_recadrer() {
    let out_dir = setup("test_pic_recadrer");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_crop.jpg");
    cleanup(&output);
    let (w_in, h_in) = image_dims(&input);
    assert!(crate::modules::pic::recadrer(
        Path::new(&input),
        Path::new(&output),
        10,
        10,
        50,
        50
    ));
    assert_output(&output, "crop");
    // Same formula as pic::recadrer (integer division) to avoid guessing a number.
    let attendu_w = (w_in * 50) / 100;
    let attendu_h = (h_in * 50) / 100;
    assert_image_dims(&output, attendu_w, attendu_h, "crop");
    cleanup(&output);
}

#[test]
fn test_pic_redimensionner_pixels() {
    let out_dir = setup("test_pic_redimensionner_pixels");
    let output = format!("{out_dir}/pic_resize_px.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::redimensionner_pixels(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&output),
        200,
        150
    ));
    assert_output(&output, "resize 200x150");
    assert_image_dims(&output, 200, 150, "resize 200x150");
    cleanup(&output);
}

#[test]
fn test_pic_redimensionner_poids() {
    let out_dir = setup("test_pic_redimensionner_poids");
    let output = format!("{out_dir}/pic_resize_kb.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::redimensionner_poids(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&output),
        50
    ));
    assert_output(&output, "resize max 50KB");
    let taille = fs::metadata(&output).unwrap().len();
    assert!(
        taille <= 55 * 1024,
        "FAIL resize max 50KB — file is {} bytes, far above the target",
        taille
    );
    cleanup(&output);
}

#[test]
fn test_pic_redimensionner_poids_echec_nettoie() {
    let out_dir = setup("test_pic_redimensionner_poids_echec_nettoie");
    let output = format!("{out_dir}/pic_resize_impossible.jpg");
    cleanup(&output);
    // Deliberately unrealistic target (0KB) to force a total failure and
    // check that the file is not left on disk despite the `false`.
    let result = crate::modules::pic::redimensionner_poids(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&output),
        0,
    );
    assert!(
        !result,
        "redimensionner_poids should have failed with a 0KB target"
    );
    assert!(
        !Path::new(&output).exists(),
        "FAIL cleanup — the output file still exists after a total failure"
    );
}

// ═══════════════════════════════════════════════════════════════
//  PIC — conversions (dimensions preserved across format change)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_convertir_jpg_vers_png() {
    let out_dir = setup("test_pic_convertir_jpg_vers_png");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_jpg2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "JPG→PNG");
    assert_dims_preservees(&input, &output, "JPG→PNG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_png_vers_jpg() {
    let out_dir = setup("test_pic_convertir_png_vers_jpg");
    let input = format!("{TEST_PIC}/png.png");
    let output = format!("{out_dir}/pic_png2jpg.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "PNG→JPG");
    assert_dims_preservees(&input, &output, "PNG→JPG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_svg_vers_png() {
    let out_dir = setup("test_pic_convertir_svg_vers_png");
    let output = format!("{out_dir}/pic_svg2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&format!("{TEST_PIC}/svg.svg")),
        Path::new(&output)
    ));
    assert_output(&output, "SVG→PNG");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL SVG→PNG — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_jpg_vers_webp() {
    let out_dir = setup("test_pic_convertir_jpg_vers_webp");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_jpg2webp.webp");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "JPG→WEBP");
    assert_dims_preservees(&input, &output, "JPG→WEBP");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_png_vers_webp() {
    let out_dir = setup("test_pic_convertir_png_vers_webp");
    let input = format!("{TEST_PIC}/png.png");
    let output = format!("{out_dir}/pic_png2webp.webp");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "PNG→WEBP");
    assert_dims_preservees(&input, &output, "PNG→WEBP");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_webp_vers_png() {
    let out_dir = setup("test_pic_convertir_webp_vers_png");
    let input = format!("{TEST_PIC}/webp.webp");
    let output = format!("{out_dir}/pic_webp2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "WEBP→PNG");
    assert_dims_preservees(&input, &output, "WEBP→PNG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_gif_vers_png() {
    let out_dir = setup("test_pic_convertir_gif_vers_png");
    let input = format!("{TEST_PIC}/gif.gif");
    let output = format!("{out_dir}/pic_gif2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "GIF→PNG");
    assert_dims_preservees(&input, &output, "GIF→PNG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_tiff_vers_jpg() {
    let out_dir = setup("test_pic_convertir_tiff_vers_jpg");
    let input = format!("{TEST_PIC}/tiff.tiff");
    let output = format!("{out_dir}/pic_tiff2jpg.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "TIFF→JPG");
    assert_dims_preservees(&input, &output, "TIFF→JPG");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_jpg_vers_jxl() {
    let out_dir = setup("test_pic_convertir_jpg_vers_jxl");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_jpg2jxl.jxl");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "JPG→JXL");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_png_vers_jxl() {
    let out_dir = setup("test_pic_convertir_png_vers_jxl");
    let input = format!("{TEST_PIC}/png.png");
    let output = format!("{out_dir}/pic_png2jxl.jxl");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "PNG→JXL");
    cleanup(&output);
}

#[test]
fn test_pic_jxl_png_nomme_jpg() {
    let out_dir = setup("test_pic_jxl_png_nomme_jpg");
    let input = format!("{out_dir}/disguised.jpg");
    let output = format!("{out_dir}/disguised.jxl");
    cleanup(&output);
    image::RgbImage::new(4, 4)
        .save_with_format(&input, image::ImageFormat::Png)
        .unwrap();
    crate::modules::pic::convertir_jxl_lossless(Path::new(&input), "disguised").unwrap();
    assert_output(&output, "PNG named .jpg→JXL");
    cleanup(&input);
    cleanup(&output);
}

#[test]
fn test_output_stems_doublons() {
    let files: Vec<std::path::PathBuf> = [
        "a/photo.png",
        "a/photo.jpg",
        "a/Photo.webp",
        "a/photo_png.gif",
        "b/photo.png",
    ]
    .iter()
    .map(Into::into)
    .collect();
    let stems = crate::utils::output_stems(&files);
    let mut got: Vec<&str> = files.iter().map(|f| stems[f].as_str()).collect();
    assert_eq!(got[4], "photo");
    assert_eq!(got[3], "photo_png");
    got.truncate(3);
    let unique: std::collections::HashSet<String> = got.iter().map(|s| s.to_lowercase()).collect();
    assert_eq!(unique.len(), 3, "{got:?}");
}

#[test]
fn test_pic_convertir_jxl_vers_jpg() {
    let out_dir = setup("test_pic_convertir_jxl_vers_jpg");
    let input = format!("{TEST_PIC}/jxl.jxl");
    let output = format!("{out_dir}/pic_jxl2jpg.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "JXL→JPG");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL JXL→JPG — zero dimensions");
    cleanup(&output);
}

#[test]
fn test_pic_convertir_jxl_vers_png() {
    let out_dir = setup("test_pic_convertir_jxl_vers_png");
    let input = format!("{TEST_PIC}/jxl.jxl");
    let output = format!("{out_dir}/pic_jxl2png.png");
    cleanup(&output);
    assert!(crate::modules::pic::convertir(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "JXL→PNG");
    let (w, h) = image_dims(&output);
    assert!(w > 0 && h > 0, "FAIL JXL→PNG — zero dimensions");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  PIC — EXIF
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_pic_lire_exif() {
    setup_tools();
    let tags = crate::modules::pic::lire_exif(Path::new(&format!("{TEST_PIC}/jpg.jpg")));
    println!("  EXIF JPG: {} entries", tags.len());
}

#[test]
fn test_pic_supprimer_exif() {
    let out_dir = setup("test_pic_supprimer_exif");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_no_exif.jpg");
    cleanup(&output);
    assert!(crate::modules::pic::supprimer_exif(
        Path::new(&input),
        Path::new(&output)
    ));
    assert_output(&output, "remove EXIF");
    // Real check: the EXIF tags must be gone from the result.
    let tags_apres = crate::modules::pic::lire_exif(Path::new(&output));
    assert!(
        tags_apres.is_empty(),
        "FAIL remove EXIF — {} tags still present after removal",
        tags_apres.len()
    );
    assert_dims_preservees(&input, &output, "remove EXIF");
    cleanup(&output);
}

#[test]
fn test_pic_watermark_accents() {
    let out_dir = setup("test_pic_watermark_accents");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_watermark.jpg");
    cleanup(&output);
    // Deliberately accented text: exactly the case the homemade bitmap
    // font failed on (rendered as solid squares before moving to resvg).
    assert!(crate::modules::pic::watermark(
        Path::new(&input),
        Path::new(&output),
        "Été à Montréal",
        40.0,
        0.5
    ));
    assert_output(&output, "watermark accents");
    assert_dims_preservees(&input, &output, "watermark accents");
    // Real check: the watermark must have changed pixels, otherwise the
    // function silently drew nothing at all.
    let avant = image::open(&input).unwrap().to_rgba8();
    let apres = image::open(&output).unwrap().to_rgba8();
    let pixels_differents = avant
        .pixels()
        .zip(apres.pixels())
        .filter(|(a, b)| a != b)
        .count();
    assert!(
        pixels_differents > 0,
        "FAIL watermark — no pixel changed, the text was probably not drawn"
    );
    cleanup(&output);
}

#[test]
fn test_pic_meme_accents() {
    let out_dir = setup("test_pic_meme_accents");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_meme.jpg");
    cleanup(&output);
    let (w_in, h_in) = image_dims(&input);
    assert!(crate::modules::pic::meme(
        Path::new(&input),
        Path::new(&output),
        "En haut à gauche",
        "Légende du bas"
    ));
    assert_output(&output, "meme accents");
    let (w_out, h_out) = image_dims(&output);
    assert_eq!(
        w_out, w_in,
        "FAIL meme — width changed although it should not"
    );
    // A band (top + bottom) is added, each of height max(h/8, 40).
    let bar_h = (h_in / 8).max(40);
    assert_eq!(
        h_out,
        h_in + 2 * bar_h,
        "FAIL meme — wrong text band height"
    );
    cleanup(&output);
}

#[test]
fn test_pic_upscale() {
    let out_dir = setup("test_pic_upscale");
    let input = format!("{TEST_PIC}/jpg.jpg");
    let output = format!("{out_dir}/pic_upscale.jpg");
    cleanup(&output);
    let (w_in, h_in) = image_dims(&input);
    assert!(crate::modules::pic::upscale(
        Path::new(&input),
        Path::new(&output),
        2
    ));
    assert_output(&output, "upscale 2x");
    assert_image_dims(&output, w_in * 2, h_in * 2, "upscale 2x");
    cleanup(&output);
}

#[test]
fn test_pic_html_to_image() {
    let out_dir = setup("test_pic_html_to_image");
    let output = format!("{out_dir}/pic_html2img.png");
    cleanup(&output);
    assert!(crate::modules::pic::html_to_image(
        Path::new(&format!("{TEST_DOC}/html.html")),
        Path::new(&output),
        600
    ));
    assert_output(&output, "html_to_image");
    let (w, h) = image_dims(&output);
    assert_eq!(
        w, 600,
        "FAIL html_to_image — width differs from the requested one"
    );
    assert!(h > 0, "FAIL html_to_image — zero height");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  DOC — conversion (result structure checked according to format)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_doc_convertir_md_vers_pdf() {
    let out_dir = setup("test_doc_convertir_md_vers_pdf");
    let output = format!("{out_dir}/doc_md2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(Path::new(&format!("{TEST_DOC}/md.md")), Path::new(&output)),
        "MD→PDF failed"
    );
    assert_output(&output, "MD→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL MD→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_convertir_md_vers_html() {
    let out_dir = setup("test_doc_convertir_md_vers_html");
    let output = format!("{out_dir}/doc_md2html.html");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(Path::new(&format!("{TEST_DOC}/md.md")), Path::new(&output)),
        "MD→HTML failed"
    );
    assert_output(&output, "MD→HTML");
    assert_contient_texte(&output, "<", "MD→HTML");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_md_vers_docx() {
    let out_dir = setup("test_doc_convertir_md_vers_docx");
    let output = format!("{out_dir}/doc_md2docx.docx");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(Path::new(&format!("{TEST_DOC}/md.md")), Path::new(&output)),
        "MD→DOCX failed"
    );
    assert_output(&output, "MD→DOCX");
    assert_zip_contient(&output, "word/document.xml", "MD→DOCX");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_docx_vers_pdf() {
    let out_dir = setup("test_doc_convertir_docx_vers_pdf");
    let output = format!("{out_dir}/doc_docx2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/docx.docx")),
            Path::new(&output)
        ),
        "DOCX→PDF failed"
    );
    assert_output(&output, "DOCX→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL DOCX→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_convertir_docx_vers_html() {
    let out_dir = setup("test_doc_convertir_docx_vers_html");
    let output = format!("{out_dir}/doc_docx2html.html");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/docx.docx")),
            Path::new(&output)
        ),
        "DOCX→HTML failed"
    );
    assert_output(&output, "DOCX→HTML");
    assert_contient_texte(&output, "<", "DOCX→HTML");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_html_vers_pdf() {
    let out_dir = setup("test_doc_convertir_html_vers_pdf");
    let output = format!("{out_dir}/doc_html2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/html.html")),
            Path::new(&output)
        ),
        "HTML→PDF failed"
    );
    assert_output(&output, "HTML→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL HTML→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_html_vers_md_keeps_struck_text_and_drops_code() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_htmd_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let (input, output) = (dir.join("page.html"), dir.join("page.md"));
    std::fs::write(
        &input,
        "<head><title>T</title><style>p{}</style></head><h1>A</h1><p><s>old</s></p><script>x()</script>",
    )
    .map_err(|e| e.to_string())?;
    assert!(crate::modules::doc::convertir(&input, &output));
    let md = std::fs::read_to_string(&output).map_err(|e| e.to_string())?;
    assert_eq!(md.trim(), "# A\n\n~~old~~");
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

fn doc_round_trip(name: &str, source: &str, via: &str) -> Result<String, String> {
    let dir = std::env::temp_dir().join(format!("oxytools_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let input = dir.join(source.split_once('\n').map_or("", |(file, _)| file));
    std::fs::write(&input, source.split_once('\n').map_or("", |(_, body)| body))
        .map_err(|e| e.to_string())?;
    let middle = dir.join(format!("middle.{via}"));
    let output = dir.join("output.txt");
    assert!(crate::modules::doc::convertir(&input, &middle));
    assert!(crate::modules::doc::extraire_texte(&middle, &output));
    let text = std::fs::read_to_string(&output).map_err(|e| e.to_string())?;
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())?;
    Ok(text)
}

#[test]
fn test_doc_docx_and_odt_keep_escaped_characters() -> Result<(), String> {
    for via in ["docx", "odt"] {
        let text = doc_round_trip("entities", "in.txt\nR&D <b> \"q\" 'a' &amp;", via)?;
        assert_eq!(text.trim(), "R&D <b> \"q\" 'a' &amp;", "{via}");
    }
    Ok(())
}

#[test]
fn test_doc_markdown_keeps_tables_code_and_nested_lists() -> Result<(), String> {
    let source = "in.md\n- parent\n    - child\n- last\n\n| a | b |\n|---|---|\n|   | 2 |\n\n```\nfn x() {\n    a  &  b\n}\n```\n";
    let expected = "• parent\n  • child\n• last\na | b\n | 2\nfn x() {\n    a  &  b\n}";
    for via in ["docx", "odt"] {
        let text = doc_round_trip("blocks", source, via)?;
        assert_eq!(text.trim(), expected, "{via}");
    }
    let rtf = doc_round_trip("blocks_rtf", source, "rtf")?;
    for part in [
        "parent",
        "child",
        "\\trowd",
        "\\intbl a\\cell",
        "    a  &  b",
    ] {
        assert!(rtf.contains(part), "rtf lost {part:?}");
    }
    Ok(())
}

#[test]
fn test_doc_html_to_text_drops_code_and_separates_blocks() -> Result<(), String> {
    let source = "in.html\n<head><title>T</title><style>p { x: 1 }</style></head><!-- <p>no</p> --><h1>A</h1><p title=\"x>y\">B<br>C</p>\n<p>1 < 2 &amp;lt;</p><SCRIPT>if (a<b) x()</SCRIPT><table><tr><td>d</td><td>e</td></tr></table>";
    let text = doc_round_trip("html_text", source, "txt")?;
    assert_eq!(text.trim(), "A\nB\nC\n1 < 2 &lt;\nd\te");
    Ok(())
}

#[test]
fn test_doc_html_to_text_decodes_entities() -> Result<(), String> {
    let source = "in.html\n<p>&eacute;&#233;&#xE9; &copy;&euro;&#146; a&nbsp;b R & D &amp;eacute; &nope; &#0;</p>";
    let text = doc_round_trip("entities_html", source, "txt")?;
    assert_eq!(text.trim(), "ééé ©€’ a b R & D &eacute; &nope; &#0;");
    Ok(())
}

#[test]
fn test_doc_pdf_tools_follow_rotation_and_keep_annotations() -> Result<(), String> {
    use crate::modules::doc::{self, RectPct};
    use lopdf::{Object, dictionary};
    let dir = std::env::temp_dir().join(format!("oxytools_rotated_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = |name: &str| dir.join(name);
    let mut doc = lopdf::Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let old = doc.add_object(dictionary! { "Type" => "Annot", "Subtype" => "Text" });
    let list = doc.add_object(vec![Object::Reference(old)]);
    let page = doc.add_object(dictionary! {
        "Type" => "Page", "Parent" => pages_id, "Annots" => list,
    });
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => vec![Object::Reference(page)], "Count" => 1,
            "MediaBox" => vec![0.into(), 0.into(), 200.into(), 400.into()], "Rotate" => 90,
        }),
    );
    let root = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", root);
    doc.save(file("in.pdf")).map_err(|e| e.to_string())?;

    let page_of = |name: &str| -> Result<lopdf::Dictionary, String> {
        let doc = lopdf::Document::load(file(name)).map_err(|e| e.to_string())?;
        let id = *doc.get_pages().get(&1).ok_or("no page")?;
        doc.get_dictionary(id).cloned().map_err(|e| e.to_string())
    };
    let numbers = |dict: &lopdf::Dictionary, key: &[u8]| -> Result<Vec<f32>, String> {
        let array = dict
            .get(key)
            .and_then(Object::as_array)
            .map_err(|e| e.to_string())?;
        array
            .iter()
            .map(|o| o.as_float().map_err(|e| e.to_string()))
            .collect()
    };

    doc::pdf_rotate(&file("in.pdf"), &file("turned.pdf"), 90, None)?;
    let turned = page_of("turned.pdf")?;
    assert_eq!(
        turned.get(b"Rotate").and_then(Object::as_i64).ok(),
        Some(180)
    );

    // Displayed page is 400 x 200: the left half is the bottom half of the sheet
    doc::pdf_crop(
        &file("in.pdf"),
        &file("cropped.pdf"),
        0.0,
        0.0,
        50.0,
        100.0,
        None,
    )?;
    assert_eq!(
        numbers(&page_of("cropped.pdf")?, b"CropBox")?,
        [0.0, 0.0, 200.0, 200.0]
    );

    let rect = RectPct {
        x: 0.0,
        y: 0.0,
        largeur: 50.0,
        hauteur: 10.0,
    };
    doc::pdf_annoter(&file("in.pdf"), &file("noted.pdf"), "n", rect, None)?;
    let noted = page_of("noted.pdf")?;
    let annots = noted
        .get(b"Annots")
        .and_then(Object::as_array)
        .map_err(|e| e.to_string())?;
    assert_eq!(annots.len(), 2);
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

#[test]
fn test_doc_docx_and_odt_keep_formatting() -> Result<(), String> {
    use crate::modules::doc::convertir;
    let dir = std::env::temp_dir().join(format!("oxytools_office_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = |name: &str| dir.join(name);
    let source = "# Title\n\nSome **bold** and *italic* & more.\n\n- one\n- two\n\n| a | b |\n|---|---|\n| 1 | **2** |\n\n<div>kept</div>\n";
    let expected = "# Title\n\nSome **bold** and *italic* & more.\n\n- one\n- two\n\n| a | b |\n|---|---|\n| 1 | **2** |\n\nkept\n";
    std::fs::write(file("in.md"), source).map_err(|e| e.to_string())?;
    let read = |name: &str| std::fs::read_to_string(file(name)).map_err(|e| e.to_string());

    for (from, via) in [("docx", "odt"), ("odt", "docx")] {
        let first = file(&format!("first.{from}"));
        let second = file(&format!("second.{via}"));
        assert!(convertir(&file("in.md"), &first));
        assert!(convertir(&first, &second));
        assert!(convertir(&second, &file("out.md")));
        assert_eq!(read("out.md")?, expected, "{from} -> {via}");
        assert!(convertir(&first, &file("out.html")));
        let html = read("out.html")?;
        for part in [
            "<h1>Title</h1>",
            "<strong>bold</strong>",
            "<li>one</li>",
            "<td>a</td>",
        ] {
            assert!(html.contains(part), "{from}: {part}");
        }
        assert!(convertir(&first, &file("out.pdf")), "{from} -> pdf");
        assert!(pdf_page_count(file("out.pdf").to_str().ok_or("path")?) > 0);
    }
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

#[test]
fn test_doc_rich_formats_keep_lists_images_and_styles() -> Result<(), String> {
    use crate::modules::doc::convertir;
    let dir = std::env::temp_dir().join(format!("oxytools_rich_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = |name: &str| dir.join(name);
    let read = |name: &str| std::fs::read_to_string(file(name)).map_err(|e| e.to_string());
    image::RgbImage::from_pixel(40, 20, image::Rgb([200, 30, 30]))
        .save(file("red.png"))
        .map_err(|e| e.to_string())?;
    let source = "# Title\n\n1. one\n2. two\n    - inner\n3. three\n\n<u>under</u> and ~~gone~~\n\n![alt](red.png)\n";
    std::fs::write(file("in.md"), source).map_err(|e| e.to_string())?;

    for (from, via) in [("docx", "odt"), ("odt", "docx")] {
        let first = file(&format!("first.{from}"));
        let second = file(&format!("second.{via}"));
        assert!(convertir(&file("in.md"), &first));
        assert!(convertir(&first, &second));
        assert!(convertir(&second, &file("out.md")));
        let md = read("out.md")?;
        for part in [
            "# Title",
            "1. one\n2. two\n    - inner\n3. three",
            "<u>under</u> and ~~gone~~",
            "![](data:image/png;base64,",
        ] {
            assert!(md.contains(part), "{from} -> {via}: {part:?} not in {md}");
        }
        for target in ["html", "rtf", "epub", "pdf"] {
            assert!(
                convertir(&second, &file(&format!("out.{target}"))),
                "{via} -> {target}"
            );
        }
        let html = read("out.html")?;
        for part in ["<ol><li>one", "<ul><li>inner", "<img src=\"data:image/png"] {
            assert!(html.contains(part), "{via}: {part:?} not in {html}");
        }
        assert!(read("out.rtf")?.contains(r"\pict\pngblip"));
    }

    // Colour, alignment and page size survive between DOCX and ODT
    let rtf_of = |input: &std::path::Path| -> Result<String, String> {
        assert!(convertir(input, &file("style.rtf")));
        read("style.rtf")
    };
    let mut bytes = Vec::new();
    {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
        zip.start_file(
            "word/document.xml",
            zip::write::SimpleFileOptions::default(),
        )
        .map_err(|e| e.to_string())?;
        zip.write_all(
            br#"<w:document xmlns:w="w"><w:body><w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:color w:val="FF0000"/></w:rPr><w:t>red</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="16838" w:h="11906"/></w:sectPr></w:body></w:document>"#,
        )
        .map_err(|e| e.to_string())?;
        zip.finish().map_err(|e| e.to_string())?;
    }
    std::fs::write(file("style.docx"), bytes).map_err(|e| e.to_string())?;
    assert!(convertir(&file("style.docx"), &file("style.odt")));
    for input in ["style.docx", "style.odt"] {
        let rtf = rtf_of(&file(input))?;
        for part in [
            r"\red255\green0\blue0",
            r"\qc",
            r"\paperw16838",
            r"\cf1 red",
        ] {
            assert!(rtf.contains(part), "{input}: {part} not in {rtf}");
        }
    }

    // PDF input: the large line becomes a heading and the image is kept
    assert!(convertir(&file("first.docx"), &file("source.pdf")));
    assert!(convertir(&file("source.pdf"), &file("from_pdf.md")));
    let md = read("from_pdf.md")?;
    assert!(md.contains("# Title"), "{md}");
    assert!(md.contains("data:image/"), "no image in {md}");
    std::fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

#[test]
fn test_doc_convertir_html_vers_md() {
    let out_dir = setup("test_doc_convertir_html_vers_md");
    let output = format!("{out_dir}/doc_html2md.md");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/html.html")),
            Path::new(&output)
        ),
        "HTML→MD failed"
    );
    assert_output(&output, "HTML→MD");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_txt_vers_pdf() {
    let out_dir = setup("test_doc_convertir_txt_vers_pdf");
    let output = format!("{out_dir}/doc_txt2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/txt.txt")),
            Path::new(&output)
        ),
        "TXT→PDF failed"
    );
    assert_output(&output, "TXT→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL TXT→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_convertir_txt_vers_html() {
    let out_dir = setup("test_doc_convertir_txt_vers_html");
    let output = format!("{out_dir}/doc_txt2html.html");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/txt.txt")),
            Path::new(&output)
        ),
        "TXT→HTML failed"
    );
    assert_output(&output, "TXT→HTML");
    assert_contient_texte(&output, "<", "TXT→HTML");
    cleanup(&output);
}

#[test]
fn test_doc_convertir_odt_vers_pdf() {
    let out_dir = setup("test_doc_convertir_odt_vers_pdf");
    let output = format!("{out_dir}/doc_odt2pdf.pdf");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/odt.odt")),
            Path::new(&output)
        ),
        "ODT→PDF failed"
    );
    assert_output(&output, "ODT→PDF");
    assert!(
        pdf_page_count(&output) > 0,
        "FAIL ODT→PDF — 0 pages in the produced PDF"
    );
    cleanup(&output);
}

#[test]
fn test_doc_convertir_odt_vers_html() {
    let out_dir = setup("test_doc_convertir_odt_vers_html");
    let output = format!("{out_dir}/doc_odt2html.html");
    cleanup(&output);
    assert!(
        crate::modules::doc::convertir(
            Path::new(&format!("{TEST_DOC}/odt.odt")),
            Path::new(&output)
        ),
        "ODT→HTML failed"
    );
    assert_output(&output, "ODT→HTML");
    assert_contient_texte(&output, "<", "ODT→HTML");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  DOC — format detection
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_doc_detecter_format_entree_md() {
    setup_tools();
    let fmt = crate::modules::doc::detecter_format_entree(Path::new(&format!("{TEST_DOC}/md.md")));
    println!("  format entree MD: {:?}", fmt);
}

#[test]
fn test_doc_detecter_format_entree_docx() {
    setup_tools();
    let fmt =
        crate::modules::doc::detecter_format_entree(Path::new(&format!("{TEST_DOC}/docx.docx")));
    println!("  format entree DOCX: {:?}", fmt);
}

#[test]
fn test_doc_detecter_format_entree_html() {
    setup_tools();
    let fmt =
        crate::modules::doc::detecter_format_entree(Path::new(&format!("{TEST_DOC}/html.html")));
    println!("  format entree HTML: {:?}", fmt);
}

#[test]
fn test_doc_detecter_format_sortie_pdf() {
    setup_tools();
    let fmt = crate::modules::doc::detecter_format_sortie(Path::new("output.pdf"));
    println!("  output format pdf: {:?}", fmt);
}

#[test]
fn test_doc_detecter_format_sortie_html() {
    setup_tools();
    let fmt = crate::modules::doc::detecter_format_sortie(Path::new("output.html"));
    println!("  output format html: {:?}", fmt);
}

// ═══════════════════════════════════════════════════════════════
//  DOC — PDF operations (page count checked at each step)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_doc_pdf_split() {
    let out_dir = setup("test_doc_pdf_split");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output_dir = format!("{out_dir}/pdf_split_pages");
    let _ = fs::remove_dir_all(&output_dir);
    let _ = fs::create_dir_all(&output_dir);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_split(Path::new(&input), Path::new(&output_dir));
    assert!(result.is_ok(), "pdf_split failed : {:?}", result);
    let fichiers: Vec<_> = fs::read_dir(&output_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert_eq!(
        fichiers.len(),
        pages_source,
        "FAIL pdf_split — {} files produced, {} pages expected (one per source page)",
        fichiers.len(),
        pages_source
    );
    for f in &fichiers {
        let p = f.path();
        let n = pdf_page_count(p.to_str().unwrap());
        assert_eq!(
            n, 1,
            "FAIL pdf_split — {:?} contains {n} pages instead of one",
            p
        );
    }
    let _ = fs::remove_dir_all(&output_dir);
}

#[test]
fn test_doc_pdf_merge() {
    let out_dir = setup("test_doc_pdf_merge");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_merged.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let p = Path::new(&input);
    let result = crate::modules::doc::pdf_merge(&[p, p], Path::new(&output));
    assert!(result.is_ok(), "pdf_merge failed : {:?}", result);
    assert_output(&output, "pdf merge");
    assert_pdf_pages(&output, pages_source * 2, "pdf merge (2 copies)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_rotate() {
    let out_dir = setup("test_doc_pdf_rotate");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_rot90.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_rotate(Path::new(&input), Path::new(&output), 90, None);
    assert!(result.is_ok(), "pdf_rotate 90 failed : {:?}", result);
    assert_output(&output, "pdf rotate 90°");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf rotate 90° (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_rotate_180() {
    let out_dir = setup("test_doc_pdf_rotate_180");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_rot180.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_rotate(Path::new(&input), Path::new(&output), 180, None);
    assert!(result.is_ok(), "pdf_rotate 180 failed : {:?}", result);
    assert_output(&output, "pdf rotate 180°");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf rotate 180° (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_rotate_pages_specifiques() {
    let out_dir = setup("test_doc_pdf_rotate_pages_specifiques");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_rot_p1.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let pages = vec![1u32];
    let result =
        crate::modules::doc::pdf_rotate(Path::new(&input), Path::new(&output), 90, Some(&pages));
    assert!(result.is_ok(), "pdf_rotate page 1 failed : {:?}", result);
    assert_output(&output, "pdf rotate page 1");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf rotate page 1 (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_compress() {
    let out_dir = setup("test_doc_pdf_compress");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_comp.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_compresser(Path::new(&input), Path::new(&output), 9);
    assert!(result.is_ok(), "pdf_compresser failed : {:?}", result);
    assert_output(&output, "pdf compress");
    assert_pdf_pages(&output, pages_source, "pdf compress (page count unchanged)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_crop() {
    let out_dir = setup("test_doc_pdf_crop");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_crop.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_crop(
        Path::new(&input),
        Path::new(&output),
        10.0,
        10.0,
        80.0,
        80.0,
        None,
    );
    assert!(result.is_ok(), "pdf_crop failed : {:?}", result);
    assert_output(&output, "pdf crop");
    assert_pdf_pages(&output, pages_source, "pdf crop (page count unchanged)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_organiser() {
    let out_dir = setup("test_doc_pdf_organiser");
    let output = format!("{out_dir}/doc_pdf_org.pdf");
    cleanup(&output);
    let result = crate::modules::doc::pdf_organiser(
        Path::new(&format!("{TEST_DOC}/pdf.pdf")),
        Path::new(&output),
        &[1],
    );
    assert!(result.is_ok(), "pdf_organiser failed : {:?}", result);
    assert_output(&output, "pdf organiser");
    assert_pdf_pages(&output, 1, "pdf organize (a single page selected)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_supprimer_pages() {
    let out_dir = setup("test_doc_pdf_supprimer_pages");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let merged = format!("{out_dir}/doc_pdf_for_del.pdf");
    cleanup(&merged);
    let p = Path::new(&input);
    let _ = crate::modules::doc::pdf_merge(&[p, p, p], Path::new(&merged));
    let pages_avant = pdf_page_count(&merged);

    let output = format!("{out_dir}/doc_pdf_del.pdf");
    cleanup(&output);
    let result =
        crate::modules::doc::pdf_supprimer_pages(Path::new(&merged), Path::new(&output), &[2]);
    assert!(result.is_ok(), "pdf_supprimer_pages failed : {:?}", result);
    assert_output(&output, "pdf supprimer page");
    assert_pdf_pages(&output, pages_avant - 1, "pdf delete page (one page fewer)");
    cleanup(&output);
    cleanup(&merged);
}

#[test]
fn test_doc_pdf_numeroter() {
    let out_dir = setup("test_doc_pdf_numeroter");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_num.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_numeroter(
        Path::new(&input),
        Path::new(&output),
        1,
        crate::modules::doc::PositionNumero::BasCentre,
        10.0,
    );
    assert!(result.is_ok(), "pdf_numeroter failed : {:?}", result);
    assert_output(&output, "pdf numbering");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf numbering (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_watermark() {
    let out_dir = setup("test_doc_pdf_watermark");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_wm.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_watermark(
        Path::new(&input),
        Path::new(&output),
        "TEST",
        40.0,
        0.3,
        None,
    );
    assert!(result.is_ok(), "pdf_watermark failed : {:?}", result);
    assert_output(&output, "pdf watermark");
    assert_pdf_pages(
        &output,
        pages_source,
        "pdf watermark (page count unchanged)",
    );
    cleanup(&output);
}

#[test]
fn test_doc_pdf_repair() {
    let out_dir = setup("test_doc_pdf_repair");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let output = format!("{out_dir}/doc_pdf_rep.pdf");
    cleanup(&output);
    let pages_source = pdf_page_count(&input);
    let result = crate::modules::doc::pdf_reparer(Path::new(&input), Path::new(&output));
    assert!(result.is_ok(), "pdf_reparer failed : {:?}", result);
    assert_output(&output, "pdf repair");
    assert_pdf_pages(&output, pages_source, "pdf repair (page count unchanged)");
    cleanup(&output);
}

#[test]
fn test_doc_pdf_protect_unlock() {
    let out_dir = setup("test_doc_pdf_protect_unlock");
    let input = format!("{TEST_DOC}/pdf.pdf");
    let protected = format!("{out_dir}/doc_pdf_prot.pdf");
    let unlocked = format!("{out_dir}/doc_pdf_unlk.pdf");
    cleanup(&protected);
    cleanup(&unlocked);
    let pages_source = pdf_page_count(&input);

    let result = crate::modules::doc::pdf_proteger(
        Path::new(&input),
        Path::new(&protected),
        "owner123",
        "user123",
        true,
        false,
    );
    assert!(result.is_ok(), "pdf_proteger failed : {:?}", result);
    assert_output(&protected, "pdf protect");

    let result = crate::modules::doc::pdf_dechiffrer(
        Path::new(&protected),
        Path::new(&unlocked),
        "owner123",
    );
    assert!(result.is_ok(), "pdf_dechiffrer failed : {:?}", result);
    assert_output(&unlocked, "pdf unlock");
    assert_pdf_pages(
        &unlocked,
        pages_source,
        "pdf protect+unlock (page count unchanged)",
    );

    cleanup(&protected);
    cleanup(&unlocked);
}

// ═══════════════════════════════════════════════════════════════
//  DOC — PDF regressions (content checked, not only page counts)
// ═══════════════════════════════════════════════════════════════
fn pdf_page_text(path: &str, page: u32) -> String {
    lopdf::Document::load(path)
        .unwrap_or_else(|e| panic!("PDF unreadable {path} : {e}"))
        .extract_text(&[page])
        .unwrap_or_else(|e| panic!("text extraction failed {path} page {page} : {e}"))
}

fn text_to_pdf(dir: &str, name: &str, content: &str) -> String {
    fs::create_dir_all(dir).expect("cannot create directory");
    let txt = format!("{dir}/{name}.txt");
    let pdf = format!("{dir}/{name}.pdf");
    fs::write(&txt, content).expect("cannot write text file");
    assert!(
        crate::modules::doc::convertir(Path::new(&txt), Path::new(&pdf)),
        "FAIL txt to pdf conversion for {txt}"
    );
    pdf
}

#[test]
fn test_doc_txt_to_pdf_accents_and_page_breaks() {
    let out_dir = setup("test_doc_txt_to_pdf_accents_and_page_breaks");
    let long_word = "é".repeat(300);
    let content = format!("Première page {long_word}\x0cDeuxième page\x0cTroisième page");
    let pdf = text_to_pdf(&out_dir, "accents", &content);
    assert!(
        pdf_page_count(&pdf) >= 3,
        "FAIL form feeds must start new pages"
    );
    assert!(
        pdf_page_text(&pdf, 1).contains("Premi"),
        "FAIL first page text missing"
    );
}

#[test]
fn test_doc_pdf_split_pages_keep_their_own_text() {
    let out_dir = setup("test_doc_pdf_split_pages_keep_their_own_text");
    let pdf = text_to_pdf(&out_dir, "three", "alpha\x0cbravo\x0ccharlie");
    let split_dir = format!("{out_dir}/split");
    let _ = fs::create_dir_all(&split_dir);
    let files = crate::modules::doc::pdf_split(Path::new(&pdf), Path::new(&split_dir))
        .expect("pdf_split failed");
    assert_eq!(files.len(), 3, "FAIL one file per page expected");
    let mut sorted = fs::read_dir(&split_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .collect::<Vec<_>>();
    sorted.sort();
    for (path, mot) in sorted.iter().zip(["alpha", "bravo", "charlie"]) {
        let p = path.to_str().unwrap();
        assert_eq!(pdf_page_count(p), 1, "FAIL split file must hold one page");
        assert!(
            pdf_page_text(p, 1).contains(mot),
            "FAIL split page {p} does not contain {mot}"
        );
    }
}

#[test]
fn test_doc_pdf_merge_keeps_order_and_same_stem_inputs() {
    let out_dir = setup("test_doc_pdf_merge_keeps_order_and_same_stem_inputs");
    let a = text_to_pdf(&format!("{out_dir}/a"), "same", "first\x0csecond");
    let b = text_to_pdf(&format!("{out_dir}/b"), "same", "third");
    let output = format!("{out_dir}/merged.pdf");
    crate::modules::doc::pdf_merge(&[Path::new(&a), Path::new(&b)], Path::new(&output))
        .expect("pdf_merge failed");
    assert_pdf_pages(&output, 3, "merge page count");
    for (page, mot) in [(1, "first"), (2, "second"), (3, "third")] {
        assert!(
            pdf_page_text(&output, page).contains(mot),
            "FAIL merged page {page} must contain {mot}"
        );
    }
}

#[test]
fn test_doc_pdf_protect_uses_aes256() {
    let out_dir = setup("test_doc_pdf_protect_uses_aes256");
    let pdf = text_to_pdf(&out_dir, "secret", "confidential");
    let protected = format!("{out_dir}/protected.pdf");
    crate::modules::doc::pdf_proteger(
        Path::new(&pdf),
        Path::new(&protected),
        "owner123",
        "user123",
        true,
        false,
    )
    .expect("pdf_proteger failed");
    let octets = fs::read(&protected).unwrap();
    let contient = |motif: &[u8]| octets.windows(motif.len()).any(|w| w == motif);
    assert!(
        contient(b"/V 5") && contient(b"/R 6"),
        "FAIL expected AES-256 (V5, R6)"
    );
    assert!(!contient(b"confidential"), "FAIL content must be encrypted");
}

#[test]
fn test_doc_pdf_overlay_wraps_original_content() {
    let out_dir = setup("test_doc_pdf_overlay_wraps_original_content");
    let pdf = text_to_pdf(&out_dir, "plain", "body");
    let output = format!("{out_dir}/numbered.pdf");
    crate::modules::doc::pdf_numeroter(
        Path::new(&pdf),
        Path::new(&output),
        1,
        crate::modules::doc::PositionNumero::BasCentre,
        12.0,
    )
    .expect("pdf_numeroter failed");
    let doc = lopdf::Document::load(&output).unwrap();
    let page_id = *doc.get_pages().get(&1).unwrap();
    let contenu = doc.get_page_content(page_id);
    let texte = String::from_utf8_lossy(&contenu);
    let q = texte.matches("\nq\n").count() + usize::from(texte.starts_with("q\n"));
    let big_q = texte.matches("\nQ\n").count();
    assert!(
        q >= 2 && q == big_q,
        "FAIL q/Q must be balanced and isolate the page content"
    );
}

// ═══════════════════════════════════════════════════════════════
//  ARCHIVE — zip, 7z, tar + extraction (content actually verified)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_archive_compresser_zip() {
    let out_dir = setup("test_archive_compresser_zip");
    let output = format!("{out_dir}/arc_test.zip");
    cleanup(&output);
    assert!(crate::modules::archive::compresser(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&output),
        "zip",
        6
    ));
    assert_output(&output, "archive zip");
    let file = fs::File::open(&output).unwrap();
    let archive = zip::ZipArchive::new(file)
        .unwrap_or_else(|e| panic!("FAIL zip archive — not a valid zip : {e}"));
    assert_eq!(
        archive.len(),
        1,
        "FAIL zip archive — {} entries, 1 expected",
        archive.len()
    );
    cleanup(&output);
}

#[test]
fn test_archive_compresser_7z() {
    let out_dir = setup("test_archive_compresser_7z");
    let output = format!("{out_dir}/arc_test.7z");
    cleanup(&output);
    assert!(crate::modules::archive::compresser(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&output),
        "7z",
        6
    ));
    assert_output(&output, "archive 7z");
    cleanup(&output);
}

#[test]
fn test_archive_compresser_tar() {
    let out_dir = setup("test_archive_compresser_tar");
    let output = format!("{out_dir}/arc_test.tar.gz");
    cleanup(&output);
    assert!(crate::modules::archive::compresser(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&output),
        "tar.gz",
        6
    ));
    assert_output(&output, "archive tar");
    cleanup(&output);
}

#[test]
fn test_archive_extraire_zip() {
    let out_dir = setup("test_archive_extraire_zip");
    let zip = format!("{out_dir}/arc_ext.zip");
    let dir = format!("{out_dir}/arc_ext_zip");
    cleanup(&zip);
    let _ = fs::remove_dir_all(&dir);
    assert!(crate::modules::archive::compresser(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&zip),
        "zip",
        6
    ));
    let _ = fs::create_dir_all(&dir);
    assert!(
        crate::modules::archive::extraire(Path::new(&zip), Path::new(&dir)),
        "zip extraction failed"
    );
    let extrait = Path::new(&dir).join("jpg.jpg");
    assert!(
        extrait.exists(),
        "FAIL extraction zip — jpg.jpg missing from the extracted folder"
    );
    let taille_extraite = fs::metadata(&extrait).unwrap().len();
    let taille_source = fs::metadata(format!("{TEST_PIC}/jpg.jpg")).unwrap().len();
    assert_eq!(
        taille_extraite, taille_source,
        "FAIL extraction zip — extracted file size differs from the source"
    );
    cleanup(&zip);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_archive_extraire_7z() {
    let out_dir = setup("test_archive_extraire_7z");
    let sz = format!("{out_dir}/arc_ext.7z");
    let dir = format!("{out_dir}/arc_ext_7z");
    cleanup(&sz);
    let _ = fs::remove_dir_all(&dir);
    assert!(crate::modules::archive::compresser(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&sz),
        "7z",
        6
    ));
    let _ = fs::create_dir_all(&dir);
    assert!(
        crate::modules::archive::extraire(Path::new(&sz), Path::new(&dir)),
        "7z extraction failed"
    );
    let extrait = Path::new(&dir).join("jpg.jpg");
    assert!(
        extrait.exists(),
        "FAIL extraction 7z — jpg.jpg missing from the extracted folder"
    );
    let taille_extraite = fs::metadata(&extrait).unwrap().len();
    let taille_source = fs::metadata(format!("{TEST_PIC}/jpg.jpg")).unwrap().len();
    assert_eq!(
        taille_extraite, taille_source,
        "FAIL extraction 7z — extracted file size differs from the source"
    );
    cleanup(&sz);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_archive_extraire_tar() {
    let out_dir = setup("test_archive_extraire_tar");
    let tar = format!("{out_dir}/arc_ext.tar.gz");
    let dir = format!("{out_dir}/arc_ext_tar");
    cleanup(&tar);
    let _ = fs::remove_dir_all(&dir);
    assert!(crate::modules::archive::compresser(
        Path::new(&format!("{TEST_PIC}/jpg.jpg")),
        Path::new(&tar),
        "tar.gz",
        6
    ));
    let _ = fs::create_dir_all(&dir);
    assert!(
        crate::modules::archive::extraire(Path::new(&tar), Path::new(&dir)),
        "tar extraction failed"
    );
    let extrait = Path::new(&dir).join("jpg.jpg");
    assert!(
        extrait.exists(),
        "FAIL extraction tar — jpg.jpg missing from the extracted folder"
    );
    let taille_extraite = fs::metadata(&extrait).unwrap().len();
    let taille_source = fs::metadata(format!("{TEST_PIC}/jpg.jpg")).unwrap().len();
    assert_eq!(
        taille_extraite, taille_source,
        "FAIL extraction tar — extracted file size differs from the source"
    );
    cleanup(&tar);
    let _ = fs::remove_dir_all(&dir);
}

// ═══════════════════════════════════════════════════════════════
//  RENAME (already real checks — unchanged)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_rename_find_replace() {
    let cfg = crate::modules::rename::RenameConfig {
        replace_enabled: true,
        find: "foo".into(),
        replace_with: "bar".into(),
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("foo_test.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "bar_test.jpg");
    println!("  rename find/replace: OK");
}

#[test]
fn test_rename_insert() {
    let cfg = crate::modules::rename::RenameConfig {
        insert_enabled: true,
        insert_text: "PREFIX_".into(),
        insert_pos: 0,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("test.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "PREFIX_test.jpg");
    println!("  rename insert: OK");
}

#[test]
fn test_rename_delete_range() {
    let cfg = crate::modules::rename::RenameConfig {
        delete_enabled: true,
        delete_from: 0,
        delete_count: 3,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("abctest.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "test.jpg");
    println!("  rename delete range: OK");
}

#[test]
fn test_rename_numbering_suffix() {
    let cfg = crate::modules::rename::RenameConfig {
        num_enabled: true,
        num_start: 1,
        num_step: 1,
        num_padding: 2,
        num_pos: crate::modules::rename::NumPos::Suffix,
        num_sep: "_".into(),
        ..Default::default()
    };
    let files = vec![
        std::path::PathBuf::from("photo.jpg"),
        std::path::PathBuf::from("photo.jpg"),
    ];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "photo_01.jpg");
    assert_eq!(previews[1].1, "photo_02.jpg");
    println!("  rename numbering suffix: OK");
}

#[test]
fn test_rename_numbering_prefix() {
    let cfg = crate::modules::rename::RenameConfig {
        num_enabled: true,
        num_start: 10,
        num_step: 2,
        num_padding: 3,
        num_pos: crate::modules::rename::NumPos::Prefix,
        num_sep: " - ".into(),
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("file.mp4")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "010 - file.mp4");
    println!("  rename numbering prefix: OK");
}

#[test]
fn test_rename_case_upper() {
    let cfg = crate::modules::rename::RenameConfig {
        case_enabled: true,
        case_mode: crate::modules::rename::CaseMode::Upper,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("hello world.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "HELLO WORLD.jpg");
    println!("  rename case upper: OK");
}

#[test]
fn test_rename_case_title() {
    let cfg = crate::modules::rename::RenameConfig {
        case_enabled: true,
        case_mode: crate::modules::rename::CaseMode::Title,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("hello world.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "Hello World.jpg");
    println!("  rename case title: OK");
}

#[test]
fn test_rename_ext_lower() {
    let cfg = crate::modules::rename::RenameConfig {
        ext_enabled: true,
        ext_mode: crate::modules::rename::ExtMode::Lower,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("FILE.JPG")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "FILE.jpg");
    println!("  rename ext lower: OK");
}

#[test]
fn test_rename_ext_replace() {
    let cfg = crate::modules::rename::RenameConfig {
        ext_enabled: true,
        ext_mode: crate::modules::rename::ExtMode::Replace,
        ext_new: "png".into(),
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("image.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "image.png");
    println!("  rename ext replace: OK");
}

#[test]
fn test_rename_strip_double_spaces() {
    let cfg = crate::modules::rename::RenameConfig {
        strip_double_spaces: true,
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("hello  world.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "hello world.jpg");
    println!("  rename strip double spaces: OK");
}

#[test]
fn test_rename_strip_chars() {
    let cfg = crate::modules::rename::RenameConfig {
        strip_chars: "!?#".into(),
        ..Default::default()
    };
    let files = vec![std::path::PathBuf::from("he!llo?wo#rld.jpg")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "helloworld.jpg");
    println!("  rename strip chars: OK");
}

#[test]
fn test_rename_no_change() {
    let cfg = crate::modules::rename::RenameConfig::default();
    let files = vec![std::path::PathBuf::from("unchanged.mp4")];
    let previews = crate::modules::rename::preview(&files, &cfg);
    assert_eq!(previews[0].1, "unchanged.mp4");
    println!("  rename no change: OK");
}

// ═══════════════════════════════════════════════════════════════
//  AUDIO — extraction from video (codec + duration verified)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_audio_extraire_depuis_mkv() {
    let out_dir = setup("test_audio_extraire_depuis_mkv");
    let input = format!("{TEST_VIDEO}/mkv.mkv");
    let output = format!("{out_dir}/audio_extrait.mkv");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::extraire(Path::new(&input), Path::new(&output)),
        "audio extract mkv",
    );
    assert_output(&output, "audio extract mkv");
    // extraire() only removes the video (-vn), the original audio codec must be kept.
    let codec_source = probe_stream_field(&input, "a:0", "codec_name");
    let codec_sortie = probe_stream_field(&output, "a:0", "codec_name");
    assert_eq!(
        codec_source, codec_sortie,
        "FAIL audio extract mkv — audio codec changed although -vn should not touch it"
    );
    assert_duree_preservee(&input, &output, "audio extract mkv");
    cleanup(&output);
}

#[test]
fn test_audio_extraire_depuis_mp4() {
    let out_dir = setup("test_audio_extraire_depuis_mp4");
    let input = format!("{TEST_VIDEO}/mp4.mp4");
    let output = format!("{out_dir}/audio_extrait_mp4.mkv");
    cleanup(&output);
    run_ffmpeg(
        || crate::modules::audio::extraire(Path::new(&input), Path::new(&output)),
        "audio extract mp4",
    );
    assert_output(&output, "audio extract mp4");
    let codec_source = probe_stream_field(&input, "a:0", "codec_name");
    let codec_sortie = probe_stream_field(&output, "a:0", "codec_name");
    assert_eq!(
        codec_source, codec_sortie,
        "FAIL audio extract mp4 — audio codec changed although -vn should not touch it"
    );
    assert_duree_preservee(&input, &output, "audio extract mp4");
    cleanup(&output);
}

// ═══════════════════════════════════════════════════════════════
//  VIDEO — conversions (codec actually checked according to target container)
// ═══════════════════════════════════════════════════════════════
#[test]
fn test_video_mkv_vers_webm() {
    let out_dir = setup("test_video_mkv_vers_webm");
    let input_str = format!("{TEST_VIDEO}/mkv.mkv");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_mkv2webm.webm");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "mkv→webm",
    );
    assert_output(&output, "mkv→webm");
    assert_video_codec(&output, "vp9", "mkv→webm");
    assert_duree_preservee(&input_str, &output, "mkv→webm");
    cleanup(&output);
}

#[test]
fn test_video_mkv_vers_mp4() {
    let out_dir = setup("test_video_mkv_vers_mp4");
    let input_str = format!("{TEST_VIDEO}/mkv.mkv");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_mkv2mp4.mp4");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "mkv→mp4",
    );
    assert_output(&output, "mkv→mp4");
    assert_video_codec(&output, "h264", "mkv→mp4");
    assert_duree_preservee(&input_str, &output, "mkv→mp4");
    cleanup(&output);
}

#[test]
fn test_video_mp4_vers_mkv() {
    let out_dir = setup("test_video_mp4_vers_mkv");
    let input_str = format!("{TEST_VIDEO}/mp4.mp4");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_mp42mkv.mkv");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "mp4→mkv",
    );
    assert_output(&output, "mp4→mkv");
    assert_video_codec(&output, "h264", "mp4→mkv");
    assert_duree_preservee(&input_str, &output, "mp4→mkv");
    cleanup(&output);
}

#[test]
fn test_video_webm_vers_mp4() {
    let out_dir = setup("test_video_webm_vers_mp4");
    let input_str = format!("{TEST_VIDEO}/webm.webm");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_webm2mp4.mp4");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "webm→mp4",
    );
    assert_output(&output, "webm→mp4");
    assert_video_codec(&output, "h264", "webm→mp4");
    assert_duree_preservee(&input_str, &output, "webm→mp4");
    cleanup(&output);
}

#[test]
fn test_video_copie_flux() {
    let out_dir = setup("test_video_copie_flux");
    let input_str = format!("{TEST_VIDEO}/mkv.mkv");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_copy.mp4");
    cleanup(&output);
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                true,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "copie flux",
    );
    assert_output(&output, "copie flux");
    // copie_flux=true → "-c copy", the source codec must be kept as is, not re-encoded.
    let codec_source = probe_stream_field(&input_str, "v:0", "codec_name");
    let codec_sortie = probe_stream_field(&output, "v:0", "codec_name");
    assert_eq!(
        codec_source, codec_sortie,
        "FAIL stream copy — video codec changed although -c copy should not re-encode"
    );
    assert_duree_preservee(&input_str, &output, "copie flux");
    cleanup(&output);
}

/// Builds a 1 s MKV with 1 video and 2 audio tracks to check track preservation.
fn creer_mkv_multi_audio(chemin: &str) {
    let status = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffmpeg())
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=1:size=160x120:rate=10",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=880:duration=1",
            "-map",
            "0:v",
            "-map",
            "1:a",
            "-map",
            "2:a",
            "-c:v",
            "libx264",
            "-y",
            chemin,
        ])
        .status()
        .expect("ffmpeg fixture spawn failed");
    assert!(status.success(), "FAIL fixture multi-audio mkv");
}

#[test]
fn test_video_copie_mkv_mkvmerge_garde_toutes_les_pistes() {
    let out_dir = setup("test_video_copie_mkv_mkvmerge");
    let input_str = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&input_str);
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_copy.mkv");
    assert!(
        crate::modules::video::utilise_mkvmerge(
            &input,
            Path::new(&output),
            true,
            false,
            &crate::modules::video::ConvertOpts::default(),
        ),
        "FAIL mkvmerge should handle mkv→mkv stream copy"
    );
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                true,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "mkvmerge copy",
    );
    assert_output(&output, "mkvmerge copy");
    assert!(
        probe_stream_field(&output, "a:1", "codec_name").is_some(),
        "FAIL mkvmerge copy — second audio track lost"
    );
}

#[test]
fn test_video_copie_mp4_garde_toutes_les_pistes_audio() {
    let out_dir = setup("test_video_copie_mp4_pistes");
    let input_str = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&input_str);
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_copy.mp4");
    assert!(
        !crate::modules::video::utilise_mkvmerge(
            &input,
            Path::new(&output),
            true,
            false,
            &crate::modules::video::ConvertOpts::default(),
        ),
        "FAIL mkvmerge must not handle mp4 output"
    );
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                true,
                false,
                1,
                "auto",
                "auto",
            )
        },
        "ffmpeg copy mp4",
    );
    assert_output(&output, "ffmpeg copy mp4");
    assert!(
        probe_stream_field(&output, "a:1", "codec_name").is_some(),
        "FAIL ffmpeg copy mp4 — second audio track lost"
    );
}

fn lancer_et_attendre(child: std::process::Child, context: &str) {
    let mut child = child;
    let status = child
        .wait()
        .unwrap_or_else(|e| panic!("{context} wait failed : {e:?}"));
    assert!(status.success(), "{context} code={:?}", status.code());
}

#[test]
fn test_video_crf_resize_et_filtre_langues() {
    let out_dir = setup("test_video_crf_resize");
    let source = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);
    let output = format!("{out_dir}/vid_crf.mp4");
    let opts = crate::modules::video::ConvertOpts {
        rate_mode: "crf".into(),
        crf: 28,
        height: 60,
        ..Default::default()
    };
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video_opts(
                &input,
                Path::new(&output),
                false,
                false,
                7,
                "h264",
                "software",
                false,
                &opts,
            )
        },
        "crf + resize",
    );
    assert_output(&output, "crf + resize");
    assert_eq!(
        probe_stream_field(&output, "v:0", "height").as_deref(),
        Some("60"),
        "FAIL resize — height not applied"
    );
}

#[test]
fn test_video_bitrate_et_gif() {
    let out_dir = setup("test_video_bitrate_gif");
    let source = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);
    let opts = crate::modules::video::ConvertOpts {
        rate_mode: "bitrate".into(),
        bitrate_kbps: 300,
        ..Default::default()
    };
    let mov = format!("{out_dir}/vid.mov");
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video_opts(
                &input,
                Path::new(&mov),
                false,
                false,
                7,
                "h264",
                "software",
                false,
                &opts,
            )
        },
        "bitrate mov",
    );
    assert_output(&mov, "bitrate mov");
    let gif = format!("{out_dir}/vid.gif");
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&gif),
                false,
                false,
                7,
                "auto",
                "auto",
            )
        },
        "gif",
    );
    assert_output(&gif, "gif");
    assert_video_codec(&gif, "gif", "gif");
}

#[test]
fn test_video_langues_audio_filtrees() {
    let out_dir = setup("test_video_langues");
    let source = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);
    let output = format!("{out_dir}/vid_one_audio.mkv");
    let opts = crate::modules::video::ConvertOpts {
        audio_langs: "und".into(),
        ..Default::default()
    };
    assert!(
        !crate::modules::video::utilise_mkvmerge(&input, Path::new(&output), true, false, &opts),
        "FAIL language filter must bypass mkvmerge"
    );
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video_opts(
                &input,
                Path::new(&output),
                true,
                false,
                4,
                "auto",
                "auto",
                false,
                &opts,
            )
        },
        "langues",
    );
    assert_output(&output, "langues");
}

#[test]
fn test_video_decoupe_miniature_et_fusion() {
    let out_dir = setup("test_video_decoupe");
    let source = format!("{out_dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);

    let coupe = format!("{out_dir}/cut.mkv");
    lancer_et_attendre(
        crate::modules::video::decouper(&input, Path::new(&coupe), "0", "0.5").expect("trim spawn"),
        "trim",
    );
    assert_output(&coupe, "trim");

    let jpg = format!("{out_dir}/thumb.jpg");
    lancer_et_attendre(
        crate::modules::video::miniature(&input, Path::new(&jpg), "0.5").expect("thumb spawn"),
        "thumbnail",
    );
    assert_output(&jpg, "thumbnail");

    let fusion = format!("{out_dir}/merged.mkv");
    let (child, liste) =
        crate::modules::video::fusionner(&[input.clone(), input.clone()], Path::new(&fusion))
            .expect("merge spawn");
    lancer_et_attendre(child, "merge");
    let _ = fs::remove_file(liste);
    assert_output(&fusion, "merge");
    let d_src = crate::utils::get_duration_secs(&input).unwrap_or(0.0);
    let d_out = crate::utils::get_duration_secs(Path::new(&fusion)).unwrap_or(0.0);
    assert!(
        d_out > d_src * 1.8,
        "FAIL merge — duration {d_out} vs {d_src}"
    );
}

#[test]
fn test_video_sous_titres_et_mux() {
    let out_dir = setup("test_video_sous_titres");
    let source = format!("{out_dir}/film.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);
    fs::write(
        format!("{out_dir}/film.fr.srt"),
        "1\n00:00:00,000 --> 00:00:00,800\nBonjour\n",
    )
    .expect("write srt");

    let externes = crate::modules::video::trouver_pistes_externes(&input);
    assert_eq!(externes.len(), 1, "FAIL mux — external srt not found");
    let muxe = format!("{out_dir}/film_oxytools.mkv");
    lancer_et_attendre(
        crate::modules::video::ajouter_pistes(&input, &externes, Path::new(&muxe))
            .expect("mux spawn"),
        "mux",
    );
    assert!(
        probe_stream_field(&muxe, "s:0", "codec_name").is_some(),
        "FAIL mux — subtitle track missing"
    );

    let srt = format!("{out_dir}/extracted.srt");
    lancer_et_attendre(
        crate::modules::video::extraire_sous_titres(Path::new(&muxe), Path::new(&srt))
            .expect("extract spawn")
            .0,
        "sub extract",
    );
    assert_output(&srt, "sub extract");

    let brule = format!("{out_dir}/burned.mp4");
    lancer_et_attendre(
        crate::modules::video::incruster_sous_titres(Path::new(&muxe), Path::new(&brule))
            .expect("burn spawn"),
        "sub burn",
    );
    assert_output(&brule, "sub burn");
}

#[test]
fn test_video_codecs_disponibles() {
    setup_tools();
    let liste = crate::modules::video::codecs_et_accelerations_disponibles();
    assert_eq!(
        liste.len(),
        4,
        "FAIL codecs_disponibles — 4 codecs expected (h264/hevc/av1/vp9)"
    );
    for (codec, accels) in &liste {
        // "software" must always be offered, whatever hardware is detected.
        assert!(
            accels.contains(&"software"),
            "FAIL codecs_disponibles — {} has no software option",
            codec
        );
        println!("  {} : {:?}", codec, accels);
    }
}

#[test]
fn test_video_codec_hevc_explicite() {
    let out_dir = setup("test_video_codec_hevc_explicite");
    let input_str = format!("{TEST_VIDEO}/mkv.mkv");
    let input = std::path::PathBuf::from(&input_str);
    let output = format!("{out_dir}/vid_hevc.mp4");
    cleanup(&output);
    // Codec explicitly chosen by the user (software, for a result that is
    // reproducible regardless of the GPU of the machine running the test).
    run_ffmpeg(
        || {
            crate::modules::video::traiter_video(
                &input,
                Path::new(&output),
                false,
                false,
                4,
                "hevc",
                "software",
            )
        },
        "hevc explicite",
    );
    assert_output(&output, "hevc explicite");
    assert_video_codec(&output, "hevc", "explicit hevc (user choice respected)");
    cleanup(&output);
}

fn placeholders(s: &str) -> usize {
    s.matches("{}").count()
}

#[test]
fn test_lang_anglais_complet() {
    let en = crate::lang::LANGUAGES[0]
        .source
        .parse::<toml::Table>()
        .expect("en.toml must be valid TOML");
    for key in crate::lang::KEYS {
        let value = en.get(*key).and_then(|v| v.as_str());
        assert!(
            value.is_some_and(|v| !v.is_empty()),
            "en.toml: missing or empty key `{key}`"
        );
    }
}

#[test]
fn test_lang_traductions_coherentes() {
    let en = crate::lang::LANGUAGES[0]
        .source
        .parse::<toml::Table>()
        .expect("en.toml must be valid TOML");
    for language in crate::lang::LANGUAGES {
        let table = language
            .source
            .parse::<toml::Table>()
            .unwrap_or_else(|e| panic!("{}.toml is not valid TOML: {e}", language.id));
        for (key, value) in &table {
            assert!(
                crate::lang::KEYS.contains(&key.as_str()),
                "{}.toml: unknown key `{key}`",
                language.id
            );
            let translated = value.as_str().unwrap_or_default();
            let reference = en.get(key).and_then(|v| v.as_str()).unwrap_or_default();
            assert_eq!(
                placeholders(translated),
                placeholders(reference),
                "{}.toml: `{key}` must keep the same number of {{}} placeholders as en.toml",
                language.id
            );
        }
    }
}

#[test]
fn test_workflow_chains_ico_png_pdf() {
    let dir = std::env::temp_dir().join("oxytools_test_workflow");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let ico = dir.join("icon.ico");
    image::RgbaImage::from_pixel(32, 32, image::Rgba([200, 30, 30, 128]))
        .save(&ico)
        .expect("test icon");

    let ctx = eframe::egui::Context::default();
    let mut app = crate::app_state::OxytoolsApp {
        custom_config_dir: Some(dir.clone()),
        current_files: vec![ico.clone()],
        format_choisi: "png".into(),
        ..Default::default()
    };
    app.add_step("image", "Convert");
    app.format_choisi = "pdf".into();
    app.pdf_owner_pass = "not-to-be-saved".into();
    app.add_step("image", "Convert");
    app.format_choisi = "webp".into();

    app.workflow.name = "ico to pdf".into();
    app.save_preset();
    let saved = std::fs::read_to_string(dir.join("workflows.toml")).expect("presets file");
    assert!(!saved.contains("not-to-be-saved"));
    app.workflow.presets.clear();
    app.load_presets();
    app.workflow.steps = app.workflow.presets[0].steps.clone();

    app.start_workflow(&ctx);
    let start = std::time::Instant::now();
    while app.workflow.run.is_some() {
        assert!(start.elapsed().as_secs() < 30, "workflow did not finish");
        std::thread::sleep(std::time::Duration::from_millis(20));
        app.advance_workflow(&ctx);
    }

    assert_eq!(app.workflow.message, app.lang.wf_done);
    assert_eq!(app.current_files, vec![ico]);
    assert_eq!(app.format_choisi, "webp");
    let pdf = dir.join("icon_oxytools_oxytools.pdf");
    assert_eq!(pdf_page_count(pdf.to_str().expect("utf-8 path")), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_archive_convert_writes_next_to_source() {
    let dir = std::env::temp_dir().join("oxytools_test_archive_convert");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let text = dir.join("note.txt");
    std::fs::write(&text, "hello").expect("test file");
    let zip = dir.join("note.zip");
    assert!(crate::modules::archive::compresser(&text, &zip, "zip", 6));

    let output = dir.join("note_oxytools.7z");
    assert!(crate::modules::archive::convertir(&zip, &output, "7z"));
    let extracted = dir.join("out");
    assert!(crate::modules::archive::extraire(&output, &extracted));
    assert_eq!(
        std::fs::read_to_string(extracted.join("note.txt")).expect("extracted file"),
        "hello"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "full")]
#[test]
fn test_workflow_tag_button_sets_the_edited_step() {
    use crate::app_state::ModuleType;
    let dir = std::env::temp_dir().join("oxytools_test_workflow_edit");
    let mut app = crate::app_state::OxytoolsApp {
        custom_config_dir: Some(dir.clone()),
        module_actif: ModuleType::Workflow,
        tag_edit_val: "kept".into(),
        ..Default::default()
    };
    app.add_step("tag", "watched");
    app.edit_step(0);
    assert!(app.module_actif == ModuleType::Tag);
    app.tag_edit_val = "for the step".into();
    app.tag_clicked("nfo_poster");
    assert!(app.module_actif == ModuleType::Workflow);
    assert_eq!(app.workflow.steps[0].action(), "nfo_poster");
    assert_eq!(app.workflow.steps[0].text("tag_edit_val"), "for the step");
    assert_eq!(app.tag_edit_val, "kept");

    app.edit_step(0);
    app.close_edit();
    assert_eq!(app.workflow.steps[0].action(), "nfo_poster");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "full")]
#[test]
fn test_workflow_scrap_button_sets_the_edited_step() {
    let dir = std::env::temp_dir().join("oxytools_test_workflow_scrap");
    let mut app = crate::app_state::OxytoolsApp {
        custom_config_dir: Some(dir.clone()),
        ..Default::default()
    };
    assert!(!app.record_scrap("movie"));
    app.add_step("scrap", "movie");
    app.edit_step(0);
    assert!(app.record_scrap("series"));
    assert_eq!(app.workflow.steps[0].module, "scrap");
    assert_eq!(app.workflow.steps[0].action(), "series");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "full")]
#[test]
fn test_workflow_scrap_auto_match() {
    use crate::modules::scrap::ScrapeResult;
    use crate::workflow::scrap_step::{confident_match, split_year};
    assert_eq!(
        split_year("Alien.1979.1080p.BluRay"),
        ("Alien".to_string(), Some("1979".to_string()))
    );
    assert_eq!(split_year("1917"), ("1917".to_string(), None));
    let film = |date: &str| ScrapeResult {
        title: "Alien".into(),
        release_date: date.into(),
        ..Default::default()
    };
    let results = [film("1979-05-25"), film("2003-01-01")];
    assert!(confident_match(&results, "alien", Some("1979")).is_some());
    assert!(confident_match(&results, "alien", None).is_none());
    assert!(confident_match(&results, "aliens", Some("1979")).is_none());
}

#[test]
fn test_workflow_runs_backup_and_multi_without_files() {
    let dir = std::env::temp_dir().join("oxytools_test_workflow_folders");
    let _ = std::fs::remove_dir_all(&dir);
    let source = dir.join("source");
    let parent = dir.join("parent");
    std::fs::create_dir_all(&source).expect("source dir");
    std::fs::create_dir_all(parent.join("album")).expect("subfolder");
    std::fs::create_dir_all(dir.join("dest")).expect("dest dir");
    std::fs::write(source.join("a.txt"), "a").expect("source file");
    std::fs::write(parent.join("album").join("b.txt"), "b").expect("sub file");

    let ctx = eframe::egui::Context::default();
    let mut app = crate::app_state::OxytoolsApp {
        module_actif: crate::app_state::ModuleType::Archive,
        archive_action: "backup".into(),
        archive_backup_source: source.to_string_lossy().into_owned(),
        archive_backup_dest: dir.join("dest").to_string_lossy().into_owned(),
        format_choisi: "zip".into(),
        ..Default::default()
    };
    app.add_step("archive", "backup");
    app.archive_multi_source = parent.to_string_lossy().into_owned();
    app.add_step("archive", "multi");

    app.start_workflow(&ctx);
    let start = std::time::Instant::now();
    while app.workflow.run.is_some() {
        assert!(start.elapsed().as_secs() < 30, "workflow did not finish");
        std::thread::sleep(std::time::Duration::from_millis(20));
        app.advance_workflow(&ctx);
    }

    assert_eq!(app.workflow.message, app.lang.wf_done);
    assert!(parent.join("album.zip").exists());
    assert!(app.current_files.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_workflow_records_and_runs_rename() {
    let dir = std::env::temp_dir().join("oxytools_test_workflow_rename");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    let ctx = eframe::egui::Context::default();
    let mut app = crate::app_state::OxytoolsApp {
        custom_config_dir: Some(dir.clone()),
        ..Default::default()
    };
    app.rename_cfg.replace_enabled = true;
    app.rename_cfg.find = "old".into();
    app.rename_cfg.replace_with = "new".into();
    app.add_step("rename", "apply");
    app.workflow.name = "rename".into();
    app.save_preset();
    app.workflow.presets.clear();
    app.load_presets();
    app.workflow.steps = app.workflow.presets[0].steps.clone();
    app.rename_cfg = Default::default();

    let file = dir.join("old.txt");
    std::fs::write(&file, "x").expect("test file");
    app.current_files = vec![file];
    app.start_workflow(&ctx);
    app.advance_workflow(&ctx);

    assert_eq!(app.workflow.message, app.lang.wf_done);
    assert_eq!(app.current_files, vec![dir.join("new.txt")]);
    assert!(dir.join("new.txt").exists());
    assert!(!app.rename_cfg.replace_enabled);
    let _ = std::fs::remove_dir_all(&dir);
}

// ═══════════════════════════════════════════════════════════════
//  AUDIO / VIDEO — regressions
// ═══════════════════════════════════════════════════════════════
fn ffmpeg_fixture(args: &[&str]) {
    setup_tools();
    let status = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffmpeg())
        .args(["-nostdin", "-v", "error", "-y"])
        .args(args)
        .status()
        .expect("ffmpeg fixture spawn failed");
    assert!(status.success(), "FAIL fixture {args:?}");
}

#[test]
fn test_audio_extraire_pcm_et_alac() {
    let dir = setup("test_audio_extraire_pcm_alac");
    for (codec, extension) in [("pcm_s24le", "wav"), ("alac", "m4a")] {
        let source = format!("{dir}/{codec}.mkv");
        ffmpeg_fixture(&["-f", "lavfi", "-i", "sine=d=1", "-c:a", codec, &source]);
        let found = crate::modules::audio::detecter_extension(Path::new(&source));
        assert_eq!(found, extension);
        let output = format!("{dir}/{codec}_out.{found}");
        lancer_et_attendre(
            crate::modules::audio::extraire(Path::new(&source), Path::new(&output))
                .expect("extract spawn"),
            codec,
        );
        assert_eq!(
            probe_stream_field(&output, "a:0", "codec_name").as_deref(),
            Some(codec)
        );
    }
}

#[test]
fn test_audio_pochette_et_tags_conserves() {
    let dir = setup("test_audio_pochette");
    let cover = format!("{dir}/cover.jpg");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "color=red:s=640x640",
        "-frames:v",
        "1",
        &cover,
    ]);
    let source = format!("{dir}/source.mp3");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "sine=d=1",
        "-i",
        &cover,
        "-map",
        "0",
        "-map",
        "1",
        "-c:v",
        "copy",
        "-disposition:v",
        "attached_pic",
        "-metadata",
        "title=Titre",
        &source,
    ]);
    let mut input = source;
    // The last round reads the tags and cover back from an Ogg file.
    for name in ["a.mp3", "a.m4a", "a.flac", "a.ogg", "a.opus"] {
        let output = format!("{dir}/{name}");
        lancer_et_attendre(
            crate::modules::audio::convertir(Path::new(&input), Path::new(&output), 2)
                .expect("convert spawn"),
            name,
        );
        let streams = crate::utils::probe_streams(Path::new(&output));
        assert!(
            streams.iter().any(|s| s.attached_pic && s.codec == "mjpeg"),
            "FAIL {name} — cover lost"
        );
        assert_eq!(streams.len(), 2, "FAIL {name} — unexpected streams");
        let tags = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffprobe())
            .args([
                "-v",
                "error",
                "-show_entries",
                "format_tags:stream_tags",
                &output,
            ])
            .output()
            .expect("ffprobe");
        assert!(
            String::from_utf8_lossy(&tags.stdout).contains("Titre"),
            "FAIL {name} — title lost"
        );
        if name == "a.ogg" {
            input = output;
        }
    }
}

#[test]
fn test_audio_wav_garde_la_profondeur() {
    let dir = setup("test_audio_wav_profondeur");
    let source = format!("{dir}/s24.flac");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "sine=d=1",
        "-sample_fmt",
        "s32",
        "-bits_per_raw_sample",
        "24",
        &source,
    ]);
    let output = format!("{dir}/s24.wav");
    lancer_et_attendre(
        crate::modules::audio::convertir(Path::new(&source), Path::new(&output), 2)
            .expect("convert spawn"),
        "wav",
    );
    assert_eq!(
        probe_stream_field(&output, "a:0", "codec_name").as_deref(),
        Some("pcm_s24le")
    );
}

#[test]
fn test_video_audio_51_et_sous_titres_mp4() {
    let dir = setup("test_video_51");
    let srt = format!("{dir}/s.srt");
    fs::write(&srt, "1\n00:00:00,000 --> 00:00:00,800\nBonjour\n").expect("write srt");
    let source = format!("{dir}/source.mp4");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc=d=1:s=320x240",
        "-f",
        "lavfi",
        "-i",
        "sine=d=1",
        "-i",
        &srt,
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p10le",
        "-c:a",
        "ac3",
        "-ac",
        "6",
        "-c:s",
        "mov_text",
        &source,
    ]);
    for (name, audio) in [("o.mkv", "ac3"), ("o.mp4", "ac3"), ("o.webm", "opus")] {
        let output = format!("{dir}/{name}");
        lancer_et_attendre(
            crate::modules::video::traiter_video_opts(
                Path::new(&source),
                Path::new(&output),
                false,
                false,
                8,
                "h264",
                "software",
                false,
                &Default::default(),
            )
            .map(vider_stderr)
            .expect("convert spawn"),
            name,
        );
        assert_eq!(
            probe_stream_field(&output, "a:0", "codec_name").as_deref(),
            Some(audio),
            "FAIL {name} — audio codec"
        );
    }
    assert_eq!(
        probe_stream_field(&format!("{dir}/o.mkv"), "v:0", "pix_fmt").as_deref(),
        Some("yuv420p")
    );
    assert_eq!(
        probe_stream_field(&format!("{dir}/o.mkv"), "s:0", "codec_name").as_deref(),
        Some("subrip")
    );

    let burned = format!("{dir}/L'été [1], a;b.mkv");
    fs::copy(format!("{dir}/o.mkv"), &burned).expect("copy");
    let output = format!("{dir}/burned.mp4");
    lancer_et_attendre(
        crate::modules::video::incruster_sous_titres(Path::new(&burned), Path::new(&output))
            .map(vider_stderr)
            .expect("burn spawn"),
        "burn with punctuation",
    );
}

/// ffmpeg blocks once its stderr pipe is full and nobody reads it.
fn vider_stderr(mut child: std::process::Child) -> std::process::Child {
    if let Some(mut stderr) = child.stderr.take() {
        std::thread::spawn(move || std::io::copy(&mut stderr, &mut std::io::sink()));
    }
    child
}

#[test]
fn test_video_refus_explicites() {
    let dir = setup("test_video_refus");
    let source = format!("{dir}/src_multi.mkv");
    creer_mkv_multi_audio(&source);
    let input = std::path::PathBuf::from(&source);

    use crate::modules::video::{ConvertOpts, apercu_commande, fusionner, plage_decoupe};
    assert!(plage_decoupe("1h30", "", None).is_err());
    assert!(plage_decoupe("10", "5", None).is_err());
    assert_eq!(plage_decoupe("1:00", "90", None), Ok((60.0, Some(30.0))));

    let other = format!("{dir}/other.webm");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "testsrc=d=1:s=64x64",
        "-c:v",
        "libvpx-vp9",
        &other,
    ]);
    assert!(
        fusionner(
            &[input.clone(), other.into()],
            Path::new(&format!("{dir}/m.mkv"))
        )
        .is_err()
    );

    let tagged = format!("{dir}/tagged.mkv");
    ffmpeg_fixture(&[
        "-i",
        &source,
        "-map",
        "0",
        "-c",
        "copy",
        "-metadata:s:a:0",
        "language=fre",
        "-metadata:s:a:1",
        "language=eng",
        &tagged,
    ]);
    let preview = |langs: &str| {
        apercu_commande(
            Path::new(&tagged),
            Path::new("o.mp4"),
            true,
            4,
            "auto",
            "software",
            false,
            &ConvertOpts {
                audio_langs: langs.into(),
                ..Default::default()
            },
        )
    };
    assert!(preview("fr").contains("-map 0:1"));
    assert!(!preview("fr").contains("-map 0:2"));
    assert!(preview("de").contains("no audio track matches"));
}

#[test]
fn test_ffmpeg_erreur_et_annulation() {
    let dir = setup("test_ffmpeg_erreur");
    let progress = crate::utils::Progress::default();
    let pids = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let child = crate::modules::audio::extraire(
        Path::new(&format!("{dir}/absent.mkv")),
        Path::new(&format!("{dir}/o.mka")),
    )
    .expect("spawn");
    let error = crate::utils::wait_ffmpeg_with_progress(child, None, &progress, &pids)
        .expect_err("missing input");
    assert!(error.contains("No such file"), "FAIL error detail: {error}");

    let child = crate::modules::audio::extraire(
        Path::new(&format!("{TEST_VIDEO}/mkv.mkv")),
        Path::new(&format!("{dir}/o.mka")),
    )
    .expect("spawn");
    let cancel = {
        let pids = std::sync::Arc::clone(&pids);
        std::thread::spawn(move || {
            while pids.lock().expect("pids").is_empty() {
                std::thread::yield_now();
            }
            pids.lock().expect("pids").clear();
        })
    };
    let result = crate::utils::wait_ffmpeg_with_progress(child, None, &progress, &pids);
    cancel.join().expect("cancel thread");
    assert_eq!(result, Err(crate::utils::CANCELLED.to_string()));
}

#[test]
fn test_video_pochette_gardee() {
    let dir = setup("test_video_pochette");
    let cover = format!("{dir}/cover.jpg");
    ffmpeg_fixture(&[
        "-f",
        "lavfi",
        "-i",
        "color=red:s=200x200",
        "-frames:v",
        "1",
        &cover,
    ]);
    let plain = format!("{dir}/plain.mkv");
    creer_mkv_multi_audio(&plain);
    let source = format!("{dir}/covered.mkv");
    ffmpeg_fixture(&[
        "-i",
        &plain,
        "-map",
        "0",
        "-c",
        "copy",
        "-attach",
        &cover,
        "-metadata:s:t",
        "mimetype=image/jpeg",
        "-metadata:s:t",
        "filename=cover.jpg",
        &source,
    ]);

    let check = |output: &str, pictures: usize| {
        let streams = crate::utils::probe_streams(Path::new(output));
        let videos = streams.iter().filter(|s| s.kind == "video");
        let (covers, real): (Vec<_>, Vec<_>) = videos.partition(|s| s.attached_pic);
        assert_eq!(real.len(), 1, "FAIL {output} — video tracks");
        assert_eq!(covers.len(), pictures, "FAIL {output} — covers");
    };
    for (name, copy, pictures) in [
        ("e.mkv", false, 1),
        ("e.mp4", false, 1),
        ("c.mp4", true, 1),
        ("e.webm", false, 0),
    ] {
        let output = format!("{dir}/{name}");
        let child = crate::modules::video::traiter_video_opts(
            Path::new(&source),
            Path::new(&output),
            copy,
            false,
            8,
            "auto",
            "software",
            false,
            &Default::default(),
        )
        .map(vider_stderr)
        .expect("convert spawn");
        lancer_et_attendre(child, name);
        crate::modules::video::nettoyer_pochettes(Path::new(&output));
        check(&output, pictures);
    }

    let cut = format!("{dir}/cut.mkv");
    let child = crate::modules::video::decouper(Path::new(&source), Path::new(&cut), "0", "0.5")
        .map(vider_stderr)
        .expect("trim spawn");
    lancer_et_attendre(child, "trim");
    check(&cut, 1);

    let merged = format!("{dir}/merged.mkv");
    let inputs = [source.clone().into(), source.clone().into()];
    let (child, list) =
        crate::modules::video::fusionner(&inputs, Path::new(&merged)).expect("merge spawn");
    lancer_et_attendre(vider_stderr(child), "merge");
    let _ = fs::remove_file(list);
    check(&merged, 1);

    let burned = format!("{dir}/burned.mkv");
    fs::write(
        format!("{dir}/s.srt"),
        "1\n00:00:00,000 --> 00:00:00,800\nHi\n",
    )
    .expect("srt");
    let subbed = format!("{dir}/subbed.mkv");
    ffmpeg_fixture(&[
        "-i",
        &source,
        "-i",
        &format!("{dir}/s.srt"),
        "-map",
        "0:V",
        "-map",
        "0:a",
        "-map",
        "1",
        "-c",
        "copy",
        "-attach",
        &cover,
        "-metadata:s:t",
        "mimetype=image/jpeg",
        &subbed,
    ]);
    let child =
        crate::modules::video::incruster_sous_titres(Path::new(&subbed), Path::new(&burned))
            .map(vider_stderr)
            .expect("burn spawn");
    lancer_et_attendre(child, "burn");
    check(&burned, 1);
}

#[test]
fn test_video_langues_du_mux_et_toutes_les_pistes_srt() {
    let dir = setup("test_video_srt");
    let film = format!("{dir}/film.mkv");
    creer_mkv_multi_audio(&film);
    for (name, text) in [("film.fr.srt", "Bonjour"), ("film.en.srt", "Hello")] {
        fs::write(
            format!("{dir}/{name}"),
            format!("1\n00:00:00,000 --> 00:00:00,800\n{text}\n"),
        )
        .expect("srt");
    }
    let film = Path::new(&film);
    let externes = crate::modules::video::trouver_pistes_externes(film);
    let muxed = format!("{dir}/muxed.mkv");
    lancer_et_attendre(
        crate::modules::video::ajouter_pistes(film, &externes, Path::new(&muxed)).expect("mux"),
        "mux",
    );
    let languages: Vec<String> = crate::utils::probe_streams(Path::new(&muxed))
        .into_iter()
        .filter(|s| s.kind == "subtitle")
        .map(|s| s.language)
        .collect();
    assert_eq!(languages, ["eng", "fre"]);

    let srt = format!("{dir}/film_oxytools.srt");
    let (child, others) =
        crate::modules::video::extraire_sous_titres(Path::new(&muxed), Path::new(&srt))
            .expect("extract spawn");
    lancer_et_attendre(vider_stderr(child), "extract");
    assert_eq!(others, [Path::new(&dir).join("film_oxytools.2.fre.srt")]);
    assert!(fs::read_to_string(&srt).expect("srt").contains("Hello"));
    assert!(
        fs::read_to_string(&others[0])
            .expect("srt")
            .contains("Bonjour")
    );
}

#[cfg(feature = "full")]
#[test]
fn test_jobs_video_sans_ecrasement() {
    use crate::app_state::{ModuleType, OxytoolsApp};
    let dir = setup("test_jobs_sans_ecrasement");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    let source = format!("{dir}/film.mkv");
    creer_mkv_multi_audio(&source);
    let previous = format!("{dir}/film_oxytools.mp4");
    fs::write(&previous, "old result").expect("write");

    let run = |action: &str| {
        let mut app = OxytoolsApp {
            module_actif: ModuleType::Video,
            video_action: action.into(),
            format_choisi: "mp4".into(),
            video_accel: "software".into(),
            current_files: vec![source.clone().into()],
            ..Default::default()
        };
        app.lancer_batch(Default::default());
        while *app.completed_jobs.lock().expect("done") < 1 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        app.batch_outputs.lock().expect("outputs").clone()
    };
    assert_eq!(
        run("Convert"),
        [Path::new(&dir).join("film_oxytools_2.mp4")]
    );
    assert_eq!(fs::read_to_string(&previous).expect("read"), "old result");

    // No subtitle to extract: the failed job leaves nothing behind.
    assert!(run("sub_extract").is_empty());
    assert!(!Path::new(&format!("{dir}/film_oxytools.srt")).exists());
}
