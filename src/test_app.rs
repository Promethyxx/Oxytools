// Tests of the interface, the job dispatcher, the settings file and the MKV tags.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::{App, egui};

use crate::app_state::{ModuleType, OxytoolsApp};
use crate::modules::{scrap, tag};

mod doc;
mod jobs;
mod pictures;
mod rename;
mod safety;
mod tabs;

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// A clean folder that belongs to a single test.
fn folder(name: &str) -> std::io::Result<PathBuf> {
    crate::test::setup_tools();
    let dir = std::env::temp_dir().join(format!("oxytools_test_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn copy(fixture: &str, dir: &Path, name: &str) -> std::io::Result<PathBuf> {
    let target = dir.join(name);
    std::fs::copy(Path::new("tests").join(fixture), &target)?;
    Ok(target)
}

fn app(dir: &Path) -> OxytoolsApp {
    OxytoolsApp {
        custom_config_dir: Some(dir.to_path_buf()),
        ..OxytoolsApp::default()
    }
}

/// Runs the queued files to the end and returns the number of failures.
fn run(app: &mut OxytoolsApp) -> Result<usize, String> {
    let total = app.current_files.len();
    app.lancer_batch(egui::Context::default());
    let start = Instant::now();
    loop {
        let done = app.exec.batch.lock().completed;
        if done >= total {
            return Ok(app.exec.batch.lock().failures);
        }
        if start.elapsed() > Duration::from_secs(120) {
            return Err("jobs did not finish".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn every_tab_is_drawn_for_every_action() -> Outcome {
    let dir = folder("tabs")?;
    let files = vec![
        copy("pic/jpg.jpg", &dir, "photo.jpg")?,
        copy("doc/pdf.pdf", &dir, "paper.pdf")?,
        copy("video/mkv.mkv", &dir, "clip.mkv")?,
    ];
    let mut app = app(&dir);
    app.view.tutorial_hidden = true;
    let ctx = egui::Context::default();
    let mut frame = eframe::Frame::_new_kittest();
    let mut draw = |app: &mut OxytoolsApp| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1400.0, 3000.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| app.ui(ui, &mut frame));
        output.textures_delta.clear();
        output.shapes.len()
    };
    draw(&mut app);
    app.view.tutorial_page = None;

    let tabs: &[(ModuleType, &[&str])] = &[
        (
            ModuleType::Archive,
            &["compress", "extract", "convert", "multi", "backup"],
        ),
        (ModuleType::Audio, &["Convert", "extract", "volume"]),
        (
            ModuleType::Doc,
            &[
                "Convert",
                "pdf_split",
                "pdf_merge",
                "pdf_rotate",
                "pdf_compress",
                "pdf_crop",
                "pdf_organize",
                "pdf_delete_pages",
                "pdf_numbers",
                "pdf_protect",
                "pdf_unlock",
                "pdf_repair",
                "pdf_watermark",
                "pdf_annotate",
                "pdf_sign",
            ],
        ),
        (
            ModuleType::Image,
            &[
                "Convert",
                "resize",
                "rotate",
                "crop",
                "exif",
                "watermark",
                "meme",
                "upscale",
                "html_to_image",
                "exif",
                "compress",
            ],
        ),
        (
            ModuleType::Rename,
            &[
                "replace",
                "insert",
                "delete",
                "numbering",
                "case",
                "clean",
                "extension",
            ],
        ),
        (
            ModuleType::Scrapper,
            &["search", "rename", "library", "keys"],
        ),
        (
            ModuleType::Tag,
            &["nfo", "title", "fields", "tracks", "chapters"],
        ),
        (
            ModuleType::Video,
            &[
                "Convert",
                "trim",
                "merge",
                "mux",
                "sub_extract",
                "sub_burn",
                "thumbnail",
            ],
        ),
        (ModuleType::Workflow, &["workflow"]),
        (
            ModuleType::Settings,
            &["general", "performance", "config", "menu", "logs"],
        ),
    ];
    for loaded in [false, true] {
        app.current_files = if loaded { files.clone() } else { Vec::new() };
        for (module, actions) in tabs {
            app.module_actif = *module;
            for action in *actions {
                match module {
                    ModuleType::Archive => {
                        crate::choices::Choice::set_id(&mut app.archive.action, action)
                    }
                    ModuleType::Audio => {
                        crate::choices::Choice::set_id(&mut app.audio.action, action)
                    }
                    ModuleType::Doc => crate::choices::Choice::set_id(&mut app.doc.action, action),
                    ModuleType::Image => {
                        crate::choices::Choice::set_id(&mut app.image.action, action)
                    }
                    ModuleType::Video => {
                        crate::choices::Choice::set_id(&mut app.video.action, action)
                    }
                    ModuleType::Rename => {
                        crate::choices::Choice::set_id(&mut app.rename.section, action)
                    }
                    ModuleType::Scrapper => {
                        crate::choices::Choice::set_id(&mut app.scrap.section, action)
                    }
                    ModuleType::Tag => crate::choices::Choice::set_id(&mut app.tag.section, action),
                    ModuleType::Settings => {
                        crate::choices::Choice::set_id(&mut app.view.settings_section, action)
                    }
                    _ => {}
                }
                draw(&mut app);
                assert!(draw(&mut app) > 0, "{module:?} {action}");
            }
        }
    }
    for page in 0..6 {
        app.view.tutorial_page = Some(page);
        draw(&mut app);
    }
    Ok(())
}

#[test]
fn image_jobs_run_from_the_queue() -> Outcome {
    let dir = folder("image_jobs")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Image;
    app.format_choisi = "png".into();
    app.image.resize_width = "64".into();
    app.image.meme_top = "top".into();
    app.image.crop_width = 16;
    app.image.crop_height = 16;
    for action in [
        "Convert",
        "resize",
        "rotate",
        "crop",
        "watermark",
        "meme",
        "upscale",
    ] {
        crate::choices::Choice::set_id(&mut app.image.action, action);
        app.current_files = vec![photo.clone()];
        assert_eq!(run(&mut app)?, 0, "{action}");
    }
    app.current_files = vec![dir.join("missing.jpg")];
    app.image.action = crate::choices::ImageAction::Convert;
    assert_eq!(run(&mut app)?, 1);
    Ok(())
}

#[test]
fn pdf_jobs_run_from_the_queue() -> Outcome {
    let dir = folder("pdf_jobs")?;
    let paper = copy("doc/pdf.pdf", &dir, "paper.pdf")?;
    let second = copy("doc/pdf.pdf", &dir, "second.pdf")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Doc;
    app.format_choisi = "pdf".into();
    app.doc.pdf_annot_texte = "note".into();
    app.doc.pdf_sign_nom = "me".into();
    app.doc.pdf_nouvel_ordre = "1".into();
    app.doc.pdf_owner_pass = "owner".into();
    app.doc.pdf_user_pass = "user".into();
    app.doc.pdf_unlock_pass = "user".into();
    for action in [
        "pdf_rotate",
        "pdf_compress",
        "pdf_crop",
        "pdf_organize",
        "pdf_numbers",
        "pdf_repair",
        "pdf_watermark",
        "pdf_annotate",
        "pdf_sign",
        "pdf_split",
        "pdf_protect",
    ] {
        crate::choices::Choice::set_id(&mut app.doc.action, action);
        app.current_files = vec![paper.clone()];
        assert_eq!(run(&mut app)?, 0, "{action}");
    }
    app.doc.action = crate::choices::DocAction::Unlock;
    app.current_files = vec![dir.join("paper_oxytools.pdf")];
    assert_eq!(run(&mut app)?, 0, "unlock");
    for position in [
        "BasGauche",
        "BasDroite",
        "HautCentre",
        "HautGauche",
        "HautDroite",
    ] {
        crate::choices::Choice::set_id(&mut app.doc.pdf_num_position, position);
        crate::choices::Choice::set_id(&mut app.doc.pdf_sign_position, position);
        for action in ["pdf_numbers", "pdf_sign"] {
            crate::choices::Choice::set_id(&mut app.doc.action, action);
            app.current_files = vec![paper.clone()];
            assert_eq!(run(&mut app)?, 0, "{action} {position}");
        }
    }
    app.doc.action = crate::choices::DocAction::Merge;
    app.current_files = vec![paper.clone(), second];
    assert_eq!(run(&mut app)?, 0, "merge");
    Ok(())
}

#[test]
fn archive_and_media_jobs_run_from_the_queue() -> Outcome {
    let dir = folder("media_jobs")?;
    let text = copy("doc/txt.txt", &dir, "notes.txt")?;
    let sound = copy("audio/wav.wav", &dir, "sound.wav")?;
    let clip = copy("video/mp4.mp4", &dir, "clip.mp4")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Archive;
    app.format_choisi = "zip".into();
    app.current_files = vec![text];
    assert_eq!(run(&mut app)?, 0, "compress");
    app.archive.action = crate::choices::ArchiveAction::Extract;
    app.current_files = vec![dir.join("notes_oxytools.zip")];
    assert_eq!(run(&mut app)?, 0, "extract");

    app.module_actif = ModuleType::Audio;
    app.format_choisi = "mp3".into();
    app.current_files = vec![sound];
    assert_eq!(run(&mut app)?, 0, "audio");
    app.audio.action = crate::choices::AudioAction::Extract;
    app.current_files = vec![clip.clone()];
    assert_eq!(run(&mut app)?, 0, "audio extract");

    app.module_actif = ModuleType::Video;
    app.format_choisi = "mp4".into();
    app.video.trim_end = "1".into();
    app.video.thumb_time = "0".into();
    for action in ["trim", "thumbnail"] {
        crate::choices::Choice::set_id(&mut app.video.action, action);
        app.current_files = vec![clip.clone()];
        assert_eq!(run(&mut app)?, 0, "{action}");
    }
    Ok(())
}

#[test]
fn options_are_sorted_in_the_alphabet_of_the_language() {
    let order = |lang: &str, labels: &[&'static str]| {
        let mut options: Vec<((), &str)> = labels.iter().map(|l| ((), *l)).collect();
        crate::lang::sort_options(lang, &mut options);
        options.into_iter().map(|(_, l)| l).collect::<Vec<_>>()
    };
    assert_eq!(
        order("fr", &["🖼 Image", "Extraire", "Écrire", "compresser"]),
        ["compresser", "Écrire", "Extraire", "🖼 Image"]
    );
    assert_eq!(
        order("uk", &["Їжак", "Ява", "Ірис"]),
        ["Ірис", "Їжак", "Ява"]
    );
    assert_eq!(order("ja", &["変換", "圧縮"]), ["変換", "圧縮"]);
}

fn loudness(path: &Path) -> Result<f64, Box<dyn std::error::Error>> {
    let out = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_ffmpeg())
        .arg("-i")
        .arg(path)
        .args(["-map", "0:a:0", "-af", "volumedetect", "-f", "null", "-"])
        .output()?;
    let text = String::from_utf8_lossy(&out.stderr);
    let level = text.split("mean_volume:").nth(1).ok_or("no level")?;
    Ok(level.split_whitespace().next().ok_or("no level")?.parse()?)
}

#[test]
fn the_volume_changes_without_converting() -> Outcome {
    let dir = folder("volume")?;
    let sources = [
        copy("audio/mp3.mp3", &dir, "a.mp3")?,
        copy("audio/flac.flac", &dir, "b.flac")?,
        copy("audio/ogg.ogg", &dir, "c.ogg")?,
        copy("audio/aac.aac", &dir, "d.aac")?,
        copy("audio/wav.wav", &dir, "e.wav")?,
        copy("video/mkv.mkv", &dir, "f.mkv")?,
        copy("audio/opus.opus", &dir, "g.opus")?,
        copy("video/mp4.mp4", &dir, "h.mp4")?,
    ];
    let mut app = app(&dir);
    app.module_actif = ModuleType::Audio;
    app.audio.action = crate::choices::AudioAction::Volume;
    for (percent, gain) in [(10, -20.0), (300, 0.0)] {
        app.audio.volume = percent;
        app.audio.limiter = percent > 100;
        app.current_files = sources.to_vec();
        assert_eq!(run(&mut app)?, 0, "{percent} %");
        for source in &sources {
            let name = source.file_stem().and_then(|s| s.to_str()).ok_or("name")?;
            let extension = source.extension().and_then(|s| s.to_str()).ok_or("ext")?;
            let output = dir.join(format!("{name}_oxytools.{extension}"));
            assert_eq!(
                crate::modules::audio::detecter_extension(&output),
                crate::modules::audio::detecter_extension(source),
            );
            let change = loudness(&output)? - loudness(source)?;
            if percent < 100 {
                assert!((change - gain).abs() < 3.0, "{output:?}: {change} dB");
            } else {
                assert!(change > gain, "{output:?}: {change} dB");
            }
            std::fs::remove_file(output)?;
        }
    }
    Ok(())
}

#[test]
fn clearing_the_queue_forgets_the_loaded_files() -> Outcome {
    let dir = folder("clear")?;
    let mut app = app(&dir);
    app.current_files = vec![dir.join("Show S01E01.mkv")];
    app.current_stem = "Show S01E01".into();
    app.clear_queue();
    assert!(app.current_files.is_empty());
    assert!(app.current_stem.is_empty());
    Ok(())
}

#[test]
fn episodes_are_renamed_with_or_without_their_title() -> Outcome {
    let dir = folder("episodes")?;
    let name = "Dexter Resurrection - S01E01 - A Beating Heart 2160p.HDR.x265-Amen";
    let video = dir.join(format!("{name}.mkv"));
    let subtitle = dir.join(format!("{name}.fr.srt"));
    std::fs::write(&video, b"video")?;
    std::fs::write(&subtitle, b"subtitle")?;
    let data = scrap::ScrapeResult {
        title: "Dexter: Resurrection".into(),
        is_series: true,
        ..Default::default()
    };
    let mut names = |_| Ok([(1, "A Beating Heart".to_string())].into());
    let videos = std::slice::from_ref(&video);
    let results = scrap::rename_episodes(videos, &data, Default::default(), Some(&mut names));
    assert!(results.iter().all(|r| r.success));
    let renamed = dir.join("Dexter Resurrection 01x01 - (A Beating Heart).mkv");
    assert!(renamed.exists());
    assert!(
        dir.join("Dexter Resurrection 01x01 - (A Beating Heart).fr.srt")
            .exists()
    );

    scrap::rename_episodes(&[renamed], &data, Default::default(), None);
    assert!(dir.join("Dexter Resurrection 01x01.mkv").exists());

    assert_eq!(
        scrap::extract_episodes("Show.S02E03E04.1080p"),
        Some((2, vec![3, 4]))
    );
    assert_eq!(scrap::extract_episodes("Movie 1920x1080"), None);
    Ok(())
}

#[test]
fn settings_are_read_back() -> Outcome {
    let dir = folder("settings")?;
    let mut saved = app(&dir);
    saved.current_theme = "Light".into();
    saved.max_parallel_jobs = 2;
    saved.view.tutorial_hidden = true;
    saved.doc.save_format = true;
    saved.image.save_format = true;
    saved.archive.save_format = true;
    saved.audio.save_format = true;
    saved.video.save_format = true;
    saved.image.ratio = 7;
    saved.archive.niveau = 9;
    saved.archive.backup_dest = "backups".into();
    saved.audio.qualite = 3;
    saved.video.crf = 23;
    saved.video.codec = "hevc".into();
    saved.video.audio_langs = "fre".into();
    let formats = [
        (ModuleType::Doc, "pdf"),
        (ModuleType::Image, "webp"),
        (ModuleType::Archive, "7z"),
        (ModuleType::Audio, "ogg"),
        (ModuleType::Video, "mkv"),
    ];
    for (module, format) in formats {
        saved.module_actif = module;
        saved.format_choisi = format.into();
        saved.save_config();
    }

    let mut read = app(&dir);
    for (module, format) in formats {
        read.module_actif = module;
        read.load_config();
        assert_eq!(read.format_choisi, format, "{module:?}");
    }
    assert_eq!(read.current_theme, "Light");
    assert_eq!((read.max_parallel_jobs, read.image.ratio), (2, 7));
    assert_eq!((read.archive.niveau, read.audio.qualite), (9, 3));
    assert_eq!((read.video.crf, read.video.codec.as_str()), (23, "hevc"));
    assert!(read.view.tutorial_hidden);

    saved.image.save_format = false;
    saved.module_actif = ModuleType::Image;
    saved.save_config();
    read.module_actif = ModuleType::Image;
    read.load_config();
    assert!(read.format_choisi.is_empty());
    Ok(())
}

#[test]
fn mkv_tags_are_written_and_removed() -> Outcome {
    let dir = folder("tags")?;
    let movie = copy("video/mkv.mkv", &dir, "Movie.mkv")?;
    copy("pic/jpg.jpg", &dir, "Movie_poster.jpg")?;
    let nfo = dir.join("Movie.nfo");
    std::fs::write(
        &nfo,
        "<movie><title>Movie &amp; more</title><genre>A</genre><genre>B</genre></movie>",
    )?;
    let data = tag::lire_nfo(&nfo)?;
    assert_eq!(data.get("genre").map(String::as_str), Some("A / B"));
    assert!(tag::lire_nfo(&dir.join("missing.nfo")).is_err());

    tag::injecter_nfo_et_poster(&movie)?;
    tag::appliquer_tags(&movie, &nfo)?;
    tag::modifier_tag(&movie, "title", "Other")?;
    tag::injecter_poster_custom(&movie, &dir.join("Movie_poster.jpg"))?;
    tag::ajouter_images_mkv(&movie)?;
    let info = crate::modules::binaries::silent_cmd(crate::modules::binaries::get_mkvmerge())
        .arg("-J")
        .arg(&movie)
        .output()?;
    let info: serde_json::Value = serde_json::from_slice(&info.stdout)?;
    assert_eq!(info["attachments"].as_array().map(Vec::len), Some(1));
    tag::marquer_vu(&movie, &nfo, "fr")?;
    tag::supprimer_tous_tags(&movie)?;

    let episode = copy("video/mkv.mkv", &dir, "Show.S01E02.mkv")?;
    std::fs::create_dir_all(dir.join("Extras"))?;
    std::fs::write(
        dir.join("Extras/season01.nfo"),
        "<season><title>One</title></season>",
    )?;
    copy("pic/jpg.jpg", &dir.join("Extras"), "season01-poster.jpg")?;
    tag::injecter_nfo_et_poster(&episode)?;
    assert!(tag::modifier_tag(&dir.join("missing.mkv"), "title", "x").is_err());
    Ok(())
}

#[test]
fn series_are_recognised_from_their_file_names() -> Outcome {
    let dir = folder("series")?;
    std::fs::create_dir_all(dir.join("season"))?;
    std::fs::write(dir.join("season/My.Show.S02E01.mkv"), "")?;
    std::fs::write(dir.join("season/My_Show.3x04.mkv"), "")?;
    let found = scrap::detect_series(std::slice::from_ref(&dir)).ok_or("no series")?;
    assert_eq!(found.0, "My Show");
    assert_eq!(found.1.into_iter().collect::<Vec<_>>(), [2, 3]);
    assert_eq!(
        scrap::collect_season_numbers(std::slice::from_ref(&dir)).len(),
        2
    );
    assert!(scrap::detect_series(&[dir.join("Movie (2001).mkv")]).is_none());
    assert_eq!(
        scrap::parse_tmdb_id("https://www.themoviedb.org/movie/603-x"),
        Some(603)
    );
    Ok(())
}

/// Drives one tab through the accessibility tree, the way a user would by label.
pub(crate) struct Screen {
    ctx: egui::Context,
    frame: eframe::Frame,
    nodes: Vec<(egui::accesskit::Role, String, egui::Rect)>,
}

impl Screen {
    pub(crate) fn new(app: &mut OxytoolsApp) -> Self {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let mut screen = Screen {
            ctx,
            frame: eframe::Frame::_new_kittest(),
            nodes: Vec::new(),
        };
        app.view.tutorial_hidden = true;
        screen.step(app, Vec::new());
        app.view.tutorial_page = None;
        screen.step(app, Vec::new());
        screen
    }

    pub(crate) fn step(&mut self, app: &mut OxytoolsApp, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1600.0, 4000.0),
            )),
            events,
            ..Default::default()
        };
        let frame = &mut self.frame;
        let mut output = self.ctx.run_ui(input, |ui| app.ui(ui, frame));
        output.textures_delta.clear();
        if let Some(update) = output.platform_output.accesskit_update {
            self.nodes = update
                .nodes
                .iter()
                .filter_map(|(_, node)| {
                    let b = node.bounds()?;
                    let name = node.label().or_else(|| node.value()).unwrap_or_default();
                    Some((
                        node.role(),
                        name.to_string(),
                        egui::Rect::from_min_max(
                            egui::pos2(b.x0 as f32, b.y0 as f32),
                            egui::pos2(b.x1 as f32, b.y1 as f32),
                        ),
                    ))
                })
                .collect();
        }
    }

    pub(crate) fn found(&self, label: &str) -> Vec<egui::Rect> {
        let mut rects: Vec<egui::Rect> = self
            .nodes
            .iter()
            .filter(|(_, name, _)| name == label)
            .map(|(_, _, rect)| *rect)
            .collect();
        rects.sort_by(|a, b| {
            a.min
                .y
                .total_cmp(&b.min.y)
                .then(a.min.x.total_cmp(&b.min.x))
        });
        rects
    }

    fn press(&mut self, app: &mut OxytoolsApp, pos: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.step(app, vec![egui::Event::PointerMoved(pos)]);
        self.step(app, vec![button(true)]);
        self.step(app, vec![button(false)]);
        self.step(app, Vec::new());
    }

    fn click_nth(&mut self, app: &mut OxytoolsApp, label: &str, nth: usize) -> Result<(), String> {
        let rect = *self
            .found(label)
            .get(nth)
            .ok_or_else(|| format!("no widget '{label}' #{nth}"))?;
        self.press(app, rect.center());
        Ok(())
    }

    pub(crate) fn click(&mut self, app: &mut OxytoolsApp, label: &str) -> Result<(), String> {
        self.click_nth(app, label, 0)
    }

    /// Opens a drop-down, counted from the top, and picks one of its entries.
    fn pick(&mut self, app: &mut OxytoolsApp, nth: usize, entry: &str) -> Result<(), String> {
        let mut combos: Vec<egui::Rect> = self
            .nodes
            .iter()
            .filter(|(role, _, _)| *role == egui::accesskit::Role::ComboBox)
            .map(|(_, _, rect)| *rect)
            .collect();
        combos.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
        let rect = *combos
            .get(nth)
            .ok_or_else(|| format!("no drop-down #{nth}"))?;
        self.press(app, rect.center());
        self.click(app, entry)
    }
}
