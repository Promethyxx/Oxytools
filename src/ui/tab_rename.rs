use super::*;

impl OxytoolsApp {
    pub(super) fn ui_rename(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            self.rename_previews = modules::rename::preview(&self.current_files, &self.rename_cfg);
            ui.heading(self.lang.tab_rename);
            ui.separator();
            // ── Find & Replace ──────────────────────────────────
            ui.collapsing(self.lang.rename_find_replace, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.rename_cfg.multi_replace,
                        false,
                        self.lang.rename_simple,
                    );
                    ui.selectable_value(
                        &mut self.rename_cfg.multi_replace,
                        true,
                        self.lang.rename_multiple,
                    );
                });
                if !self.rename_cfg.multi_replace {
                    // ── Simple mode ──
                    ui.checkbox(
                        &mut self.rename_cfg.replace_enabled,
                        self.lang.rename_enable,
                    );
                    ui.horizontal(|ui| {
                        ui.label(self.lang.rename_find);
                        ui.text_edit_singleline(&mut self.rename_cfg.find);
                    });
                    ui.horizontal(|ui| {
                        ui.label(self.lang.rename_replace_with);
                        ui.text_edit_singleline(&mut self.rename_cfg.replace_with);
                    });
                } else {
                    // ── Multiple mode ──
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut self.rename_cfg.multi_replace_enabled,
                            self.lang.rename_enable,
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(self.lang.rename_find);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.rename_multi_find)
                                .desired_width(150.0),
                        );
                        ui.label(self.lang.rename_replace_with);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.rename_multi_replace)
                                .desired_width(150.0),
                        );
                        if ui
                            .button("➕")
                            .on_hover_text(self.lang.rename_add_rule)
                            .clicked()
                            && !self.rename_multi_find.is_empty()
                        {
                            self.rename_cfg.replace_list.add(
                                self.rename_multi_find.clone(),
                                self.rename_multi_replace.clone(),
                            );
                            self.rename_multi_find.clear();
                            self.rename_multi_replace.clear();
                        }
                    });
                    // Import / Export (always visible at the top)
                    ui.horizontal(|ui| {
                        // ── Active profile ──────────────────────────────
                        if let Some(ref p) = self.rename_last_list_path {
                            ui.small(format!(
                                "📌 {}",
                                p.file_name().unwrap_or_default().to_string_lossy()
                            ));
                            if ui
                                .small_button("✖")
                                .on_hover_text(self.lang.rename_forget_profile)
                                .clicked()
                            {
                                self.rename_last_list_path = None;
                                self.save_config();
                            }
                            ui.separator();
                        }
                        if ui.button(self.lang.rename_save).clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("TSV", &["tsv"])
                                .set_file_name("replace_rules.tsv")
                                .save_file()
                            && let Err(e) = self.rename_cfg.replace_list.save(&path)
                        {
                            log_error(&format!("Save replace list: {}", e));
                        }
                        if ui.button(self.lang.rename_load).clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("TSV", &["tsv"])
                                .pick_file()
                        {
                            match modules::rename::ReplaceList::load(&path) {
                                Ok(list) => {
                                    self.rename_cfg.replace_list = list;
                                    self.rename_last_list_path = Some(path);
                                    self.save_config();
                                }
                                Err(e) => log_error(&format!("Load replace list: {}", e)),
                            }
                        }
                        if ui.button("📂 Ant Renamer").clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("XML", &["xml"])
                                .pick_file()
                        {
                            match modules::rename::ReplaceList::list_ant_renamer_sets(&path) {
                                Ok(sets) if sets.is_empty() => {
                                    // No named sets, load CurrentList
                                    match modules::rename::ReplaceList::load_ant_renamer_xml(
                                        &path, None,
                                    ) {
                                        Ok(list) => self.rename_cfg.replace_list = list,
                                        Err(e) => log_error(&format!("Import Ant Renamer: {}", e)),
                                    }
                                }
                                Ok(sets) if sets.len() == 1 => {
                                    // Single set, load it directly
                                    match modules::rename::ReplaceList::load_ant_renamer_xml(
                                        &path,
                                        Some(&sets[0]),
                                    ) {
                                        Ok(list) => self.rename_cfg.replace_list = list,
                                        Err(e) => log_error(&format!("Import Ant Renamer: {}", e)),
                                    }
                                }
                                Ok(sets) => {
                                    // Several sets → show the selector
                                    self.rename_ant_sets = sets;
                                    self.rename_ant_path = Some(path);
                                }
                                Err(e) => log_error(&format!("Import Ant Renamer: {}", e)),
                            }
                        }
                        if ui
                            .button("🗑")
                            .on_hover_text(self.lang.rename_clear_rules)
                            .clicked()
                        {
                            self.rename_cfg.replace_list.rules.clear();
                            self.rename_last_list_path = None;
                            self.save_config();
                        }
                    });
                    // Ant Renamer Set selector (shown when several sets are available)
                    if !self.rename_ant_sets.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label(self.lang.rename_set);
                            for set_name in self.rename_ant_sets.clone() {
                                if ui.button(&set_name).clicked() {
                                    if let Some(ref path) = self.rename_ant_path {
                                        match modules::rename::ReplaceList::load_ant_renamer_xml(
                                            path,
                                            Some(&set_name),
                                        ) {
                                            Ok(list) => self.rename_cfg.replace_list = list,
                                            Err(e) => log_error(&format!(
                                                "Import Ant Renamer set '{}': {}",
                                                set_name, e
                                            )),
                                        }
                                    }
                                    self.rename_ant_sets.clear();
                                    self.rename_ant_path = None;
                                }
                            }
                            // Also offer CurrentList
                            if ui.button("CurrentList").clicked() {
                                if let Some(ref path) = self.rename_ant_path {
                                    match modules::rename::ReplaceList::load_ant_renamer_xml(
                                        path, None,
                                    ) {
                                        Ok(list) => self.rename_cfg.replace_list = list,
                                        Err(e) => log_error(&format!(
                                            "Import Ant Renamer CurrentList: {}",
                                            e
                                        )),
                                    }
                                }
                                self.rename_ant_sets.clear();
                                self.rename_ant_path = None;
                            }
                            if ui.button("✖").clicked() {
                                self.rename_ant_sets.clear();
                                self.rename_ant_path = None;
                            }
                        });
                    }
                    // Rules table (scrollable)
                    let mut to_remove: Option<usize> = None;
                    let mut to_move_up: Option<usize> = None;
                    let mut to_move_down: Option<usize> = None;
                    if !self.rename_cfg.replace_list.rules.is_empty() {
                        egui::ScrollArea::vertical()
                            .max_height(200.0)
                            .id_salt("multi_replace_scroll")
                            .show(ui, |ui| {
                                egui::Grid::new("multi_replace_grid").striped(true).show(
                                    ui,
                                    |ui| {
                                        ui.label(""); // checkbox col
                                        ui.strong(self.lang.rename_find);
                                        ui.strong(self.lang.rename_replace_with);
                                        ui.label(""); // actions
                                        ui.end_row();
                                        for (i, rule) in self
                                            .rename_cfg
                                            .replace_list
                                            .rules
                                            .iter_mut()
                                            .enumerate()
                                        {
                                            ui.checkbox(&mut rule.enabled, "");
                                            ui.add(
                                                egui::TextEdit::singleline(&mut rule.find)
                                                    .desired_width(140.0),
                                            );
                                            ui.add(
                                                egui::TextEdit::singleline(&mut rule.replace)
                                                    .desired_width(140.0),
                                            );
                                            ui.horizontal(|ui| {
                                                if ui.small_button("▲").clicked() {
                                                    to_move_up = Some(i);
                                                }
                                                if ui.small_button("▼").clicked() {
                                                    to_move_down = Some(i);
                                                }
                                                if ui.small_button("🗑").clicked() {
                                                    to_remove = Some(i);
                                                }
                                            });
                                            ui.end_row();
                                        }
                                    },
                                );
                            });
                    }
                    if let Some(i) = to_move_up {
                        self.rename_cfg.replace_list.move_up(i);
                    }
                    if let Some(i) = to_move_down {
                        self.rename_cfg.replace_list.move_down(i);
                    }
                    if let Some(i) = to_remove {
                        self.rename_cfg.replace_list.remove(i);
                    }
                }
            });
            // ── Insertion ───────────────────────────────────────
            ui.collapsing(self.lang.rename_insert, |ui| {
                ui.checkbox(&mut self.rename_cfg.insert_enabled, self.lang.rename_enable);
                ui.horizontal(|ui| {
                    ui.label(self.lang.rename_text);
                    ui.text_edit_singleline(&mut self.rename_cfg.insert_text);
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.rename_at_pos);
                    ui.add(egui::DragValue::new(&mut self.rename_cfg.insert_pos).range(0..=999));
                    ui.selectable_value(
                        &mut self.rename_cfg.insert_from_end,
                        false,
                        self.lang.rename_from_start,
                    );
                    ui.selectable_value(
                        &mut self.rename_cfg.insert_from_end,
                        true,
                        self.lang.rename_from_end,
                    );
                });
            });
            // ── Range deletion ──────────────────────────────────
            ui.collapsing(self.lang.rename_delete_range, |ui| {
                ui.checkbox(&mut self.rename_cfg.delete_enabled, self.lang.rename_enable);
                ui.horizontal(|ui| {
                    ui.label(self.lang.rename_from);
                    ui.add(egui::DragValue::new(&mut self.rename_cfg.delete_from).range(0..=999));
                    ui.label(self.lang.rename_count);
                    ui.add(egui::DragValue::new(&mut self.rename_cfg.delete_count).range(0..=999));
                    ui.selectable_value(
                        &mut self.rename_cfg.delete_from_end,
                        false,
                        self.lang.rename_from_start,
                    );
                    ui.selectable_value(
                        &mut self.rename_cfg.delete_from_end,
                        true,
                        self.lang.rename_from_end,
                    );
                });
            });
            // ── Numbering ───────────────────────────────────────
            ui.collapsing(self.lang.rename_numbering, |ui| {
                ui.checkbox(&mut self.rename_cfg.num_enabled, self.lang.rename_enable);
                if self.rename_cfg.num_enabled {
                    ui.horizontal(|ui| {
                        ui.label(self.lang.rename_start);
                        ui.add(
                            egui::DragValue::new(&mut self.rename_cfg.num_start).range(0..=99999),
                        );
                        ui.label(self.lang.rename_step);
                        ui.add(egui::DragValue::new(&mut self.rename_cfg.num_step).range(1..=100));
                        ui.label(self.lang.rename_padding);
                        ui.add(
                            egui::DragValue::new(&mut self.rename_cfg.num_padding).range(0..=10),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(self.lang.rename_separator);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.rename_cfg.num_sep)
                                .desired_width(40.0),
                        );
                        ui.label(self.lang.rename_position);
                        egui::ComboBox::from_id_salt("num_pos")
                            .selected_text(match self.rename_cfg.num_pos {
                                modules::rename::NumPos::Prefix => self.lang.rename_prefix,
                                modules::rename::NumPos::Suffix => self.lang.rename_suffix,
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.rename_cfg.num_pos,
                                    modules::rename::NumPos::Prefix,
                                    self.lang.rename_prefix,
                                );
                                ui.selectable_value(
                                    &mut self.rename_cfg.num_pos,
                                    modules::rename::NumPos::Suffix,
                                    self.lang.rename_suffix,
                                );
                            });
                    });
                }
            });
            // ── Case ────────────────────────────────────────────
            ui.collapsing(self.lang.rename_case, |ui| {
                ui.checkbox(&mut self.rename_cfg.case_enabled, self.lang.rename_enable);
                ui.horizontal(|ui| {
                    for mode in [
                        modules::rename::CaseMode::Unchanged,
                        modules::rename::CaseMode::Lower,
                        modules::rename::CaseMode::Upper,
                        modules::rename::CaseMode::Title,
                        modules::rename::CaseMode::Sentence,
                    ] as [modules::rename::CaseMode; 5]
                    {
                        let label = mode.label();
                        ui.selectable_value(&mut self.rename_cfg.case_mode, mode, label);
                    }
                });
            });
            // ── Cleanup ─────────────────────────────────────────
            ui.collapsing(self.lang.rename_clean, |ui| {
                ui.checkbox(
                    &mut self.rename_cfg.strip_trailing_spaces,
                    self.lang.rename_trim_spaces,
                );
                ui.checkbox(
                    &mut self.rename_cfg.strip_double_spaces,
                    self.lang.rename_double_spaces,
                );
                ui.checkbox(
                    &mut self.rename_cfg.strip_leading_dots,
                    self.lang.rename_leading_dots,
                );
                ui.horizontal(|ui| {
                    ui.label(self.lang.rename_strip_chars);
                    ui.text_edit_singleline(&mut self.rename_cfg.strip_chars);
                });
            });
            // ── Extension ───────────────────────────────────────
            ui.collapsing(self.lang.rename_extension, |ui| {
                ui.checkbox(&mut self.rename_cfg.ext_enabled, self.lang.rename_enable);
                ui.horizontal(|ui| {
                    for mode in [
                        modules::rename::ExtMode::Unchanged,
                        modules::rename::ExtMode::Lower,
                        modules::rename::ExtMode::Upper,
                        modules::rename::ExtMode::Replace,
                        modules::rename::ExtMode::Remove,
                    ] as [modules::rename::ExtMode; 5]
                    {
                        let label = mode.label();
                        ui.selectable_value(&mut self.rename_cfg.ext_mode, mode, label);
                    }
                });
                if self.rename_cfg.ext_mode == modules::rename::ExtMode::Replace {
                    ui.horizontal(|ui| {
                        ui.label(self.lang.rename_new_ext);
                        ui.text_edit_singleline(&mut self.rename_cfg.ext_new);
                    });
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                let has_files = !self.current_files.is_empty();
                if ui
                    .add_enabled(has_files, egui::Button::new(self.lang.rename_apply))
                    .clicked()
                {
                    self.rename_results = modules::rename::apply_renames(&self.rename_previews);
                    let mut applied: Vec<modules::rename::RenameResult> = Vec::new();
                    for r in &self.rename_results {
                        if r.success {
                            if let Some(pos) =
                                self.current_files.iter().position(|f| *f == r.original)
                            {
                                let parent =
                                    r.original.parent().unwrap_or(std::path::Path::new(""));
                                self.current_files[pos] = parent.join(&r.new_name);
                            }
                            applied.push(modules::rename::RenameResult {
                                original: r.original.clone(),
                                new_name: r.new_name.clone(),
                                success: true,
                                error: None,
                            });
                        }
                    }
                    if !applied.is_empty() {
                        self.rename_undo_stack.push(applied);
                    }
                }
                if ui
                    .add_enabled(has_files, egui::Button::new(self.lang.clear_all))
                    .clicked()
                {
                    self.current_files.clear();
                }
                if ui.button(self.lang.rename_reset).clicked() {
                    self.rename_cfg = modules::rename::RenameConfig::default();
                }
                if let Some(count) = self.rename_undo_stack.last().map(|last| last.len())
                    && ui
                        .button(self.lang.rename_undo.replace("{}", &count.to_string()))
                        .clicked()
                    && let Some(batch) = self.rename_undo_stack.pop()
                {
                    let undo_results = modules::rename::undo_renames(&batch);
                    for r in &undo_results {
                        if r.success {
                            let parent = r.original.parent().unwrap_or(std::path::Path::new(""));
                            let restored = parent.join(&r.new_name);
                            if let Some(pos) =
                                self.current_files.iter().position(|f| *f == r.original)
                            {
                                self.current_files[pos] = restored;
                            }
                        }
                    }
                    self.rename_results = undo_results;
                }
            });
            ui.separator();
            // ── Preview ─────────────────────────────────────────
            if self.current_files.is_empty() {
                ui.label(self.lang.drop_here);
            } else {
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        egui::Grid::new("rename_preview")
                            .striped(true)
                            .min_col_width(200.0)
                            .show(ui, |ui| {
                                ui.strong(self.lang.rename_original);
                                ui.strong(self.lang.rename_new_name);
                                ui.end_row();
                                for (orig, new_name) in &self.rename_previews {
                                    let orig_str =
                                        orig.file_name().and_then(|n| n.to_str()).unwrap_or("");
                                    if orig_str != new_name {
                                        ui.colored_label(egui::Color32::LIGHT_GREEN, orig_str);
                                        ui.colored_label(egui::Color32::LIGHT_GREEN, new_name);
                                    } else {
                                        ui.label(orig_str);
                                        ui.label(new_name);
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                ui.separator();
                if !self.rename_results.is_empty() {
                    let ok = self.rename_results.iter().filter(|r| r.success).count();
                    let err = self.rename_results.iter().filter(|r| !r.success).count();
                    if err > 0 {
                        ui.colored_label(
                            egui::Color32::RED,
                            crate::lang::fmt2(
                                self.lang.rename_errors,
                                &ok.to_string(),
                                &err.to_string(),
                            ),
                        );
                        for r in self.rename_results.iter().filter(|r| !r.success) {
                            if let Some(e) = &r.error {
                                ui.colored_label(
                                    egui::Color32::RED,
                                    format!("  • {}: {}", r.new_name, e),
                                );
                            }
                        }
                    } else {
                        ui.colored_label(
                            egui::Color32::LIGHT_GREEN,
                            format!("✅ {} {}", ok, self.lang.rename_done),
                        );
                    }
                }
            }
        });
    }
}
