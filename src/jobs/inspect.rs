//! Background reading of file details and archive contents.

use crate::app_state::{ArchiveListing, OxytoolsApp};
use crate::modules;
use crate::modules::media_info::{self, Kind};
use std::path::PathBuf;
use std::sync::Arc;

impl OxytoolsApp {
    /// Reads in the background: a whole season takes a moment.
    pub(crate) fn read_info(&mut self, kind: Kind) {
        let files = self.current_files.clone();
        // A new list, so that a slower previous reading cannot overwrite it.
        self.view.info_reports = Default::default();
        self.view.info_open = true;
        let reports = Arc::clone(&self.view.info_reports);
        let exec = self.exec.clone();
        std::thread::spawn(move || {
            let read: Vec<_> = files.iter().map(|f| media_info::read(f, kind)).collect();
            *reports.lock().unwrap_or_else(|e| e.into_inner()) = Some(read);
            exec.repaint();
        });
    }

    pub(crate) fn list_archive(&mut self, path: PathBuf) {
        let slot = Arc::clone(&self.archive.listing);
        let password = self.archive.password.clone();
        let exec = self.exec.clone();
        std::thread::spawn(move || {
            let entries = modules::archive::lister(&path, Some(&password))
                .map(|entries| entries.into_iter().map(|e| (e, true)).collect());
            *slot.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(ArchiveListing { path, entries });
            exec.repaint();
        });
    }
}
