// Tests of the interface, the job dispatcher, the settings file and the MKV tags.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::{App, egui};

use crate::app_state::{Core, ModuleType, OxytoolsApp};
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
        core: Core {
            prefs: crate::app_state::Preferences {
                custom_config_dir: Some(dir.to_path_buf()),
                ..Default::default()
            },
            ..Core::default()
        },
        ..OxytoolsApp::default()
    }
}

/// Runs the queued files to the end and returns the number of failures.
fn run(app: &mut OxytoolsApp) -> Result<usize, String> {
    let total = app.core.selection.current_files.len();
    app.core.lancer_batch();
    let start = Instant::now();
    loop {
        let done = app.core.exec.batch.lock().completed;
        if done >= total {
            return Ok(app.core.exec.batch.lock().failures);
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
    app.core.prefs.tutorial_hidden = true;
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
        app.core.selection.current_files = if loaded { files.clone() } else { Vec::new() };
        for (module, actions) in tabs {
            app.core.selection.module_actif = *module;
            for action in *actions {
                match module {
                    ModuleType::Archive => {
                        crate::choices::Choice::set_id(&mut app.core.archive.action, action)
                    }
                    ModuleType::Audio => {
                        crate::choices::Choice::set_id(&mut app.core.full.audio.action, action)
                    }
                    ModuleType::Doc => {
                        crate::choices::Choice::set_id(&mut app.core.doc.action, action)
                    }
                    ModuleType::Image => {
                        crate::choices::Choice::set_id(&mut app.core.image.action, action)
                    }
                    ModuleType::Video => {
                        crate::choices::Choice::set_id(&mut app.core.full.video.action, action)
                    }
                    ModuleType::Rename => {
                        crate::choices::Choice::set_id(&mut app.core.rename.section, action)
                    }
                    ModuleType::Scrapper => {
                        crate::choices::Choice::set_id(&mut app.core.full.scrap.section, action)
                    }
                    ModuleType::Tag => {
                        crate::choices::Choice::set_id(&mut app.core.full.tag.section, action)
                    }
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
    app.core.selection.module_actif = ModuleType::Image;
    app.core.selection.format_choisi = "png".into();
    app.core.image.resize_width = "64".into();
    app.core.image.meme_top = "top".into();
    app.core.image.crop_width = 16;
    app.core.image.crop_height = 16;
    for action in [
        "Convert",
        "resize",
        "rotate",
        "crop",
        "watermark",
        "meme",
        "upscale",
    ] {
        crate::choices::Choice::set_id(&mut app.core.image.action, action);
        app.core.selection.current_files = vec![photo.clone()];
        assert_eq!(run(&mut app)?, 0, "{action}");
    }
    app.core.selection.current_files = vec![dir.join("missing.jpg")];
    app.core.image.action = crate::choices::ImageAction::Convert;
    assert_eq!(run(&mut app)?, 1);
    Ok(())
}

#[test]
fn pdf_jobs_run_from_the_queue() -> Outcome {
    let dir = folder("pdf_jobs")?;
    let paper = copy("doc/pdf.pdf", &dir, "paper.pdf")?;
    let second = copy("doc/pdf.pdf", &dir, "second.pdf")?;
    let mut app = app(&dir);
    app.core.selection.module_actif = ModuleType::Doc;
    app.core.selection.format_choisi = "pdf".into();
    app.core.doc.pdf_annot_texte = "note".into();
    app.core.doc.pdf_sign_nom = "me".into();
    app.core.doc.pdf_nouvel_ordre = "1".into();
    app.core.doc.pdf_owner_pass = "owner".into();
    app.core.doc.pdf_user_pass = "user".into();
    app.core.doc.pdf_unlock_pass = "user".into();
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
        crate::choices::Choice::set_id(&mut app.core.doc.action, action);
        app.core.selection.current_files = vec![paper.clone()];
        assert_eq!(run(&mut app)?, 0, "{action}");
    }
    app.core.doc.action = crate::choices::DocAction::Unlock;
    app.core.selection.current_files = vec![dir.join("paper_oxytools.pdf")];
    assert_eq!(run(&mut app)?, 0, "unlock");
    for position in [
        "BasGauche",
        "BasDroite",
        "HautCentre",
        "HautGauche",
        "HautDroite",
    ] {
        crate::choices::Choice::set_id(&mut app.core.doc.pdf_num_position, position);
        crate::choices::Choice::set_id(&mut app.core.doc.pdf_sign_position, position);
        for action in ["pdf_numbers", "pdf_sign"] {
            crate::choices::Choice::set_id(&mut app.core.doc.action, action);
            app.core.selection.current_files = vec![paper.clone()];
            assert_eq!(run(&mut app)?, 0, "{action} {position}");
        }
    }
    app.core.doc.action = crate::choices::DocAction::Merge;
    app.core.selection.current_files = vec![paper.clone(), second];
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
    app.core.selection.module_actif = ModuleType::Archive;
    app.core.selection.format_choisi = "zip".into();
    app.core.selection.current_files = vec![text];
    assert_eq!(run(&mut app)?, 0, "compress");
    app.core.archive.action = crate::choices::ArchiveAction::Extract;
    app.core.selection.current_files = vec![dir.join("notes_oxytools.zip")];
    assert_eq!(run(&mut app)?, 0, "extract");

    app.core.selection.module_actif = ModuleType::Audio;
    app.core.selection.format_choisi = "mp3".into();
    app.core.selection.current_files = vec![sound];
    assert_eq!(run(&mut app)?, 0, "audio");
    app.core.full.audio.action = crate::choices::AudioAction::Extract;
    app.core.selection.current_files = vec![clip.clone()];
    assert_eq!(run(&mut app)?, 0, "audio extract");

    app.core.selection.module_actif = ModuleType::Video;
    app.core.selection.format_choisi = "mp4".into();
    app.core.full.video.trim_end = "1".into();
    app.core.full.video.thumb_time = "0".into();
    for action in ["trim", "thumbnail"] {
        crate::choices::Choice::set_id(&mut app.core.full.video.action, action);
        app.core.selection.current_files = vec![clip.clone()];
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
    app.core.selection.module_actif = ModuleType::Audio;
    app.core.full.audio.action = crate::choices::AudioAction::Volume;
    for (percent, gain) in [(10, -20.0), (300, 0.0)] {
        app.core.full.audio.volume = percent;
        app.core.full.audio.limiter = percent > 100;
        app.core.selection.current_files = sources.to_vec();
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
    app.core.selection.current_files = vec![dir.join("Show S01E01.mkv")];
    app.core.selection.current_stem = "Show S01E01".into();
    app.clear_queue();
    assert!(app.core.selection.current_files.is_empty());
    assert!(app.core.selection.current_stem.is_empty());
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
    saved.core.prefs.current_theme = "Light".into();
    saved.core.prefs.max_parallel_jobs = 2;
    saved.core.prefs.tutorial_hidden = true;
    saved.core.doc.save_format = true;
    saved.core.image.save_format = true;
    saved.core.archive.save_format = true;
    saved.core.full.audio.save_format = true;
    saved.core.full.video.save_format = true;
    saved.core.image.ratio = 7;
    saved.core.archive.niveau = 9;
    saved.core.archive.backup_dest = "backups".into();
    saved.core.full.audio.qualite = 3;
    saved.core.full.video.crf = 23;
    saved.core.full.video.codec = "hevc".into();
    saved.core.full.video.audio_langs = "fre".into();
    let formats = [
        (ModuleType::Doc, "pdf"),
        (ModuleType::Image, "webp"),
        (ModuleType::Archive, "7z"),
        (ModuleType::Audio, "ogg"),
        (ModuleType::Video, "mkv"),
    ];
    for (module, format) in formats {
        saved.core.selection.module_actif = module;
        saved.core.selection.format_choisi = format.into();
        saved.core.save_config();
    }

    let mut read = app(&dir);
    for (module, format) in formats {
        read.core.selection.module_actif = module;
        read.core.load_config();
        assert_eq!(read.core.selection.format_choisi, format, "{module:?}");
    }
    assert_eq!(read.core.prefs.current_theme, "Light");
    assert_eq!(
        (read.core.prefs.max_parallel_jobs, read.core.image.ratio),
        (2, 7)
    );
    assert_eq!(
        (read.core.archive.niveau, read.core.full.audio.qualite),
        (9, 3)
    );
    assert_eq!(
        (
            read.core.full.video.crf,
            read.core.full.video.codec.as_str()
        ),
        (23, "hevc")
    );
    assert!(read.core.prefs.tutorial_hidden);

    saved.core.image.save_format = false;
    saved.core.selection.module_actif = ModuleType::Image;
    saved.core.save_config();
    read.core.selection.module_actif = ModuleType::Image;
    read.core.load_config();
    assert!(read.core.selection.format_choisi.is_empty());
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
        app.core.prefs.tutorial_hidden = true;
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
