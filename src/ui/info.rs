use super::*;
use crate::modules::media_info::Kind;

impl OxytoolsApp {
    fn info_kind(&self) -> Option<Kind> {
        match self.core.selection.module_actif {
            #[cfg(feature = "full")]
            ModuleType::Audio | ModuleType::Video => Some(Kind::Media),
            ModuleType::Image => Some(Kind::Image),
            ModuleType::Doc => Some(Kind::Document),
            _ => None,
        }
    }

    /// Button of the tabs that can describe their files, and the window it opens.
    pub(crate) fn ui_info(&mut self, ui: &mut egui::Ui) {
        if let Some(kind) = self.info_kind()
            && !self.core.selection.current_files.is_empty()
            && self.core.workflow.editing.is_none()
            && ui.button(self.core.lang.media_info).clicked()
        {
            self.core.read_info(kind);
        }
        if !self.view.info_open {
            return;
        }
        let mut open = true;
        let mut export = false;
        egui::Window::new(self.core.lang.media_info)
            .open(&mut open)
            .collapsible(false)
            .default_width(480.0)
            .show(ui.ctx(), |ui| {
                let reports = self
                    .core
                    .info_reports
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                let Some(reports) = reports.as_ref() else {
                    ui.spinner();
                    return;
                };
                export = ui.button(self.core.lang.media_info_export).clicked();
                egui::ScrollArea::both().max_height(400.0).show(ui, |ui| {
                    for (i, report) in reports.iter().enumerate() {
                        let name = report.file.file_name().unwrap_or_default();
                        egui::CollapsingHeader::new(name.to_string_lossy())
                            .id_salt(i)
                            .default_open(reports.len() == 1)
                            .show(ui, |ui| {
                                egui::Grid::new(("info", i)).striped(true).show(ui, |ui| {
                                    for (property, value) in &report.rows {
                                        ui.strong(property);
                                        ui.add(egui::Label::new(value).extend());
                                        ui.end_row();
                                    }
                                });
                            });
                    }
                });
            });
        self.view.info_open = open;
        if export {
            self.pick(Target::InfoCsv);
        }
    }
}
