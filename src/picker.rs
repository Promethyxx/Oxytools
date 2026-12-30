//! What the app asks the user to choose, and the in-app file explorer used on Android.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Files,
    Report,
    InfoCsv,
    BackupSource,
    BackupDest,
    MultiSource,
    ArchiveAdd,
    ArchiveAddFolder,
    ConfigDir,
    SaveRules,
    LoadRules,
    AntRenamer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Files,
    File,
    Folder,
    Save,
}

impl Target {
    pub fn kind(self) -> Kind {
        match self {
            Target::Files | Target::ArchiveAdd => Kind::Files,
            Target::LoadRules | Target::AntRenamer => Kind::File,
            Target::BackupSource
            | Target::BackupDest
            | Target::MultiSource
            | Target::ArchiveAddFolder
            | Target::ConfigDir => Kind::Folder,
            Target::Report | Target::InfoCsv | Target::SaveRules => Kind::Save,
        }
    }

    pub fn filter(self) -> Option<(&'static str, &'static str)> {
        match self {
            Target::Report => Some(("txt", "txt")),
            Target::InfoCsv => Some(("CSV", "csv")),
            Target::SaveRules | Target::LoadRules => Some(("TSV", "tsv")),
            Target::AntRenamer => Some(("XML", "xml")),
            _ => None,
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Target::Report => "oxytools_report.txt",
            Target::InfoCsv => "oxytools_info.csv",
            Target::SaveRules => "replace_rules.tsv",
            _ => "",
        }
    }
}

#[cfg(any(target_os = "android", test))]
pub use explorer::{Explorer, Outcome};

#[cfg(any(target_os = "android", test))]
mod explorer {
    use super::{Kind, Target};
    use eframe::egui;
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    #[derive(Debug, PartialEq)]
    pub enum Outcome {
        Picked(Vec<PathBuf>),
        Cancelled,
    }

    pub struct Explorer {
        pub target: Target,
        dir: PathBuf,
        entries: Vec<(PathBuf, bool)>,
        selected: BTreeSet<PathBuf>,
        name: String,
        error: Option<String>,
    }

    impl Explorer {
        pub fn new(target: Target, start: &Path) -> Self {
            let mut explorer = Explorer {
                target,
                dir: PathBuf::new(),
                entries: Vec::new(),
                selected: BTreeSet::new(),
                name: target.file_name().to_string(),
                error: None,
            };
            explorer.open(start.to_path_buf());
            explorer
        }

        pub fn open(&mut self, dir: PathBuf) {
            self.entries.clear();
            self.error = None;
            match std::fs::read_dir(&dir) {
                Ok(entries) => {
                    self.entries = entries
                        .filter_map(Result::ok)
                        .map(|entry| entry.path())
                        .map(|path| {
                            let is_dir = path.is_dir();
                            (path, is_dir)
                        })
                        .filter(|(path, is_dir)| self.shows(path, *is_dir))
                        .collect();
                    self.entries.sort_by_cached_key(|(path, is_dir)| {
                        (!*is_dir, name_of(path).to_lowercase())
                    });
                }
                Err(e) => self.error = Some(e.to_string()),
            }
            self.dir = dir;
        }

        fn shows(&self, path: &Path, is_dir: bool) -> bool {
            if name_of(path).starts_with('.') {
                return false;
            }
            if is_dir {
                return true;
            }
            if self.target.kind() == Kind::Folder {
                return false;
            }
            self.target.filter().is_none_or(|(_, extension)| {
                path.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(extension))
            })
        }

        pub fn toggle(&mut self, path: &Path) {
            if self.selected.remove(path) {
                return;
            }
            if self.target.kind() != Kind::Files {
                self.selected.clear();
            }
            self.selected.insert(path.to_path_buf());
        }

