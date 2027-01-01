//! The list of files being worked on, and what follows its changes.

use crate::app_state::Core;
#[cfg(feature = "full")]
use crate::app_state::ModuleType;

impl Core {
    pub(crate) fn set_lang(&mut self, lang: &'static crate::lang::Lang, lang_id: &'static str) {
        self.translate_idle_status(self.lang, lang);
        self.lang = lang;
        self.lang_id = lang_id;
        self.save_config();
        #[cfg(all(feature = "full", any(windows, target_os = "linux")))]
        if let Err(e) = crate::shell::refresh(lang) {
            crate::log_error(&format!("Shell menu update: {}", e));
        }
    }

    /// Takes the dropped or picked files. They join the list, except in the
    /// scrapper which works on one title, and on Android.
    pub(crate) fn add_files(&mut self, files: Vec<std::path::PathBuf>) {
        #[cfg(feature = "full")]
        let single = self.selection.module_actif == ModuleType::Scrapper;
        #[cfg(not(feature = "full"))]
        let single = false;
        if single || cfg!(target_os = "android") {
            self.selection.current_files.clear();
            self.archive.additions.clear();
        }
        for file in files {
            if !self.selection.current_files.contains(&file) {
                self.selection.current_files.push(file);
            }
        }
        if let Some(first) = self.selection.current_files.first() {
            self.selection.current_stem = first
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        #[cfg(feature = "full")]
        self.full
            .scrap
            .results
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        if !self.selection.current_files.is_empty() {
            *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = self
                .lang
                .files_loaded
                .replace("{}", &self.selection.current_files.len().to_string());
        }
    }

    /// Takes one file out of the list.
    pub(crate) fn remove_file(&mut self, index: usize) {
        if index >= self.selection.current_files.len() {
            return;
        }
        self.selection.current_files.remove(index);
        if self.selection.current_files.is_empty() {
            self.clear_queue();
            return;
        }
        // The search results belong to the first file.
        if index == 0 {
            self.selection.current_stem = self.selection.current_files[0]
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            #[cfg(feature = "full")]
            self.clear_scrap();
        }
        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = self
            .lang
            .files_loaded
            .replace("{}", &self.selection.current_files.len().to_string());
    }

    /// The status is stored as text, so the idle message is translated by hand.
    pub(crate) fn translate_idle_status(&self, from: &crate::lang::Lang, to: &crate::lang::Lang) {
        let mut status = self.exec.status.lock().unwrap_or_else(|e| e.into_inner());
        if *status == from.drop_files {
            *status = to.drop_files.into();
        }
    }

    /// Empties the file list and forgets what was shown about those files.
    pub(crate) fn clear_queue(&mut self) {
        self.selection.current_files.clear();
        self.selection.current_stem.clear();
        self.archive.additions.clear();
        #[cfg(feature = "full")]
        self.clear_scrap();
        if !self.batch_running() {
            {
                let mut batch = self.exec.batch.lock();
                batch.total = 0;
                batch.completed = 0;
            }
            *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) =
                self.lang.drop_files.into();
        }
    }

    /// Stops the running ffmpeg and mkvmerge processes.
    pub(crate) fn kill_processes(&self) {
        let pids = std::mem::take(&mut *self.exec.pids.lock().unwrap_or_else(|e| e.into_inner()));
        for pid in pids {
            #[cfg(unix)]
            {
                let _ = std::process::Command::new("kill")
                    .arg(pid.to_string())
                    .status();
            }
            #[cfg(windows)]
            {
                let _ = crate::modules::binaries::silent_cmd("taskkill".into())
                    .args(["/PID", &pid.to_string(), "/F"])
                    .status();
            }
        }
    }

    /// Drops the waiting files and stops the conversions in progress.
    pub(crate) fn cancel_conversions(&mut self) {
        self.exec.batch.lock().drop_waiting();
        self.stop_queue();
        self.kill_processes();
        #[cfg(feature = "full")]
        self.full
            .tag_stop
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
