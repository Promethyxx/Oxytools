use super::*;

impl OxytoolsApp {
    /// Sections of the current tab in display order, empty for tabs without any.
    #[cfg(not(target_os = "android"))]
    pub(super) fn sections(&self) -> Vec<(&'static str, &'static str)> {
        let lang = self.lang;
        match self.module_actif {
            ModuleType::Rename => vec![
                ("replace", lang.rename_find_replace),
                ("insert", lang.rename_insert),
                ("delete", lang.rename_delete_range),
                ("numbering", lang.rename_numbering),
                ("case", lang.rename_case),
                ("clean", lang.rename_clean),
                ("extension", lang.rename_extension),
            ],
            #[cfg(feature = "full")]
            ModuleType::Scrapper => vec![
                ("search", lang.section_search),
                ("rename", lang.tab_rename),
                ("library", lang.section_library),
                ("keys", lang.section_api_keys),
            ],
            #[cfg(feature = "full")]
            ModuleType::Tag => vec![
                ("nfo", "📎 NFO / Poster"),
                ("title", lang.section_title),
                ("fields", lang.tag_fields),
                ("tracks", lang.tag_tracks),
                ("chapters", lang.tag_chapters),
            ],
            ModuleType::Settings => {
                let mut sections = vec![
                    ("general", lang.section_general),
                    ("performance", lang.settings_performance),
                    (
                        "config",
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
                    sections.push(("menu", menu));
                }
                sections.push(("logs", lang.settings_logs));
                sections
            }
            _ => Vec::new(),
        }
    }

    /// The open section of the current tab.
    #[cfg(not(target_os = "android"))]
    pub(super) fn section_mut(&mut self) -> Option<&mut String> {
        match self.module_actif {
            ModuleType::Rename => Some(&mut self.rename_section),
            #[cfg(feature = "full")]
            ModuleType::Scrapper => Some(&mut self.scrap_section),
            #[cfg(feature = "full")]
            ModuleType::Tag => Some(&mut self.tag_section),
            ModuleType::Settings => Some(&mut self.settings_section),
            _ => None,
        }
    }

    /// Sections whose settings will change something.
    #[cfg(not(target_os = "android"))]
    pub(super) fn marked_sections(&self) -> Vec<&'static str> {
        if self.module_actif != ModuleType::Rename {
            return Vec::new();
        }
        let cfg = &self.rename_cfg;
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

    /// Whether this part of the tab is on screen.
    #[cfg(not(target_os = "android"))]
    pub(super) fn shows(&mut self, id: &str) -> bool {
        self.section_mut().is_none_or(|open| open == id)
    }

    /// Android shows the whole tab.
    #[cfg(target_os = "android")]
    pub(super) fn shows(&mut self, _id: &str) -> bool {
        true
    }

    /// Draws `body` when its section is the open one.
    #[cfg(not(target_os = "android"))]
    pub(super) fn section(
        &mut self,
        ui: &mut egui::Ui,
        id: &str,
        _title: &str,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        if self.section_mut().is_none_or(|open| open == id) {
            body(self, ui);
        }
    }

    /// Android has no room for a column, every section is folded in place.
    #[cfg(target_os = "android")]
    pub(super) fn section(
        &mut self,
        ui: &mut egui::Ui,
        _id: &str,
        title: &str,
        body: impl FnOnce(&mut Self, &mut egui::Ui),
    ) {
        ui.collapsing(title, |ui| body(self, ui));
    }
}
