use super::*;
use crate::choices::{ArchiveAction, Choice, DocAction, ImageAction};
#[cfg(feature = "full")]
use crate::choices::{AudioAction, VideoAction};

/// The file being processed and the names chosen for it.
pub(super) struct Job<'a> {
    pub(super) input: &'a Path,
    pub(super) output: &'a Path,
    pub(super) stem: &'a str,
    pub(super) testing: bool,
    pub(super) image: bool,
}

/// Runs the waiting files of `batch` on up to `workers` threads.
/// `repaint` is called each time there is something new to show.
pub(super) fn start(batch: Batch, workers: usize, repaint: impl Fn() + Send + Sync + 'static) {
    let count = batch.exec.batch.lock().waiting.len();
    let batch = Arc::new(batch);
    let repaint = Arc::new(repaint);
    for _ in 0..workers.min(count) {
        let batch = Arc::clone(&batch);
        let repaint = Arc::clone(&repaint);
        std::thread::spawn(move || work(&batch, repaint.as_ref()));
    }
}

fn work(batch: &Batch, repaint: &dyn Fn()) {
    modules::progress::follow(Arc::clone(&batch.progress));
    loop {
        while batch.saved.paused() && !batch.exec.batch.lock().waiting.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        let job = batch.exec.batch.lock().waiting.pop();
        let input = match job {
            Some(path) => path,
            None => break,
        };
        process(batch, input, repaint);
    }
}

