// Tests of the interface, the job dispatcher, the settings file and the MKV tags.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::{App, egui};

use crate::app_state::{ModuleType, OxytoolsApp};
use crate::modules::{scrap, tag};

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
        let done = *app.completed_jobs.lock().map_err(|e| e.to_string())?;
        if done >= total {
            return Ok(*app.batch_failures.lock().map_err(|e| e.to_string())?);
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
    app.tutorial_hidden = true;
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
    app.tutorial_page = None;

    let tabs: &[(ModuleType, &[&str])] = &[
        (
            ModuleType::Archive,
            &["compress", "extract", "convert", "multi", "backup"],
        ),
        (ModuleType::Audio, &["Convert", "extract"]),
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
        (ModuleType::Rename, &["rename"]),
        (ModuleType::Scrapper, &["scrap"]),
        (ModuleType::Tag, &["tag"]),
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
        (ModuleType::Settings, &["settings"]),
    ];
    for loaded in [false, true] {
        app.current_files = if loaded { files.clone() } else { Vec::new() };
        for (module, actions) in tabs {
            app.module_actif = *module;
            for action in *actions {
                match module {
                    ModuleType::Archive => app.archive_action = (*action).into(),
                    ModuleType::Audio => app.audio_action = (*action).into(),
                    ModuleType::Doc => app.doc_action = (*action).into(),
                    ModuleType::Image => app.image_action = (*action).into(),
                    ModuleType::Video => app.video_action = (*action).into(),
                    _ => {}
                }
                draw(&mut app);
                assert!(draw(&mut app) > 0, "{module:?} {action}");
            }
        }
    }
    for page in 0..6 {
        app.tutorial_page = Some(page);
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
    app.resize_width = "64".into();
    app.img_meme_top = "top".into();
    app.crop_width = 16;
    app.crop_height = 16;
    for action in [
        "Convert",
        "resize",
        "rotate",
        "crop",
        "watermark",
        "meme",
        "upscale",
    ] {
        app.image_action = action.into();
        app.current_files = vec![photo.clone()];
        assert_eq!(run(&mut app)?, 0, "{action}");
    }
    app.current_files = vec![dir.join("missing.jpg")];
    app.image_action = "Convert".into();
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
    app.pdf_annot_texte = "note".into();
    app.pdf_sign_nom = "me".into();
    app.pdf_nouvel_ordre = "1".into();
    app.pdf_owner_pass = "owner".into();
    app.pdf_user_pass = "user".into();
    app.pdf_unlock_pass = "user".into();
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
        app.doc_action = action.into();
        app.current_files = vec![paper.clone()];
        assert_eq!(run(&mut app)?, 0, "{action}");
    }
    app.doc_action = "pdf_unlock".into();
    app.current_files = vec![dir.join("paper_oxytools.pdf")];
    assert_eq!(run(&mut app)?, 0, "unlock");
    for position in [
        "BasGauche",
        "BasDroite",
        "HautCentre",
        "HautGauche",
        "HautDroite",
    ] {
        app.pdf_num_position = position.into();
        app.pdf_sign_position = position.into();
        for action in ["pdf_numbers", "pdf_sign"] {
            app.doc_action = action.into();
            app.current_files = vec![paper.clone()];
            assert_eq!(run(&mut app)?, 0, "{action} {position}");
        }
    }
    app.doc_action = "pdf_merge".into();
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
    app.archive_action = "extract".into();
    app.current_files = vec![dir.join("notes_oxytools.zip")];
    assert_eq!(run(&mut app)?, 0, "extract");

    app.module_actif = ModuleType::Audio;
    app.format_choisi = "mp3".into();
    app.current_files = vec![sound];
    assert_eq!(run(&mut app)?, 0, "audio");
    app.audio_action = "extract".into();
    app.current_files = vec![clip.clone()];
    assert_eq!(run(&mut app)?, 0, "audio extract");

    app.module_actif = ModuleType::Video;
    app.format_choisi = "mp4".into();
    app.video_trim_end = "1".into();
    app.video_thumb_time = "0".into();
    for action in ["trim", "thumbnail"] {
        app.video_action = action.into();
        app.current_files = vec![clip.clone()];
        assert_eq!(run(&mut app)?, 0, "{action}");
    }
    Ok(())
}

#[test]
fn settings_are_read_back() -> Outcome {
    let dir = folder("settings")?;
    let mut saved = app(&dir);
    saved.current_theme = "Light".into();
    saved.max_parallel_jobs = 2;
    saved.tutorial_hidden = true;
    saved.save_doc_format = true;
    saved.save_image_format = true;
    saved.save_archive_format = true;
    saved.save_audio_format = true;
    saved.save_video_format = true;
    saved.ratio_img = 7;
    saved.archive_niveau = 9;
    saved.archive_backup_dest = "backups".into();
    saved.audio_qualite = 3;
    saved.video_crf = 23;
    saved.video_codec = "hevc".into();
    saved.video_audio_langs = "fre".into();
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
    assert_eq!((read.max_parallel_jobs, read.ratio_img), (2, 7));
    assert_eq!((read.archive_niveau, read.audio_qualite), (9, 3));
    assert_eq!((read.video_crf, read.video_codec.as_str()), (23, "hevc"));
    assert!(read.tutorial_hidden);

    saved.save_image_format = false;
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
        app.tutorial_hidden = true;
        screen.step(app, Vec::new());
        app.tutorial_page = None;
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

#[test]
fn the_rename_tab_edits_the_rules_and_renames_the_files() -> Outcome {
    let dir = folder("rename_tab")?;
    let original = dir.join("holiday.JPG");
    std::fs::write(&original, b"x")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Rename;
    app.current_files = vec![original.clone()];
    let lang = app.lang;
    let mut screen = Screen::new(&mut app);
    for section in [
        lang.rename_find_replace,
        lang.rename_insert,
        lang.rename_delete_range,
        lang.rename_numbering,
        lang.rename_case,
        lang.rename_clean,
        lang.rename_extension,
    ] {
        screen.click(&mut app, section)?;
    }

    screen.click(&mut app, lang.rename_multiple)?;
    app.rename_multi_find = "holi".into();
    app.rename_multi_replace = "work".into();
    screen.click(&mut app, "➕")?;
    app.rename_multi_find = "day".into();
    screen.click(&mut app, "➕")?;
    assert_eq!(app.rename_cfg.replace_list.rules.len(), 2);
    screen.click_nth(&mut app, "▼", 0)?;
    assert_eq!(app.rename_cfg.replace_list.rules[0].find, "day");
    screen.click_nth(&mut app, "▲", 1)?;
    assert_eq!(app.rename_cfg.replace_list.rules[0].find, "holi");
    let bins = screen.found("🗑").len();
    screen.click_nth(&mut app, "🗑", bins - 1)?;
    assert_eq!(app.rename_cfg.replace_list.rules.len(), 1);

    app.rename_last_list_path = Some(dir.join("rules.tsv"));
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, "✖")?;
    assert!(app.rename_last_list_path.is_none());

    let xml = dir.join("sets.xml");
    std::fs::write(
        &xml,
        "<Set Name=\"one\"><![CDATA[a\tb]]></Set><CurrentList><![CDATA[c\td]]></CurrentList>",
    )?;
    for (button, found) in [("one", Some("a")), ("CurrentList", Some("c")), ("✖", None)] {
        app.rename_cfg.replace_list.rules.clear();
        app.rename_ant_sets = vec!["one".into()];
        app.rename_ant_path = Some(xml.clone());
        screen.step(&mut app, Vec::new());
        screen.click(&mut app, button)?;
        assert!(app.rename_ant_sets.is_empty(), "{button}");
        let first = app.rename_cfg.replace_list.rules.first();
        assert_eq!(first.map(|r| r.find.as_str()), found, "{button}");
    }
    screen.click(&mut app, "🗑")?;
    assert!(app.rename_cfg.replace_list.rules.is_empty());
    screen.click(&mut app, lang.rename_simple)?;

    app.rename_cfg.num_enabled = true;
    app.rename_cfg.ext_mode = crate::modules::rename::ExtMode::Replace;
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, "UPPERCASE")?;
    app.rename_cfg = crate::modules::rename::RenameConfig {
        case_enabled: true,
        case_mode: crate::modules::rename::CaseMode::Upper,
        ..Default::default()
    };
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.rename_apply)?;
    assert_eq!(entries(&dir, "holiday.jpg")?, ["HOLIDAY.JPG"]);

    let undo = lang.rename_undo.replace("{}", "1");
    screen.click(&mut app, &undo)?;
    assert_eq!(entries(&dir, "holiday.jpg")?, ["holiday.JPG"]);

    screen.click(&mut app, lang.rename_reset)?;
    assert!(!app.rename_cfg.case_enabled);
    screen.click(&mut app, lang.clear_all)?;
    assert!(app.current_files.is_empty());
    Ok(())
}

#[test]
fn every_rename_rule_changes_the_name_as_announced() {
    use crate::modules::rename::{
        CaseMode, ExtMode, NumPos, PosOrigin, RenameConfig, ReplaceList, preview,
    };
    let name = |file: &str, cfg: &RenameConfig| {
        preview(&[PathBuf::from(file)], cfg)
            .into_iter()
            .map(|(_, n)| n)
            .collect::<String>()
    };
    for (mode, expected) in [
        (CaseMode::Unchanged, "hELLO wORLD"),
        (CaseMode::Lower, "hello world"),
        (CaseMode::Upper, "HELLO WORLD"),
        (CaseMode::Title, "Hello World"),
        (CaseMode::Sentence, "Hello world"),
    ] {
        assert!(!mode.label().is_empty());
        let cfg = RenameConfig {
            case_enabled: true,
            case_mode: mode,
            ..Default::default()
        };
        assert_eq!(name("hELLO wORLD", &cfg), expected);
    }
    for (mode, expected) in [
        (ExtMode::Unchanged, "a.TxT"),
        (ExtMode::Lower, "a.txt"),
        (ExtMode::Upper, "a.TXT"),
        (ExtMode::Replace, "a.md"),
        (ExtMode::Remove, "a"),
    ] {
        assert!(!mode.label().is_empty());
        let cfg = RenameConfig {
            ext_enabled: true,
            ext_mode: mode.clone(),
            ext_new: ".md".into(),
            ..Default::default()
        };
        assert_eq!(name("a.TxT", &cfg), expected);
        if mode != ExtMode::Replace {
            assert_eq!(name("a", &cfg), "a");
        }
    }
    for origin in [PosOrigin::FromStart, PosOrigin::FromEnd] {
        assert!(!origin.label().is_empty());
    }
    let cleaned = RenameConfig {
        strip_chars: "#".into(),
        strip_leading_dots: true,
        strip_double_spaces: true,
        strip_trailing_spaces: true,
        ..Default::default()
    };
    assert_eq!(name("..#a    b # .txt", &cleaned), "a b.txt");
    let numbered = RenameConfig {
        num_enabled: true,
        num_padding: 0,
        num_start: 7,
        num_pos: NumPos::Prefix,
        num_sep: "-".into(),
        insert_enabled: true,
        insert_from_end: true,
        insert_text: "+".into(),
        delete_enabled: true,
        delete_from_end: true,
        delete_count: 1,
        ..Default::default()
    };
    assert_eq!(name("abc.txt", &numbered), "7-abc.txt");
    let mut list = ReplaceList::new();
    list.add("a+", "b");
    list.rules.iter_mut().for_each(|r| r.use_regex = true);
    list.add("", "ignored");
    list.move_up(0);
    list.move_down(9);
    list.remove(9);
    assert_eq!(list.apply("aaac"), "bc");
}

