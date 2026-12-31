//! The queue of conversions, seen from the interface.

use crate::app_state::{ModuleType, OxytoolsApp};
#[cfg(feature = "full")]
use crate::choices::VideoAction;
use crate::choices::{ArchiveAction, DocAction};
use crate::queue::Entry;
use eframe::egui;

fn module_name(module: ModuleType) -> Option<&'static str> {
    match module {
        ModuleType::Archive => Some("archive"),
        #[cfg(feature = "full")]
        ModuleType::Audio => Some("audio"),
        #[cfg(feature = "full")]
        ModuleType::Video => Some("video"),
        ModuleType::Doc => Some("doc"),
        ModuleType::Image => Some("image"),
        _ => None,
    }
}

impl OxytoolsApp {
    /// What is needed to run the current batch again, when it can be saved.
    /// Passwords and archive contents picked by hand are never written to disk.
    pub(crate) fn queue_entry(&self) -> Option<Entry> {
        let module = module_name(self.module_actif)?;
        if self.workflow.run.is_some() || self.current_files.is_empty() {
            return None;
        }
        let secret = match self.module_actif {
            ModuleType::Archive => {
                !self.archive.password.is_empty()
                    || self.archive.action == ArchiveAction::Modify
                    || (self.archive.action == ArchiveAction::Extract
                        && self.archive_selection().is_some())
            }
            ModuleType::Doc => matches!(self.doc.action, DocAction::Protect | DocAction::Unlock),
            _ => false,
        };
        if secret {
            return None;
        }
        let whole = self.groups_into_one_archive()
            || (self.module_actif == ModuleType::Doc && self.doc.action == DocAction::Merge);
        #[cfg(feature = "full")]
        let whole = whole
            || (self.module_actif == ModuleType::Video && self.video.action == VideoAction::Merge);
        Some(Entry::new(
            module,
            self.capture_params(),
            self.current_files.clone(),
            whole,
        ))
    }

    /// Starts the first waiting entry. The tabs keep their own settings.
    pub(crate) fn start_queued(&mut self, ctx: &egui::Context) {
        let Some(entry) = self.queue.journal().waiting().cloned() else {
            self.queue.playing = false;
            return;
        };
        let module = match entry.module.as_str() {
            "archive" => ModuleType::Archive,
            #[cfg(feature = "full")]
            "audio" => ModuleType::Audio,
            #[cfg(feature = "full")]
            "video" => ModuleType::Video,
            "doc" => ModuleType::Doc,
            "image" => ModuleType::Image,
            _ => {
                self.queue.journal().remove(entry.id);
                return;
            }
        };
        let params = self.capture_params();
        let saved_module = self.module_actif;
        let files = std::mem::take(&mut self.current_files);
        let password = std::mem::take(&mut self.archive.password);
        self.module_actif = module;
        self.apply_params(&entry.params);
        self.current_files = entry.files;
        self.launch(ctx.clone(), Some(entry.id));
        self.current_files = files;
        self.archive.password = password;
        self.module_actif = saved_module;
        self.apply_params(&params);
    }

    /// Called on every frame: moves on to the next entry once a batch is over.
    pub(crate) fn advance_queue(&mut self, ctx: &egui::Context) {
        if self.queue.playing && !self.batch_running() && self.workflow.run.is_none() {
            self.start_queued(ctx);
        }
    }
}
