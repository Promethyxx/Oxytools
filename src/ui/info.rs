use super::*;
use crate::modules::media_info::{self, Kind};
use std::sync::Arc;

impl OxytoolsApp {
    fn info_kind(&self) -> Option<Kind> {
        match self.module_actif {
            #[cfg(feature = "full")]
            ModuleType::Audio | ModuleType::Video => Some(Kind::Media),
            ModuleType::Image => Some(Kind::Image),
            ModuleType::Doc => Some(Kind::Document),
            _ => None,
        }
    }

    /// Button of the tabs that can describe their files, and the window it opens.
    pub(super) fn ui_info(&mut self, ui: &mut egui::Ui) {
        if let Some(kind) = self.info_kind()
            && !self.current_files.is_empty()
            && self.workflow.editing.is_none()
            && ui.button(self.lang.media_info).clicked()
        {
            self.read_info(kind, ui.ctx().clone());
        }
        if !self.view.info_open {
            return;
        }
        let mut open = true;
        let mut export = false;
        egui::Window::new(self.lang.media_info)
            .open(&mut open)
            .collapsible(false)
            .default_width(480.0)
            .show(ui.ctx(), |ui| {
                let reports = self
                    .view
                    .info_reports
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                let Some(reports) = reports.as_ref() else {
                    ui.spinner();
                    return;
                };
                export = ui.button(self.lang.media_info_export).clicked();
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

    /// Reads in the background: a whole season takes a moment.
    fn read_info(&mut self, kind: Kind, ctx: egui::Context) {
        let files = self.current_files.clone();
        // A new list, so that a slower previous reading cannot overwrite it.
        self.view.info_reports = Default::default();
        self.view.info_open = true;
        let reports = Arc::clone(&self.view.info_reports);
        std::thread::spawn(move || {
            let read: Vec<_> = files.iter().map(|f| media_info::read(f, kind)).collect();
            *reports.lock().unwrap_or_else(|e| e.into_inner()) = Some(read);
            ctx.request_repaint();
        });
    }

    pub(super) fn save_info(&mut self, path: &std::path::Path) {
        let text = self
            .view
            .info_reports
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_deref()
            .map(media_info::csv);
        let Some(text) = text else {
            return;
        };
        if let Err(e) = std::fs::write(path, text) {
            log_error(&format!("Media info not saved {path:?}: {e}"));
            *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = e.to_string();
        }
    }
}