#[test]
fn rename_lists_are_saved_and_loaded_back() -> Outcome {
    use crate::modules::rename::ReplaceList;
    let dir = folder("rename_lists")?;
    let tsv = dir.join("rules.tsv");
    let mut list = ReplaceList::new();
    list.add("a\tb", "c\nd");
    list.save(&tsv)?;
    let loaded = ReplaceList::load(&tsv)?;
    assert_eq!(loaded.apply("a\tb"), "c\nd");
    std::fs::write(&tsv, "# comment\n\nlonely\nx\ty\n")?;
    assert_eq!(ReplaceList::load(&tsv)?.rules.len(), 1);
    assert!(ReplaceList::load(&dir.join("none")).is_err());
    assert!(list.save(&dir.join("no/such/folder.tsv")).is_err());

    let xml = dir.join("ant.xml");
    std::fs::write(&xml, "<Set Name=\"one\"><![CDATA[a\tb\n\n\tz]]></Set>")?;
    assert_eq!(ReplaceList::list_ant_renamer_sets(&xml)?, ["one"]);
    assert_eq!(
        ReplaceList::load_ant_renamer_xml(&xml, None)?.rules.len(),
        1
    );
    assert!(ReplaceList::load_ant_renamer_xml(&xml, Some("two")).is_err());
    for broken in [
        "<none/>",
        "<CurrentList></CurrentList>",
        "<CurrentList><![CDATA[a",
    ] {
        std::fs::write(&xml, broken)?;
        assert!(
            ReplaceList::load_ant_renamer_xml(&xml, None).is_err(),
            "{broken}"
        );
    }
    Ok(())
}

#[test]
fn renaming_reports_conflicts_and_undo_reports_what_it_cannot_restore() -> Outcome {
    use crate::modules::rename::{apply_renames, undo_renames};
    let dir = folder("rename_errors")?;
    let first = dir.join("first");
    let taken = dir.join("taken");
    std::fs::write(&first, b"1")?;
    std::fs::write(&taken, b"2")?;
    let results = apply_renames(&[
        (first.clone(), "taken".into()),
        (first.clone(), "first".into()),
        (dir.join("missing"), "other".into()),
    ]);
    let ok: Vec<bool> = results.iter().map(|r| r.success).collect();
    assert_eq!(ok, [false, true, false]);

    let done = apply_renames(&[(first.clone(), "moved".into())]);
    std::fs::write(&first, b"3")?;
    assert!(!undo_renames(&done).iter().any(|r| r.success));
    std::fs::remove_file(dir.join("moved"))?;
    assert!(!undo_renames(&done).iter().any(|r| r.success));
    Ok(())
}

fn entries(dir: &Path, name: &str) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let file = entry?.file_name().to_string_lossy().into_owned();
        if file.eq_ignore_ascii_case(name) {
            found.push(file);
        }
    }
    found.sort();
    Ok(found)
}

#[test]
fn renaming_can_change_only_the_case_of_a_name() -> Outcome {
    use crate::modules::rename::{apply_renames, undo_renames};
    let dir = folder("rename_case_only")?;
    let file = dir.join("photo.jpg");
    std::fs::write(&file, b"1")?;
    let done = apply_renames(&[(file.clone(), "PHOTO.jpg".into())]);
    assert!(done.iter().all(|r| r.success));
    assert_eq!(entries(&dir, "photo.jpg")?, ["PHOTO.jpg"]);
    assert!(undo_renames(&done).iter().all(|r| r.success));
    assert_eq!(entries(&dir, "photo.jpg")?, ["photo.jpg"]);

    #[cfg(target_os = "linux")]
    {
        let other = dir.join("PHOTO.jpg");
        std::fs::write(&other, b"2")?;
        let refused = apply_renames(&[(file.clone(), "PHOTO.jpg".into())]);
        assert!(!refused.iter().any(|r| r.success));
        assert_eq!(std::fs::read(&other)?, b"2");
    }
    Ok(())
}

#[test]
fn image_functions_report_every_kind_of_bad_input_and_output() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_errors")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let junk = dir.join("junk.jpg");
    std::fs::write(&junk, b"not an image")?;
    let missing = dir.join("missing.png");
    let nowhere = dir.join("no/such/out.png");
    let out = dir.join("out.png");
    for bad in [&junk, &missing] {
        assert!(!pic::compresser(bad, &out, 5));
        assert!(!pic::compresser(bad, &dir.join("out.pdf"), 5));
        assert!(!pic::convertir(bad, &out));
        assert!(!pic::supprimer_exif(bad, &out));
        assert!(!pic::pivoter(bad, &out, 90));
        assert!(!pic::recadrer(bad, &out, 0, 0, 50, 50));
        assert!(!pic::redimensionner_pixels(bad, &out, 8, 8));
        assert!(!pic::redimensionner_poids(bad, &out, 100));
        assert!(!pic::watermark(bad, &out, "x", 12.0, 0.5));
        assert!(!pic::meme(bad, &out, "a", "b"));
        assert!(!pic::upscale(bad, &out, 2));
    }
    for name in ["x.svg", "x.psd", "x.jxl", "x.dng"] {
        let broken = dir.join(name);
        for _ in 0..2 {
            assert!(!pic::convertir(&broken, &out), "{name}");
            assert!(!pic::compresser(&broken, &out, 5), "{name}");
            assert!(!pic::generer_ico_multi(
                &broken,
                &dir.join("x.ico"),
                &[(16, 16)]
            ));
            std::fs::write(&broken, b"broken")?;
        }
    }
    assert!(!pic::html_to_image(&dir.join("none.html"), &out, 200));
    assert!(!pic::compresser(&photo, &dir.join("no/such/out.pdf"), 5));
    for ext in ["png", "jpg", "webp", "ico", "jxl"] {
        let target = dir.join(format!("no/such/out.{ext}"));
        assert!(!pic::compresser(&photo, &target, 5), "{ext}");
        assert!(!pic::convertir(&photo, &target), "{ext}");
    }
    assert!(!pic::pivoter(&photo, &nowhere, 90));
    assert!(!pic::recadrer(&photo, &nowhere, 0, 0, 50, 50));
    assert!(!pic::recadrer(&photo, &out, 60, 0, 60, 50));
    assert!(!pic::redimensionner_pixels(&photo, &nowhere, 8, 8));
    assert!(!pic::upscale(&photo, &nowhere, 2));
    assert!(pic::pivoter(&photo, &out, 45));
    assert!(pic::lire_exif(&missing).is_empty());
    Ok(())
}

#[test]
fn image_conversions_cover_the_less_common_formats() -> Outcome {
    use crate::modules::pic::{self, ImageFormat};
    let dir = folder("pic_formats")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let jxl = dir.join("photo.jxl");
    assert!(pic::convertir(&photo, &jxl));
    let size = image::image_dimensions(&photo)?;
    for ext in ["png", "jxl"] {
        let a = dir.join(format!("from_jxl_a.{ext}"));
        let b = dir.join(format!("from_jxl_b.{ext}"));
        assert!(pic::convertir(&jxl, &a));
        assert!(pic::compresser(&jxl, &b, 5));
    }
    assert_eq!(image::image_dimensions(dir.join("from_jxl_a.png"))?, size);
    for ext in ["jpg", "webp", "gif", "tiff", "bmp", "ico", "pdf", "jxl"] {
        assert!(
            pic::compresser(&photo, &dir.join(format!("c.{ext}")), 7),
            "{ext}"
        );
    }
    for source in [&photo, &jxl] {
        assert!(pic::generer_ico_multi(
            source,
            &dir.join("m.ico"),
            &[(16, 16), (300, 200)]
        ));
    }
    let svg = dir.join("shape.svg");
    std::fs::write(
        &svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#,
    )?;
    assert!(pic::generer_ico_multi(
        &svg,
        &dir.join("s.ico"),
        &[(32, 32)]
    ));
    assert!(!pic::generer_ico_multi(
        &photo,
        &dir.join("no/such.ico"),
        &[(16, 16)]
    ));
    for format in [
        ImageFormat::Gif,
        ImageFormat::Jpg,
        ImageFormat::Png,
        ImageFormat::WebP,
        ImageFormat::Exr,
        ImageFormat::Jxl,
        ImageFormat::Tiff,
        ImageFormat::Ico,
        ImageFormat::Svg,
        ImageFormat::Raw,
        ImageFormat::Dng,
        ImageFormat::Psd,
    ] {
        assert!(!format.extension().is_empty());
    }
    Ok(())
}

