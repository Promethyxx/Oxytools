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
                ui.separator();
                self.ui_tag_fields(ui);
                self.ui_tag_tracks(ui);
                self.ui_tag_chapters(ui);
                if self.workflow.editing.is_none() && ui.button(self.lang.tag_undo).clicked() {
                    self.tag_clicked("undo");
                }
            });
        });
    }

    fn ui_tag_fields(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(self.lang.tag_fields, |ui| {
            ui.label(self.lang.tag_fields_hint);
            ui.horizontal(|ui| {
                if ui.button(self.lang.tag_load).clicked()
                    && let Some(path) = self.current_files.first()
                {
                    match modules::mkv::read_tags(path) {
                        Ok(tags) => self.tag_fields = tags.into_iter().collect(),
                        Err(e) => self.tag_error(&e),
                    }
                }
                if ui.button(self.lang.tag_add_field).clicked() {
                    self.tag_fields.push((String::new(), String::new()));
                }
            });
            let mut removed = None;
            for (i, (name, value)) in self.tag_fields.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(name).desired_width(140.0));
                    ui.add(egui::TextEdit::singleline(value).desired_width(260.0));
                    if ui.small_button("✖").clicked() {
                        removed = Some(i);
                    }
                });
            }
            if let Some(i) = removed {
                self.tag_fields.remove(i);
            }
            if ui.button(self.lang.tag_apply).clicked() {
                self.tag_clicked("fields");
            }
        });
    }

    fn ui_tag_tracks(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(self.lang.tag_tracks, |ui| {
            ui.horizontal(|ui| {
                for (kind, label) in [
                    ("v", self.lang.tab_video),
                    ("a", self.lang.tab_audio),
                    ("s", self.lang.tag_subtitle),
                ] {
                    ui.selectable_value(&mut self.tag_track_kind, kind.into(), label);
                }
                ui.label(self.lang.tag_track_number);
                ui.add(egui::DragValue::new(&mut self.tag_track_number).range(1..=99));
            });
            let choices = [
                (None, self.lang.tag_keep),
                (Some(true), self.lang.tag_yes),
                (Some(false), self.lang.tag_no),
            ];
            for (label, value) in [
                (self.lang.tag_default, &mut self.tag_track_default),
                (self.lang.tag_forced, &mut self.tag_track_forced),
            ] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    for (choice, text) in choices {
                        ui.selectable_value(value, choice, text);
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label(self.lang.tag_language);
                ui.add(egui::TextEdit::singleline(&mut self.tag_track_lang).desired_width(60.0));
                ui.label(self.lang.tag_track_name);
                ui.text_edit_singleline(&mut self.tag_track_name);
            });
            if ui.button(self.lang.tag_apply).clicked() {
                self.tag_clicked("track");
            }
        });
    }

    fn ui_tag_chapters(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(self.lang.tag_chapters, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.lang.tag_chapter_minutes);
                ui.add(egui::DragValue::new(&mut self.tag_chapter_minutes).range(1..=120));
                if ui.button(self.lang.tag_generate).clicked() {
                    self.tag_clicked("chapters_auto");
                }
            });
            ui.horizontal(|ui| {
                if ui.button(self.lang.tag_load).clicked()
                    && let Some(path) = self.current_files.first()
                {
                    match modules::mkv::read_chapters(path) {
                        Ok(text) => self.tag_chapters = text,
                        Err(e) => self.tag_error(&e),
                    }
                }
                if ui.button(self.lang.tag_import).clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Chapters", &["txt", "xml"])
                        .pick_file()
                {
                    match std::fs::read_to_string(path) {
                        Ok(text) => self.tag_chapters = text,
                        Err(e) => self.tag_error(&e.to_string()),
                    }
                }
                if self.workflow.editing.is_none() && ui.button(self.lang.tag_export).clicked() {
                    self.tag_clicked("chapters_export");
                }
                if ui.button(self.lang.tag_remove_chapters).clicked() {
                    self.tag_clicked("chapters_remove");
                }
            });
            ui.add(
                egui::TextEdit::multiline(&mut self.tag_chapters)
                    .desired_rows(6)
                    .code_editor(),
            );
            if ui
                .add_enabled(
                    !self.tag_chapters.trim().is_empty(),
                    egui::Button::new(self.lang.tag_apply),
                )
                .clicked()
            {
                self.tag_clicked("chapters");
            }
        });
    }

    fn tag_error(&self, error: &str) {
        crate::log_error(&format!("tag: {error}"));
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = format!("⚠️ {error}");
    }
}
