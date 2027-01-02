//! Files written on request from the window.

use crate::app_state::Core;
use crate::{log_error, modules};
use std::path::Path;

impl Core {
    #[cfg(feature = "full")]
    pub(crate) fn save_keys(&mut self) {
        use crate::full::secrets;
        let saved = secrets::set(secrets::TMDB, &self.full.tmdb_api_key)
            .and_then(|()| secrets::set(secrets::FANART, &self.full.fanart_api_key));
        self.full.scrap.status = match saved {
            Ok(()) => {
                // A keys file would take over from the store at the next start.
                self.full.keys_env_path = None;
                self.save_config();
                "✅ 🔑".to_string()
            }
            Err(e) => format!("⚠️ {e}"),
        };
    }

    #[cfg(feature = "full")]
    pub(crate) fn export_library(
        &mut self,
        path: &Path,
        issues: &[modules::library::Issue],
        label: impl Fn(modules::library::Kind) -> &'static str,
    ) {
        if let Err(e) = std::fs::write(path, modules::library::csv(issues, label)) {
            self.full.scrap.status = format!("⚠️ {e}");
        }
    }

    /// Goes back to the default config folder, and forgets the custom one next to the exe.
    pub(crate) fn reset_config_dir(&mut self) {
        self.prefs.custom_config_dir = None;
        let bootstrap = Self::exe_config_dir().join("settings.toml");
        if let Ok(c) = std::fs::read_to_string(&bootstrap)
            && let Ok(mut parsed) = c.parse::<toml::Table>()
        {
            if let Some(app) = parsed.get_mut("app").and_then(|a| a.as_table_mut()) {
                app.remove("config_dir");
            }
            self.write_settings(&bootstrap, &parsed);
        }
    }

    pub(crate) fn save_error_report(&mut self, path: &Path) {
        let report: String = self
            .exec
            .batch
            .lock()
            .errors
            .iter()
            .map(|(file, reason)| format!("{}\n    {}\n", file.display(), reason))
            .collect();
        if let Err(e) = std::fs::write(path, report) {
            log_error(&format!("Report not saved {:?}: {}", path, e));
            *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = e.to_string();
        }
    }

    pub(crate) fn save_info(&mut self, path: &Path) {
        let text = self
            .info_reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_deref()
            .map(modules::media_info::csv);
        let Some(text) = text else {
            return;
        };
        if let Err(e) = std::fs::write(path, text) {
            log_error(&format!("Media info not saved {path:?}: {e}"));
            *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = e.to_string();
        }
    }
}