#[test]
fn image_batch_conversions_skip_what_is_already_done() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_batch")?;
    let album = dir.join("album");
    std::fs::create_dir_all(album.join("sub"))?;
    std::fs::create_dir_all(album.join("old jxl"))?;
    let photo = copy("pic/jpg.jpg", &album, "photo.jpg")?;
    copy("pic/jpg.jpg", &album.join("sub"), "inner.JPG")?;
    copy("pic/jpg.jpg", &album.join("old jxl"), "skipped.jpg")?;
    assert_eq!(pic::collecter_sources_jxl(&album).len(), 2);
    for _ in 0..2 {
        pic::convertir_jxl_lossless(&photo, "photo")?;
        pic::convertir_jxl_dossier(&photo, "photo")?;
        pic::convertir_jxl_pivot(&photo, "photo")?;
    }
    assert!(album.join("photo.jxl").exists());
    assert!(dir.join("album jxl/photo.jxl").exists());
    assert!(album.join("photo_pivot.jxl").exists());
    pic::convertir_jxl_dossier(&album.join("old jxl/skipped.jpg"), "skipped")?;
    let missing = album.join("missing.jpg");
    assert!(pic::convertir_jxl_lossless(&missing, "missing").is_err());
    assert!(pic::convertir_jxl_dossier(&missing, "missing").is_err());
    assert!(pic::convertir_jxl_pivot(&missing, "missing").is_err());
    Ok(())
}

#[test]
fn text_drawn_on_images_changes_the_pixels() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_text")?;
    let base = dir.join("base.png");
    image::RgbImage::new(200, 120).save(&base)?;
    let out = dir.join("out.png");
    assert!(pic::watermark(&base, &out, "<A&B>", 30.0, 1.0));
    assert!(image::open(&out)?.to_rgb8().pixels().any(|p| p.0 != [0; 3]));
    for (top, bottom, height) in [("up", "", 160), ("", "down", 160), ("up", "down", 200)] {
        assert!(pic::meme(&base, &out, top, bottom));
        assert_eq!(image::image_dimensions(&out)?, (200, height));
    }
    let html = dir.join("page.html");
    let long = "word ".repeat(80);
    std::fs::write(&html, format!("<h1>T &amp; U</h1><p>{long}</p>"))?;
    assert!(pic::html_to_image(&html, &out, 240));
    let (width, height) = image::image_dimensions(&out)?;
    assert_eq!(width, 240);
    assert!(height > 100);
    Ok(())
}

#[test]
fn the_image_tab_keeps_its_options() -> Outcome {
    let dir = folder("image_tab")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Image;
    app.image_action = "Convert".into();
    app.format_choisi = "jpg".into();
    app.current_files = vec![photo];
    let lang = app.lang;
    let mut screen = Screen::new(&mut app);
    for label in [lang.save_format, lang.keep_quality] {
        screen.click(&mut app, label)?;
    }
    assert!(app.save_image_format);
    assert!(app.keep_quality_image);
    for (format, mode) in [("jxl", "lossless"), ("jxl", "folder"), ("jxl", "pivot")] {
        app.format_choisi = format.into();
        app.jxl_mode = mode.into();
        screen.step(&mut app, Vec::new());
    }
    app.format_choisi = "ico".into();
    screen.step(&mut app, Vec::new());
    let before = app.ico_size_16;
    screen.click(&mut app, "16×16")?;
    assert_ne!(app.ico_size_16, before);
    for label in [
        "32×32",
        "64×64",
        "128×128",
        "256×256",
        "512×512",
        lang.img_ico_custom,
    ] {
        screen.click(&mut app, label)?;
    }
    assert!(app.ico_size_custom);
    app.image_action = "resize".into();
    screen.step(&mut app, Vec::new());
    let before = app.save_image_format;
    screen.click(&mut app, lang.save_format)?;
    assert_ne!(app.save_image_format, before);
    Ok(())
}

#[test]
fn documents_convert_between_every_pair_of_formats() -> Outcome {
    use crate::modules::doc;
    let dir = folder("doc_matrix")?;
    let md = dir.join("source.md");
    std::fs::write(
        &md,
        "# Title\n\n## Sub\n\n### Third\n\nSome **bold**, *italic* and ***both*** <tags> & {braces} \\ café.\n\n- one\n- two\n\n1. first\n\n> quote\n\n`code`\n\n```\nblock\n```\n\n[link](x)\n",
    )?;
    let inputs = ["md", "html", "docx", "odt", "pdf", "txt"];
    for ext in ["html", "docx", "odt", "pdf", "txt"] {
        let out = dir.join(format!("source.{ext}"));
        assert!(doc::convertir(&md, &out), "md -> {ext}");
    }
    for input in inputs {
        let source = dir.join(format!("source.{input}"));
        for output in [
            "html", "md", "txt", "docx", "odt", "rtf", "epub", "pdf", "tex",
        ] {
            let target = dir.join(format!("{input}_to.{output}"));
            assert!(doc::convertir(&source, &target), "{input} -> {output}");
            assert!(std::fs::metadata(&target)?.len() > 0, "{input} -> {output}");
        }
        let text = dir.join(format!("{input}_text.txt"));
        assert!(doc::extraire_texte(&source, &text), "{input}");
        assert!(std::fs::read_to_string(&text)?.contains("Title"), "{input}");
    }
    let missing = dir.join("missing.docx");
    for output in [
        "html", "md", "txt", "docx", "odt", "rtf", "epub", "pdf", "tex",
    ] {
        assert!(!doc::convertir(&missing, &dir.join(format!("no.{output}"))));
    }
    assert!(!doc::extraire_texte(&missing, &dir.join("no.txt")));
    for output in ["docx", "odt", "rtf", "epub", "pdf", "html"] {
        let target = dir.join(format!("no/such/out.{output}"));
        assert!(!doc::convertir(&md, &target), "{output}");
    }
    let format = || crate::modules::doc::FormatSortie::Html;
    let made = |name: &str| dir.join(name);
    assert!(doc::convertir_csv(&md, &made("a.html"), format()));
    assert!(doc::traiter_log(&md, &made("b.html")));
    assert!(doc::convertir_yaml(&md, &made("c.html"), format()));
    assert!(doc::convertir_typst(&md, &made("d.html"), format()));
    assert!(doc::convertir_pdf(&md, &made("e.html"), format()));
    assert!(doc::convertir_avec_formats(
        &md,
        &made("f.html"),
        None,
        None
    ));
    assert!(doc::convertir_vers_pdf(&md, None).is_ok());
    assert!(doc::convertir_vers_pdf(&missing, None).is_err());
    Ok(())
}

#[test]
fn unsupported_documents_fail_instead_of_being_copied() -> Outcome {
    use crate::modules::doc;
    let dir = folder("doc_unsupported")?;
    let pptx = dir.join("slides.pptx");
    std::fs::write(&pptx, b"PK\x03\x04\xff\xfe")?;
    for ext in [
        "docx", "epub", "html", "md", "odt", "pdf", "rtf", "txt", "tex",
    ] {
        let out = dir.join(format!("slides.{ext}"));
        assert!(!doc::convertir(&pptx, &out), "pptx -> {ext}");
        assert!(!out.exists(), "pptx -> {ext}");
    }

    let deck = dir.join("deck.pptx");
    minimal_pptx(&deck)?;
    let deck_pdf = dir.join("deck.pdf");
    assert!(doc::convertir(&deck, &deck_pdf));
    assert!(std::fs::read(&deck_pdf)?.starts_with(b"%PDF"));
    let deck_txt = dir.join("deck.txt");
    assert!(!doc::convertir(&deck, &deck_txt));
    assert!(!deck_txt.exists());

    let tex = dir.join("source.tex");
    std::fs::write(&tex, "Title")?;
    let pdf = dir.join("tex.pdf");
    assert!(doc::convertir(&tex, &pdf));
    assert!(std::fs::read(&pdf)?.starts_with(b"%PDF"));

    let odt = dir.join("source.odt");
    assert!(doc::convertir(&tex, &odt));
    let md = dir.join("odt.md");
    assert!(doc::convertir(&odt, &md));
    assert!(std::fs::read_to_string(&md)?.contains("Title"));
    Ok(())
}

/// A presentation with one empty slide.
fn minimal_pptx(path: &std::path::Path) -> Outcome {
    use std::io::Write;
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const NS: &str = "xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\"";
    let rels = |kind: &str, target: &str| {
        format!(
            "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/{kind}\" Target=\"{target}\"/></Relationships>"
        )
    };
    let parts = [
        (
            "[Content_Types].xml",
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/></Types>".to_string(),
        ),
        ("_rels/.rels", rels("officeDocument", "ppt/presentation.xml")),
        (
            "ppt/presentation.xml",
            format!("<p:presentation {NS} xmlns:r=\"{REL}\"><p:sldIdLst><p:sldId id=\"256\" r:id=\"rId1\"/></p:sldIdLst><p:sldSz cx=\"9144000\" cy=\"6858000\"/></p:presentation>"),
        ),
        (
            "ppt/_rels/presentation.xml.rels",
            rels("slide", "slides/slide1.xml"),
        ),
        (
            "ppt/slides/slide1.xml",
            format!("<p:sld {NS}><p:cSld><p:spTree/></p:cSld></p:sld>"),
        ),
    ];
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path)?);
    for (name, content) in parts {
        zip.start_file(name, zip::write::SimpleFileOptions::default())?;
        zip.write_all(content.as_bytes())?;
    }
    zip.finish()?;
    Ok(())
}

/// A one page PDF that draws one image, `side` pixels wide, on 72 points.
fn pdf_with_image(path: &Path, side: u32, color: &str, components: usize, jpeg: bool) -> Outcome {
    use lopdf::content::{Content, Operation};
    use lopdf::{Document, Object, Stream, dictionary};
    let mut seed = 7u32;
    let pixels: Vec<u8> = (0..(side * side) as usize * components)
        .map(|_| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 24) as u8 & 0x3f
        })
        .collect();
    let mut image = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(side),
            "Height" => i64::from(side),
            "ColorSpace" => color,
            "BitsPerComponent" => 8,
        },
        pixels.clone(),
    );
    if jpeg {
        let mut encoded = Vec::new();
        let kind = if components == 1 {
            image::ExtendedColorType::L8
        } else {
            image::ExtendedColorType::Rgb8
        };
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, 100)
            .encode(&pixels, side, side, kind)?;
        image.dict.set("Filter", "DCTDecode");
        image.set_content(encoded);
        image.dict.set("Filter", "DCTDecode");
    } else {
        image.compress()?;
    }
    let mut doc = Document::with_version("1.5");
    let pages = doc.new_object_id();
    let image_id = doc.add_object(image);
    let draw = |name: &str| Operation::new("Do", vec![name.into()]);
    let cm = Operation::new(
        "cm",
        vec![72.into(), 0.into(), 0.into(), 72.into(), 0.into(), 0.into()],
    );
    let form = Content {
        operations: vec![draw("Im0")],
    };
    let form_id = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), 1.into(), 1.into()],
            "Matrix" => vec![1.into(), 0.into(), 0.into(), 1.into(), 0.into(), 0.into()],
            "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => image_id } },
        },
        form.encode()?,
    ));
    let content = Content {
        operations: vec![
            Operation::new("q", vec![]),
            cm,
            draw("Fm0"),
            Operation::new("Q", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode()?));
    let page = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages,
        "Contents" => content_id,
        "Resources" => dictionary! { "XObject" => dictionary! { "Fm0" => form_id } },
        "MediaBox" => vec![0.into(), 0.into(), 72.into(), 72.into()],
    });
    doc.objects.insert(
        pages,
        Object::Dictionary(
            dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 },
        ),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
    doc.trailer.set("Root", catalog);
    doc.save(path)?;
    Ok(())
}

