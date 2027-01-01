use super::*;
use crate::choices::ArchiveAction;

impl OxytoolsApp {
    pub(crate) fn ui_archive(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os = "android")]
        self.ui_action_button(ui);
        if matches!(
            self.core.archive.action,
            ArchiveAction::Convert | ArchiveAction::Multi
        ) && modules::archive::is_single_file_format(&self.core.selection.format_choisi)
        {
            self.core.selection.format_choisi = "zip".into();
        }
        let protectable = matches!(
            self.core.selection.format_choisi.as_str(),
            "zip" | "7z" | "rar"
        );
        if matches!(
            self.core.archive.action,
            ArchiveAction::Extract
                | ArchiveAction::Convert
                | ArchiveAction::Test
                | ArchiveAction::Modify
        ) || (matches!(
            self.core.archive.action,
            ArchiveAction::Compress | ArchiveAction::Multi
        ) && protectable)
        {
            ui.horizontal(|ui| {
                ui.label(self.core.lang.arc_password);
                ui.add(egui::TextEdit::singleline(&mut self.core.archive.password).password(true));
            });
        }
        match self.core.archive.action {
            ArchiveAction::Compress => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt")
                        .selected_text(&self.core.selection.format_choisi)
                        .show_ui(ui, |ui| {
                            let has_folder =
                                self.core.selection.current_files.iter().any(|p| p.is_dir());
                            let single = modules::archive::SINGLE_FILE_FORMATS
                                .iter()
                                .filter(|_| !has_folder);
                            let names = modules::archive::CONTAINER_FORMATS.iter().chain(single);
                            for f in crate::lang::by_name(names.copied()) {
                                ui.selectable_value(
                                    &mut self.core.selection.format_choisi,
                                    f.into(),
                                    f,
                                );
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !self.core.archive.keep_quality,
                            egui::Slider::new(&mut self.core.archive.niveau, 1..=9)
                                .text(self.core.lang.compression_slider),
                        )
                        .changed()
                    {
                        self.core.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut self.core.archive.keep_quality,
                            self.core.lang.keep_quality,
                        )
                        .changed()
                    {
                        self.core.save_config();
                    }
                });
                if !modules::archive::is_single_file_format(&self.core.selection.format_choisi) {
                    ui.checkbox(&mut self.core.archive.single, self.core.lang.arc_single);
                }
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.arc_volume);
                    ui.add(egui::DragValue::new(&mut self.core.archive.volume).range(0..=100_000));
                });
                if ui
                    .checkbox(
                        &mut self.core.archive.save_format,
                        self.core.lang.save_format,
                    )
                    .changed()
                {
                    self.core.save_config();
                }
            }
            ArchiveAction::Extract => {
                ui.label(self.core.lang.arc_extract_hint);
                self.ui_archive_contents(ui);
            }
            ArchiveAction::Modify => {
                ui.label(self.core.lang.arc_modify_hint);
                self.ui_archive_contents(ui);
                self.ui_archive_additions(ui);
            }
            ArchiveAction::Convert => {
                ui.label(self.core.lang.arc_convert_hint);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt_conv")
                        .selected_text(&self.core.selection.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in crate::lang::by_name(modules::archive::CONTAINER_FORMATS) {
                                ui.selectable_value(
                                    &mut self.core.selection.format_choisi,
                                    f.into(),
                                    f,
                                );
                            }
                        });
                });
            }
            ArchiveAction::Backup => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.arc_source);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.core.archive.backup_source)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked() {
                        self.pick(Target::BackupSource);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.arc_destination);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.core.archive.backup_dest)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked() {
                        self.pick(Target::BackupDest);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.arc_exclusions);
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut self.core.archive.backup_exclusions)
                                .desired_width(250.0),
                        )
                        .lost_focus()
                    {
                        self.core.save_config();
                    }
                });
                ui.small(self.core.lang.arc_exclusions_hint);
                ui.add_space(5.0);
                let can_backup = self.core.workflow.editing.is_none()
                    && !self.core.archive.backup_source.is_empty()
                    && !self.core.archive.backup_dest.is_empty()
                    && !self.core.batch_running()
                    && !self
                        .core
                        .archive
                        .backup_running
                        .load(std::sync::atomic::Ordering::Relaxed);
                if ui
                    .add_enabled(can_backup, egui::Button::new(self.core.lang.arc_run_backup))
                    .clicked()
                {
                    self.core.lancer_backup();
                }
            }
            ArchiveAction::Multi => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.arc_parent);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.core.archive.multi_source)
                            .desired_width(250.0),
                    );
                    if ui.button("📂").clicked() {
                        self.pick(Target::MultiSource);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.format_label);
                    egui::ComboBox::from_id_salt("arfmt_multi")
                        .selected_text(&self.core.selection.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in crate::lang::by_name(modules::archive::CONTAINER_FORMATS) {
                                ui.selectable_value(
                                    &mut self.core.selection.format_choisi,
                                    f.into(),
                                    f,
                                );
                            }
                        });
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !self.core.archive.keep_quality,
                            egui::Slider::new(&mut self.core.archive.niveau, 1..=9)
                                .text(self.core.lang.compression_slider),
                        )
                        .changed()
                    {
                        self.core.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut self.core.archive.keep_quality,
                            self.core.lang.keep_quality,
                        )
                        .changed()
                    {
                        self.core.save_config();
                    }
                });
                ui.small(self.core.lang.arc_multi_hint);
                ui.add_space(5.0);
                let can_multi = self.core.workflow.editing.is_none()
                    && !self.core.archive.multi_source.is_empty();
                if ui
                    .add_enabled(can_multi, egui::Button::new(self.core.lang.arc_multi_run))
                    .clicked()
                {
                    let parent = std::path::Path::new(&self.core.archive.multi_source);
                    match std::fs::read_dir(parent) {
                        Ok(entries) => {
                            self.core.selection.current_files = entries
                                .filter_map(|e| e.ok())
                                .map(|e| e.path())
                                .filter(|p| p.is_dir())
                                .collect();
                            if self.core.selection.current_files.is_empty() {
                                *self
                                    .core
                                    .exec
                                    .status
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner()) =
                                    self.core.lang.arc_no_subfolders.into();
                            } else {
                                crate::log_info(&format!(
                                    "Archive multi: {} subfolders found in {:?}",
                                    self.core.selection.current_files.len(),
                                    parent
                                ));
                                self.core.lancer_batch();
                            }
                        }
                        Err(e) => {
                            *self
                                .core
                                .exec
                                .status
                                .lock()
                                .unwrap_or_else(|e| e.into_inner()) = format!("⚠️ {}", e);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn ui_archive_additions(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if ui.button(self.core.lang.arc_add_files).clicked() {
                self.pick(Target::ArchiveAdd);
            }
            if ui.button(self.core.lang.arc_add_folder).clicked() {
                self.pick(Target::ArchiveAddFolder);
            }
        });
        let mut dropped = None;
        for (index, path) in self.core.archive.additions.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button("✖").clicked() {
                    dropped = Some(index);
                }
                ui.label(format!("➕ {}", path.display()));
            });
        }
        if let Some(index) = dropped {
            self.core.archive.additions.remove(index);
        }
    }

    fn ui_archive_contents(&mut self, ui: &mut egui::Ui) {
        let Some(path) = self.core.selection.current_files.first().cloned() else {
            return;
        };
        if ui.button(self.core.lang.arc_show).clicked() {
            self.core.list_archive(path.clone());
        }
        let mut slot = self
            .core
            .archive
            .listing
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
            if ui.button(self.core.lang.arc_select_all).clicked() {
                entries.iter_mut().for_each(|(_, ticked)| *ticked = true);
            }
            if ui.button(self.core.lang.arc_select_none).clicked() {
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
