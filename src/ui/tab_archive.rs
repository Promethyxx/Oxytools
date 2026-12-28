use super::*;
use std::sync::Arc;

impl OxytoolsApp {
    pub(super) fn ui_archive(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(self.lang.action_label);
            #[cfg_attr(not(feature = "screenshots"), allow(unused_variables))]
            let action = egui::ComboBox::from_id_salt("archive_action")
                .selected_text(super::tab_workflow::action_label(
                    self.lang,
                    ModuleType::Archive,
                    &self.archive_action,
                ))
                .show_ui(ui, |ui| {
                    for (id, label) in [
                        ("compress", self.lang.act_compress),
                        ("extract", self.lang.act_extract),
                        ("test", self.lang.act_test),
                        ("modify", self.lang.act_modify),
                        ("convert", self.lang.doc_convert),
                        ("backup", self.lang.act_backup),
                        ("multi", self.lang.act_multi),
                    ] {
                        ui.selectable_value(&mut self.archive_action, id.into(), label);
                    }
                });
            #[cfg(feature = "screenshots")]
            self.open_shot_combo(ui.ctx(), &action.response);
        });
        ui.separator();
        if matches!(self.archive_action.as_str(), "convert" | "multi")
            && modules::archive::is_single_file_format(&self.format_choisi)
        {
            self.format_choisi = "zip".into();
        }
        let protectable = matches!(self.format_choisi.as_str(), "zip" | "7z");
        if matches!(
            self.archive_action.as_str(),
            "extract" | "convert" | "test" | "modify"
        ) || (matches!(self.archive_action.as_str(), "compress" | "multi") && protectable)
        {
            ui.horizontal(|ui| {
                ui.label(self.lang.arc_password);
                ui.add(egui::TextEdit::singleline(&mut self.archive_password).password(true));
            });
        }
        match self.archive_action.as_str() {
            "compress" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            let has_folder = self.current_files.iter().any(|p| p.is_dir());
                            let single = modules::archive::SINGLE_FILE_FORMATS
                                .iter()
                                .filter(|_| !has_folder);
                            for &f in modules::archive::CONTAINER_FORMATS.iter().chain(single) {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.keep_quality_archive,
                            egui::Slider::new(&mut self.archive_niveau, 1..=9)
                                .text(self.lang.compression_slider),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                    if ui
                        .checkbox(&mut self.keep_quality_archive, self.lang.keep_quality)
                        .changed()
                    {
                        self.save_config();
                    }
                });
                if !modules::archive::is_single_file_format(&self.format_choisi) {
                    ui.checkbox(&mut self.archive_single, self.lang.arc_single);
                }
                ui.horizontal(|ui| {
                    ui.label(self.lang.arc_volume);
                    ui.add(egui::DragValue::new(&mut self.archive_volume).range(0..=100_000));
                });
                if ui
                    .checkbox(&mut self.save_archive_format, self.lang.save_format)
                    .changed()
                {
                    self.save_config();
                }
            }
            "extract" => {
                ui.label(self.lang.arc_extract_hint);
                self.ui_archive_contents(ui, ctx);
            }
            "modify" => {
                ui.label(self.lang.arc_modify_hint);
                self.ui_archive_contents(ui, ctx);
                self.ui_archive_additions(ui);
            }
            "convert" => {
                ui.label(self.lang.arc_convert_hint);
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt_conv")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in modules::archive::CONTAINER_FORMATS {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
            }
            "backup" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.arc_source);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.archive_backup_source)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked() {
                        self.pick(Target::BackupSource);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.arc_destination);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.archive_backup_dest)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked() {
                        self.pick(Target::BackupDest);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.arc_exclusions);
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.archive_backup_exclusions)
                                .desired_width(250.0),
                        )
                        .lost_focus()
                    {
                        self.save_config();
                    }
                });
                ui.small(self.lang.arc_exclusions_hint);
                ui.add_space(5.0);
                let can_backup = self.workflow.editing.is_none()
                    && !self.archive_backup_source.is_empty()
                    && !self.archive_backup_dest.is_empty();
                if ui
                    .add_enabled(can_backup, egui::Button::new(self.lang.arc_run_backup))
                    .clicked()
                {
                    let exclusions: Vec<&str> = self
                        .archive_backup_exclusions
                        .split(',')
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let source = std::path::Path::new(&self.archive_backup_source);
                    let dest = std::path::Path::new(&self.archive_backup_dest);
                    match modules::archive::backup_zip(source, dest, &exclusions) {
                        Ok(path) => {
                            *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                                self.lang.arc_backup_ok.replace("{}", &path.to_string());
                        }
                        Err(e) => {
                            *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                                self.lang.arc_backup_error.replace("{}", &e.to_string());
                        }
                    }
                }
            }
            "multi" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.arc_parent);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.archive_multi_source)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked() {
                        self.pick(Target::MultiSource);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt_multi")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in modules::archive::CONTAINER_FORMATS {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.keep_quality_archive,
                            egui::Slider::new(&mut self.archive_niveau, 1..=9)
                                .text(self.lang.compression_slider),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                    if ui
                        .checkbox(&mut self.keep_quality_archive, self.lang.keep_quality)
                        .changed()
                    {
                        self.save_config();
                    }
                });
                ui.small(self.lang.arc_multi_hint);
                ui.add_space(5.0);
                let can_multi =
                    self.workflow.editing.is_none() && !self.archive_multi_source.is_empty();
                if ui
                    .add_enabled(can_multi, egui::Button::new(self.lang.arc_multi_run))
                    .clicked()
                {
                    let parent = std::path::Path::new(&self.archive_multi_source);
                    match std::fs::read_dir(parent) {
                        Ok(entries) => {
                            self.current_files = entries
                                .filter_map(|e| e.ok())
                                .map(|e| e.path())
                                .filter(|p| p.is_dir())
                                .collect();
                            if self.current_files.is_empty() {
                                *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                                    self.lang.arc_no_subfolders.into();
                            } else {
                                crate::log_info(&format!(
                                    "Archive multi: {} subfolders found in {:?}",
                                    self.current_files.len(),
                                    parent
                                ));
                                self.lancer_batch(ctx.clone());
                            }
                        }
                        Err(e) => {
                            *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                                format!("⚠️ {}", e);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn ui_archive_additions(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(self.lang.arc_add_files).clicked() {
                self.pick(Target::ArchiveAdd);
            }
            if ui.button(self.lang.arc_add_folder).clicked() {
                self.pick(Target::ArchiveAddFolder);
            }
        });
        let mut dropped = None;
        for (index, path) in self.archive_additions.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button("✖").clicked() {
                    dropped = Some(index);
                }
                ui.label(format!("➕ {}", path.display()));
            });
        }
        if let Some(index) = dropped {
            self.archive_additions.remove(index);
        }
    }

    fn ui_archive_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(path) = self.current_files.first().cloned() else {
            return;
        };
        if ui.button(self.lang.arc_show).clicked() {
            let slot = Arc::clone(&self.archive_listing);
            let password = self.archive_password.clone();
            let ctx = ctx.clone();
            let path = path.clone();
            std::thread::spawn(move || {
                let entries = modules::archive::lister(&path, Some(&password))
                    .map(|entries| entries.into_iter().map(|e| (e, true)).collect());
                *slot.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some(crate::app_state::ArchiveListing { path, entries });
                ctx.request_repaint();
            });
        }
        let mut slot = self
            .archive_listing
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Some(listing) = slot.as_mut().filter(|l| l.path == path) else {
            return;
        };
        let entries = match &mut listing.entries {
            Ok(entries) => entries,
            Err(e) => {
                ui.label(format!("⚠️ {e}"));
                return;
            }
        };
        ui.horizontal(|ui| {
            if ui.button(self.lang.arc_select_all).clicked() {
                entries.iter_mut().for_each(|(_, ticked)| *ticked = true);
            }
            if ui.button(self.lang.arc_select_none).clicked() {
                entries.iter_mut().for_each(|(_, ticked)| *ticked = false);
            }
        });
        let row = ui.spacing().interact_size.y;
        egui::ScrollArea::vertical()
            .id_salt("archive_contents")
            .max_height(220.0)
            .show_rows(ui, row, entries.len(), |ui, rows| {
                for (entry, ticked) in entries.iter_mut().skip(rows.start).take(rows.len()) {
                    ui.horizontal(|ui| {
                        ui.checkbox(ticked, &entry.name);
                        if entry.size > 0 {
                            ui.weak(format!("{:.1} KB", entry.size as f64 / 1024.0));
                        }
                    });
                }
            });
    }
}
