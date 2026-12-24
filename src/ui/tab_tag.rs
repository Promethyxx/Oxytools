use super::*;

impl OxytoolsApp {
    pub(super) fn ui_tag(&mut self, ui: &mut egui::Ui) {
        let has_files = !self.current_files.is_empty();
        ui.vertical(|ui| {
            ui.add_enabled_ui(has_files || self.workflow.editing.is_some(), |ui| {
                if ui.button(self.lang.tag_mark_watched).clicked() {
                    self.tag_clicked("watched");
                }
                if ui.button(self.lang.tag_inject_nfo).clicked() {
                    self.tag_clicked("nfo");
                }
                if ui.button(self.lang.tag_add_poster).clicked() {
                    self.tag_clicked("poster");
                }
                // ── Inject NFO + Poster with custom checkboxes ───
                ui.horizontal(|ui| {
                    if ui.button(self.lang.tag_inject_nfo_and_poster).clicked() {
                        self.tag_clicked("nfo_poster");
                    }
                    // Custom NFO checkbox
                    ui.checkbox(&mut self.use_custom_nfo, self.lang.tag_custom_nfo);
                    if self.use_custom_nfo {
                        let label = self
                            .custom_nfo_path
                            .as_ref()
                            .map(|p| {
                                p.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string()
                            })
                            .unwrap_or_else(|| "…".into());
                        if ui.small_button(format!("📄 {}", label)).clicked()
                            && let Some(p) = rfd::FileDialog::new()
                                .add_filter("NFO", &["nfo"])
                                .pick_file()
                        {
                            self.custom_nfo_path = Some(p);
                        }
                    }
                    // Custom poster checkbox
                    ui.checkbox(&mut self.use_custom_poster, self.lang.tag_custom_poster);
                    if self.use_custom_poster {
                        let label = self
                            .custom_poster_path
                            .as_ref()
                            .map(|p| {
                                p.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string()
                            })
                            .unwrap_or_else(|| "…".into());
                        if ui.small_button(format!("🖼 {}", label)).clicked()
                            && let Some(p) = rfd::FileDialog::new()
                                .add_filter("Image", &["jpg", "jpeg", "png"])
                                .pick_file()
                        {
                            self.custom_poster_path = Some(p);
                        }
                    }
                });
                if ui.button(self.lang.tag_reset_tags).clicked() {
                    self.tag_clicked("reset");
                }
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.tag_edit_val);
                    if ui.button(self.lang.tag_edit_title).clicked() {
                        self.tag_clicked("title");
                    }
                });
            });
        });
    }
}
