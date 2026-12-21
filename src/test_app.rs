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
