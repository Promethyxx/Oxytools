use super::*;
use crate::choices::{Choice, RenameSection, SettingsSection};
#[cfg(feature = "full")]
use crate::choices::{ScrapSection, TagSection};

impl OxytoolsApp {
    /// Sections of the current tab in display order, empty for tabs without any.
    pub(crate) fn sections(&self) -> Vec<(&'static str, &'static str)> {
        let lang = self.core.lang;
        match self.core.selection.module_actif {
            ModuleType::Rename => vec![
                (RenameSection::Replace.id(), lang.rename_find_replace),
                (RenameSection::Insert.id(), lang.rename_insert),
                (RenameSection::Delete.id(), lang.rename_delete_range),
                (RenameSection::Numbering.id(), lang.rename_numbering),
                (RenameSection::Case.id(), lang.rename_case),
                (RenameSection::Clean.id(), lang.rename_clean),
                (RenameSection::Extension.id(), lang.rename_extension),
            ],
            #[cfg(feature = "full")]
            ModuleType::Scrapper => vec![
                (ScrapSection::Search.id(), lang.section_search),
                (ScrapSection::Rename.id(), lang.tab_rename),
                (ScrapSection::Library.id(), lang.section_library),
                (ScrapSection::Keys.id(), lang.section_api_keys),
            ],
            #[cfg(feature = "full")]
            ModuleType::Tag => vec![
                (TagSection::Nfo.id(), "📎 NFO / Poster"),
                (TagSection::Title.id(), lang.section_title),
                (TagSection::Fields.id(), lang.tag_fields),
                (TagSection::Tracks.id(), lang.tag_tracks),
                (TagSection::Chapters.id(), lang.tag_chapters),
            ],
            ModuleType::Settings => {
                let mut sections = vec![
                    (SettingsSection::General.id(), lang.section_general),
                    (SettingsSection::Performance.id(), lang.settings_performance),
                    (
                        SettingsSection::Config.id(),
                        lang.settings_config_dir.trim_end_matches([' ', ':', '：']),
                    ),
                ];
                #[cfg(all(feature = "full", any(windows, target_os = "linux")))]
                if !crate::shell::is_store_install() {
                    let menu = if cfg!(windows) {
                        lang.settings_shell_heading
                    } else {
                        lang.settings_dolphin_heading
                    };
                    sections.push((SettingsSection::Menu.id(), menu));
                }
                sections.push((SettingsSection::Logs.id(), lang.settings_logs));
                sections
            }
            _ => Vec::new(),
        }
    }

    /// The open section of the current tab.
    pub(crate) fn section_mut(&mut self) -> Option<&mut dyn Choice> {
        match self.core.selection.module_actif {
            ModuleType::Rename => Some(&mut self.core.rename.section),
            #[cfg(feature = "full")]
            ModuleType::Scrapper => Some(&mut self.core.full.scrap.section),
            #[cfg(feature = "full")]
            ModuleType::Tag => Some(&mut self.core.full.tag.section),
            ModuleType::Settings => Some(&mut self.view.settings_section),
            _ => None,
        }
    }

    /// Sections whose settings will change something.
    pub(crate) fn marked_sections(&self) -> Vec<&'static str> {
        if self.core.selection.module_actif != ModuleType::Rename {
            return Vec::new();
        }
        let cfg = &self.core.rename.cfg;
        let replace = if cfg.multi_replace {
            cfg.multi_replace_enabled
        } else {
            cfg.replace_enabled
        };
        let clean = cfg.strip_trailing_spaces
            || cfg.strip_double_spaces
            || cfg.strip_leading_dots
            || !cfg.strip_chars.is_empty();
        [
            ("replace", replace),
            ("insert", cfg.insert_enabled),
            ("delete", cfg.delete_enabled),
            ("numbering", cfg.num_enabled),
            ("case", cfg.case_enabled),
            ("clean", clean),
            ("extension", cfg.ext_enabled),
        ]
        .into_iter()
        .filter_map(|(id, on)| on.then_some(id))
        .collect()
    }

    /// Whether this part of the tab is on screen. A phone shows them all.
    pub(crate) fn shows(&mut self, id: &str) -> bool {
        cfg!(target_os = "android") || self.section_mut().is_none_or(|open| open.id() == id)
    }

    /// Draws `body` when its section is the open one. On a phone only the rename
    /// rules have chips to choose from, other sections are folded in place.
    pub(crate) fn section(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        title: &str,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        if cfg!(target_os = "android") && self.core.selection.module_actif != ModuleType::Rename {
            ui.collapsing(title, |ui| body(self, ui));
        } else if self.section_mut().is_none_or(|open| open.id() == id) {
            body(self, ui);
        }
    }
}
