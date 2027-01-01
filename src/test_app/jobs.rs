use super::*;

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
    assert!(crate::modules::archive::compresser(&notes, &zipped, "zip", 5).is_ok());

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
            ModuleType::Archive => crate::choices::Choice::set_id(&mut app.archive.action, action),
            ModuleType::Audio => crate::choices::Choice::set_id(&mut app.audio.action, action),
            ModuleType::Doc => crate::choices::Choice::set_id(&mut app.doc.action, action),
            ModuleType::Image => crate::choices::Choice::set_id(&mut app.image.action, action),
            ModuleType::Video => crate::choices::Choice::set_id(&mut app.video.action, action),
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
    app.tag.edit_val = "A title".into();
    for action in ["title", "reset", "watched", "nfo", "poster", "nfo_poster"] {
        app.add_step("tag", action);
    }
    app.rename.cfg.insert_text = "done_".into();
    app.rename.cfg.insert_enabled = true;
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
    screen.click(&mut app, "tags (8)")?;
    assert_eq!(app.workflow.steps.len(), 8);
    assert_eq!(app.workflow.steps[0].action(), "title");

    let mut reloaded = OxytoolsApp {
        custom_config_dir: Some(dir.clone()),
        ..OxytoolsApp::default()
    };
    reloaded.load_presets();
    assert_eq!(reloaded.workflow.presets.len(), 1);

    app.workflow.steps.retain(|s| {
        matches!(s.action(), "title" | "reset")
            || s.module == crate::workflow::Module::Rename
            || s.module == crate::workflow::Module::Archive
    });
    finish_workflow(&mut app)?;
    assert_eq!(app.workflow.message, lang.wf_done);
    assert!(dir.join("done_clip.mkv").exists());
    assert!(dir.join("done_clip_oxytools.zip").exists());
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, "🗑")?;
    assert!(app.workflow.presets.is_empty());
    app.workflow.steps.clear();
    screen.step(&mut app, Vec::new());
    assert!(app.workflow.steps.len() == 1 && app.workflow.steps[0].is_empty());
    screen.click(&mut app, lang.wf_choose)?;
    screen.click_nth(&mut app, lang.tab_archive, 1)?;
    assert!(app.workflow.editing.is_some());
    assert!(app.module_actif == ModuleType::Archive);
    app.archive.action = crate::choices::ArchiveAction::Compress;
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
    app.archive.backup_source = source.to_string_lossy().into();
    app.archive.backup_dest = dest.to_string_lossy().into();
    app.add_step("archive", "backup");
    assert!(!app.needs_files());
    finish_workflow(&mut app)?;
    assert_eq!(app.workflow.message, lang.wf_done);

    app.workflow.steps.clear();
    app.archive.multi_source = source.to_string_lossy().into();
    app.format_choisi = "zip".into();
    app.add_step("archive", "multi");
    finish_workflow(&mut app)?;
    assert!(source.join("one.zip").exists());
    app.archive.multi_source = dir.join("missing").to_string_lossy().into();
    app.workflow.steps.clear();
    app.add_step("archive", "multi");
    finish_workflow(&mut app)?;
    assert_eq!(app.workflow.message, lang.wf_failed.replace("{}", "1"));

    app.workflow.steps.clear();
    app.current_files = vec![photo.clone()];
    app.image.rotation_angle = 90;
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
