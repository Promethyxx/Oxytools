use super::*;
use crate::app_state::{Core, ModuleType};

#[test]
fn an_interrupted_queue_comes_back_without_its_partial_output() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_queue_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let [a, b, partial] = ["a.wav", "b.wav", "b_oxytools.mp3"].map(|n| dir.join(n));
    for file in [&a, &b, &partial] {
        std::fs::write(file, b"x").map_err(|e| e.to_string())?;
    }
    {
        let mut journal = Journal::open(&dir);
        let files = vec![a.clone(), b.clone()];
        let id = journal.add(Entry::new("audio", toml::Table::new(), files, false));
        journal.started(id, &a, None);
        journal.finished(id, &a);
        journal.started(id, &b, Some(&partial));
        // A second instance keeps its own queue and touches nothing.
        assert!(Journal::open(&dir).entries.is_empty());
        assert!(partial.exists());
    }
    let journal = Journal::open(&dir);
    assert_eq!(journal.entries.len(), 1);
    assert_eq!(journal.entries[0].files, vec![b.clone()]);
    assert!(!partial.exists() && b.exists());
    drop(journal);
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

#[test]
fn a_merge_keeps_all_its_files_until_it_ends() {
    let mut journal = Journal::default();
    let files = vec![PathBuf::from("a.pdf"), PathBuf::from("b.pdf")];
    let id = journal.add(Entry::new("doc", toml::Table::new(), files, true));
    journal.started(id, Path::new("b.pdf"), None);
    assert_eq!(journal.entries[0].files.len(), 2);
    journal.finished(id, Path::new("b.pdf"));
    assert!(journal.entries.is_empty());
}

#[test]
fn a_queued_batch_runs_with_its_own_settings() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_queued_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let input = dir.join("note.txt");
    std::fs::write(&input, "hello").map_err(|e| e.to_string())?;

    let mut app = Core {
        doc: crate::app_state::DocState {
            action: crate::choices::DocAction::Convert,
            ..Default::default()
        },
        selection: crate::app_state::Selection {
            module_actif: ModuleType::Doc,
            format_choisi: "html".into(),
            current_files: vec![input.clone()],
            ..Default::default()
        },
        ..Default::default()
    };
    let entry = app.queue_entry().ok_or("not queueable")?;
    app.queue.journal().add(entry);
    app.selection.format_choisi = "docx".into();
    app.selection.current_files.clear();

    app.queue.playing = true;
    app.start_queued();
    let started = Instant::now();
    while app.batch_running() && started.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(dir.join("note_oxytools.html").is_file());
    assert!(app.queue.journal().entries.is_empty());
    assert_eq!(app.selection.format_choisi, "docx");
    assert!(app.selection.current_files.is_empty());
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

#[test]
fn an_unreadable_queue_is_kept_aside() -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("oxytools_queue_bad_{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("queue.toml"), "not = [toml").map_err(|e| e.to_string())?;
    assert!(Journal::open(&dir).entries.is_empty());
    let kept = std::fs::read_to_string(dir.join("queue.toml.bad")).map_err(|e| e.to_string())?;
    assert_eq!(kept, "not = [toml");
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}
