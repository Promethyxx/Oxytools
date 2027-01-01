use super::*;
use crate::picker::Target;
use std::path::PathBuf;

impl OxytoolsApp {
    #[cfg(not(target_os = "android"))]
    pub(crate) fn pick(&mut self, target: Target) {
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
    pub(crate) fn pick(&mut self, target: Target) {
        self.view.explorer = Some(crate::picker::Explorer::new(
            target,
            &crate::android::storage_root(),
        ));
    }

    #[cfg(target_os = "android")]
    pub(crate) fn ui_explorer(&mut self, ui: &mut egui::Ui) -> bool {
        use crate::picker::Outcome;
        let Some(mut explorer) = self.view.explorer.take() else {
            return false;
        };
        let lang = self.core.lang;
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
            None => self.view.explorer = Some(explorer),
        }
        true
    }

    fn picked(&mut self, target: Target, paths: Vec<PathBuf>) {
        let Some(path) = paths.first().cloned() else {
            return;
        };
        match target {
            Target::Files => self.core.add_files(paths),
            Target::ArchiveAdd | Target::ArchiveAddFolder => {
                for path in paths {
                    if !self.core.archive.additions.contains(&path) {
                        self.core.archive.additions.push(path);
                    }
                }
            }
            Target::Report => self.core.save_error_report(&path),
            Target::InfoCsv => self.core.save_info(&path),
            Target::BackupSource => {
                self.core.archive.backup_source = path.to_string_lossy().to_string();
                self.core.save_config();
            }
            Target::BackupDest => {
                self.core.archive.backup_dest = path.to_string_lossy().to_string();
                self.core.save_config();
            }
            Target::MultiSource => {
                self.core.archive.multi_source = path.to_string_lossy().to_string();
                self.core.save_config();
            }
            Target::ConfigDir => {
                self.core.prefs.custom_config_dir = Some(path);
                self.core.save_config();
            }
            Target::SaveRules => {
                if let Err(e) = self.core.rename.cfg.replace_list.save(&path) {
                    log_error(&format!("Save replace list: {}", e));
                }
            }
            Target::LoadRules => match modules::rename::ReplaceList::load(&path) {
                Ok(list) => {
                    self.core.rename.cfg.replace_list = list;
                    self.core.rename.last_list_path = Some(path);
                    self.core.save_config();
                }
                Err(e) => log_error(&format!("Load replace list: {}", e)),
            },
            Target::AntRenamer => self.import_ant_renamer(path),
        }
    }

    fn import_ant_renamer(&mut self, path: PathBuf) {
        match modules::rename::ReplaceList::list_ant_renamer_sets(&path) {
            Ok(sets) if sets.len() > 1 => {
                // Several sets → show the selector
                self.core.rename.ant_sets = sets;
                self.core.rename.ant_path = Some(path);
            }
            Ok(sets) => {
                // No named set loads CurrentList, a single set is loaded directly
                match modules::rename::ReplaceList::load_ant_renamer_xml(
                    &path,
                    sets.first().map(String::as_str),
                ) {
                    Ok(list) => self.core.rename.cfg.replace_list = list,
                    Err(e) => log_error(&format!("Import Ant Renamer: {}", e)),
                }
            }
            Err(e) => log_error(&format!("Import Ant Renamer: {}", e)),
        }
    }
}
