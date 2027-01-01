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
fn a_document_never_overwrites_nor_loses_an_existing_file() -> Result<(), Box<dyn std::error::Error>>
{
    use crate::app_state::ModuleType;
    use crate::choices::DocAction;
    use crate::queue::Journal;
    let dir = super::folder("doc_overwrite")?;
    let config = dir.join("config");
    std::fs::create_dir_all(&config)?;
    let note = dir.join("note.txt");
    std::fs::write(&note, "hello ".repeat(200_000))?;
    let broken = dir.join("broken.docx");
    std::fs::write(&broken, "not a document")?;
    let pdf = super::copy("doc/pdf.pdf", &dir, "paper.pdf")?;
    let mine = [
        "note_oxytools.html",
        "broken_oxytools.html",
        "merged_oxytools.pdf",
    ]
    .map(|n| dir.join(n));
    for file in &mine {
        std::fs::write(file, "mine")?;
    }
    std::fs::create_dir_all(dir.join("paper_pages"))?;
    std::fs::write(dir.join("paper_pages/paper_page_0001.pdf"), "mine")?;

    let mut app = super::app(&dir);
    *app.core.queue.journal() = Journal::open(&config);
    app.core.selection.module_actif = ModuleType::Doc;
    app.core.doc.action = DocAction::Convert;
    app.core.selection.format_choisi = "html".into();
    app.core.selection.current_files = vec![note];
    app.core.lancer_batch();
    let queue = config.join("queue.toml");
    let mut interrupted = String::new();
    while app.core.batch_running() {
        let text = std::fs::read_to_string(&queue).unwrap_or_default();
        if text.contains("output = ") {
            interrupted = text;
        }
    }
    assert!(dir.join("note_oxytools_2.html").exists());
    assert!(
        interrupted.contains("note_oxytools_2.html"),
        "{interrupted}"
    );

    app.core.selection.current_files = vec![broken];
    assert_eq!(super::run(&mut app)?, 1);
    assert!(!dir.join("broken_oxytools_2.html").exists());

    app.core.doc.action = DocAction::Split;
    app.core.selection.current_files = vec![pdf.clone()];
    assert_eq!(super::run(&mut app)?, 0);
    assert!(dir.join("paper_pages_2/paper_page_0001.pdf").exists());

    app.core.doc.action = DocAction::Merge;
    app.core.selection.current_files =
        vec![pdf.clone(), dir.join("paper_pages_2/paper_page_0001.pdf")];
    assert_eq!(super::run(&mut app)?, 0);
    assert!(dir.join("merged_oxytools_2.pdf").exists());
    let outputs = app.core.exec.batch.lock().outputs.clone();
    assert_eq!(outputs, vec![dir.join("merged_oxytools_2.pdf")]);

    drop(app);
    let reopened = dir.join("reopened");
    std::fs::create_dir_all(&reopened)?;
    std::fs::write(reopened.join("queue.toml"), interrupted)?;
    drop(Journal::open(&reopened));
    assert!(!dir.join("note_oxytools_2.html").exists());
    for file in mine
        .iter()
        .chain([&dir.join("paper_pages/paper_page_0001.pdf")])
    {
        assert_eq!(std::fs::read_to_string(file)?, "mine", "{file:?}");
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn unreadable_settings_and_presets_are_kept() -> Result<(), Box<dyn std::error::Error>> {
    let dir = super::folder("bad_settings")?;
    let bad = "[archive]\nbackup_source = \"/data\"\n[app\n";
    for name in ["settings.toml", "workflows.toml"] {
        std::fs::write(dir.join(name), bad)?;
    }
    let mut app = super::app(&dir);
    app.core.load_config();
    app.core.load_presets();
    assert!(
        app.core
            .exec
            .status
            .lock()
            .is_ok_and(|s| s.contains(".bad"))
    );
    assert!(app.core.workflow.message.contains(".bad"));
    app.core.save_config();
    for name in ["settings.toml", "workflows.toml"] {
        assert_eq!(
            std::fs::read_to_string(dir.join(format!("{name}.bad")))?,
            bad
        );
    }
    std::fs::read_to_string(dir.join("settings.toml"))?.parse::<toml::Table>()?;

    // Not text at all, and a first copy already kept.
    std::fs::write(dir.join("settings.toml"), [0xff, 0xfe, 0x00])?;
    app.core.save_config();
    assert_eq!(
        std::fs::read(dir.join("settings.toml.bad_2"))?,
        [0xff, 0xfe, 0x00]
    );
    assert!(
        !std::fs::read_dir(&dir)?
            .flatten()
            .any(|f| { f.file_name().to_string_lossy().ends_with(".part") })
    );
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn a_tag_from_the_context_menu_can_be_undone() -> Result<(), Box<dyn std::error::Error>> {
    use crate::modules::{mkv, tag};
    use crate::shell::{ShellAction, run_tag};
    let dir = super::folder("shell_undo")?;
    let file = super::copy("video/mkv.mkv", &dir, "clip.mkv")?;
    tag::modifier_tag(&file, "title", "Mine")?;
    mkv::set_fields(&file, &[("GENRE".into(), "Drama".into())])?;
    let before = mkv::read_tags(&file)?;
    let app = super::app(&dir);
    let backups = app.core.tag_backups();
    for action in [ShellAction::TagReset, ShellAction::TagVu] {
        run_tag(action, std::slice::from_ref(&file), "en", &backups);
        assert_ne!(mkv::read_tags(&file)?, before, "{action:?}");
        mkv::restore(&backups, &file)?;
        assert_eq!(mkv::read_tags(&file)?, before, "{action:?}");
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn tags_and_workflow_backups_leave_the_window_free() -> Result<(), Box<dyn std::error::Error>> {
    use crate::choices::TagAction;
    use crate::modules::mkv;
    let dir = super::folder("tag_thread")?;
    let files = (0..6)
        .map(|n| super::copy("video/mkv.mkv", &dir, &format!("clip{n}.mkv")))
        .collect::<Result<Vec<_>, _>>()?;
    let watched = || -> Result<usize, String> {
        let mut count = 0;
        for file in &files {
            count += usize::from(mkv::read_tags(file)?.contains_key("WATCHED"));
        }
        Ok(count)
    };
    let wait = |core: &mut crate::app_state::Core| {
        while core.batch_running() || core.workflow.run.is_some() {
            core.advance_workflow();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    let mut app = super::app(&dir);
    app.core.selection.current_files = files.clone();
    app.core.tag_clicked(TagAction::Watched);
    assert!(app.core.batch_running() && app.core.tagging());
    // Ignored: the first one is not over.
    app.core.tag_clicked(TagAction::Reset);
    wait(&mut app.core);
    assert_eq!(watched()?, files.len());
    assert!(
        app.core
            .exec
            .status
            .lock()
            .is_ok_and(|s| s.contains("✅ 6"))
    );

    app.core.end_tagging();
    app.core.tag_clicked(TagAction::Undo);
    while app.core.batch_running() && app.core.exec.batch.lock().completed == 0 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Closing the app waits for the file being written, not for the others.
    app.core.end_tagging();
    assert!(!app.core.tagging() && !app.core.batch_running());
    assert!(watched()? < files.len());

    let (source, saves) = (dir.join("source"), dir.join("saves"));
    std::fs::create_dir_all(&source)?;
    std::fs::write(source.join("data.txt"), "data")?;
    app.core.archive.backup_source = source.to_string_lossy().into_owned();
    app.core.archive.backup_dest = saves.to_string_lossy().into_owned();
    app.core.add_step("archive", "backup");
    app.core.start_workflow();
    assert!(app.core.workflow.run.is_some());
    wait(&mut app.core);
    assert_eq!(std::fs::read_dir(&saves)?.count(), 1);
    assert_eq!(app.core.workflow.message, app.core.lang.wf_done);
    std::fs::remove_dir_all(dir)?;
    Ok(())
}