fn image_widths(path: &Path) -> Result<Vec<i64>, lopdf::Error> {
    let doc = lopdf::Document::load(path)?;
    Ok(doc
        .objects
        .values()
        .filter_map(|object| object.as_stream().ok())
        .filter_map(|stream| stream.dict.get(b"Width").and_then(|w| w.as_i64()).ok())
        .collect())
}

#[test]
fn oversized_pdf_images_are_downsampled_only_when_asked() -> Outcome {
    use crate::modules::doc;
    let dir = folder("pdf_images")?;
    for (name, color, components, jpeg) in [
        ("rgb_flate", "DeviceRGB", 3, false),
        ("gray_flate", "DeviceGray", 1, false),
        ("rgb_jpeg", "DeviceRGB", 3, true),
        ("gray_jpeg", "DeviceGray", 1, true),
    ] {
        let big = dir.join(format!("{name}.pdf"));
        pdf_with_image(&big, 600, color, components, jpeg)?;
        let kept = dir.join(format!("{name}_kept.pdf"));
        doc::pdf_compresser(&big, &kept, 9)?;
        assert_eq!(image_widths(&kept)?, [600], "{name}");
        let smaller = dir.join(format!("{name}_small.pdf"));
        doc::pdf_compresser_images(&big, &smaller, 9)?;
        assert_eq!(image_widths(&smaller)?, [150], "{name}");
    }
    let low = dir.join("low.pdf");
    pdf_with_image(&low, 100, "DeviceRGB", 3, false)?;
    let same = dir.join("low_out.pdf");
    doc::pdf_compresser_images(&low, &same, 5)?;
    assert_eq!(image_widths(&same)?, [100]);
    let odd = dir.join("cmyk.pdf");
    pdf_with_image(&odd, 600, "DeviceCMYK", 4, false)?;
    doc::pdf_compresser_images(&odd, &same, 5)?;
    assert_eq!(image_widths(&same)?, [600]);
    Ok(())
}

#[test]
fn pdf_tools_fail_cleanly_on_a_broken_file_and_accept_other_documents() -> Outcome {
    use crate::modules::doc::{self, PositionNumero, RectPct};
    let dir = folder("pdf_errors")?;
    let broken = dir.join("broken.pdf");
    std::fs::write(&broken, b"%PDF-1.5 nothing")?;
    let text = dir.join("notes.txt");
    std::fs::write(&text, "hello")?;
    let out = dir.join("out.pdf");
    for input in [&broken, &text] {
        let good = input == &text;
        let results = [
            doc::pdf_rotate(input, &out, 90, None).is_ok(),
            doc::pdf_compresser(input, &out, 5).is_ok(),
            doc::pdf_crop(input, &out, 0.1, 0.1, 0.8, 0.8, Some(&[1])).is_ok(),
            doc::pdf_organiser(input, &out, &[1]).is_ok(),
            doc::pdf_numeroter(input, &out, 1, PositionNumero::BasCentre, 10.0).is_ok(),
            doc::pdf_watermark(input, &out, "w", 20.0, 0.5, None).is_ok(),
            doc::pdf_annoter(
                input,
                &out,
                "a",
                RectPct {
                    x: 0.1,
                    y: 0.1,
                    largeur: 0.2,
                    hauteur: 0.2,
                },
                None,
            )
            .is_ok(),
            doc::pdf_signer(input, &out, "s", PositionNumero::BasCentre, 10.0, None).is_ok(),
            doc::pdf_reparer(input, &out).is_ok(),
            doc::pdf_split(input, &dir.join("pages")).is_ok(),
            doc::pdf_merge(&[input, input], &out).is_ok(),
            doc::pdf_proteger(input, &out, "o", "u", true, true).is_ok(),
        ];
        assert!(
            results.iter().all(|ok| *ok == good),
            "{input:?} {results:?}"
        );
    }
    Ok(())
}

#[test]
fn every_job_action_succeeds_on_a_good_file_and_fails_on_a_broken_one() -> Outcome {
    let dir = folder("job_matrix")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let sound = copy("audio/mp3.mp3", &dir, "sound.mp3")?;
    let clip = copy("video/mkv.mkv", &dir, "clip.mkv")?;
    let movie = copy("video/mp4.mp4", &dir, "movie.mp4")?;
    let notes = copy("doc/txt.txt", &dir, "notes.txt")?;
    let paper = dir.join("paper.pdf");
    crate::modules::doc::pdf_merge(
        &[
            &copy("doc/pdf.pdf", &dir, "a.pdf")?,
            &copy("doc/pdf.pdf", &dir, "b.pdf")?,
        ],
        &paper,
    )?;
    std::fs::write(
        dir.join("movie.fr.srt"),
        "1\n00:00:00,000 --> 00:00:01,000\nBonjour\n",
    )?;
    let bundle = dir.join("bundle");
    std::fs::create_dir_all(bundle.join("inner"))?;
    std::fs::write(bundle.join("inner/file.txt"), "content")?;
    let zipped = dir.join("zipped.zip");
    assert!(crate::modules::archive::compresser(
        &notes, &zipped, "zip", 5
    ));

    let broken = dir.join("broken");
    std::fs::create_dir_all(&broken)?;
    let bad = |name: &str| -> std::io::Result<PathBuf> {
        let path = broken.join(name);
        std::fs::write(&path, b"not what the extension says")?;
        Ok(path)
    };

    let mut app = app(&dir);
    app.format_choisi = "png".into();
    let mut job = |module: ModuleType, action: &str, format: &str, input: &Path| {
        app.module_actif = module;
        app.format_choisi = format.into();
        match module {
            ModuleType::Archive => app.archive_action = action.into(),
            ModuleType::Audio => app.audio_action = action.into(),
            ModuleType::Doc => app.doc_action = action.into(),
            ModuleType::Image => app.image_action = action.into(),
            ModuleType::Video => app.video_action = action.into(),
            _ => {}
        }
        app.current_files = vec![input.to_path_buf()];
        run(&mut app).map(|failures| failures == 0)
    };

    use ModuleType::{Archive, Audio, Doc, Image, Video};
    for (module, action, format, input) in [
        (Archive, "compress", "zip", &notes),
        (Archive, "compress", "7z", &notes),
        (Archive, "compress", "tar.gz", &notes),
        (Archive, "extract", "zip", &zipped),
        (Archive, "convert", "7z", &zipped),
        (Archive, "multi", "zip", &bundle),
        (Audio, "Convert", "flac", &sound),
        (Audio, "extract", "mka", &clip),
        (Video, "Convert", "mkv", &movie),
        (Video, "trim", "mkv", &clip),
        (Video, "mux", "mkv", &movie),
        (Video, "thumbnail", "jpg", &clip),
        (Video, "merge", "mkv", &clip),
        (Doc, "pdf_split", "pdf", &paper),
        (Doc, "pdf_merge", "pdf", &paper),
        (Doc, "pdf_rotate", "pdf", &paper),
        (Doc, "pdf_compress", "pdf", &paper),
        (Doc, "pdf_crop", "pdf", &paper),
        (Doc, "pdf_repair", "pdf", &paper),
        (Doc, "pdf_watermark", "pdf", &paper),
        (Doc, "pdf_annotate", "pdf", &paper),
        (Doc, "pdf_sign", "pdf", &paper),
        (Doc, "pdf_numbers", "pdf", &paper),
        (Doc, "pdf_protect", "pdf", &paper),
        (Image, "Convert", "png", &photo),
        (Image, "Convert", "ico", &photo),
        (Image, "resize", "png", &photo),
        (Image, "rotate", "png", &photo),
        (Image, "crop", "png", &photo),
        (Image, "watermark", "png", &photo),
        (Image, "meme", "png", &photo),
        (Image, "upscale", "png", &photo),
        (Image, "unknown", "png", &photo),
        (Doc, "unknown", "pdf", &notes),
    ] {
        assert!(
            job(module, action, format, input)?,
            "{module:?} {action} {format}"
        );
    }

    let lost = bad("lost.mkv")?;
    let torn = bad("torn.pdf")?;
    let smudge = bad("smudge.jpg")?;
    let crumb = bad("crumb.zip")?;
    for (module, action, format, input) in [
        (Archive, "extract", "zip", &crumb),
        (Archive, "convert", "7z", &crumb),
        (Audio, "Convert", "flac", &lost),
        (Audio, "extract", "mka", &lost),
        (Video, "Convert", "mp4", &lost),
        (Video, "trim", "mkv", &lost),
        (Video, "mux", "mkv", &lost),
        (Video, "sub_extract", "srt", &lost),
        (Video, "sub_burn", "mp4", &lost),
        (Video, "thumbnail", "jpg", &lost),
        (Video, "merge", "mkv", &lost),
        (Doc, "pdf_split", "pdf", &torn),
        (Doc, "pdf_merge", "pdf", &torn),
        (Doc, "pdf_rotate", "pdf", &torn),
        (Doc, "pdf_compress", "pdf", &torn),
        (Doc, "pdf_crop", "pdf", &torn),
        (Doc, "pdf_organize", "pdf", &torn),
        (Doc, "pdf_delete_pages", "pdf", &torn),
        (Doc, "pdf_repair", "pdf", &torn),
        (Doc, "pdf_watermark", "pdf", &torn),
        (Doc, "pdf_annotate", "pdf", &torn),
        (Doc, "pdf_sign", "pdf", &torn),
        (Doc, "pdf_numbers", "pdf", &torn),
        (Doc, "pdf_protect", "pdf", &torn),
        (Doc, "pdf_unlock", "pdf", &torn),
        (Image, "Convert", "png", &smudge),
        (Image, "Convert", "ico", &smudge),
        (Image, "resize", "png", &smudge),
        (Image, "rotate", "png", &smudge),
        (Image, "crop", "png", &smudge),
        (Image, "watermark", "png", &smudge),
        (Image, "meme", "png", &smudge),
        (Image, "upscale", "png", &smudge),
        (Image, "html_to_image", "png", &lost),
        (Image, "unknown", "png", &smudge),
    ] {
        let good = job(module, action, format, input)?;
        if action != "html_to_image" {
            assert!(!good, "{module:?} {action} {format} accepted a broken file");
        }
    }
    Ok(())
}