fn process(batch: &Batch, input: PathBuf, repaint: &dyn Fn()) {
    let status_arc = &batch.exec.status;

    let lang = batch.lang;
    let module = batch.module;
    let fmt = &batch.fmt;
    #[cfg(feature = "full")]
    let video_action = &batch.video_action;
    #[cfg(feature = "full")]
    let audio_action = &batch.audio_action;
    let archive_action = &batch.archive_action;
    let img_action = &batch.img_action;
    let jxl_mode = &batch.jxl_mode;
    let doc_action = &batch.doc_action;
    let stems = &batch.stems;
    let grouped = &batch.grouped;

    batch.exec.batch.lock().active += 1;
    let effective_fmt = if module == ModuleType::Doc && *doc_action != DocAction::Convert {
        "pdf".to_string()
    } else {
        fmt.to_lowercase()
    };
    #[cfg(feature = "full")]
    let effective_fmt = if module == ModuleType::Video {
        match video_action {
            VideoAction::Thumbnail => "jpg".to_string(),
            VideoAction::Mux => "mkv".to_string(),
            VideoAction::SubExtract => "srt".to_string(),
            // An empty choice keeps the format of the input.
            VideoAction::SubConvert if batch.video_sub_format.is_empty() => input
                .extension()
                .map_or_else(|| "srt".into(), |e| e.to_string_lossy().to_lowercase()),
            VideoAction::SubConvert => batch.video_sub_format.clone(),
            _ => effective_fmt,
        }
    } else {
        effective_fmt
    };
    // A volume change keeps the format of the input.
    #[cfg(feature = "full")]
    let effective_fmt = match input.extension() {
        Some(ext) if module == ModuleType::Audio && *audio_action == AudioAction::Volume => {
            ext.to_string_lossy().into_owned()
        }
        _ => effective_fmt,
    };
    let effective_fmt = if module == ModuleType::Image {
        match img_action {
            ImageAction::HtmlToImage => "png".to_string(),
            ImageAction::Convert | ImageAction::Resize if !effective_fmt.is_empty() => {
                effective_fmt
            }
            // The other actions have no format picker: the input keeps its own
            _ => modules::pic::format_conserve(&input),
        }
    } else {
        effective_fmt
    };
    let shared_stem = grouped.as_ref().map(|_| {
        input
            .parent()
            .and_then(Path::file_name)
            .map_or_else(|| "archive".into(), |n| n.to_string_lossy().into_owned())
    });
    let stem = shared_stem
        .or_else(|| stems.get(&input).cloned())
        .unwrap_or_else(|| {
            input
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
    // A single file format keeps the original extension: notes.txt.gz
    let effective_fmt = match input.extension() {
        Some(ext)
            if module == ModuleType::Archive
                && modules::archive::is_single_file_format(&effective_fmt) =>
        {
            format!("{}.{effective_fmt}", ext.to_string_lossy())
        }
        _ => effective_fmt,
    };
    let output = match input.parent() {
        Some(parent) => parent.join(format!("{stem}_oxytools.{effective_fmt}")),
        None => {
            log_error(&format!(
                "FAILED | file={:?} | reason=file has no parent folder",
                input
            ));
            let (done, total_count) = batch.exec.batch.lock().finish_one();
            *status_arc.lock().unwrap_or_else(|e| e.into_inner()) = crate::lang::fmt2(
                lang.processing_files,
                &done.to_string(),
                &total_count.to_string(),
            );
            repaint();
            return;
        }
    };

    // Archive jobs never overwrite an existing file or folder.
    // A test writes nothing: its input stands for the output, and must never be freed.
    // Modifying rewrites the input itself, which must not be freed either.
    let testing = module == ModuleType::Archive
        && matches!(archive_action, ArchiveAction::Test | ArchiveAction::Modify);
    // An integrity check only reads its input.
    #[cfg(feature = "full")]
    let testing = testing
        || (module == ModuleType::Audio && *audio_action == AudioAction::Check)
        || (module == ModuleType::Video && *video_action == VideoAction::Check);
    // Conversions never overwrite either. Extraction and merge name their
    // own file, further down.
    #[cfg(feature = "full")]
    let media = match module {
        ModuleType::Audio => !matches!(audio_action, AudioAction::Extract | AudioAction::Check),
        ModuleType::Video => !matches!(video_action, VideoAction::Merge | VideoAction::Check),
        _ => false,
    };
    #[cfg(not(feature = "full"))]
    let media = false;
    // ICO and the JXL modes of Convert name their own files
    let image = module == ModuleType::Image
        && !(*img_action == ImageAction::Convert && matches!(fmt.as_str(), "ico" | "jxl"));
    let (output, reserved) = if testing {
        (input.clone(), Ok(()))
    } else if media || image {
        match modules::archive::reserver(&output, false) {
            Ok(path) => (path, Ok(())),
            Err(e) => (output, Err(e)),
        }
    } else if module == ModuleType::Archive {
        let wanted = match archive_action {
            ArchiveAction::Extract => output.with_file_name(modules::archive::folder_stem(&stem)),
            ArchiveAction::Multi => output.with_file_name(format!(
                "{}.{fmt}",
                input.file_name().unwrap_or_default().to_string_lossy()
            )),
            _ => output,
        };
        match modules::archive::reserver(&wanted, *archive_action == ArchiveAction::Extract) {
            Ok(path) => (path, Ok(())),
            Err(e) => (wanted, Err(e)),
        }
    } else {
        (output, Ok(()))
    };

    // ── Timing ──────────────────────────────────────────────
    let start = std::time::Instant::now();
    log_info(&format!(
        "START | module={:?} | file={:?} | output={:?}",
        module, input, output
    ));

    let (current, total_count) = {
        let state = batch.exec.batch.lock();
        (state.completed + state.active, state.total)
    };
    *status_arc.lock().unwrap_or_else(|e| e.into_inner()) = crate::lang::fmt2(
        lang.processing_files,
        &current.to_string(),
        &total_count.to_string(),
    );
    repaint();

    let input_bytes = crate::queue::size(&input);
    if let Some(ticket) = batch.ticket {
        // Only an output this job has just created may be removed after a crash.
        let created = (!testing && reserved.is_ok() && output.is_file()).then_some(&*output);
        batch.saved.journal().started(ticket, &input, created);
    }

    // ── Execution with detailed result ──────────────────────
    // Files this job created: removed if it fails.
    #[cfg(feature = "full")]
    let mut produit = (media && reserved.is_ok()).then(|| output.clone());
    #[cfg(feature = "full")]
    let mut en_plus: Vec<PathBuf> = Vec::new();
    let mut ico_written: Vec<PathBuf> = Vec::new();
    let job = Job {
        input: &input,
        output: &output,
        stem: &stem,
        testing,
        image,
    };
    let result: Result<(), String> = match module {
        ModuleType::Archive => reserved.and_then(|()| archive::run(batch, &job)),
        #[cfg(feature = "full")]
        ModuleType::Audio => reserved.and_then(|()| media::audio(batch, &job, &mut produit)),
        #[cfg(feature = "full")]
        ModuleType::Video => {
            reserved.and_then(|()| media::video(batch, &job, &mut produit, &mut en_plus))
        }
        ModuleType::Doc => doc::run(batch, &job),
        ModuleType::Image => reserved.and_then(|()| image::run(batch, &job, &mut ico_written)),
        _ => Ok(()),
    };

    #[cfg(feature = "full")]
    let result = {
        if module == ModuleType::Video {
            modules::video::nettoyer_pochettes(&output);
        }
        let result = result.and_then(|()| match &produit {
            Some(p) if std::fs::metadata(p).is_ok_and(|m| m.len() == 0) => {
                Err("nothing was written to the output file".to_string())
            }
            _ => Ok(()),
        });
        if result.is_err() {
            for path in produit.iter().chain(&en_plus) {
                let _ = std::fs::remove_file(path);
            }
        }
        result
    };

    // A file stopped by closing the app stays in the queue.
    let interrupted = matches!(&result, Err(e) if e == crate::utils::CANCELLED);
    if let Some(ticket) = batch.ticket.filter(|_| !interrupted) {
        batch.saved.journal().finished(ticket, &input);
    }
    let output_bytes = if result.is_ok() && !testing && output != input {
        crate::queue::size(&output)
    } else {
        0
    };
    batch.saved.stats().done(input_bytes, output_bytes);

    // ── Result + timing ──────────────────────────────────────
    let elapsed = start.elapsed();
    match &result {
        Ok(()) => {
            let action = match module {
                ModuleType::Archive => archive_action.id(),
                #[cfg(feature = "full")]
                ModuleType::Audio => audio_action.id(),
                #[cfg(feature = "full")]
                ModuleType::Video => video_action.id(),
                ModuleType::Doc => doc_action.id(),
                ModuleType::Image => img_action.id(),
                _ => "",
            };
            let written = || {
                if !ico_written.is_empty() {
                    return ico_written.clone();
                }
                crate::workflow::job_outputs(
                    module,
                    action,
                    fmt,
                    jxl_mode.id(),
                    &input,
                    &stem,
                    &output,
                )
            };
            #[cfg(feature = "full")]
            let outputs = match module {
                ModuleType::Audio if *audio_action == AudioAction::Check => written(),
                ModuleType::Video if *video_action == VideoAction::Check => written(),
                ModuleType::Audio | ModuleType::Video => {
                    produit.iter().chain(&en_plus).cloned().collect()
                }
                _ => written(),
            };
            #[cfg(not(feature = "full"))]
            let outputs = written();
            batch.exec.batch.lock().outputs.extend(outputs);
            if elapsed.as_secs() > 30 {
                log_warn(&format!(
                    "OK but SLOW ({:.1}s) | module={:?} | {:?}",
                    elapsed.as_secs_f32(),
                    module,
                    input
                ));
            } else {
                log_info(&format!(
                    "OK ({:.2}s) | module={:?} | {:?}",
                    elapsed.as_secs_f32(),
                    module,
                    input
                ));
            }
        }
        Err(raison) => {
            {
                let mut state = batch.exec.batch.lock();
                state.failures += 1;
                state.errors.push((input.clone(), raison.clone()));
            }
            log_error(&format!(
                "FAILED ({:.2}s) | module={:?} | file={:?} | reason={}",
                elapsed.as_secs_f32(),
                module,
                input,
                raison
            ));
        }
    }

    let (done, total_count) = batch.exec.batch.lock().finish_one();
    if done >= total_count {
        log_info(&format!(
            "=== BATCH END | {}/{} files processed ===",
            done, total_count
        ));
        *status_arc.lock().unwrap_or_else(|e| e.into_inner()) =
            crate::lang::fmt2(lang.done_files, &done.to_string(), &total_count.to_string());
    } else {
        *status_arc.lock().unwrap_or_else(|e| e.into_inner()) = crate::lang::fmt2(
            lang.processing_files,
            &done.to_string(),
            &total_count.to_string(),
        );
    }
    repaint();
}
