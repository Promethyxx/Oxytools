use super::*;

impl OxytoolsApp {
    pub(crate) fn ui_rename(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            self.core.rename.previews =
                modules::rename::preview(&self.core.selection.current_files, &self.core.rename.cfg);
            #[cfg(target_os = "android")]
            self.ui_section_chips(ui);
            // ── Find & Replace ──────────────────────────────────
            self.section(
                ui,
                "replace",
                self.core.lang.rename_find_replace,
                |app, ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(
                            &mut app.core.rename.cfg.multi_replace,
                            false,
                            app.core.lang.rename_simple,
                        );
                        ui.selectable_value(
                            &mut app.core.rename.cfg.multi_replace,
                            true,
                            app.core.lang.rename_multiple,
                        );
                    });
                    if !app.core.rename.cfg.multi_replace {
                        // ── Simple mode ──
                        ui.checkbox(
                            &mut app.core.rename.cfg.replace_enabled,
                            app.core.lang.rename_enable,
                        );
                        ui.horizontal_wrapped(|ui| {
                            ui.label(app.core.lang.rename_find);
                            ui.text_edit_singleline(&mut app.core.rename.cfg.find);
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(app.core.lang.rename_replace_with);
                            ui.text_edit_singleline(&mut app.core.rename.cfg.replace_with);
                        });
                    } else {
                        // ── Multiple mode ──
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(
                                &mut app.core.rename.cfg.multi_replace_enabled,
                                app.core.lang.rename_enable,
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(app.core.lang.rename_find);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.core.rename.multi_find)
                                    .desired_width(150.0),
                            );
                            ui.label(app.core.lang.rename_replace_with);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.core.rename.multi_replace)
                                    .desired_width(150.0),
                            );
                            if ui
                                .button("➕")
                                .on_hover_text(app.core.lang.rename_add_rule)
                                .clicked()
                                && !app.core.rename.multi_find.is_empty()
                            {
                                app.core.rename.cfg.replace_list.add(
                                    app.core.rename.multi_find.clone(),
                                    app.core.rename.multi_replace.clone(),
                                );
                                app.core.rename.multi_find.clear();
                                app.core.rename.multi_replace.clear();
                            }
                        });
                        // Import / Export (always visible at the top)
                        ui.horizontal_wrapped(|ui| {
                            // ── Active profile ──────────────────────────────
                            if let Some(ref p) = app.core.rename.last_list_path {
                                ui.small(format!(
                                    "📌 {}",
                                    p.file_name().unwrap_or_default().to_string_lossy()
                                ));
                                if ui
                                    .small_button("✖")
                                    .on_hover_text(app.core.lang.rename_forget_profile)
                                    .clicked()
                                {
                                    app.core.rename.last_list_path = None;
                                    app.core.save_config();
                                }
                                ui.separator();
                            }
                            if ui.button(app.core.lang.rename_save).clicked() {
                                app.pick(Target::SaveRules);
                            }
                            if ui.button(app.core.lang.rename_load).clicked() {
                                app.pick(Target::LoadRules);
                            }
                            if ui.button("📂 Ant Renamer").clicked() {
                                app.pick(Target::AntRenamer);
                            }
                            if ui
                                .button("🗑")
                                .on_hover_text(app.core.lang.rename_clear_rules)
                                .clicked()
                            {
                                app.core.rename.cfg.replace_list.rules.clear();
                                app.core.rename.last_list_path = None;
                                app.core.save_config();
                            }
                        });
                        // Ant Renamer Set selector (shown when several sets are available)
                        if !app.core.rename.ant_sets.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                            ui.label(app.core.lang.rename_set);
                            for set_name in app.core.rename.ant_sets.clone() {
                                if ui.button(&set_name).clicked() {
                                    if let Some(ref path) = app.core.rename.ant_path {
                                        match modules::rename::ReplaceList::load_ant_renamer_xml(
                                            path,
                                            Some(&set_name),
                                        ) {
                                            Ok(list) => app.core.rename.cfg.replace_list = list,
                                            Err(e) => log_error(&format!(
                                                "Import Ant Renamer set '{}': {}",
                                                set_name, e
                                            )),
                                        }
                                    }
                                    app.core.rename.ant_sets.clear();
                                    app.core.rename.ant_path = None;
                                }
                            }
                            // Also offer CurrentList
                            if ui.button("CurrentList").clicked() {
                                if let Some(ref path) = app.core.rename.ant_path {
                                    match modules::rename::ReplaceList::load_ant_renamer_xml(
                                        path, None,
                                    ) {
                                        Ok(list) => app.core.rename.cfg.replace_list = list,
                                        Err(e) => log_error(&format!(
                                            "Import Ant Renamer CurrentList: {}",
                                            e
                                        )),
                                    }
                                }
                                app.core.rename.ant_sets.clear();
                                app.core.rename.ant_path = None;
                            }
                            if ui.button("✖").clicked() {
                                app.core.rename.ant_sets.clear();
                                app.core.rename.ant_path = None;
                            }
                        });
                        }
                        // Rules table (scrollable)
                        let mut to_remove: Option<usize> = None;
                        let mut to_move_up: Option<usize> = None;
                        let mut to_move_down: Option<usize> = None;
                        if !app.core.rename.cfg.replace_list.rules.is_empty() {
                            egui::ScrollArea::vertical()
                                .max_height(200.0)
                                .id_salt("multi_replace_scroll")
                                .show(ui, |ui| {
                                    egui::Grid::new("multi_replace_grid").striped(true).show(
                                        ui,
                                        |ui| {
                                            ui.label(""); // checkbox col
                                            ui.strong(app.core.lang.rename_find);
                                            ui.strong(app.core.lang.rename_replace_with);
                                            ui.label(""); // actions
                                            ui.end_row();
                                            for (i, rule) in app
                                                .core
                                                .rename
                                                .cfg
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
                                                ui.horizontal_wrapped(|ui| {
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
                            app.core.rename.cfg.replace_list.move_up(i);
                        }
                        if let Some(i) = to_move_down {
                            app.core.rename.cfg.replace_list.move_down(i);
                        }
                        if let Some(i) = to_remove {
                            app.core.rename.cfg.replace_list.remove(i);
                        }
                    }
                },
            );
            // ── Insertion ───────────────────────────────────────
            self.section(ui, "insert", self.core.lang.rename_insert, |app, ui| {
                ui.checkbox(
                    &mut app.core.rename.cfg.insert_enabled,
                    app.core.lang.rename_enable,
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label(app.core.lang.rename_text);
                    ui.text_edit_singleline(&mut app.core.rename.cfg.insert_text);
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(app.core.lang.rename_at_pos);
                    ui.add(
                        egui::DragValue::new(&mut app.core.rename.cfg.insert_pos).range(0..=999),
                    );
                    ui.selectable_value(
                        &mut app.core.rename.cfg.insert_from_end,
                        false,
                        app.core.lang.rename_from_start,
                    );
                    ui.selectable_value(
                        &mut app.core.rename.cfg.insert_from_end,
                        true,
                        app.core.lang.rename_from_end,
                    );
                });
            });
            // ── Range deletion ──────────────────────────────────
            self.section(
                ui,
                "delete",
                self.core.lang.rename_delete_range,
                |app, ui| {
                    ui.checkbox(
                        &mut app.core.rename.cfg.delete_enabled,
                        app.core.lang.rename_enable,
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.label(app.core.lang.rename_from);
                        ui.add(
                            egui::DragValue::new(&mut app.core.rename.cfg.delete_from)
                                .range(0..=999),
                        );
                        ui.label(app.core.lang.rename_count);
                        ui.add(
                            egui::DragValue::new(&mut app.core.rename.cfg.delete_count)
                                .range(0..=999),
                        );
                        ui.selectable_value(
                            &mut app.core.rename.cfg.delete_from_end,
                            false,
                            app.core.lang.rename_from_start,
                        );
                        ui.selectable_value(
                            &mut app.core.rename.cfg.delete_from_end,
                            true,
                            app.core.lang.rename_from_end,
                        );
                    });
                },
            );
            // ── Numbering ───────────────────────────────────────
            self.section(
                ui,
                "numbering",
                self.core.lang.rename_numbering,
                |app, ui| {
                    ui.checkbox(
                        &mut app.core.rename.cfg.num_enabled,
                        app.core.lang.rename_enable,
                    );
                    if app.core.rename.cfg.num_enabled {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(app.core.lang.rename_start);
                            ui.add(
                                egui::DragValue::new(&mut app.core.rename.cfg.num_start)
                                    .range(0..=99999),
                            );
                            ui.label(app.core.lang.rename_step);
                            ui.add(
                                egui::DragValue::new(&mut app.core.rename.cfg.num_step)
                                    .range(1..=100),
                            );
                            ui.label(app.core.lang.rename_padding);
                            ui.add(
                                egui::DragValue::new(&mut app.core.rename.cfg.num_padding)
                                    .range(0..=10),
                            );
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label(app.core.lang.rename_separator);
                            ui.add(
                                egui::TextEdit::singleline(&mut app.core.rename.cfg.num_sep)
                                    .desired_width(40.0),
                            );
                            ui.label(app.core.lang.rename_position);
                            egui::ComboBox::from_id_salt("num_pos")
                                .selected_text(match app.core.rename.cfg.num_pos {
                                    modules::rename::NumPos::Prefix => app.core.lang.rename_prefix,
                                    modules::rename::NumPos::Suffix => app.core.lang.rename_suffix,
                                })
                                .show_ui(ui, |ui| {
                                    let mut positions = [
                                        (
                                            modules::rename::NumPos::Prefix,
                                            app.core.lang.rename_prefix,
                                        ),
                                        (
                                            modules::rename::NumPos::Suffix,
                                            app.core.lang.rename_suffix,
                                        ),
                                    ];
                                    crate::lang::sort_options(app.core.lang_id, &mut positions);
                                    for (position, label) in positions {
                                        ui.selectable_value(
                                            &mut app.core.rename.cfg.num_pos,
                                            position,
                                            label,
                                        );
                                    }
                                });
                        });
                    }
                },
            );
            // ── Case ────────────────────────────────────────────
            self.section(ui, "case", self.core.lang.rename_case, |app, ui| {
                ui.checkbox(
                    &mut app.core.rename.cfg.case_enabled,
                    app.core.lang.rename_enable,
                );
                ui.horizontal_wrapped(|ui| {
                    for mode in [
                        modules::rename::CaseMode::Unchanged,
                        modules::rename::CaseMode::Lower,
                        modules::rename::CaseMode::Upper,
                        modules::rename::CaseMode::Title,
                        modules::rename::CaseMode::Sentence,
                    ] as [modules::rename::CaseMode; 5]
                    {
                        let label = mode.label();
                        ui.selectable_value(&mut app.core.rename.cfg.case_mode, mode, label);
                    }
                });
            });
            // ── Cleanup ─────────────────────────────────────────
            self.section(ui, "clean", self.core.lang.rename_clean, |app, ui| {
                ui.checkbox(
                    &mut app.core.rename.cfg.strip_trailing_spaces,
                    app.core.lang.rename_trim_spaces,
                );
                ui.checkbox(
                    &mut app.core.rename.cfg.strip_double_spaces,
                    app.core.lang.rename_double_spaces,
                );
                ui.checkbox(
                    &mut app.core.rename.cfg.strip_leading_dots,
                    app.core.lang.rename_leading_dots,
                );
                ui.horizontal_wrapped(|ui| {
                    ui.label(app.core.lang.rename_strip_chars);
                    ui.text_edit_singleline(&mut app.core.rename.cfg.strip_chars);
                });
            });
            // ── Extension ───────────────────────────────────────
            self.section(
                ui,
                "extension",
                self.core.lang.rename_extension,
                |app, ui| {
                    ui.checkbox(
                        &mut app.core.rename.cfg.ext_enabled,
                        app.core.lang.rename_enable,
                    );
                    ui.horizontal_wrapped(|ui| {
                        for mode in [
                            modules::rename::ExtMode::Unchanged,
                            modules::rename::ExtMode::Lower,
                            modules::rename::ExtMode::Upper,
                            modules::rename::ExtMode::Replace,
                            modules::rename::ExtMode::Remove,
                        ] as [modules::rename::ExtMode; 5]
                        {
                            let label = mode.label();
                            ui.selectable_value(&mut app.core.rename.cfg.ext_mode, mode, label);
                        }
                    });
                    if app.core.rename.cfg.ext_mode == modules::rename::ExtMode::Replace {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(app.core.lang.rename_new_ext);
                            ui.text_edit_singleline(&mut app.core.rename.cfg.ext_new);
                        });
                    }
                },
            );
            ui.separator();
            if let Some(error) = self.core.rename.cfg.regex_error() {
                ui.colored_label(egui::Color32::LIGHT_RED, format!("⚠️ {error}"));
            }
            // ── Preview ─────────────────────────────────────────
            if !self.core.selection.current_files.is_empty() {
                // The preview is the file list of this tab.
                #[cfg(target_os = "android")]
                self.ui_mobile_files(ui);
                #[cfg(not(target_os = "android"))]
                self.ui_rename_grid(ui);
                #[cfg(not(target_os = "android"))]
                ui.vertical_centered(|ui| ui.weak(self.core.lang.drop_more));
                ui.separator();
                if !self.core.rename.results.is_empty() {
                    let ok = self
                        .core
                        .rename
                        .results
                        .iter()
                        .filter(|r| r.success)
                        .count();
                    let err = self
                        .core
                        .rename
                        .results
                        .iter()
                        .filter(|r| !r.success)
                        .count();
                    if err > 0 {
                        ui.colored_label(
                            egui::Color32::RED,
                            crate::lang::fmt2(
                                self.core.lang.rename_errors,
                                &ok.to_string(),
                                &err.to_string(),
                            ),
                        );
                        for r in self.core.rename.results.iter().filter(|r| !r.success) {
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
                            format!("✅ {} {}", ok, self.core.lang.rename_done),
                        );
                    }
                }
            }
        });
    }

    /// The names before and after, side by side.
    #[cfg(not(target_os = "android"))]
    fn ui_rename_grid(&mut self, ui: &mut egui::Ui) {
        let height = (ui.available_height() - 80.0).max(120.0);
        let mut removed = None;
        egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| {
                egui::Grid::new("rename_preview")
                    .striped(true)
                    .min_col_width(200.0)
                    .show(ui, |ui| {
                        ui.strong(self.core.lang.rename_original);
                        ui.strong(self.core.lang.rename_new_name);
                        ui.end_row();
                        for (index, (orig, new_name)) in
                            self.core.rename.previews.iter().enumerate()
                        {
                            let orig_str = orig.file_name().and_then(|n| n.to_str()).unwrap_or("");
                            let color = if orig_str != new_name {
                                egui::Color32::LIGHT_GREEN
                            } else {
                                ui.visuals().text_color()
                            };
                            ui.horizontal(|ui| {
                                if ui.small_button("✖").clicked() {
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
    }

    /// Apply, undo and reset.
    pub(crate) fn ui_rename_buttons(&mut self, ui: &mut egui::Ui) {
        let has_files = !self.core.selection.current_files.is_empty();
        if ui
            .add_enabled(
                has_files || self.core.workflow.editing.is_some(),
                egui::Button::new(self.core.lang.rename_apply),
            )
            .clicked()
        {
            self.core.rename_clicked();
        }
        if let Some(count) = self.core.rename.undo_stack.last().map(|last| last.len())
            && ui
                .button(self.core.lang.rename_undo.replace("{}", &count.to_string()))
                .clicked()
            && let Some(batch) = self.core.rename.undo_stack.pop()
        {
            let undo_results = modules::rename::undo_renames(&batch);
            for r in &undo_results {
                if r.success {
                    let parent = r.original.parent().unwrap_or(std::path::Path::new(""));
                    let restored = parent.join(&r.new_name);
                    if let Some(pos) = self
                        .core
                        .selection
                        .current_files
                        .iter()
                        .position(|f| *f == r.original)
                    {
                        self.core.selection.current_files[pos] = restored;
                    }
                }
            }
            self.core.rename.results = undo_results;
        }
        // The bar of a phone has no room for the full word.
        let reset = if cfg!(target_os = "android") {
            ui.button("⟲").on_hover_text(self.core.lang.rename_reset)
        } else {
            ui.button(self.core.lang.rename_reset)
        };
        if reset.clicked() {
            self.core.rename.cfg = modules::rename::RenameConfig::default();
        }
    }
}
