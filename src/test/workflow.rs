use super::*;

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

    let mut app = crate::app_state::Core {
        prefs: crate::app_state::Preferences {
            custom_config_dir: Some(dir.clone()),
            ..Default::default()
        },
        selection: crate::app_state::Selection {
            current_files: vec![ico.clone()],
            format_choisi: "png".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    app.add_step("image", "Convert");
    app.selection.format_choisi = "pdf".into();
    app.doc.pdf_owner_pass = "not-to-be-saved".into();
    app.add_step("image", "Convert");
    app.selection.format_choisi = "webp".into();

    app.workflow.name = "ico to pdf".into();
    app.save_preset();
    let saved = std::fs::read_to_string(dir.join("workflows.toml")).expect("presets file");
    assert!(!saved.contains("not-to-be-saved"));
    app.workflow.presets.clear();
    app.load_presets();
    app.workflow.steps = app.workflow.presets[0].steps.clone();

    app.start_workflow();
    let start = std::time::Instant::now();
    while app.workflow.run.is_some() {
        assert!(start.elapsed().as_secs() < 30, "workflow did not finish");
        std::thread::sleep(std::time::Duration::from_millis(20));
        app.advance_workflow();
    }

    assert_eq!(app.workflow.message, app.lang.wf_done);
    assert_eq!(app.selection.current_files, vec![ico]);
    assert_eq!(app.selection.format_choisi, "webp");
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
    assert!(crate::modules::archive::compresser(&text, &zip, "zip", 6).is_ok());

    let output = dir.join("note_oxytools.7z");
    assert!(crate::modules::archive::convertir(&zip, &output, "7z").is_ok());
    let extracted = dir.join("out");
    assert!(crate::modules::archive::extraire(&output, &extracted).is_ok());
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
    let mut app = crate::app_state::Core {
        prefs: crate::app_state::Preferences {
            custom_config_dir: Some(dir.clone()),
            ..Default::default()
        },
        selection: crate::app_state::Selection {
            module_actif: ModuleType::Workflow,
            ..Default::default()
        },
        full: crate::full::state::State {
            tag: crate::full::state::TagState {
                edit_val: "kept".into(),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    app.add_step("tag", "watched");
    app.edit_step(0);
    assert!(app.selection.module_actif == ModuleType::Tag);
    app.full.tag.edit_val = "for the step".into();
    app.tag_clicked(crate::choices::TagAction::NfoPoster);
    assert!(app.selection.module_actif == ModuleType::Workflow);
    assert_eq!(app.workflow.steps[0].action(), "nfo_poster");
    assert_eq!(app.workflow.steps[0].text("tag_edit_val"), "for the step");
    assert_eq!(app.full.tag.edit_val, "kept");

    app.edit_step(0);
    app.close_edit();
    assert_eq!(app.workflow.steps[0].action(), "nfo_poster");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "full")]
#[test]
fn test_workflow_scrap_button_sets_the_edited_step() {
    let dir = std::env::temp_dir().join("oxytools_test_workflow_scrap");
    let mut app = crate::app_state::Core {
        prefs: crate::app_state::Preferences {
            custom_config_dir: Some(dir.clone()),
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(!app.record_scrap(crate::choices::ScrapKind::Movie));
    app.add_step("scrap", "movie");
    app.edit_step(0);
    assert!(app.record_scrap(crate::choices::ScrapKind::Series));
    assert_eq!(app.workflow.steps[0].module, crate::workflow::Module::Scrap);
    assert_eq!(app.workflow.steps[0].action(), "series");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(feature = "full")]
#[test]
fn test_workflow_scrap_auto_match() {
    use crate::modules::scrap::ScrapeResult;
    use crate::scrap_step::{confident_match, split_year};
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

    let mut app = crate::app_state::Core {
        archive: crate::app_state::ArchiveState {
            action: crate::choices::ArchiveAction::Backup,
            backup_source: source.to_string_lossy().into_owned(),
            backup_dest: dir.join("dest").to_string_lossy().into_owned(),
            ..Default::default()
        },
        selection: crate::app_state::Selection {
            module_actif: crate::app_state::ModuleType::Archive,
            format_choisi: "zip".into(),
            ..Default::default()
        },
        ..Default::default()
    };
    app.add_step("archive", "backup");
    app.archive.multi_source = parent.to_string_lossy().into_owned();
    app.add_step("archive", "multi");

    app.start_workflow();
    let start = std::time::Instant::now();
    while app.workflow.run.is_some() {
        assert!(start.elapsed().as_secs() < 30, "workflow did not finish");
        std::thread::sleep(std::time::Duration::from_millis(20));
        app.advance_workflow();
    }

    assert_eq!(app.workflow.message, app.lang.wf_done);
    assert!(parent.join("album.zip").exists());
    assert!(app.selection.current_files.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_workflow_records_and_runs_rename() {
    let dir = std::env::temp_dir().join("oxytools_test_workflow_rename");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");

    let mut app = crate::app_state::Core {
        prefs: crate::app_state::Preferences {
            custom_config_dir: Some(dir.clone()),
            ..Default::default()
        },
        ..Default::default()
    };
    app.rename.cfg.replace_enabled = true;
    app.rename.cfg.find = "old".into();
    app.rename.cfg.replace_with = "new".into();
    app.add_step("rename", "apply");
    app.workflow.name = "rename".into();
    app.save_preset();
    app.workflow.presets.clear();
    app.load_presets();
    app.workflow.steps = app.workflow.presets[0].steps.clone();
    app.rename.cfg = Default::default();

    let file = dir.join("old.txt");
    std::fs::write(&file, "x").expect("test file");
    app.selection.current_files = vec![file];
    app.start_workflow();
    app.advance_workflow();

    assert_eq!(app.workflow.message, app.lang.wf_done);
    assert_eq!(app.selection.current_files, vec![dir.join("new.txt")]);
    assert!(dir.join("new.txt").exists());
    assert!(!app.rename.cfg.replace_enabled);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_workflow_preset_keeps_module_names() -> Result<(), String> {
    use crate::workflow::{Module, Preset};
    let text = "name = \"p\"\n\n[[steps]]\nmodule = \"video\"\n\n[steps.params]\n\n[[steps]]\nmodule = \"future\"\n\n[steps.params]\n";
    let preset: Preset = toml::from_str(text).map_err(|e| e.to_string())?;
    assert_eq!(preset.steps[0].module, Module::Video);
    assert_eq!(preset.steps[1].module, Module::Other("future".into()));
    let written = toml::to_string_pretty(&preset).map_err(|e| e.to_string())?;
    assert!(written.contains("module = \"video\""));
    assert!(written.contains("module = \"future\""));
    Ok(())
}
