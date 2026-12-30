use super::*;
use crate::picker::Target;
use std::path::PathBuf;

impl OxytoolsApp {
    #[cfg(not(target_os = "android"))]
    pub(super) fn pick(&mut self, target: Target) {
        use crate::picker::Kind;
        let mut dialog = rfd::FileDialog::new();
        if let Some((name, extension)) = target.filter() {
            dialog = dialog.add_filter(name, &[extension]);
        }
        if !target.file_name().is_empty() {
            dialog = dialog.set_file_name(target.file_name());
        }
        let paths = match target.kind() {
            Kind::Files => dialog.pick_files(),
            Kind::File => dialog.pick_file().map(|path| vec![path]),
            Kind::Folder => dialog.pick_folder().map(|path| vec![path]),
            Kind::Save => dialog.save_file().map(|path| vec![path]),
        };
        if let Some(paths) = paths {
            self.picked(target, paths);
        }
    }

    #[cfg(target_os = "android")]
    pub(super) fn pick(&mut self, target: Target) {
        self.explorer = Some(crate::picker::Explorer::new(
            target,
            &crate::android::storage_root(),
        ));
    }

    #[cfg(target_os = "android")]
    pub(super) fn ui_explorer(&mut self, ui: &mut egui::Ui) -> bool {
        use crate::picker::Outcome;
        let Some(mut explorer) = self.explorer.take() else {
            return false;
        };
        let lang = self.lang;
        let mut outcome = None;
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(crate::android::TOP_MARGIN);
            if !crate::android::has_storage_access() && ui.button(lang.picker_grant).clicked() {
                crate::android::request_storage_access();
            }
            outcome = explorer.show(ui, lang);
        });
        match outcome {
            Some(Outcome::Picked(paths)) => self.picked(explorer.target, paths),
            Some(Outcome::Cancelled) => {}
            None => self.explorer = Some(explorer),
        }
        true
    }

    fn picked(&mut self, target: Target, paths: Vec<PathBuf>) {
        let Some(path) = paths.first().cloned() else {
            return;
        };
        match target {
            Target::Files => self.load_files(paths),
            Target::ArchiveAdd | Target::ArchiveAddFolder => {
                for path in paths {
                    if !self.archive_additions.contains(&path) {
                        self.archive_additions.push(path);
                    }
                }
            }
            Target::Report => self.save_error_report(&path),
            Target::InfoCsv => self.save_info(&path),
            Target::BackupSource => {
                self.archive_backup_source = path.to_string_lossy().to_string();
                self.save_config();
            }
            Target::BackupDest => {
                self.archive_backup_dest = path.to_string_lossy().to_string();
                self.save_config();
            }
            Target::MultiSource => {
                self.archive_multi_source = path.to_string_lossy().to_string();
                self.save_config();
            }
            Target::ConfigDir => {
                self.custom_config_dir = Some(path);
                self.save_config();
            }
            Target::SaveRules => {
                if let Err(e) = self.rename_cfg.replace_list.save(&path) {
                    log_error(&format!("Save replace list: {}", e));
                }
            }
            Target::LoadRules => match modules::rename::ReplaceList::load(&path) {
                Ok(list) => {
                    self.rename_cfg.replace_list = list;
                    self.rename_last_list_path = Some(path);
                    self.save_config();
                }
                Err(e) => log_error(&format!("Load replace list: {}", e)),
            },
            Target::AntRenamer => self.import_ant_renamer(path),
        }
    }

    fn load_files(&mut self, paths: Vec<PathBuf>) {
        self.current_files = paths;
        self.archive_additions.clear();
        if let Some(p) = self.current_files.first() {
            self.current_stem = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
        }
        #[cfg(feature = "full")]
        self.results_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = self
            .lang
            .files_loaded
            .replace("{}", &self.current_files.len().to_string());
    }

    fn save_error_report(&mut self, path: &std::path::Path) {
        let report: String = self
            .batch_errors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|(file, reason)| format!("{}\n    {}\n", file.display(), reason))
            .collect();
        if let Err(e) = std::fs::write(path, report) {
            log_error(&format!("Report not saved {:?}: {}", path, e));
            *self.status.lock().unwrap_or_else(|e| e.into_inner()) = e.to_string();
        }
    }

    fn import_ant_renamer(&mut self, path: PathBuf) {
        match modules::rename::ReplaceList::list_ant_renamer_sets(&path) {
            Ok(sets) if sets.len() > 1 => {
                // Several sets → show the selector
                self.rename_ant_sets = sets;
                self.rename_ant_path = Some(path);
            }
            Ok(sets) => {
                // No named set loads CurrentList, a single set is loaded directly
                match modules::rename::ReplaceList::load_ant_renamer_xml(
                    &path,
                    sets.first().map(String::as_str),
                ) {
                    Ok(list) => self.rename_cfg.replace_list = list,
                    Err(e) => log_error(&format!("Import Ant Renamer: {}", e)),
                }
            }
            Err(e) => log_error(&format!("Import Ant Renamer: {}", e)),
        }
    }
}