fn finish_workflow(app: &mut OxytoolsApp) -> Outcome {
    let ctx = egui::Context::default();
    app.start_workflow(&ctx);
    let start = Instant::now();
    while app.workflow.run.is_some() {
        app.advance_workflow(&ctx);
        if start.elapsed() > Duration::from_secs(120) {
            return Err("workflow did not finish".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

#[test]
fn a_recorded_workflow_chains_tags_rename_images_and_archives() -> Outcome {
    let dir = folder("workflow_chain")?;
    let clip = copy("video/mkv.mkv", &dir, "clip.mkv")?;
    let mut app = app(&dir);
    let lang = app.lang;
    app.current_files = vec![clip.clone()];
    app.tag_edit_val = "A title".into();
    for action in ["title", "reset", "watched", "nfo", "poster", "nfo_poster"] {
        app.add_step("tag", action);
    }
    app.rename_cfg.insert_text = "done_".into();
    app.rename_cfg.insert_enabled = true;
    app.add_step("rename", "apply");
    app.add_step("archive", "compress");
    assert_eq!(app.workflow.steps.len(), 8);

    app.module_actif = ModuleType::Workflow;
    let mut screen = Screen::new(&mut app);
    screen.click_nth(&mut app, "⬇", 0)?;
    screen.click_nth(&mut app, "⬆", 1)?;
    app.workflow.name = "tags".into();
    screen.click(&mut app, lang.rename_save)?;
    screen.click_nth(&mut app, "✖", 0)?;
    assert_eq!(app.workflow.steps.len(), 7);
    screen.click(&mut app, lang.rename_load)?;
    assert_eq!(app.workflow.steps.len(), 8);
    assert_eq!(app.workflow.steps[0].action(), "title");

    let mut reloaded = OxytoolsApp {
        custom_config_dir: Some(dir.clone()),
        ..OxytoolsApp::default()
    };
    reloaded.load_presets();
    assert_eq!(reloaded.workflow.presets.len(), 1);

    app.workflow.steps.retain(|s| {
        matches!(s.action(), "title" | "reset") || s.module == "rename" || s.module == "archive"
    });
    finish_workflow(&mut app)?;
    assert_eq!(app.workflow.message, lang.wf_done);
    assert!(dir.join("done_clip.mkv").exists());
    assert!(dir.join("done_clip_oxytools.zip").exists());
    screen.step(&mut app, Vec::new());
    screen.click_nth(&mut app, "✖", 4)?;
    assert!(app.workflow.presets.is_empty());
    app.workflow.steps.clear();
    screen.step(&mut app, Vec::new());
    assert!(app.workflow.steps.len() == 1 && app.workflow.steps[0].is_empty());
    screen.click(&mut app, lang.wf_choose)?;
    screen.click_nth(&mut app, lang.tab_archive, 1)?;
    assert!(app.workflow.editing.is_some());
    assert!(app.module_actif == ModuleType::Archive);
    app.archive_action = "compress".into();
    screen.click(&mut app, &lang.wf_validate.replace("{}", "1"))?;
    assert_eq!(app.workflow.steps[0].action(), "compress");
    screen.click(&mut app, "➕")?;
    assert_eq!(app.workflow.steps.len(), 2);
    screen.click_nth(&mut app, "⚙", 0)?;
    assert!(app.module_actif == ModuleType::Archive);
    screen.click(&mut app, &lang.wf_validate.replace("{}", "1"))?;
    assert!(app.module_actif == ModuleType::Workflow && app.workflow.editing.is_none());
    screen.click_nth(&mut app, "⚙", 0)?;
    screen.click(&mut app, lang.wf_cancel)?;
    assert!(app.module_actif == ModuleType::Workflow && app.workflow.editing.is_none());
    Ok(())
}

#[test]
fn a_workflow_stops_at_the_step_that_fails_and_runs_folder_steps() -> Outcome {
    let dir = folder("workflow_fail")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let source = dir.join("source");
    std::fs::create_dir_all(source.join("one"))?;
    std::fs::write(source.join("one/a.txt"), "a")?;
    let dest = dir.join("backups");
    std::fs::create_dir_all(&dest)?;
    let mut app = app(&dir);
    let lang = app.lang;
    app.archive_backup_source = source.to_string_lossy().into();
    app.archive_backup_dest = dest.to_string_lossy().into();
    app.add_step("archive", "backup");
    assert!(!app.needs_files());
    finish_workflow(&mut app)?;
    assert_eq!(app.workflow.message, lang.wf_done);

    app.workflow.steps.clear();
    app.archive_multi_source = source.to_string_lossy().into();
    app.format_choisi = "zip".into();
    app.add_step("archive", "multi");
    finish_workflow(&mut app)?;
    assert!(source.join("one.zip").exists());
    app.archive_multi_source = dir.join("missing").to_string_lossy().into();
    app.workflow.steps.clear();
    app.add_step("archive", "multi");
    finish_workflow(&mut app)?;
    assert_eq!(app.workflow.message, lang.wf_failed.replace("{}", "1"));

    app.workflow.steps.clear();
    app.current_files = vec![photo.clone()];
    app.rotation_angle = 90;
    app.add_step("image", "rotate");
    app.format_choisi = "png".into();
    app.add_step("image", "Convert");
    app.add_step("doc", "pdf_repair");
    app.add_step("audio", "extract");
    app.add_step("video", "thumbnail");
    app.module_actif = ModuleType::Workflow;
    Screen::new(&mut app);
    finish_workflow(&mut app)?;
    assert_eq!(app.workflow.message, lang.wf_failed.replace("{}", "3"));
    assert_eq!(app.current_files, [photo]);
    Ok(())
}

#[test]
fn the_archive_audio_video_and_settings_tabs_respond_to_clicks() -> Outcome {
    let dir = folder("tab_clicks")?;
    let sound = copy("audio/mp3.mp3", &dir, "sound.mp3")?;
    let parent = dir.join("parent");
    std::fs::create_dir_all(&parent)?;
    let mut app = app(&dir);
    let lang = app.lang;

    app.module_actif = ModuleType::Archive;
    app.archive_action = "compress".into();
    app.format_choisi = "zip".into();
    let mut screen = Screen::new(&mut app);
    screen.click(&mut app, lang.keep_quality)?;
    screen.click(&mut app, lang.save_format)?;
    assert!(app.keep_quality_archive && app.save_archive_format);
    screen.pick(&mut app, 1, "7z")?;
    assert_eq!(app.format_choisi, "7z");
    screen.pick(&mut app, 0, lang.act_multi)?;
    assert_eq!(app.archive_action, "multi");
    app.archive_multi_source = parent.to_string_lossy().into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.arc_multi_run)?;
    assert_eq!(
        *app.status.lock().map_err(|e| e.to_string())?,
        lang.arc_no_subfolders
    );
    app.archive_multi_source = dir.join("missing").to_string_lossy().into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.arc_multi_run)?;
    app.archive_action = "backup".into();
    app.archive_backup_source = parent.to_string_lossy().into();
    app.archive_backup_dest = dir.to_string_lossy().into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.arc_run_backup)?;
    app.archive_backup_source = dir.join("missing").to_string_lossy().into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.arc_run_backup)?;

    app.module_actif = ModuleType::Audio;
    app.audio_action = "Convert".into();
    app.current_files = vec![sound];
    app.format_choisi = "flac".into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.audio_detect_codec)?;
    assert!(!app.audio_formats_dispo.is_empty());
    screen.click(&mut app, lang.keep_quality)?;
    screen.click(&mut app, lang.save_format)?;
    assert!(app.save_audio_format);
    screen.pick(&mut app, 0, lang.audio_extract)?;
    assert_eq!(app.audio_action, "extract");

    app.module_actif = ModuleType::Video;
    app.video_action = "Convert".into();
    app.format_choisi = "mkv".into();
    app.video_codec = "auto".into();
    app.video_accel = "auto".into();
    app.copie_flux = false;
    screen.step(&mut app, Vec::new());
    for label in [
        lang.video_stream_copy,
        lang.video_stream_copy,
        lang.keep_quality,
        lang.video_tonemap,
        lang.video_no_subs,
        lang.save_format,
        lang.video_cmd_preview,
    ] {
        screen.click(&mut app, label)?;
    }
    assert!(app.video_tonemap && app.video_no_subs && app.save_video_format);
    screen.pick(&mut app, 4, lang.video_rate_crf)?;
    assert_eq!(app.video_rate_mode, "crf");
    screen.pick(&mut app, 4, lang.video_rate_bitrate)?;
    assert_eq!(app.video_rate_mode, "bitrate");
    screen.pick(&mut app, 5, "720p")?;
    assert_eq!(app.video_height, 720);
    screen.pick(&mut app, 2, "h264")?;
    assert_eq!(app.video_codec, "h264");
    screen.pick(&mut app, 3, "software")?;
    assert_eq!(app.video_accel, "software");
    screen.pick(&mut app, 1, "mp4")?;
    assert_eq!(app.format_choisi, "mp4");

    app.module_actif = ModuleType::Settings;
    app.max_parallel_jobs = 2;
    screen.step(&mut app, Vec::new());
    screen.pick(&mut app, 0, lang.settings_theme_light)?;
    assert_eq!(app.current_theme, "Light");
    screen.click(&mut app, lang.tut_open)?;
    assert_eq!(app.tutorial_page, Some(0));
    app.tutorial_page = None;
    screen.step(&mut app, Vec::new());
    Ok(())
}

