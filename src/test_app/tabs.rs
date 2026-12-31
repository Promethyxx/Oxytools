use super::*;

#[test]
fn the_archive_audio_video_and_settings_tabs_respond_to_clicks() -> Outcome {
    let dir = folder("tab_clicks")?;
    let sound = copy("audio/mp3.mp3", &dir, "sound.mp3")?;
    let parent = dir.join("parent");
    std::fs::create_dir_all(&parent)?;
    let mut app = app(&dir);
    let lang = app.lang;

    app.module_actif = ModuleType::Archive;
    app.archive.action = crate::choices::ArchiveAction::Compress;
    app.format_choisi = "zip".into();
    let mut screen = Screen::new(&mut app);
    screen.click(&mut app, lang.keep_quality)?;
    screen.click(&mut app, lang.save_format)?;
    assert!(app.archive.keep_quality && app.archive.save_format);
    screen.pick(&mut app, 0, "7z")?;
    assert_eq!(app.format_choisi, "7z");
    screen.click(&mut app, lang.act_multi)?;
    assert_eq!(app.archive.action, crate::choices::ArchiveAction::Multi);
    app.archive.multi_source = parent.to_string_lossy().into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.arc_multi_run)?;
    assert_eq!(
        *app.status.lock().map_err(|e| e.to_string())?,
        lang.arc_no_subfolders
    );
    app.archive.multi_source = dir.join("missing").to_string_lossy().into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.arc_multi_run)?;
    app.archive.action = crate::choices::ArchiveAction::Backup;
    app.archive.backup_source = parent.to_string_lossy().into();
    app.archive.backup_dest = dir.to_string_lossy().into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.arc_run_backup)?;
    app.archive.backup_source = dir.join("missing").to_string_lossy().into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.arc_run_backup)?;

    app.module_actif = ModuleType::Audio;
    app.audio.action = crate::choices::AudioAction::Convert;
    app.current_files = vec![sound];
    app.format_choisi = "flac".into();
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.audio_detect_codec)?;
    assert!(!app.audio.formats_dispo.is_empty());
    screen.click(&mut app, lang.keep_quality)?;
    screen.click(&mut app, lang.save_format)?;
    assert!(app.audio.save_format);
    screen.click(&mut app, lang.audio_extract)?;
    assert_eq!(app.audio.action, crate::choices::AudioAction::Extract);

    app.module_actif = ModuleType::Video;
    app.video.action = crate::choices::VideoAction::Convert;
    app.format_choisi = "mkv".into();
    app.video.codec = "auto".into();
    app.video.accel = "auto".into();
    app.video.copie_flux = false;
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
    assert!(app.video.tonemap && app.video.no_subs && app.video.save_format);
    screen.pick(&mut app, 3, lang.video_rate_crf)?;
    assert_eq!(app.video.rate_mode, crate::choices::RateMode::Crf);
    screen.pick(&mut app, 3, lang.video_rate_bitrate)?;
    assert_eq!(app.video.rate_mode, crate::choices::RateMode::Bitrate);
    screen.pick(&mut app, 4, "720p")?;
    assert_eq!(app.video.height, 720);
    screen.pick(&mut app, 1, "h264")?;
    assert_eq!(app.video.codec, "h264");
    screen.pick(&mut app, 2, "software")?;
    assert_eq!(app.video.accel, "software");
    screen.pick(&mut app, 0, "mp4")?;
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
    app.tag.edit_val = "Title".into();
    let lang = app.lang;
    let mut screen = Screen::new(&mut app);
    screen.click(&mut app, lang.section_title)?;
    screen.click(&mut app, lang.tag_edit_title)?;
    screen.click(&mut app, "📎 NFO / Poster")?;
    for label in [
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
    assert!(app.tag.use_custom_nfo && app.tag.use_custom_poster);
    app.tag.custom_nfo_path = Some(dir.join("other.nfo"));
    app.tag.custom_poster_path = Some(dir.join("other.jpg"));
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
    app.scrap.fetch_fanart = false;
    app.scrap.fetch_clearlogo = false;
    app.keys_env_path = Some(dir.join("keys.env"));
    let lang = app.lang;
    let mut screen = Screen::new(&mut app);

    screen.click(&mut app, lang.section_api_keys)?;
    screen.click(&mut app, lang.scrap_save_keys)?;
    assert!(std::fs::read_to_string(dir.join("keys.env"))?.contains("TMDB_API_KEY="));
    app.keys_env_path = Some(dir.join("no/such/keys.env"));
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.scrap_save_keys)?;
    assert!(app.scrap.status.starts_with("⚠️"));
    screen.click(&mut app, lang.section_search)?;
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
    assert!(app.scrap.popup_query.is_some());
    screen.click(&mut app, lang.scrap_manual_search)?;
    assert!(app.scrap.popup_query.is_none());
    *app.scrap.no_result_flag.lock().map_err(|e| e.to_string())? = true;
    screen.step(&mut app, Vec::new());
    assert!(app.scrap.popup_query.is_some());
    app.scrap.popup_query = None;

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
        let mut results = app.scrap.results.lock().map_err(|e| e.to_string())?;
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

    app.scrap.fullscreen = Some(texture.clone());
    screen.step(&mut app, Vec::new());
    screen.step(&mut app, Vec::new());
    app.scrap.fullscreen = None;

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
        assert!(
            archive::compresser(&tree, &packed, format, 5).is_ok(),
            "{format}"
        );
        let out = dir.join(format!("out_{}", format.replace('.', "_")));
        assert!(archive::extraire(&packed, &out).is_ok(), "{format}");
        let target = dir.join(format!("again_{}.zip", format.replace('.', "_")));
        assert!(
            archive::convertir(&packed, &target, "zip").is_ok(),
            "{format}"
        );
        assert!(archive::compresser(&dir.join("missing"), &packed, format, 5).is_err());
        std::fs::write(&packed, b"broken")?;
        assert!(archive::extraire(&packed, &out).is_err(), "{format}");
        assert!(
            archive::convertir(&packed, &target, "zip").is_err(),
            "{format}"
        );
    }
    let plain = dir.join("plain.tar");
    let mut builder = tar::Builder::new(std::fs::File::create(&plain)?);
    builder.append_dir_all("tree", &tree)?;
    builder.finish()?;
    assert!(archive::extraire(&plain, &dir.join("out_plain")).is_ok());
    assert!(dir.join("out_plain/tree/a/b/deep.txt").exists());
    assert!(archive::compresser(&tree.join("top.txt"), &dir.join("one.tar"), "tar", 5).is_ok());
    assert!(archive::compresser(&dir.join("missing"), &dir.join("no.tar"), "tar", 5).is_err());
    std::fs::write(&plain, b"broken")?;
    assert!(archive::extraire(&plain, &dir.join("out_broken")).is_err());
    let unknown = dir.join("x.rar");
    std::fs::write(&unknown, b"x")?;
    assert!(archive::compresser(&tree, &unknown, "cab", 5).is_err());
    assert!(archive::extraire(&unknown, &dir.join("none")).is_err());
    let odd = dir.join("noext");
    std::fs::write(&odd, b"x")?;
    assert!(archive::extraire(&odd, &dir.join("none")).is_err());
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
                ModuleType::Archive => {
                    crate::choices::Choice::set_id(&mut app.archive.action, action)
                }
                ModuleType::Audio => crate::choices::Choice::set_id(&mut app.audio.action, action),
                ModuleType::Doc => crate::choices::Choice::set_id(&mut app.doc.action, action),
                ModuleType::Image => crate::choices::Choice::set_id(&mut app.image.action, action),
                ModuleType::Video => crate::choices::Choice::set_id(&mut app.video.action, action),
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
                screen.step(
                    &mut app,
                    vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                );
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
    app.archive.action = crate::choices::ArchiveAction::Compress;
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
    while app.run_state.lock().completed < 1 {
        if start.elapsed() > Duration::from_secs(30) {
            return Err("job did not finish".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    screen.step(&mut app, Vec::new());
    app.run_state.lock().total = 3;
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
fn picked_files_join_the_list_except_in_the_scraper() -> Outcome {
    let dir = folder("file_list")?;
    let sound = copy("audio/mp3.mp3", &dir, "sound.mp3")?;
    let photo = copy("pic/jpg.jpg", &dir, "photo.jpg")?;
    let mut app = app(&dir);
    app.module_actif = ModuleType::Archive;
    let mut screen = Screen::new(&mut app);
    app.add_files(vec![sound.clone()]);
    app.add_files(vec![photo.clone(), sound.clone()]);
    assert_eq!(app.current_files, [sound.clone(), photo.clone()]);
    let start = Instant::now();
    while screen.found("mp3").is_empty() {
        if start.elapsed() > Duration::from_secs(30) {
            return Err("the codec was not read".into());
        }
        std::thread::sleep(Duration::from_millis(50));
        screen.step(&mut app, Vec::new());
    }
    assert!(!screen.found("sound.mp3").is_empty());
    screen.step(&mut app, Vec::new());
    screen.click_nth(&mut app, "✖", 0)?;
    assert_eq!(app.current_files, std::slice::from_ref(&photo));
    app.module_actif = ModuleType::Rename;
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, "✖")?;
    assert!(app.current_files.is_empty());
    app.add_files(vec![sound]);
    app.module_actif = ModuleType::Scrapper;
    app.add_files(vec![photo.clone()]);
    assert_eq!(app.current_files, [photo]);
    Ok(())
}
