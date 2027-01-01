use super::*;
use crate::test_app::Screen;

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn folder(name: &str) -> std::io::Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!("oxytools_step_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn film(title: &str) -> ScrapeResult {
    ScrapeResult {
        title: title.into(),
        release_date: "2001-02-03".into(),
        ..Default::default()
    }
}

fn searcher() -> Searcher {
    Searcher {
        is_series: false,
        tmdb_key: "key".into(),
        lang_id: "en",
        pending: PendingChoice::default(),
        replies: channel(),
        exec: Default::default(),
    }
}

fn answer(
    pending: PendingChoice,
    reply: Reply,
) -> JoinHandle<Result<(String, usize), &'static str>> {
    std::thread::spawn(move || {
        for _ in 0..500 {
            let waiting = pending.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(waiting) = waiting {
                let seen = (waiting.query.clone(), waiting.results.len());
                waiting.reply.send(reply).map_err(|_| "reply lost")?;
                return Ok(seen);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Err("nothing asked")
    })
}

#[test]
fn the_user_picks_or_skips_a_result() -> Outcome {
    for (reply, expected) in [
        (Reply::Pick(Box::new(film("Alien"))), Some("Alien")),
        (Reply::Skip, None),
    ] {
        let searcher = searcher();
        let user = answer(Arc::clone(&searcher.pending), reply);
        let choice = searcher.ask("label", "query".into(), vec![film("Alien")])?;
        assert_eq!(choice.as_ref().map(|c| c.title.as_str()), expected);
        let seen = user.join().map_err(|_| "user thread")??;
        assert_eq!(seen, ("query".to_string(), 1));
    }
    Ok(())
}

#[test]
fn folders_are_scanned_for_videos_and_grouped() -> Outcome {
    let dir = folder("targets")?;
    let show = dir.join("Show");
    std::fs::create_dir_all(show.join("Extras"))?;
    for name in [
        "Show.S01E02.mkv",
        "Show.S01E01.MKV",
        "special.mkv",
        "notes.txt",
        "Extras/trailer.mkv",
    ] {
        std::fs::write(show.join(name), b"x")?;
    }
    let files = video_files(std::slice::from_ref(&dir));
    assert_eq!(files.len(), 3);

    let movies = targets(files.clone(), false);
    assert_eq!(movies.len(), 3);
    assert!(movies.iter().all(|t| t.files.len() == 1));

    let series = targets(files, true);
    assert_eq!(series.len(), 1);
    assert_eq!(
        (series[0].label.as_str(), series[0].files.len()),
        ("Show", 3)
    );
    Ok(())
}

#[test]
fn a_chosen_result_is_saved_for_movies_and_series() -> Outcome {
    let dir = folder("save")?;
    for (name, is_series) in [("Film.mkv", false), ("Show.S01E01.mkv", true)] {
        let mut target = Target {
            label: "Title".into(),
            files: vec![dir.join(name)],
        };
        std::fs::write(&target.files[0], b"x")?;
        let data = ScrapeResult {
            is_series,
            ..film("Title")
        };
        for download in save(&mut target, data, is_series, "", false, false)? {
            download.join().map_err(|_| "download thread")?;
        }
    }
    assert!(dir.join("Extras/Film.nfo").exists());
    assert!(std::fs::read_dir(dir.join("Extras"))?.count() > 1);

    let mut empty = Target {
        label: "Title".into(),
        files: Vec::new(),
    };
    assert!(save(&mut empty, film("Title"), false, "", false, false)?.is_empty());
    Ok(())
}

#[test]
fn the_choice_panel_sends_the_answer() -> Outcome {
    let dir = folder("panel")?;
    let mut app = crate::app_state::OxytoolsApp {
        core: Core {
            prefs: crate::app_state::Preferences {
                custom_config_dir: Some(dir),
                ..Default::default()
            },
            selection: crate::app_state::Selection {
                module_actif: crate::app_state::ModuleType::Scrapper,
                ..Default::default()
            },
            full: crate::full::state::State {
                scrap: crate::full::state::ScrapState {
                    rename: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let lang = app.core.lang;
    let mut screen = Screen::new(&mut app);
    for (button, results) in [
        (lang.scrap_choose, vec![film("Alien")]),
        (lang.scrap_retry_search, Vec::new()),
        ("✖", Vec::new()),
        (lang.scrap_stop, Vec::new()),
    ] {
        let (reply, replies) = channel();
        app.core.full.scrap.stop.store(false, Ordering::Relaxed);
        *app.core
            .workflow
            .pending
            .lock()
            .map_err(|e| e.to_string())? = Some(Pending {
            label: "label".into(),
            query: "query".into(),
            results,
            reply,
        });
        screen.step(&mut app, Vec::new());
        screen.click(&mut app, button)?;
        match replies.try_recv()? {
            Reply::Pick(result) => assert_eq!(result.title, "Alien"),
            Reply::Search(text) => assert_eq!(text, "query"),
            Reply::Skip => {}
        }
        assert_eq!(
            app.core.full.scrap.stop.load(Ordering::Relaxed),
            button == lang.scrap_stop
        );
        assert!(
            app.core
                .workflow
                .pending
                .lock()
                .map_err(|e| e.to_string())?
                .is_none()
        );
    }
    Ok(())
}

#[test]
fn a_missing_key_is_reported_without_any_request() -> Outcome {
    if std::env::var_os("TMDB_API_KEY").is_some() {
        return Ok(());
    }
    let searcher = Searcher {
        tmdb_key: String::new(),
        ..searcher()
    };
    for query in ["Alien", "603"] {
        let user = answer(Arc::clone(&searcher.pending), Reply::Search(query.into()));
        assert!(searcher.ask("label", String::new(), Vec::new()).is_err());
        user.join().map_err(|_| "user thread")??;
    }

    let dir = folder("no_key")?;
    let mut app = Core {
        prefs: crate::app_state::Preferences {
            custom_config_dir: Some(dir.clone()),
            ..Default::default()
        },
        selection: crate::app_state::Selection {
            current_files: vec![dir.join("Film.mkv")],
            ..Default::default()
        },
        full: crate::full::state::State {
            tmdb_api_key: String::new(),
            ..Default::default()
        },
        ..Default::default()
    };
    app.start_scrap_step(crate::choices::ScrapKind::Movie);
    for _ in 0..500 {
        if app.exec.batch.lock().completed == 1 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(app.exec.batch.lock().failures, 1);
    assert!(
        app.exec
            .status
            .lock()
            .map_err(|e| e.to_string())?
            .starts_with("⚠️")
    );
    Ok(())
}