#[test]
fn the_tag_tab_buttons_tag_the_queued_file() -> Outcome {
    let dir = folder("tag_tab")?;
    let clip = copy("video/mkv.mkv", &dir, "clip.mkv")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Tag;
    app.current_files = vec![clip];
    app.tag_edit_val = "Title".into();
    let lang = app.lang;
    let mut screen = Screen::new(&mut app);
    for label in [
        lang.tag_edit_title,
        lang.tag_mark_watched,
        lang.tag_inject_nfo,
        lang.tag_add_poster,
        lang.tag_inject_nfo_and_poster,
        lang.tag_reset_tags,
    ] {
        screen.click(&mut app, label)?;
    }
    screen.click(&mut app, lang.tag_custom_nfo)?;
    screen.click(&mut app, lang.tag_custom_poster)?;
    assert!(app.use_custom_nfo && app.use_custom_poster);
    app.custom_nfo_path = Some(dir.join("other.nfo"));
    app.custom_poster_path = Some(dir.join("other.jpg"));
    screen.step(&mut app, Vec::new());
    assert!(!screen.found("📄 other.nfo").is_empty());
    assert!(!screen.found("🖼 other.jpg").is_empty());
    Ok(())
}

#[test]
fn a_keys_file_outside_the_config_folder_is_remembered() -> Outcome {
    let dir = folder("keys_outside")?;
    let outside = folder("keys_outside_file")?.join("my keys.env");
    std::fs::write(&outside, "tmdb key = \"abc\"\nFANART_API_KEY=def\n")?;
    let mut first = app(&dir);
    first.import_keys_file(outside.clone());
    let mut second = app(&dir);
    second.load_config();
    assert_eq!(second.keys_env_path, Some(outside));
    assert_eq!(second.tmdb_api_key, "abc");
    assert_eq!(second.fanart_api_key, "def");
    Ok(())
}

#[test]
fn the_scraper_tab_saves_keys_and_writes_the_chosen_result_offline() -> Outcome {
    use crate::app_state::ScrapeEntry;
    let dir = folder("scrap_tab")?;
    let movie = dir.join("Film (2001).mkv");
    std::fs::write(&movie, b"x")?;
    let season = dir.join("Show");
    std::fs::create_dir_all(&season)?;
    let episode = season.join("Show.S01E01.mkv");
    std::fs::write(&episode, b"x")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Scrapper;
    app.tmdb_api_key.clear();
    app.fanart_api_key.clear();
    app.fetch_fanart = false;
    app.fetch_clearlogo = false;
    app.keys_env_path = Some(dir.join("keys.env"));
    let lang = app.lang;
    let mut screen = Screen::new(&mut app);

    screen.click(&mut app, lang.scrap_save_keys)?;
    assert!(std::fs::read_to_string(dir.join("keys.env"))?.contains("TMDB_API_KEY="));
    app.keys_env_path = Some(dir.join("no/such/keys.env"));
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.scrap_save_keys)?;
    assert!(app.scrap_status.starts_with("⚠️"));
    screen.click(&mut app, lang.scrap_fetch_fanart)?;
    screen.click(&mut app, lang.scrap_fetch_fanart)?;
    screen.click(&mut app, lang.scrap_fetch_clearlogo)?;
    screen.click(&mut app, lang.scrap_fetch_clearlogo)?;
    for label in [lang.scrap_movie, lang.scrap_series] {
        screen.click(&mut app, label)?;
        assert_eq!(
            *app.status.lock().map_err(|e| e.to_string())?,
            lang.scrap_error_no_key
        );
    }
    screen.click(&mut app, lang.scrap_manual_search)?;
    assert!(app.scrap_popup_query.is_some());
    screen.click(&mut app, lang.scrap_manual_search)?;
    assert!(app.scrap_popup_query.is_none());
    *app.no_result_flag.lock().map_err(|e| e.to_string())? = true;
    screen.step(&mut app, Vec::new());
    assert!(app.scrap_popup_query.is_some());
    app.scrap_popup_query = None;

    let texture = screen.ctx.load_texture(
        "poster",
        egui::ColorImage::filled([9, 13], egui::Color32::RED),
        Default::default(),
    );
    let show = |app: &OxytoolsApp, is_series: bool| -> Outcome {
        let data = scrap::ScrapeResult {
            id: 1,
            title: if is_series { "Show" } else { "Film" }.into(),
            release_date: "2001-02-03".into(),
            is_series,
            ..Default::default()
        };
        let mut results = app.results_ui.lock().map_err(|e| e.to_string())?;
        *results = vec![ScrapeEntry {
            data,
            texture: (!is_series).then(|| texture.clone()),
        }];
        Ok(())
    };
    app.current_files = vec![movie];
    show(&app, false)?;
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.scrap_choose)?;
    assert!(dir.join("Extras/Film (2001).nfo").exists());
    for target in [episode, season.clone()] {
        app.current_files = vec![target];
        show(&app, true)?;
        screen.step(&mut app, Vec::new());
        screen.click(&mut app, lang.scrap_choose)?;
    }
    assert!(std::fs::read_dir(&season)?.count() > 1);

    app.scrap_fullscreen = Some(texture.clone());
    screen.step(&mut app, Vec::new());
    screen.step(&mut app, Vec::new());
    app.scrap_fullscreen = None;

    for (button, kind) in [(lang.scrap_series, "series"), (lang.scrap_movie, "movie")] {
        app.workflow.steps.clear();
        app.add_step("scrap", "movie");
        app.edit_step(0);
        screen.step(&mut app, Vec::new());
        screen.click(&mut app, button)?;
        assert_eq!(app.workflow.steps[0].action(), kind);
        assert!(app.workflow.editing.is_none());
    }
    Ok(())
}

#[test]
fn archives_keep_their_folder_tree_in_every_format() -> Outcome {
    use crate::modules::archive;
    let dir = folder("archive_tree")?;
    let tree = dir.join("tree");
    std::fs::create_dir_all(tree.join("a/b"))?;
    std::fs::write(tree.join("top.txt"), "top")?;
    std::fs::write(tree.join("a/b/deep.txt"), "deep")?;
    for format in ["zip", "7z", "tar.gz", "tgz"] {
        let packed = dir.join(format!("packed.{format}"));
        assert!(archive::compresser(&tree, &packed, format, 5), "{format}");
        let out = dir.join(format!("out_{}", format.replace('.', "_")));
        assert!(archive::extraire(&packed, &out), "{format}");
        let target = dir.join(format!("again_{}.zip", format.replace('.', "_")));
        assert!(archive::convertir(&packed, &target, "zip"), "{format}");
        assert!(!archive::compresser(
            &dir.join("missing"),
            &packed,
            format,
            5
        ));
        std::fs::write(&packed, b"broken")?;
        assert!(!archive::extraire(&packed, &out), "{format}");
        assert!(!archive::convertir(&packed, &target, "zip"), "{format}");
    }
    let plain = dir.join("plain.tar");
    let mut builder = tar::Builder::new(std::fs::File::create(&plain)?);
    builder.append_dir_all("tree", &tree)?;
    builder.finish()?;
    assert!(archive::extraire(&plain, &dir.join("out_plain")));
    assert!(dir.join("out_plain/tree/a/b/deep.txt").exists());
    assert!(archive::compresser(
        &tree.join("top.txt"),
        &dir.join("one.tar"),
        "tar",
        5
    ));
    assert!(!archive::compresser(
        &dir.join("missing"),
        &dir.join("no.tar"),
        "tar",
        5
    ));
    std::fs::write(&plain, b"broken")?;
    assert!(!archive::extraire(&plain, &dir.join("out_broken")));
    let unknown = dir.join("x.rar");
    std::fs::write(&unknown, b"x")?;
    assert!(!archive::compresser(&tree, &unknown, "cab", 5));
    assert!(!archive::extraire(&unknown, &dir.join("none")));
    let odd = dir.join("noext");
    std::fs::write(&odd, b"x")?;
    assert!(!archive::extraire(&odd, &dir.join("none")));
    Ok(())
}

#[test]
fn drop_downs_and_check_boxes_work_on_every_action() -> Outcome {
    use egui::accesskit::Role;
    let dir = folder("widgets")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let mut app = app(&dir);
    app.current_files = vec![photo];
    let mut screen = Screen::new(&mut app);
    let actions: &[(ModuleType, &[&str])] = &[
        (
            ModuleType::Archive,
            &["compress", "extract", "convert", "multi", "backup"],
        ),
        (ModuleType::Audio, &["Convert", "extract"]),
        (
            ModuleType::Doc,
            &[
                "Convert",
                "pdf_annotate",
                "pdf_compress",
                "pdf_crop",
                "pdf_delete_pages",
                "pdf_merge",
                "pdf_numbers",
                "pdf_organize",
                "pdf_protect",
                "pdf_repair",
                "pdf_rotate",
                "pdf_sign",
                "pdf_split",
                "pdf_unlock",
                "pdf_watermark",
            ],
        ),
        (
            ModuleType::Image,
            &[
                "Convert",
                "resize",
                "rotate",
                "crop",
                "watermark",
                "meme",
                "upscale",
                "html_to_image",
            ],
        ),
        (
            ModuleType::Video,
            &["Convert", "trim", "merge", "sub_burn", "thumbnail"],
        ),
        (ModuleType::Settings, &["settings"]),
    ];
    for (module, names) in actions {
        for action in *names {
            app.module_actif = *module;
            match module {
                ModuleType::Archive => app.archive_action = (*action).into(),
                ModuleType::Audio => app.audio_action = (*action).into(),
                ModuleType::Doc => app.doc_action = (*action).into(),
                ModuleType::Image => app.image_action = (*action).into(),
                ModuleType::Video => app.video_action = (*action).into(),
                _ => {}
            }
            screen.step(&mut app, Vec::new());
            screen.step(&mut app, Vec::new());
            let of = |screen: &Screen, wanted: Role| -> Vec<egui::Pos2> {
                screen
                    .nodes
                    .iter()
                    .filter(|(role, _, _)| *role == wanted)
                    .map(|(_, _, rect)| rect.center())
                    .collect()
            };
            for pos in of(&screen, Role::CheckBox) {
                screen.press(&mut app, pos);
                screen.press(&mut app, pos);
            }
            for pos in of(&screen, Role::ComboBox) {
                screen.press(&mut app, pos);
                screen.press(&mut app, egui::pos2(1590.0, 3990.0));
            }
        }
    }
    Ok(())
}

