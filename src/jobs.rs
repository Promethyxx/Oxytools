// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Conversion job orchestration (business logic)
// ═══════════════════════════════════════════════════════════════

use crate::app_state::{ModuleType, OxytoolsApp};
use crate::{log_error, log_info, log_warn, modules, utils};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;

mod archive;
mod batch;
mod doc;
mod image;
#[cfg(feature = "full")]
mod media;
mod queued;
mod worker;

use batch::Batch;
use worker::Job;

impl OxytoolsApp {
    pub(crate) fn verifier_deps(&mut self) {
        self.deps_manquantes = Vec::new();
    }
    pub(crate) fn lancer_batch(&mut self, ctx: egui::Context) {
        self.launch(ctx, None);
    }

    /// Runs the files of the tab. `queued` is their entry when they come from the queue.
    fn launch(&mut self, ctx: egui::Context, queued: Option<u64>) {
        log_info(&format!(
            "=== BATCH START | {} file(s) | {} workers max | module={:?} | action={} ===",
            self.current_files.len(),
            self.max_parallel_jobs,
            self.module_actif,
            match self.module_actif {
                ModuleType::Doc => self.doc_action.as_str(),
                ModuleType::Image => self.image_action.as_str(),
                _ => "-",
            }
        ));
        for f in &self.current_files {
            log_info(&format!("  Queued file: {:?}", f));
        }

        // The progress is shared: a backup has to end first.
        if self.backup_running.load(Ordering::Relaxed) {
            return;
        }
        self.archive_progress.reset();
        self.queue.set_paused(false);
        // Saved before anything starts, so that a crash loses nothing.
        let entry = queued.is_none().then(|| self.queue_entry()).flatten();
        {
            let mut journal = self.queue.journal();
            journal.end_current();
            journal.current = queued.or_else(|| entry.map(|entry| journal.add(entry)));
        }
        *self.queue.stats() = crate::queue::Stats::start(&self.current_files);
        *self
            .completed_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = 0;
        let mut jobs = self.current_files.clone();
        if self.groups_into_one_archive() {
            jobs.truncate(1);
        }
        *self.total_jobs.lock().unwrap_or_else(|e| e.into_inner()) = jobs.len();
        *self.active_jobs.lock().unwrap_or_else(|e| e.into_inner()) = 0;
        self.batch_outputs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        *self
            .batch_failures
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = 0;
        self.batch_errors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        let mut queue = self.job_queue.lock().unwrap_or_else(|e| e.into_inner());
        queue.clear();
        let count = jobs.len();
        queue.extend(jobs);
        drop(queue);
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
            self.lang.starting_tasks.replace("{}", &count.to_string());
        for _ in 0..self.max_parallel_jobs.min(count) {
            self.spawn_worker(ctx.clone());
        }
    }
    /// The listed archive and the files unticked in it.
    fn archive_removals(&self) -> Option<(PathBuf, std::collections::HashSet<String>)> {
        if self.workflow.run.is_some() {
            return None;
        }
        let listing = self
            .archive_listing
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
    pub(crate) fn lancer_backup(&mut self, ctx: egui::Context) {
        let exclusions = self.archive_backup_exclusions.clone();
        let source = PathBuf::from(&self.archive_backup_source);
        let dest = PathBuf::from(&self.archive_backup_dest);
        let status = Arc::clone(&self.status);
        let progress = Arc::clone(&self.archive_progress);
        let running = Arc::clone(&self.backup_running);
        let lang = self.lang;
        progress.reset();
        // The bar of the previous batch would hide the result.
        *self.total_jobs.lock().unwrap_or_else(|e| e.into_inner()) = 0;
        *self
            .completed_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = 0;
        status.lock().unwrap_or_else(|e| e.into_inner()).clear();
        running.store(true, Ordering::Relaxed);
        std::thread::spawn(move || {
            modules::progress::follow(progress);
            let exclusions: Vec<&str> = exclusions
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            let message = match modules::archive::backup_zip(&source, &dest, &exclusions) {
                Ok(path) => lang.arc_backup_ok.replace("{}", &path),
                Err(e) => lang.arc_backup_error.replace("{}", &e),
            };
            *status.lock().unwrap_or_else(|e| e.into_inner()) = message;
            running.store(false, Ordering::Relaxed);
            ctx.request_repaint();
        });
    }

    /// Stops the running archive job and drops those still waiting.
    pub(crate) fn cancel_archive_jobs(&mut self) {
        self.archive_progress.cancel();
        self.stop_queue();
        let dropped = {
            let mut queue = self.job_queue.lock().unwrap_or_else(|e| e.into_inner());
            let dropped = queue.len();
            queue.clear();
            dropped
        };
        let mut total = self.total_jobs.lock().unwrap_or_else(|e| e.into_inner());
        *total = total.saturating_sub(dropped);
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
            .archive_listing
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
        self.module_actif == ModuleType::Archive
            && self.archive_action == "compress"
            && self.archive_single
            && self.current_files.len() > 1
            && !modules::archive::is_single_file_format(&self.format_choisi)
    }
}