        pub fn choice(&self) -> Option<Vec<PathBuf>> {
            match self.target.kind() {
                Kind::Folder => Some(vec![self.dir.clone()]),
                Kind::Save => {
                    let name = self.name.trim();
                    let valid = !name.is_empty() && !name.contains(['/', '\\']) && name != "..";
                    valid.then(|| vec![self.dir.join(name)])
                }
                Kind::Files | Kind::File => {
                    (!self.selected.is_empty()).then(|| self.selected.iter().cloned().collect())
                }
            }
        }

        pub fn show(&mut self, ui: &mut egui::Ui, lang: &crate::lang::Lang) -> Option<Outcome> {
            let mut outcome = None;
            let mut enter = None;
            let mut toggled = None;
            ui.horizontal(|ui| {
                if ui.button("⬆").clicked() {
                    enter = self.dir.parent().map(Path::to_path_buf);
                }
                ui.label(self.dir.to_string_lossy());
            });
            if self.target.kind() == Kind::Save {
                ui.text_edit_singleline(&mut self.name);
            }
            ui.horizontal(|ui| {
                let choice = self.choice();
                if ui
                    .add_enabled(choice.is_some(), egui::Button::new(lang.picker_select))
                    .clicked()
                {
                    outcome = choice.map(Outcome::Picked);
                }
                if ui.button(lang.picker_cancel).clicked() {
                    outcome = Some(Outcome::Cancelled);
                }
            });
            ui.separator();
            if let Some(error) = &self.error {
                ui.colored_label(egui::Color32::RED, error);
            }
            egui::ScrollArea::vertical()
                .id_salt("explorer")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (path, is_dir) in &self.entries {
                        if *is_dir {
                            if ui.button(format!("📁 {}", name_of(path))).clicked() {
                                enter = Some(path.clone());
                            }
                        } else if ui
                            .selectable_label(self.selected.contains(path), name_of(path))
                            .clicked()
                        {
                            toggled = Some(path.clone());
                        }
                    }
                });
            if let Some(path) = toggled {
                self.toggle(&path);
                if self.target.kind() == Kind::Save {
                    self.name = name_of(&path);
                }
            }
            if let Some(dir) = enter {
                self.open(dir);
            }
            outcome
        }
    }

    fn name_of(path: &Path) -> String {
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn folder(name: &str) -> std::io::Result<PathBuf> {
            let dir =
                std::env::temp_dir().join(format!("oxytools_picker_{}_{name}", std::process::id()));
            std::fs::create_dir_all(dir.join("sub"))?;
            for file in ["b.tsv", "a.txt", ".hidden"] {
                std::fs::write(dir.join(file), "x")?;
            }
            Ok(dir)
        }

        #[test]
        fn files_are_listed_after_folders_and_selected_together() -> std::io::Result<()> {
            let dir = folder("files")?;
            let mut explorer = Explorer::new(Target::Files, &dir);
            let names: Vec<String> = explorer.entries.iter().map(|(p, _)| name_of(p)).collect();
            assert_eq!(names, ["sub", "a.txt", "b.tsv"]);
            assert_eq!(explorer.choice(), None);
            explorer.toggle(&dir.join("b.tsv"));
            explorer.toggle(&dir.join("a.txt"));
            assert_eq!(
                explorer.choice(),
                Some(vec![dir.join("a.txt"), dir.join("b.tsv")])
            );
            std::fs::remove_dir_all(dir)
        }

        #[test]
        fn filters_and_single_selection_follow_the_target() -> std::io::Result<()> {
            let dir = folder("filter")?;
            let rules = Explorer::new(Target::LoadRules, &dir);
            assert_eq!(rules.entries.len(), 2);
            let folders = Explorer::new(Target::BackupDest, &dir);
            assert_eq!(folders.entries.len(), 1);
            assert_eq!(folders.choice(), Some(vec![dir.clone()]));
            let mut save = Explorer::new(Target::Report, &dir);
            assert_eq!(save.choice(), Some(vec![dir.join("oxytools_report.txt")]));
            save.name = "../x".into();
            assert_eq!(save.choice(), None);
            std::fs::remove_dir_all(dir)
        }
    }
}
