use super::*;

impl OxytoolsApp {
    pub(super) fn ui_archive(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(self.lang.action_label);
            egui::ComboBox::from_id_salt("archive_action")
                .selected_text(match self.archive_action.as_str() {
                    "compress" => "Compress",
                    "extract" => "Extract",
                    "convert" => "Convert",
                    "backup" => "Backup",
                    "multi" => "Multi-compress",
                    _ => "Compress",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.archive_action, "compress".into(), "Compress");
                    ui.selectable_value(&mut self.archive_action, "extract".into(), "Extract");
                    ui.selectable_value(&mut self.archive_action, "convert".into(), "Convert");
                    ui.selectable_value(&mut self.archive_action, "backup".into(), "Backup");
                    ui.selectable_value(&mut self.archive_action, "multi".into(), "Multi-compress");
                });
        });
        ui.separator();
        match self.archive_action.as_str() {
            "compress" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in ["7z", "tar", "zip"] {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
                if ui
                    .add(
                        egui::Slider::new(&mut self.archive_niveau, 1..=9)
                            .text(self.lang.compression_slider),
                    )
                    .changed()
                {
                    self.save_config();
                }
                if ui
                    .checkbox(&mut self.save_archive_format, self.lang.save_format)
                    .changed()
                {
                    self.save_config();
                }
            }
            "extract" => {
                ui.label("Drop archive files above, they will be extracted next to the original.");
            }
            "convert" => {
                ui.label("Drop archive files above to convert to another format.");
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt_conv")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in ["7z", "tar", "zip"] {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
            }
            "backup" => {
                ui.horizontal(|ui| {
                    ui.label("Source:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.archive_backup_source)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                    {
                        self.archive_backup_source = path.to_string_lossy().to_string();
                        self.save_config();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Destination:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.archive_backup_dest)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                    {
                        self.archive_backup_dest = path.to_string_lossy().to_string();
                        self.save_config();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Exclusions:");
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
                ui.small(
                    "Comma-separated folder names to exclude (e.g. .git, target, node_modules)",
                );
                ui.add_space(5.0);
                let can_backup =
                    !self.archive_backup_source.is_empty() && !self.archive_backup_dest.is_empty();
                if ui
                    .add_enabled(can_backup, egui::Button::new("▶ Run Backup"))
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
                                format!("✅ Backup: {}", path);
                        }
                        Err(e) => {
                            *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                                format!("⚠️ Backup: {}", e);
                        }
                    }
                }
            }
            "multi" => {
                ui.horizontal(|ui| {
                    ui.label("Parent folder:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.archive_multi_source)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked()
                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                    {
                        self.archive_multi_source = path.to_string_lossy().to_string();
                        self.save_config();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt_multi")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in ["7z", "tar", "zip"] {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
                if ui
                    .add(
                        egui::Slider::new(&mut self.archive_niveau, 1..=9)
                            .text(self.lang.compression_slider),
                    )
                    .changed()
                {
                    self.save_config();
                }
                ui.small("Each direct subfolder will be compressed as an individual archive.");
                ui.add_space(5.0);
                let can_multi = !self.archive_multi_source.is_empty();
                if ui
                    .add_enabled(can_multi, egui::Button::new("▶ Compress All Subfolders"))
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
                                    "No subfolders found.".into();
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
}