#[test]
fn the_main_window_shows_progress_and_clears_the_queue() -> Outcome {
    let dir = folder("main_window")?;
    let notes = copy("doc/txt.txt", &dir, "notes.txt")?;
    let mut app = app(&dir);
    let lang = app.lang;
    app.module_actif = ModuleType::Archive;
    app.archive_action = "compress".into();
    let mut screen = Screen::new(&mut app);
    for tab in [lang.tab_doc, lang.tab_image, lang.tab_archive] {
        screen.click(&mut app, tab)?;
    }
    *app.fichiers_produits.lock().map_err(|e| e.to_string())? = Some(vec![notes.clone()]);
    app.deps_manquantes = vec!["ffmpeg".into()];
    screen.step(&mut app, Vec::new());
    assert_eq!(app.current_files, [notes]);
    app.format_choisi = "zip".into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.run_all)?;
    let start = Instant::now();
    while *app.completed_jobs.lock().map_err(|e| e.to_string())? < 1 {
        if start.elapsed() > Duration::from_secs(30) {
            return Err("job did not finish".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    screen.step(&mut app, Vec::new());
    *app.total_jobs.lock().map_err(|e| e.to_string())? = 3;
    screen.step(&mut app, Vec::new());
    app.conv_progress
        .lock()
        .map_err(|e| e.to_string())?
        .insert(1, 0.5);
    screen.step(&mut app, Vec::new());
    app.process = Some(std::process::Command::new("cargo").arg("-V").spawn()?);
    let start = Instant::now();
    while app.process.is_some() && start.elapsed() < Duration::from_secs(30) {
        screen.step(&mut app, Vec::new());
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(app.process.is_none());
    screen.click(&mut app, lang.clear_all)?;
    assert!(app.current_files.is_empty());
    Ok(())
}

#[test]
fn time_page_and_folder_helpers_read_what_users_type() -> Outcome {
    use crate::utils;
    assert_eq!(utils::parse_time_to_secs("01:02:03"), Some(3723.0));
    assert_eq!(utils::parse_time_to_secs("02:03.5"), Some(123.5));
    assert_eq!(utils::parse_time_to_secs("12"), None);
    assert_eq!(utils::parse_time_to_secs("a:b"), None);
    assert_eq!(utils::parse_pages_spec(" 1, 3, "), Ok(Some(vec![1, 3])));
    assert_eq!(utils::parse_pages_spec("1-end"), Ok(None));
    assert_eq!(utils::parse_pages_spec(""), Ok(None));
    for invalid in ["1,3,x", "2-5", "x", "0", ","] {
        assert!(utils::parse_pages_spec(invalid).is_err(), "{invalid}");
    }
    let dir = folder("helpers")?;
    std::fs::create_dir_all(dir.join("season/extra"))?;
    std::fs::create_dir_all(dir.join("season/Extras"))?;
    for name in [
        "season/a.mkv",
        "season/extra/b.MKV",
        "season/c.txt",
        "d.mkv",
        "season/Extras/trailer.mkv",
    ] {
        std::fs::write(dir.join(name), b"x")?;
    }
    let found = utils::expand_to_mkv(&[dir.join("season"), dir.join("d.mkv")]);
    assert_eq!(found.len(), 3);
    assert_eq!(utils::get_duration_secs(&dir.join("d.mkv")), None);
    Ok(())
}

#[test]
fn reserver_never_overwrites() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::archive::{liberer, reserver};
    let dir = std::env::temp_dir().join(format!("oxytools_reserve_{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    for (name, second) in [
        ("photos.zip", "photos_2.zip"),
        ("notes.txt.gz", "notes_2.txt.gz"),
        ("photos.tar.gz", "photos_2.tar.gz"),
    ] {
        assert_eq!(reserver(&dir.join(name), false), Ok(dir.join(name)));
        assert_eq!(reserver(&dir.join(name), false), Ok(dir.join(second)));
        liberer(&dir.join(second));
        assert!(!dir.join(second).exists());
    }
    assert_eq!(reserver(&dir.join("v1.0"), true), Ok(dir.join("v1.0")));
    assert_eq!(reserver(&dir.join("v1.0"), true), Ok(dir.join("v1.0_2")));
    std::fs::write(dir.join("v1.0/keep.txt"), "x")?;
    liberer(&dir.join("v1.0"));
    assert!(dir.join("v1.0/keep.txt").exists());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn a_backup_never_contains_backups() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::archive::backup_zip;
    let dir = std::env::temp_dir().join(format!("oxytools_backup_{}", std::process::id()));
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("data.txt"), "data")?;
    for dest in [dir.clone(), dir.join("saves")] {
        let first = backup_zip(&dir, &dest, &[])?;
        let second = backup_zip(&dir, &dest, &[])?;
        assert_ne!(first, second);
        let zip = zip::ZipArchive::new(std::fs::File::open(&second)?)?;
        let names = zip.file_names().collect::<Result<Vec<_>, _>>()?;
        assert!(names.iter().any(|n| n == "data.txt"), "{names:?}");
        assert!(
            !names.iter().any(|n| n.starts_with("saves/Backup_")),
            "{names:?}"
        );
        if dest == dir {
            assert!(!names.iter().any(|n| n.starts_with("Backup_")), "{names:?}");
        }
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn a_rename_never_leaves_the_folder() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::rename::apply_renames;
    let dir = std::env::temp_dir().join(format!("oxytools_traversal_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("inner/sub"))?;
    let file = dir.join("inner/a.txt");
    std::fs::write(&file, "a")?;
    for name in ["../a.txt", "sub/a.txt", "/tmp/a.txt", "..", ".", "", "b/"] {
        let results = apply_renames(&[(file.clone(), name.into())]);
        assert!(!results.iter().any(|r| r.success), "{name}");
        assert!(file.exists(), "{name}");
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn cleanup_keeps_the_tools_of_another_instance() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::binaries;
    binaries::extraire_deps()?;
    let ffmpeg = binaries::get_ffmpeg();
    let lock = std::env::temp_dir()
        .join("oxytools_tools")
        .join(format!("{}.lock", crate::VERSION));
    let other = std::fs::File::open(lock)?;
    other.lock_shared()?;
    binaries::cleanup();
    assert!(ffmpeg.exists());
    other.unlock()?;
    Ok(())
}

#[test]
fn an_invalid_regex_is_reported() {
    use crate::modules::rename::{RenameConfig, ReplaceRule};
    let mut cfg = RenameConfig {
        multi_replace: true,
        multi_replace_enabled: true,
        ..RenameConfig::default()
    };
    let mut rule = ReplaceRule::new("(", "");
    rule.use_regex = true;
    cfg.replace_list.rules.push(rule);
    assert!(cfg.regex_error().is_some_and(|e| e.starts_with("Regex:")));
    cfg.replace_list.rules[0].enabled = false;
    assert_eq!(cfg.regex_error(), None);
}

#[test]
fn image_outputs_hold_the_expected_pixels() -> Outcome {
    use crate::modules::pic;
    use image::{GenericImageView, Rgba, RgbaImage};
    let dir = folder("pic_content")?;
    let path = |name: &str| dir.join(name);

    let clear = path("clear.png");
    RgbaImage::from_pixel(20, 10, Rgba([0, 0, 0, 0])).save(&clear)?;
    assert!(pic::convertir(&clear, &path("clear.jpg")));
    assert!(image::open(path("clear.jpg"))?.get_pixel(5, 5).0[0] > 250);

    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg).encode_image(&image::RgbImage::new(80, 40))?;
    let mut exif = vec![0xFF, 0xE1, 0x00, 0x22];
    exif.extend_from_slice(b"Exif\0\0MM\0\x2A\0\0\0\x08");
    exif.extend_from_slice(b"\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
    jpeg.splice(2..2, exif);
    let turned = path("turned.jpg");
    std::fs::write(&turned, jpeg)?;
    assert!(pic::convertir(&turned, &path("turned.png")));
    assert_eq!(image::image_dimensions(path("turned.png"))?, (40, 80));

    let svg = path("shape.svg");
    std::fs::write(
        &svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="40"><rect width="20" height="20" fill="red" fill-opacity="0.5"/><text x="40" y="30" font-size="30">HELLO</text></svg>"#,
    )?;
    assert!(pic::convertir(&svg, &path("shape.png")));
    let shape = image::open(path("shape.png"))?;
    assert_eq!(shape.get_pixel(5, 5).0, [255, 0, 0, 128]);
    let written = shape.pixels().any(|(x, _, p)| x >= 40 && p.0[3] > 0);
    assert!(written, "SVG text");
    assert!(pic::compresser(&svg, &path("shape.pdf"), 5));
    pic::convertir_jxl_lossless(&svg, "shape")?;
    assert!(pic::pivoter(&path("shape.jxl"), &path("back.jxl"), 90));

    let deep = path("deep.png");
    let color = image::Rgb([1000u16, 30000, 60000]);
    image::ImageBuffer::from_pixel(16, 16, color).save(&deep)?;
    pic::convertir_jxl_lossless(&deep, "deep")?;
    assert!(pic::convertir(&path("deep.jxl"), &path("deep_back.png")));
    let back = image::open(path("deep_back.png"))?.into_rgb16();
    assert_eq!(*back.get_pixel(3, 3), color);

    let gif = path("moving.gif");
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(std::fs::File::create(&gif)?);
        for x in [0, 1] {
            let mut frame = RgbaImage::new(16, 8);
            frame.put_pixel(x * 8, 0, Rgba([200, 0, 0, 255]));
            encoder.encode_frame(image::Frame::new(frame))?;
        }
    }
    assert!(pic::pivoter(&gif, &path("moved.gif"), 180));
    let reader = std::io::BufReader::new(std::fs::File::open(path("moved.gif"))?);
    let frames = image::AnimationDecoder::into_frames(image::codecs::gif::GifDecoder::new(reader)?)
        .collect_frames()?;
    assert_eq!(frames.len(), 2);
    let second = frames[1].buffer();
    assert_eq!(second.get_pixel(7, 7).0[3], 255);
    assert_eq!(second.get_pixel(15, 7).0[3], 0, "first frame left behind");

    assert!(pic::redimensionner_pixels(&clear, &path("wide.png"), 60, 0));
    assert_eq!(image::image_dimensions(path("wide.png"))?, (60, 30));
    assert!(pic::redimensionner_poids(&clear, &path("fits.png"), 1000));
    assert_eq!(image::image_dimensions(path("fits.png"))?, (20, 10));

    let html = path("page.html");
    let long = format!("<style>p {{ }}</style><p>a{}</p>", "é".repeat(200));
    std::fs::write(&html, long)?;
    assert!(pic::html_to_image(&html, &path("page.png"), 1024));

    let black = path("black.png");
    RgbaImage::from_pixel(300, 160, Rgba([0, 0, 0, 255])).save(&black)?;
    assert!(pic::meme(&black, &path("meme.png"), &"W".repeat(40), ""));
    let meme = image::open(path("meme.png"))?;
    let edge = (0..meme.height()).any(|y| meme.get_pixel(299, y).0[0] > 0);
    assert!(!edge, "meme text cut off");
    Ok(())
}

#[test]
fn image_jobs_never_overwrite_and_keep_their_format() -> Outcome {
    let dir = folder("image_names")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Image;
    app.format_choisi = String::new();
    app.image_action = "rotate".into();
    for _ in 0..2 {
        app.current_files = vec![photo.clone()];
        assert_eq!(run(&mut app)?, 0);
    }
    assert!(dir.join("photo_oxytools.jpg").exists());
    assert!(dir.join("photo_oxytools_2.jpg").exists());

    app.image_action = "Convert".into();
    app.format_choisi = "ico".into();
    app.ico_size_256 = false;
    app.ico_size_custom = true;
    app.ico_custom_w = "40".into();
    app.ico_custom_h = "20".into();
    app.current_files = vec![photo.clone()];
    assert_eq!(run(&mut app)?, 0);
    assert!(dir.join("photo_40x20.ico").exists());

    app.image_action = "resize".into();
    app.format_choisi = "png".into();
    app.current_files = vec![photo.clone()];
    assert_eq!(run(&mut app)?, 0, "no size given");
    let size = image::image_dimensions(dir.join("photo.jpg"))?;
    assert_eq!(
        image::image_dimensions(dir.join("photo_oxytools.png"))?,
        size
    );
    Ok(())
}

#[test]
fn image_metadata_is_kept_by_edits_and_removed_on_demand() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_exif")?;
    // Orientation 6 and a camera name, then a thumbnail directory
    let mut tiff = b"MM\0\x2A\0\0\0\x08\0\x02".to_vec();
    tiff.extend_from_slice(b"\x01\x10\0\x02\0\0\0\x04Cam\0");
    tiff.extend_from_slice(b"\x01\x12\0\x03\0\0\0\x01\0\x06\0\0");
    tiff.extend_from_slice(b"\0\0\0\x26\0\x02");
    tiff.extend_from_slice(b"\x02\x01\0\x04\0\0\0\x01\0\0\0\x44");
    tiff.extend_from_slice(b"\x02\x02\0\x04\0\0\0\x01\0\0\0\x05");
    tiff.extend_from_slice(b"\0\0\0\0THUMB");
    let mut plain = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut plain)
        .encode_image(&image::RgbImage::new(80, 40))?;
    let mut jpeg = plain.clone();
    let mut app1 = vec![0xFF, 0xE1];
    app1.extend_from_slice(&u16::try_from(tiff.len() + 8)?.to_be_bytes());
    app1.extend_from_slice(b"Exif\0\0");
    app1.extend_from_slice(&tiff);
    jpeg.splice(2..2, app1);
    jpeg.extend_from_slice(b"TRAILER");
    let photo = dir.join("photo.jpg");
    std::fs::write(&photo, &jpeg)?;
    let holds = |path: &Path, wanted: &[u8]| -> std::io::Result<bool> {
        Ok(std::fs::read(path)?
            .windows(wanted.len())
            .any(|w| w == wanted))
    };

    for name in ["kept.jpg", "kept.png", "kept.webp"] {
        let out = dir.join(name);
        assert!(pic::convertir(&photo, &out), "{name}");
        assert_eq!(image::image_dimensions(&out)?, (40, 80), "{name}");
        let tags = pic::lire_exif(&out).join("\n");
        assert!(tags.contains("Cam"), "{name}: {tags}");
        assert!(!holds(&out, b"THUMB")?, "{name} keeps the thumbnail");
    }
    assert!(pic::convertir(
        &dir.join("kept.jpg"),
        &dir.join("again.jpg")
    ));
    assert_eq!(image::image_dimensions(dir.join("again.jpg"))?, (40, 80));

    let clean = dir.join("clean.jpg");
    assert!(pic::supprimer_exif(&photo, &clean));
    let tags = pic::lire_exif(&clean);
    assert_eq!(tags.len(), 1, "only the orientation: {tags:?}");
    for leftover in [&b"Cam\0"[..], b"THUMB", b"TRAILER"] {
        assert!(!holds(&clean, leftover)?);
    }
    assert_eq!(
        image::open(&clean)?.into_rgb8(),
        image::load_from_memory(&plain)?.into_rgb8()
    );

    assert!(pic::supprimer_exif(
        &dir.join("kept.png"),
        &dir.join("clean.png")
    ));
    assert!(pic::lire_exif(&dir.join("clean.png")).is_empty());
    Ok(())
}

#[test]
fn image_edits_work_on_layered_and_raw_files() -> Outcome {
    use crate::modules::pic;
    let dir = folder("pic_special")?;
    for name in ["psd.psd", "dng.dng", "svg.svg", "jxl.jxl"] {
        let source = copy(&format!("pic/{name}"), &dir, name)?;
        let out = dir.join(format!("{name}.png"));
        assert!(pic::pivoter(&source, &out, 90), "{name} rotate");
        assert!(pic::recadrer(&source, &out, 0, 0, 50, 50), "{name} crop");
        assert!(
            pic::redimensionner_pixels(&source, &out, 64, 0),
            "{name} resize"
        );
        assert!(
            pic::watermark(&source, &out, "x", 12.0, 0.5),
            "{name} watermark"
        );
        assert!(pic::meme(&source, &out, "a", "b"), "{name} meme");
        assert!(pic::supprimer_exif(&source, &out), "{name} exif");
    }
    Ok(())
}

#[test]
fn image_formats_keep_frames_profile_and_quality() -> Outcome {
    use crate::modules::pic;
    use image::{AnimationDecoder, ImageDecoder, ImageEncoder, Rgba, RgbaImage};
    let dir = folder("pic_modern")?;
    let path = |name: &str| dir.join(name);

    let heic = copy("pic/heic.heic", &dir, "photo.heic")?;
    assert!(pic::convertir(&heic, &path("heic.png")));
    let red = image::open(path("heic.png"))?.into_rgb8();
    assert_eq!(red.dimensions(), (64, 64));
    let pixel = red.get_pixel(32, 32).0;
    assert!(
        pixel[0] > 200 && pixel[1] < 60 && pixel[2] < 60,
        "{pixel:?}"
    );
    assert!(pic::pivoter(&heic, &path("turned.jpg"), 90));
    assert_eq!(pic::format_conserve(&heic), "jpg");

    let noise = path("noise.png");
    image::RgbImage::from_fn(200, 150, |x, y| {
        image::Rgb([((x * 7) ^ (y * 13)) as u8, (x * y) as u8, (x + y * 3) as u8])
    })
    .save(&noise)?;
    for (name, quality) in [("low.webp", 2), ("high.webp", 8), ("exact.webp", 10)] {
        assert!(pic::compresser(&noise, &path(name), quality), "{name}");
    }
    let size = |name: &str| std::fs::metadata(path(name)).map(|m| m.len());
    assert!(size("low.webp")? < size("high.webp")?);
    assert!(size("high.webp")? < size("exact.webp")?);
    assert_eq!(
        image::open(path("exact.webp"))?.into_rgb8(),
        image::open(&noise)?.into_rgb8()
    );

    let mut profile = vec![0u8; 132];
    profile[..4].copy_from_slice(&132u32.to_be_bytes());
    profile[16..20].copy_from_slice(b"RGB ");
    let tagged = path("tagged.png");
    {
        let mut encoder = image::codecs::png::PngEncoder::new(std::fs::File::create(&tagged)?);
        encoder.set_icc_profile(profile.clone())?;
        encoder.write_image(&[9; 48], 4, 4, image::ExtendedColorType::Rgb8)?;
    }
    for (name, quality) in [
        ("icc.jpg", 8),
        ("icc.png", 8),
        ("a.webp", 8),
        ("b.webp", 10),
    ] {
        assert!(pic::compresser(&tagged, &path(name), quality), "{name}");
        let kept = image::ImageReader::open(path(name))?
            .into_decoder()?
            .icc_profile()?;
        assert_eq!(kept.as_ref(), Some(&profile), "{name}");
    }

    let gif = path("moving.gif");
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(std::fs::File::create(&gif)?);
        for x in [0, 1] {
            let mut frame = RgbaImage::new(16, 8);
            frame.put_pixel(x * 8, 0, Rgba([200, 0, 0, 255]));
            encoder.encode_frame(image::Frame::new(frame))?;
        }
    }
    let webp_frames = |name: &str| -> Result<usize, Box<dyn std::error::Error>> {
        let file = std::io::BufReader::new(std::fs::File::open(path(name))?);
        let decoder = image::codecs::webp::WebPDecoder::new(file)?;
        Ok(decoder.into_frames().collect_frames()?.len())
    };
    let png_frames = |name: &str| -> Result<usize, Box<dyn std::error::Error>> {
        let file = std::io::BufReader::new(std::fs::File::open(path(name))?);
        let decoder = image::codecs::png::PngDecoder::new(file)?;
        Ok(decoder.apng()?.into_frames().collect_frames()?.len())
    };
    assert!(pic::convertir(&gif, &path("moving.webp")));
    assert_eq!(webp_frames("moving.webp")?, 2);
    assert!(pic::pivoter(&path("moving.webp"), &path("turned.webp"), 90));
    assert_eq!(webp_frames("turned.webp")?, 2);
    assert!(pic::compresser(&gif, &path("lossy.webp"), 5));
    assert_eq!(webp_frames("lossy.webp")?, 2);
    assert!(pic::convertir(&gif, &path("moving.png")));
    assert_eq!(png_frames("moving.png")?, 2);
    assert!(pic::upscale(&path("moving.png"), &path("big.png"), 2));
    assert_eq!(png_frames("big.png")?, 2);
    assert!(pic::supprimer_exif(
        &path("moving.webp"),
        &path("clean.webp")
    ));
    assert_eq!(webp_frames("clean.webp")?, 2);
    Ok(())
}
