// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Conversion job orchestration (business logic)
// ═══════════════════════════════════════════════════════════════

use crate::app_state::{Core, ModuleType};
use crate::choices::{ArchiveAction, Choice};
use crate::{log_error, log_info, log_warn, modules, utils};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

mod archive;
pub(crate) mod batch;
mod doc;
mod files;
mod image;
mod inspect;
mod queued;
mod state;
pub(crate) mod worker;

use batch::Batch;
pub(crate) use state::Execution;
use worker::Job;

impl Core {
    pub(crate) fn lancer_batch(&mut self) {
        self.launch(None);
    }

    /// Runs the files of the tab. `queued` is their entry when they come from the queue.
    fn launch(&mut self, queued: Option<u64>) {
        log_info(&format!(
            "=== BATCH START | {} file(s) | {} workers max | module={:?} | action={} ===",
            self.selection.current_files.len(),
            self.prefs.max_parallel_jobs,
            self.selection.module_actif,
            match self.selection.module_actif {
                ModuleType::Doc => self.doc.action.id(),
                ModuleType::Image => self.image.action.id(),
                _ => "-",
            }
        ));
        for f in &self.selection.current_files {
            log_info(&format!("  Queued file: {:?}", f));
        }

        // The progress is shared: a backup has to end first.
        if self.archive.backup_running.load(Ordering::Relaxed) {
            return;
        }
        self.archive.progress.reset();
        self.queue.set_paused(false);
        // Saved before anything starts, so that a crash loses nothing.
        let entry = queued.is_none().then(|| self.queue_entry()).flatten();
        {
            let mut journal = self.queue.journal();
            journal.end_current();
            journal.current = queued.or_else(|| entry.map(|entry| journal.add(entry)));
        }
        *self.queue.stats() = crate::queue::Stats::start(&self.selection.current_files);
        let mut jobs = self.selection.current_files.clone();
        if self.groups_into_one_archive() {
            jobs.truncate(1);
        }
        let count = jobs.len();
        self.exec.batch.lock().start(jobs);
        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) =
            self.lang.starting_tasks.replace("{}", &count.to_string());
        worker::start(self.batch(), self.prefs.max_parallel_jobs);
    }
    /// The listed archive and the files unticked in it.
    fn archive_removals(&self) -> Option<(PathBuf, std::collections::HashSet<String>)> {
        if self.workflow.run.is_some() {
            return None;
        }
        let listing = self
            .archive
            .listing
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let listing = listing.as_ref()?;
        let entries = listing.entries.as_ref().ok()?;
        let unticked = entries.iter().filter(|(_, ticked)| !*ticked);
        Some((
            listing.path.clone(),
            unticked.map(|(entry, _)| entry.name.clone()).collect(),
        ))
    }

    /// Runs the backup on its own thread, so that the window shows its progress.
    pub(crate) fn lancer_backup(&mut self) {
        // The bar of the previous batch would hide the result.
        {
            let mut batch = self.exec.batch.lock();
            batch.total = 0;
            batch.completed = 0;
        }
        self.spawn_backup(|_| {});
    }

    /// `done` is given the path of the backup, or the error.
    pub(crate) fn spawn_backup(
        &mut self,
        done: impl FnOnce(Result<String, String>) + Send + 'static,
    ) {
        let exclusions = self.archive.backup_exclusions.clone();
        let source = PathBuf::from(&self.archive.backup_source);
        let dest = PathBuf::from(&self.archive.backup_dest);
        let exec = self.exec.clone();
        let progress = Arc::clone(&self.archive.progress);
        let running = Arc::clone(&self.archive.backup_running);
        let lang = self.lang;
        progress.reset();
        exec.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        running.store(true, Ordering::Relaxed);
        std::thread::spawn(move || {
            modules::progress::follow(progress);
            let exclusions: Vec<&str> = exclusions
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            let result = modules::archive::backup_zip(&source, &dest, &exclusions);
            let message = match &result {
                Ok(path) => lang.arc_backup_ok.replace("{}", path),
                Err(e) => lang.arc_backup_error.replace("{}", e),
            };
            *exec.status.lock().unwrap_or_else(|e| e.into_inner()) = message;
            running.store(false, Ordering::Relaxed);
            done(result);
            exec.repaint();
        });
    }

    /// Stops the running archive job and drops those still waiting.
    pub(crate) fn cancel_archive_jobs(&mut self) {
        self.archive.progress.cancel();
        self.stop_queue();
        self.exec.batch.lock().drop_waiting();
    }

    /// A cancelled batch is forgotten, and nothing follows it.
    pub(crate) fn stop_queue(&mut self) {
        self.queue.playing = false;
        self.queue.journal().end_current();
        self.queue.set_paused(false);
    }

    /// The listed archive and the files ticked in it, when some are left out.
    fn archive_selection(&self) -> Option<(PathBuf, std::collections::HashSet<String>)> {
        if self.workflow.run.is_some() {
            return None;
        }
        let listing = self
            .archive
            .listing
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let listing = listing.as_ref()?;
        let entries = listing.entries.as_ref().ok()?;
        if entries.iter().all(|(_, ticked)| *ticked) {
            return None;
        }
        let ticked = entries.iter().filter(|(_, ticked)| *ticked);
        Some((
            listing.path.clone(),
            ticked.map(|(entry, _)| entry.name.clone()).collect(),
        ))
    }

    fn groups_into_one_archive(&self) -> bool {
        self.selection.module_actif == ModuleType::Archive
            && self.archive.action == ArchiveAction::Compress
            && self.archive.single
            && self.selection.current_files.len() > 1
            && !modules::archive::is_single_file_format(&self.selection.format_choisi)
    }
}
