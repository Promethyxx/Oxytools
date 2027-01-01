//! The queue of conversions, seen from the interface.

use crate::app_state::{Core, ModuleType};
#[cfg(feature = "full")]
use crate::choices::VideoAction;
use crate::choices::{ArchiveAction, DocAction};
use crate::queue::Entry;
use crate::workflow::Module;

fn module_name(module: ModuleType) -> Option<Module> {
    match module {
        ModuleType::Archive => Some(Module::Archive),
        #[cfg(feature = "full")]
        ModuleType::Audio => Some(Module::Audio),
        #[cfg(feature = "full")]
        ModuleType::Video => Some(Module::Video),
        ModuleType::Doc => Some(Module::Doc),
        ModuleType::Image => Some(Module::Image),
        _ => None,
    }
}

impl Core {
    /// What is needed to run the current batch again, when it can be saved.
    /// Passwords and archive contents picked by hand are never written to disk.
    pub(crate) fn queue_entry(&self) -> Option<Entry> {
        let module = module_name(self.selection.module_actif)?;
        if self.workflow.run.is_some() || self.selection.current_files.is_empty() {
            return None;
        }
        let secret = match self.selection.module_actif {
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
            || (self.selection.module_actif == ModuleType::Doc
                && self.doc.action == DocAction::Merge);
        #[cfg(feature = "full")]
        let whole = whole
            || (self.selection.module_actif == ModuleType::Video
                && self.full.video.action == VideoAction::Merge);
        Some(Entry::new(
            module.id(),
            self.capture_params(),
            self.selection.current_files.clone(),
            whole,
        ))
    }

    /// Starts the first waiting entry. The tabs keep their own settings.
    pub(crate) fn start_queued(&mut self) {
        let Some(entry) = self.queue.journal().waiting().cloned() else {
            self.queue.playing = false;
            return;
        };
        let Some(module) = Module::from(entry.module.as_str())
            .module_type()
            .filter(|&module| module_name(module).is_some())
        else {
            self.queue.journal().remove(entry.id);
            return;
        };
        let params = self.capture_params();
        let saved_module = self.selection.module_actif;
        let files = std::mem::take(&mut self.selection.current_files);
        let password = std::mem::take(&mut self.archive.password);
        self.selection.module_actif = module;
        self.apply_params(&entry.params);
        self.selection.current_files = entry.files;
        self.launch(Some(entry.id));
        self.selection.current_files = files;
        self.archive.password = password;
        self.selection.module_actif = saved_module;
        self.apply_params(&params);
    }

    /// Called on every frame: moves on to the next entry once a batch is over.
    pub(crate) fn advance_queue(&mut self) {
        if self.queue.playing && !self.batch_running() && self.workflow.run.is_none() {
            self.start_queued();
        }
    }
}
