use super::*;

impl OxytoolsApp {
    pub(super) fn ui_rename(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            self.rename_previews = modules::rename::preview(&self.current_files, &self.rename_cfg);
            #[cfg(target_os = "android")]
            {
                ui.heading(self.lang.tab_rename);
                ui.separator();
            }
            // ── Find & Replace ──────────────────────────────────
            self.section(ui, "replace", self.lang.rename_find_replace, |app, ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut app.rename_cfg.multi_replace,
                        false,
                        app.lang.rename_simple,
                    );
                    ui.selectable_value(
                        &mut app.rename_cfg.multi_replace,
                        true,
                        app.lang.rename_multiple,
                    );
                });
                if !app.rename_cfg.multi_replace {
                    // ── Simple mode ──
                    ui.checkbox(&mut app.rename_cfg.replace_enabled, app.lang.rename_enable);
                    ui.horizontal(|ui| {
                        ui.label(app.lang.rename_find);
                        ui.text_edit_singleline(&mut app.rename_cfg.find);
                    });
                    ui.horizontal(|ui| {
                        ui.label(app.lang.rename_replace_with);
                        ui.text_edit_singleline(&mut app.rename_cfg.replace_with);
                    });
                } else {
                    // ── Multiple mode ──
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut app.rename_cfg.multi_replace_enabled,
                            app.lang.rename_enable,
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(app.lang.rename_find);
                        ui.add(
                            egui::TextEdit::singleline(&mut app.rename_multi_find)
                                .desired_width(150.0),
                        );
                        ui.label(app.lang.rename_replace_with);
                        ui.add(
                            egui::TextEdit::singleline(&mut app.rename_multi_replace)
                                .desired_width(150.0),
                        );
                        if ui
                            .button("➕")
                            .on_hover_text(app.lang.rename_add_rule)
                            .clicked()
                            && !app.rename_multi_find.is_empty()
                        {
                            app.rename_cfg.replace_list.add(
                                app.rename_multi_find.clone(),
                                app.rename_multi_replace.clone(),
                            );
                            app.rename_multi_find.clear();
                            app.rename_multi_replace.clear();
                        }
                    });
                    // Import / Export (always visible at the top)
                    ui.horizontal(|ui| {
                        // ── Active profile ──────────────────────────────
                        if let Some(ref p) = app.rename_last_list_path {
                            ui.small(format!(
                                "📌 {}",
                                p.file_name().unwrap_or_default().to_string_lossy()
                            ));
                            if ui
                                .small_button("✖")
                                .on_hover_text(app.lang.rename_forget_profile)
                                .clicked()
                            {
                                app.rename_last_list_path = None;
                                app.save_config();
                            }
                            ui.separator();
                        }
                        if ui.button(app.lang.rename_save).clicked() {
                            app.pick(Target::SaveRules);
                        }
                        if ui.button(app.lang.rename_load).clicked() {
                            app.pick(Target::LoadRules);
                        }
                        if ui.button("📂 Ant Renamer").clicked() {
                            app.pick(Target::AntRenamer);
                        }
                        if ui
                            .button("🗑")
                            .on_hover_text(app.lang.rename_clear_rules)
                            .clicked()
                        {
                            app.rename_cfg.replace_list.rules.clear();
                            app.rename_last_list_path = None;
                            app.save_config();
                        }
                    });
                    // Ant Renamer Set selector (shown when several sets are available)
                    if !app.rename_ant_sets.is_empty() {
                        ui.horizontal(|ui| {
                            ui.label(app.lang.rename_set);
                            for set_name in app.rename_ant_sets.clone() {
                                if ui.button(&set_name).clicked() {
                                    if let Some(ref path) = app.rename_ant_path {
                                        match modules::rename::ReplaceList::load_ant_renamer_xml(
                                            path,
                                            Some(&set_name),
                                        ) {
                                            Ok(list) => app.rename_cfg.replace_list = list,
                                            Err(e) => log_error(&format!(
                                                "Import Ant Renamer set '{}': {}",
                                                set_name, e
                                            )),
                                        }
                                    }
                                    app.rename_ant_sets.clear();
                                    app.rename_ant_path = None;
                                }
                            }
                            // Also offer CurrentList
                            if ui.button("CurrentList").clicked() {
                                if let Some(ref path) = app.rename_ant_path {
                                    match modules::rename::ReplaceList::load_ant_renamer_xml(
                                        path, None,
                                    ) {
                                        Ok(list) => app.rename_cfg.replace_list = list,
                                        Err(e) => log_error(&format!(
                                            "Import Ant Renamer CurrentList: {}",
                                            e
                                        )),
                                    }
                                }
                                app.rename_ant_sets.clear();
                                app.rename_ant_path = None;
                            }
                            if ui.button("✖").clicked() {
                                app.rename_ant_sets.clear();
                                app.rename_ant_path = None;
                            }
                        });
                    }
                    // Rules table (scrollable)
                    let mut to_remove: Option<usize> = None;
                    let mut to_move_up: Option<usize> = None;
                    let mut to_move_down: Option<usize> = None;
                    if !app.rename_cfg.replace_list.rules.is_empty() {
                        egui::ScrollArea::vertical()
                            .max_height(200.0)
                            .id_salt("multi_replace_scroll")
                            .show(ui, |ui| {
                                egui::Grid::new("multi_replace_grid").striped(true).show(
                                    ui,
                                    |ui| {
                                        ui.label(""); // checkbox col
                                        ui.strong(app.lang.rename_find);
                                        ui.strong(app.lang.rename_replace_with);
                                        ui.label(""); // actions
                                        ui.end_row();
                                        for (i, rule) in
                                            app.rename_cfg.replace_list.rules.iter_mut().enumerate()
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
                        app.rename_cfg.replace_list.move_up(i);
                    }
                    if let Some(i) = to_move_down {
                        app.rename_cfg.replace_list.move_down(i);
                    }
                    if let Some(i) = to_remove {
                        app.rename_cfg.replace_list.remove(i);
                    }
                }
            });
            // ── Insertion ───────────────────────────────────────
            self.section(ui, "insert", self.lang.rename_insert, |app, ui| {
                ui.checkbox(&mut app.rename_cfg.insert_enabled, app.lang.rename_enable);
                ui.horizontal(|ui| {
                    ui.label(app.lang.rename_text);
                    ui.text_edit_singleline(&mut app.rename_cfg.insert_text);
                });
                ui.horizontal(|ui| {
                    ui.label(app.lang.rename_at_pos);
                    ui.add(egui::DragValue::new(&mut app.rename_cfg.insert_pos).range(0..=999));
                    ui.selectable_value(
                        &mut app.rename_cfg.insert_from_end,
                        false,
                        app.lang.rename_from_start,
                    );
                    ui.selectable_value(
                        &mut app.rename_cfg.insert_from_end,
                        true,
                        app.lang.rename_from_end,
                    );
                });
            });
            // ── Range deletion ──────────────────────────────────
            self.section(ui, "delete", self.lang.rename_delete_range, |app, ui| {
                ui.checkbox(&mut app.rename_cfg.delete_enabled, app.lang.rename_enable);
                ui.horizontal(|ui| {
                    ui.label(app.lang.rename_from);
                    ui.add(egui::DragValue::new(&mut app.rename_cfg.delete_from).range(0..=999));
                    ui.label(app.lang.rename_count);
                    ui.add(egui::DragValue::new(&mut app.rename_cfg.delete_count).range(0..=999));
                    ui.selectable_value(
                        &mut app.rename_cfg.delete_from_end,
                        false,
                        app.lang.rename_from_start,
                    );
                    ui.selectable_value(
                        &mut app.rename_cfg.delete_from_end,
                        true,
                        app.lang.rename_from_end,
                    );
                });
            });
            // ── Numbering ───────────────────────────────────────
            self.section(ui, "numbering", self.lang.rename_numbering, |app, ui| {
                ui.checkbox(&mut app.rename_cfg.num_enabled, app.lang.rename_enable);
                if app.rename_cfg.num_enabled {
                    ui.horizontal(|ui| {
                        ui.label(app.lang.rename_start);
                        ui.add(
                            egui::DragValue::new(&mut app.rename_cfg.num_start).range(0..=99999),
                        );
                        ui.label(app.lang.rename_step);
                        ui.add(egui::DragValue::new(&mut app.rename_cfg.num_step).range(1..=100));
                        ui.label(app.lang.rename_padding);
                        ui.add(egui::DragValue::new(&mut app.rename_cfg.num_padding).range(0..=10));
                    });
                    ui.horizontal(|ui| {
                        ui.label(app.lang.rename_separator);
                        ui.add(
                            egui::TextEdit::singleline(&mut app.rename_cfg.num_sep)
                                .desired_width(40.0),
                        );
                        ui.label(app.lang.rename_position);
                        egui::ComboBox::from_id_salt("num_pos")
                            .selected_text(match app.rename_cfg.num_pos {
                                modules::rename::NumPos::Prefix => app.lang.rename_prefix,
                                modules::rename::NumPos::Suffix => app.lang.rename_suffix,
                            })
                            .show_ui(ui, |ui| {
                                let mut positions = [
                                    (modules::rename::NumPos::Prefix, app.lang.rename_prefix),
                                    (modules::rename::NumPos::Suffix, app.lang.rename_suffix),
                                ];
                                crate::lang::sort_options(app.lang_id, &mut positions);
                                for (position, label) in positions {
                                    ui.selectable_value(
                                        &mut app.rename_cfg.num_pos,
                                        position,
                                        label,
                                    );
                                }
                            });
                    });
                }
            });
            // ── Case ────────────────────────────────────────────
            self.section(ui, "case", self.lang.rename_case, |app, ui| {
                ui.checkbox(&mut app.rename_cfg.case_enabled, app.lang.rename_enable);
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
                        ui.selectable_value(&mut app.rename_cfg.case_mode, mode, label);
                    }
                });
            });
            // ── Cleanup ─────────────────────────────────────────
            self.section(ui, "clean", self.lang.rename_clean, |app, ui| {
                ui.checkbox(
                    &mut app.rename_cfg.strip_trailing_spaces,
                    app.lang.rename_trim_spaces,
                );
                ui.checkbox(
                    &mut app.rename_cfg.strip_double_spaces,
                    app.lang.rename_double_spaces,
                );
                ui.checkbox(
                    &mut app.rename_cfg.strip_leading_dots,
                    app.lang.rename_leading_dots,
                );
                ui.horizontal(|ui| {
                    ui.label(app.lang.rename_strip_chars);
                    ui.text_edit_singleline(&mut app.rename_cfg.strip_chars);
                });
            });
            // ── Extension ───────────────────────────────────────
            self.section(ui, "extension", self.lang.rename_extension, |app, ui| {
                ui.checkbox(&mut app.rename_cfg.ext_enabled, app.lang.rename_enable);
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
                        ui.selectable_value(&mut app.rename_cfg.ext_mode, mode, label);
                    }
                });
                if app.rename_cfg.ext_mode == modules::rename::ExtMode::Replace {
                    ui.horizontal(|ui| {
                        ui.label(app.lang.rename_new_ext);
                        ui.text_edit_singleline(&mut app.rename_cfg.ext_new);
                    });
                }
            });
            ui.separator();
            #[cfg(target_os = "android")]
            {
                ui.horizontal(|ui| self.ui_rename_buttons(ui));
                ui.separator();
            }
            if let Some(error) = self.rename_cfg.regex_error() {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("⚠️ {error}"));
            }
            // ── Preview ─────────────────────────────────────────
            #[cfg(target_os = "android")]
            if self.current_files.is_empty() {
                ui.label(self.lang.drop_here);
            }
            if !self.current_files.is_empty() {
                // The preview is the file list of this tab.
                let height = if cfg!(target_os = "android") {
                    200.0
                } else {
                    (ui.available_height() - 80.0).max(120.0)
                };
                let mut removed = None;
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .show(ui, |ui| {
                        egui::Grid::new("rename_preview")
                            .striped(true)
                            .min_col_width(200.0)
                            .show(ui, |ui| {
                                ui.strong(self.lang.rename_original);
                                ui.strong(self.lang.rename_new_name);
                                ui.end_row();
                                for (index, (orig, new_name)) in
                                    self.rename_previews.iter().enumerate()
                                {
                                    let orig_str =
                                        orig.file_name().and_then(|n| n.to_str()).unwrap_or("");
                                    let color = if orig_str != new_name {
                                        egui::Color32::LIGHT_GREEN
                                    } else {
                                        ui.visuals().text_color()
                                    };
                                    ui.horizontal(|ui| {
                                        if cfg!(not(target_os = "android"))
                                            && ui.small_button("✖").clicked()
                                        {
                                            removed = Some(index);
                                        }
                                        ui.colored_label(color, orig_str);
                                    });
                                    ui.colored_label(color, new_name);
                                    ui.end_row();
                                }
                            });
                    });
                if let Some(index) = removed {
                    self.remove_file(index);
                }
                #[cfg(not(target_os = "android"))]
                ui.vertical_centered(|ui| ui.weak(self.lang.drop_more));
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

    /// Apply, undo and reset.
    pub(super) fn ui_rename_buttons(&mut self, ui: &mut egui::Ui) {
        let has_files = !self.current_files.is_empty();
        if ui
            .add_enabled(
                has_files || self.workflow.editing.is_some(),
                egui::Button::new(self.lang.rename_apply),
            )
            .clicked()
        {
            self.rename_clicked();
        }
        #[cfg(target_os = "android")]
        if ui
            .add_enabled(has_files, egui::Button::new(self.lang.clear_all))
            .clicked()
        {
            self.current_files.clear();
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
                    if let Some(pos) = self.current_files.iter().position(|f| *f == r.original) {
                        self.current_files[pos] = restored;
                    }
                }
            }
            self.rename_results = undo_results;
        }
        if ui.button(self.lang.rename_reset).clicked() {
            self.rename_cfg = modules::rename::RenameConfig::default();
        }
    }
}
