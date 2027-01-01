use super::*;
use crate::choices::TagAction;

impl OxytoolsApp {
    pub(crate) fn ui_tag(&mut self, ui: &mut egui::Ui) {
        let has_files = !self.core.selection.current_files.is_empty();
        ui.vertical(|ui| {
            ui.add_enabled_ui(has_files || self.core.workflow.editing.is_some(), |ui| {
                if self.shows("nfo") {
                    if ui.button(self.core.lang.tag_mark_watched).clicked() {
                        self.core.tag_clicked(TagAction::Watched);
                    }
                    if ui.button(self.core.lang.tag_inject_nfo).clicked() {
                        self.core.tag_clicked(TagAction::Nfo);
                    }
                    if ui.button(self.core.lang.tag_add_poster).clicked() {
                        self.core.tag_clicked(TagAction::Poster);
                    }
                    // ── Inject NFO + Poster with custom checkboxes ───
                    ui.horizontal(|ui| {
                        if ui
                            .button(self.core.lang.tag_inject_nfo_and_poster)
                            .clicked()
                        {
                            self.core.tag_clicked(TagAction::NfoPoster);
                        }
                        // Custom NFO checkbox
                        ui.checkbox(
                            &mut self.core.full.tag.use_custom_nfo,
                            self.core.lang.tag_custom_nfo,
                        );
                        if self.core.full.tag.use_custom_nfo {
                            let label = self
                                .core
                                .full
                                .tag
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
                                self.core.full.tag.custom_nfo_path = Some(p);
                            }
                        }
                        // Custom poster checkbox
                        ui.checkbox(
                            &mut self.core.full.tag.use_custom_poster,
                            self.core.lang.tag_custom_poster,
                        );
                        if self.core.full.tag.use_custom_poster {
                            let label = self
                                .core
                                .full
                                .tag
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
                                self.core.full.tag.custom_poster_path = Some(p);
                            }
                        }
                    });
                    if ui.button(self.core.lang.tag_reset_tags).clicked() {
                        self.core.tag_clicked(TagAction::Reset);
                    }
                }
                if self.shows("title") {
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut self.core.full.tag.edit_val);
                        if ui.button(self.core.lang.tag_edit_title).clicked() {
                            self.core.tag_clicked(TagAction::Title);
                        }
                    });
                }
                #[cfg(target_os = "android")]
                ui.separator();
                self.ui_tag_fields(ui);
                self.ui_tag_tracks(ui);
                self.ui_tag_chapters(ui);
                #[cfg(target_os = "android")]
                self.ui_tag_undo(ui);
            });
        });
    }

    fn ui_tag_fields(&mut self, ui: &mut egui::Ui) {
        self.section(ui, "fields", self.core.lang.tag_fields, |app, ui| {
            ui.label(app.core.lang.tag_fields_hint);
            ui.horizontal(|ui| {
                if ui.button(app.core.lang.tag_load).clicked()
                    && let Some(path) = app.core.selection.current_files.first()
                {
                    match modules::mkv::read_tags(path) {
                        Ok(tags) => app.core.full.tag.fields = tags.into_iter().collect(),
                        Err(e) => app.tag_error(&e),
                    }
                }
                if ui.button(app.core.lang.tag_add_field).clicked() {
                    app.core
                        .full
                        .tag
                        .fields
                        .push((String::new(), String::new()));
                }
            });
            let mut removed = None;
            for (i, (name, value)) in app.core.full.tag.fields.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(name).desired_width(140.0));
                    ui.add(egui::TextEdit::singleline(value).desired_width(260.0));
                    if ui.small_button("✖").clicked() {
                        removed = Some(i);
                    }
                });
            }
            if let Some(i) = removed {
                app.core.full.tag.fields.remove(i);
            }
            #[cfg(target_os = "android")]
            app.ui_tag_apply(ui, TagAction::Fields);
        });
    }

    fn ui_tag_tracks(&mut self, ui: &mut egui::Ui) {
        self.section(ui, "tracks", self.core.lang.tag_tracks, |app, ui| {
            ui.horizontal(|ui| {
                for (kind, label) in [
                    ("v", app.core.lang.tab_video),
                    ("a", app.core.lang.tab_audio),
                    ("s", app.core.lang.tag_subtitle),
                ] {
                    ui.selectable_value(&mut app.core.full.tag.track_kind, kind.into(), label);
                }
                ui.label(app.core.lang.tag_track_number);
                ui.add(egui::DragValue::new(&mut app.core.full.tag.track_number).range(1..=99));
            });
            let choices = [
                (None, app.core.lang.tag_keep),
                (Some(true), app.core.lang.tag_yes),
                (Some(false), app.core.lang.tag_no),
            ];
            for (label, value) in [
                (
                    app.core.lang.tag_default,
                    &mut app.core.full.tag.track_default,
                ),
                (
                    app.core.lang.tag_forced,
                    &mut app.core.full.tag.track_forced,
                ),
            ] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    for (choice, text) in choices {
                        ui.selectable_value(value, choice, text);
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label(app.core.lang.tag_language);
                ui.add(
                    egui::TextEdit::singleline(&mut app.core.full.tag.track_lang)
                        .desired_width(60.0),
                );
                ui.label(app.core.lang.tag_track_name);
                ui.text_edit_singleline(&mut app.core.full.tag.track_name);
            });
            #[cfg(target_os = "android")]
            app.ui_tag_apply(ui, TagAction::Track);
        });
    }

    fn ui_tag_chapters(&mut self, ui: &mut egui::Ui) {
        self.section(ui, "chapters", self.core.lang.tag_chapters, |app, ui| {
            ui.horizontal(|ui| {
                ui.label(app.core.lang.tag_chapter_minutes);
                ui.add(egui::DragValue::new(&mut app.core.full.tag.chapter_minutes).range(1..=120));
                if ui.button(app.core.lang.tag_generate).clicked() {
                    app.core.tag_clicked(TagAction::ChaptersAuto);
                }
            });
            ui.horizontal(|ui| {
                if ui.button(app.core.lang.tag_load).clicked()
                    && let Some(path) = app.core.selection.current_files.first()
                {
                    match modules::mkv::read_chapters(path) {
                        Ok(text) => app.core.full.tag.chapters = text,
                        Err(e) => app.tag_error(&e),
                    }
                }
                if ui.button(app.core.lang.tag_import).clicked()
                    && let Some(path) = rfd::FileDialog::new()
                        .add_filter("Chapters", &["txt", "xml"])
                        .pick_file()
                {
                    match std::fs::read_to_string(path) {
                        Ok(text) => app.core.full.tag.chapters = text,
                        Err(e) => app.tag_error(&e.to_string()),
                    }
                }
                if app.core.workflow.editing.is_none()
                    && ui.button(app.core.lang.tag_export).clicked()
                {
                    app.core.tag_clicked(TagAction::ChaptersExport);
                }
                if ui.button(app.core.lang.tag_remove_chapters).clicked() {
                    app.core.tag_clicked(TagAction::ChaptersRemove);
                }
            });
            ui.add(
                egui::TextEdit::multiline(&mut app.core.full.tag.chapters)
                    .desired_rows(6)
                    .code_editor(),
            );
            #[cfg(target_os = "android")]
            app.ui_tag_apply(ui, TagAction::Chapters);
        });
    }

    /// Applies the values typed in the section of `action`.
    pub(crate) fn ui_tag_apply(&mut self, ui: &mut egui::Ui, action: TagAction) {
        let ready = action != TagAction::Chapters || !self.core.full.tag.chapters.trim().is_empty();
        if ui
            .add_enabled(ready, egui::Button::new(self.core.lang.tag_apply))
            .clicked()
        {
            self.core.tag_clicked(action);
        }
    }

    pub(crate) fn ui_tag_undo(&mut self, ui: &mut egui::Ui) {
        if self.core.workflow.editing.is_none() && ui.button(self.core.lang.tag_undo).clicked() {
            self.core.tag_clicked(TagAction::Undo);
        }
    }

    fn tag_error(&self, error: &str) {
        crate::log_error(&format!("tag: {error}"));
        *self
            .core
            .exec
            .status
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = format!("⚠️ {error}");
    }
}
