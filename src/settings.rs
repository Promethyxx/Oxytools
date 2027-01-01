// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Configuration loading and saving (settings.toml)
// ═══════════════════════════════════════════════════════════════

use crate::app_state::{Core, ModuleType};
use crate::modules;
use std::path::{Path, PathBuf};

/// Reads a settings file, empty when there is none. One that is not valid is set
/// aside; one that cannot be read is an error, so that it is never replaced.
fn read_settings(path: &Path) -> Result<(toml::Table, Option<PathBuf>), String> {
    let text = match std::fs::read(path) {
        Ok(bytes) => String::from_utf8(bytes).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok((toml::Table::new(), None));
        }
        Err(e) => return Err(e.to_string()),
    };
    match text.and_then(|t| t.parse::<toml::Table>().map_err(|e| e.to_string())) {
        Ok(table) => Ok((table, None)),
        Err(e) => {
            let kept = crate::utils::set_aside(path)?;
            crate::log_error(&format!("Settings: {path:?} kept as {kept:?}: {e}"));
            Ok((toml::Table::new(), Some(kept)))
        }
    }
}

impl Core {
    /// Sets aside a settings file that is not valid, and says so.
    fn check_settings(&self, path: &Path) {
        match read_settings(path) {
            Ok((_, None)) => {}
            Ok((_, Some(kept))) => self.show_settings_error(&format!(
                "{} → {}",
                path.display(),
                kept.file_name().unwrap_or_default().to_string_lossy()
            )),
            Err(e) => self.settings_failed(path, &e),
        }
    }

    fn settings_failed(&self, path: &Path, error: &str) {
        crate::log_error(&format!("Settings: {path:?}: {error}"));
        self.show_settings_error(&format!("{}: {error}", path.display()));
    }

    fn show_settings_error(&self, message: &str) {
        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = format!("⚠️ {message}");
    }

    /// Path of the config folder: next to the exe when writable, otherwise the OS user config folder.
    pub(crate) fn exe_config_dir() -> std::path::PathBuf {
        crate::utils::default_config_dir()
    }

