//! Changes to the tags of MKV files, on their own thread.

use crate::app_state::Core;
use crate::choices::TagAction;
use crate::modules::{mkv, tag};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// The action and its options, copied when it starts.
struct Job {
    action: TagAction,
    backups: PathBuf,
    nfo: Option<PathBuf>,
    poster: Option<PathBuf>,
    fields: Vec<(String, String)>,
    track: mkv::TrackEdit,
    chapters: String,
    chapter_minutes: u32,
    title: String,
    lang_id: &'static str,
}

impl Job {
    fn apply(&self, path: &Path) -> Result<(), String> {
        // Nothing is written to a file that could not be saved first.
        if !matches!(self.action, TagAction::Undo | TagAction::ChaptersExport) {
            mkv::backup(&self.backups, path)?;
        }
        let nfo = self
            .nfo
            .clone()
            .unwrap_or_else(|| path.with_extension("nfo"));
        let add_poster = || match &self.poster {
            Some(poster) => tag::injecter_poster_custom(path, poster),
            None => tag::ajouter_images_mkv(path),
        };
        match self.action {
            TagAction::Undo => mkv::restore(&self.backups, path),
            TagAction::Fields => mkv::set_fields(path, &self.fields),
            TagAction::Track => mkv::edit_track(path, &self.track),
            TagAction::Chapters => mkv::set_chapters(path, &self.chapters),
            TagAction::ChaptersRemove => mkv::set_chapters(path, ""),
            TagAction::ChaptersAuto => match crate::utils::get_duration_secs(path) {
                Some(duration) => mkv::set_chapters(
                    path,
                    &mkv::interval_chapters(duration, self.chapter_minutes),
                ),
                None => Err("unknown duration".into()),
            },
            TagAction::ChaptersExport => mkv::export_chapters(path).map(|_| ()),
            TagAction::Watched => tag::marquer_vu(path, &nfo, self.lang_id),
            TagAction::Nfo => tag::appliquer_tags(path, &nfo),
            TagAction::Poster => add_poster(),
            TagAction::NfoPoster => {
                let tags = tag::appliquer_tags(path, &nfo);
                let poster = add_poster();
                tags.and(poster)
            }
            TagAction::Reset => tag::supprimer_tous_tags(path),
            TagAction::Title => tag::modifier_tag(path, "title", &self.title),
        }
    }
}

impl Core {
    pub(crate) fn run_tag(&mut self, action: TagAction) {
        if self.batch_running() || self.archive.backup_running.load(Ordering::Relaxed) {
            return;
        }
        let selected = self.selection.current_files.clone();
        let files = if action == TagAction::Reset {
            crate::utils::expand_to_mkv(&selected)
        } else {
            selected.clone()
        };
        let state = &self.full.tag;
        let job = Job {
            action,
            backups: self.tag_backups(),
            nfo: state
                .custom_nfo_path
                .clone()
                .filter(|_| state.use_custom_nfo),
            poster: state
                .custom_poster_path
                .clone()
                .filter(|_| state.use_custom_poster),
            fields: state.fields.clone(),
            track: self.track_edit(),
            chapters: state.chapters.clone(),
            chapter_minutes: state.chapter_minutes,
            title: state.edit_val.clone(),
            lang_id: self.lang_id,
        };
        {
            let mut batch = self.exec.batch.lock();
            batch.start(Vec::new());
            batch.total = files.len();
        }
        *self.queue.stats() = crate::queue::Stats::default();
        let exec = self.exec.clone();
        self.full.tag_stop.store(false, Ordering::Relaxed);
        let stop = Arc::clone(&self.full.tag_stop);
        self.full.tag_worker = Some(std::thread::spawn(move || {
            let (mut ok, mut err) = (0usize, 0usize);
            for path in &files {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                exec.batch.lock().active = 1;
                let result = job.apply(path);
                let mut batch = exec.batch.lock();
                match result {
                    Ok(()) => ok += 1,
                    Err(e) => {
                        crate::log_error(&format!("tag {action} {path:?}: {e}"));
                        batch.errors.push((path.clone(), e));
                        err += 1;
                    }
                }
                // The last file is counted below, with the results.
                if ok + err < files.len() {
                    batch.finish_one();
                }
                drop(batch);
                exec.repaint();
            }
            *exec.status.lock().unwrap_or_else(|e| e.into_inner()) = format!("✅ {ok} | ⚠️ {err}");
            {
                // Without a total, the window shows the message above.
                let mut batch = exec.batch.lock();
                batch.failures = err;
                batch.outputs = if ok > 0 { selected } else { Vec::new() };
                (batch.total, batch.completed, batch.active) = (0, 0, 0);
            }
            exec.repaint();
        }));
    }

    pub(crate) fn tagging(&self) -> bool {
        self.full
            .tag_worker
            .as_ref()
            .is_some_and(|worker| !worker.is_finished())
    }

    /// Stops after the file being written, and waits for it: it is never left half changed.
    pub(crate) fn end_tagging(&mut self) {
        self.full.tag_stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.full.tag_worker.take()
            && worker.join().is_err()
        {
            crate::log_error("tag: the worker stopped unexpectedly");
        }
    }

    fn track_edit(&self) -> mkv::TrackEdit {
        let filled = |text: &str| Some(text.trim().to_string()).filter(|t| !t.is_empty());
        mkv::TrackEdit {
            kind: self.full.tag.track_kind.clone(),
            number: self.full.tag.track_number,
            default: self.full.tag.track_default,
            forced: self.full.tag.track_forced,
            language: filled(&self.full.tag.track_lang),
            // A lone dash removes the name.
            name: filled(&self.full.tag.track_name)
                .map(|n| if n == "-" { String::new() } else { n }),
        }
    }
}
