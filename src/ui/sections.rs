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
            _ => Vec::new(),
        }
    }

    /// The open section of the current tab.
    #[cfg(not(target_os = "android"))]
    pub(super) fn section_mut(&mut self) -> Option<&mut String> {
        match self.module_actif {
            ModuleType::Rename => Some(&mut self.rename_section),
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