    /// Effective config folder: custom if set, otherwise exe_config_dir.
    pub(crate) fn config_dir(&self) -> std::path::PathBuf {
        if let Some(ref p) = self.prefs.custom_config_dir {
            let _ = std::fs::create_dir_all(p);
            p.clone()
        } else {
            Self::exe_config_dir()
        }
    }
    pub(crate) fn load_config(&mut self) {
        self.check_settings(&Self::exe_config_dir().join("settings.toml"));
        // Bootstrap: read custom_config_dir from the settings.toml next to the exe
        if self.prefs.custom_config_dir.is_none() {
            let bootstrap = Self::exe_config_dir().join("settings.toml");
            if let Ok(c) = std::fs::read_to_string(&bootstrap)
                && let Ok(parsed) = c.parse::<toml::Table>()
                && let Some(p) = parsed
                    .get("app")
                    .and_then(|a| a.get("config_dir"))
                    .and_then(|v| v.as_str())
            {
                let pb = std::path::PathBuf::from(p);
                if pb.exists() || std::fs::create_dir_all(&pb).is_ok() {
                    self.prefs.custom_config_dir = Some(pb);
                }
            }
        }
        if self.prefs.custom_config_dir.is_some() {
            self.check_settings(&self.config_dir().join("settings.toml"));
        }
        match self.selection.module_actif {
            ModuleType::Image => self.selection.format_choisi = String::new(),
            ModuleType::Doc => self.selection.format_choisi = String::new(),
            ModuleType::Rename => {}
            #[cfg(feature = "full")]
            ModuleType::Video => self.selection.format_choisi = String::new(),
            #[cfg(feature = "full")]
            ModuleType::Audio => self.selection.format_choisi = String::new(),
            ModuleType::Archive => self.selection.format_choisi = String::new(),
            _ => (),
        }
        if let Ok(c) = std::fs::read_to_string(self.config_dir().join("settings.toml"))
            && let Ok(parsed) = c.parse::<toml::Table>()
        {
            if let Some(theme) = parsed
                .get("display")
                .and_then(|d| d.get("theme"))
                .and_then(|t| t.as_str())
            {
                self.prefs.current_theme = theme.to_string();
            }
            if let Some(max_jobs) = parsed
                .get("performance")
                .and_then(|p| p.get("max_parallel_jobs"))
                .and_then(|j| j.as_integer())
            {
                self.prefs.max_parallel_jobs = max_jobs as usize;
            }
            if let Some(hidden) = parsed
                .get("app")
                .and_then(|a| a.get("tutorial_hidden"))
                .and_then(|v| v.as_bool())
            {
                self.prefs.tutorial_hidden = hidden;
            }
            #[cfg(all(feature = "full", not(target_os = "android")))]
            if let Some(check) = parsed
                .get("app")
                .and_then(|a| a.get("check_updates"))
                .and_then(|v| v.as_bool())
            {
                self.full.check_updates = check;
            }
            if let Some(lang_str) = parsed
                .get("app")
                .and_then(|a| a.get("lang"))
                .and_then(|l| l.as_str())
            {
                let (lang, lang_id) = crate::lang::get(lang_str);
                self.lang = lang;
                self.lang_id = lang_id;
            }
            // A saved format means its box was ticked.
            let saved = |section: &str| {
                parsed
                    .get(section)
                    .is_some_and(|s| s.get("format").is_some())
            };
            self.doc.save_format = saved("doc");
            self.image.save_format = saved("image");
            self.archive.save_format = saved("archive");

            if let Some(doc) = parsed.get("doc")
                && let Some(fmt) = doc.get("format").and_then(|f| f.as_str())
                && self.selection.module_actif == ModuleType::Doc
            {
                self.selection.format_choisi = fmt.to_string();
            }
            if let Some(img) = parsed.get("image") {
                if let Some(fmt) = img.get("format").and_then(|f| f.as_str())
                    && self.selection.module_actif == ModuleType::Image
                {
                    self.selection.format_choisi = fmt.to_string();
                }
                if let Some(ratio) = img.get("ratio_img").and_then(|r| r.as_integer()) {
                    self.image.ratio = ratio as u32;
                }
            }
            if let Some(arc) = parsed.get("archive") {
                if let Some(fmt) = arc.get("format").and_then(|f| f.as_str())
                    && self.selection.module_actif == ModuleType::Archive
                {
                    self.selection.format_choisi = fmt.to_string();
                }
                if let Some(n) = arc.get("niveau").and_then(|v| v.as_integer()) {
                    self.archive.niveau = n as u32;
                }
                if let Some(k) = arc.get("keep_quality").and_then(|v| v.as_bool()) {
                    self.archive.keep_quality = k;
                }
                if let Some(s) = arc.get("backup_source").and_then(|v| v.as_str()) {
                    self.archive.backup_source = s.to_string();
                }
                if let Some(s) = arc.get("backup_dest").and_then(|v| v.as_str()) {
                    self.archive.backup_dest = s.to_string();
                }
                if let Some(s) = arc.get("backup_exclusions").and_then(|v| v.as_str()) {
                    self.archive.backup_exclusions = s.to_string();
                }
                if let Some(s) = arc.get("multi_source").and_then(|v| v.as_str()) {
                    self.archive.multi_source = s.to_string();
                }
            }
            #[cfg(feature = "full")]
            self.load_media_settings(&parsed);
        }
        // ── Load the last multi-replace profile ──────────────────
        if let Ok(c) = std::fs::read_to_string(self.config_dir().join("settings.toml"))
            && let Ok(parsed) = c.parse::<toml::Table>()
            && let Some(rn) = parsed.get("rename")
            && let Some(p) = rn.get("last_list_path").and_then(|v| v.as_str())
        {
            let path = std::path::PathBuf::from(p);
            if path.exists()
                && let Ok(list) = modules::rename::ReplaceList::load(&path)
            {
                self.rename.cfg.replace_list = list;
                self.rename.cfg.multi_replace = true;
                self.rename.last_list_path = Some(path);
            }
        }
        #[cfg(feature = "full")]
        self.load_scraper();
    }
    pub(crate) fn save_config(&self) {
        let path = self.config_dir().join("settings.toml");
        let mut parsed = match read_settings(&path) {
            Ok((table, _)) => table,
            Err(e) => return self.settings_failed(&path, &e),
        };
        let display = parsed
            .entry("display")
            .or_insert(toml::Value::Table(toml::Table::new()));
        if let Some(display_table) = display.as_table_mut() {
            display_table.insert(
                "theme".to_string(),
                toml::Value::String(self.prefs.current_theme.clone()),
            );
        }
        let perf = parsed
            .entry("performance")
            .or_insert(toml::Value::Table(toml::Table::new()));
        if let Some(perf_table) = perf.as_table_mut() {
            perf_table.insert(
                "max_parallel_jobs".to_string(),
                toml::Value::Integer(self.prefs.max_parallel_jobs as i64),
            );
        }
        let app = parsed
            .entry("app")
            .or_insert(toml::Value::Table(toml::Table::new()));
        if let Some(app_table) = app.as_table_mut() {
            app_table.insert(
                "lang".to_string(),
                toml::Value::String(self.lang_id.to_string()),
            );
            app_table.insert(
                "tutorial_hidden".to_string(),
                toml::Value::Boolean(self.prefs.tutorial_hidden),
            );
            #[cfg(all(feature = "full", not(target_os = "android")))]
            app_table.insert(
                "check_updates".to_string(),
                toml::Value::Boolean(self.full.check_updates),
            );
        }
        #[cfg(feature = "full")]
        self.save_scraper(&mut parsed);
        if self.doc.save_format
            && !self.selection.format_choisi.is_empty()
            && self.selection.module_actif == ModuleType::Doc
        {
            let doc = parsed
                .entry("doc")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(doc_table) = doc.as_table_mut() {
                doc_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.selection.format_choisi.clone()),
                );
            }
        } else if !self.doc.save_format
            && self.selection.module_actif == ModuleType::Doc
            && let Some(doc_table) = parsed.get_mut("doc").and_then(|v| v.as_table_mut())
        {
            doc_table.remove("format");
        }
        if self.image.save_format
            && !self.selection.format_choisi.is_empty()
            && self.selection.module_actif == ModuleType::Image
        {
            let image = parsed
                .entry("image")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(img_table) = image.as_table_mut() {
                img_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.selection.format_choisi.clone()),
                );
                img_table.insert(
                    "ratio_img".to_string(),
                    toml::Value::Integer(self.image.ratio as i64),
                );
            }
        } else if !self.image.save_format
            && self.selection.module_actif == ModuleType::Image
            && let Some(img_table) = parsed.get_mut("image").and_then(|v| v.as_table_mut())
        {
            img_table.remove("format");
        }
        if self.selection.module_actif == ModuleType::Image {
            let image = parsed
                .entry("image")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(img_table) = image.as_table_mut() {
                img_table.insert(
                    "ratio_img".to_string(),
                    toml::Value::Integer(self.image.ratio as i64),
                );
            }
        }
        if self.archive.save_format
            && !self.selection.format_choisi.is_empty()
            && self.selection.module_actif == ModuleType::Archive
        {
            let archive = parsed
                .entry("archive")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(arc_table) = archive.as_table_mut() {
                arc_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.selection.format_choisi.clone()),
                );
            }
        } else if !self.archive.save_format
            && self.selection.module_actif == ModuleType::Archive
            && let Some(arc_table) = parsed.get_mut("archive").and_then(|v| v.as_table_mut())
        {
            arc_table.remove("format");
        }
        if self.selection.module_actif == ModuleType::Archive {
            let archive = parsed
                .entry("archive")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(arc_table) = archive.as_table_mut() {
                arc_table.insert(
                    "niveau".to_string(),
                    toml::Value::Integer(self.archive.niveau as i64),
                );
                arc_table.insert(
                    "keep_quality".to_string(),
                    toml::Value::Boolean(self.archive.keep_quality),
                );
                arc_table.insert(
                    "backup_source".to_string(),
                    toml::Value::String(self.archive.backup_source.clone()),
                );
                arc_table.insert(
                    "backup_dest".to_string(),
                    toml::Value::String(self.archive.backup_dest.clone()),
                );
                arc_table.insert(
                    "backup_exclusions".to_string(),
                    toml::Value::String(self.archive.backup_exclusions.clone()),
                );
                arc_table.insert(
                    "multi_source".to_string(),
                    toml::Value::String(self.archive.multi_source.clone()),
                );
            }
        }
        #[cfg(feature = "full")]
        self.save_media_settings(&mut parsed);
        // ── Persist the last multi-replace profile ───────────────
        {
            let rename_table = parsed
                .entry("rename")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(rt) = rename_table.as_table_mut() {
                if let Some(ref p) = self.rename.last_list_path {
                    rt.insert(
                        "last_list_path".to_string(),
                        toml::Value::String(p.to_string_lossy().to_string()),
                    );
                } else {
                    rt.remove("last_list_path");
                }
            }
        }
        // Save in the effective config_dir
        self.write_settings(&path, &parsed);
        // Also save in the exe bootstrap so custom_config_dir survives a restart
        if self.prefs.custom_config_dir.is_some() {
            let bootstrap_dir = Self::exe_config_dir();
            let bootstrap = bootstrap_dir.join("settings.toml");
            let mut bootstrap_parsed = match read_settings(&bootstrap) {
                Ok((table, _)) => table,
                Err(e) => return self.settings_failed(&bootstrap, &e),
            };
            let app = bootstrap_parsed
                .entry("app")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(t) = app.as_table_mut() {
                if let Some(ref p) = self.prefs.custom_config_dir {
                    t.insert(
                        "config_dir".to_string(),
                        toml::Value::String(p.to_string_lossy().into_owned()),
                    );
                } else {
                    t.remove("config_dir");
                }
            }
            self.write_settings(&bootstrap, &bootstrap_parsed);
        }
    }

    pub(crate) fn write_settings(&self, path: &Path, table: &toml::Table) {
        let written = toml::to_string(table)
            .map_err(|e| e.to_string())
            .and_then(|text| crate::utils::write_atomic(path, &text).map_err(|e| e.to_string()));
        if let Err(e) = written {
            self.settings_failed(path, &e);
        }
    }
}
