use super::*;

impl OxytoolsApp {
    pub(super) fn ui_doc(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.lang.action_label);
            #[cfg_attr(not(feature = "screenshots"), allow(unused_variables))]
            let action = egui::ComboBox::from_id_salt("doc_action")
                .selected_text(super::tab_workflow::action_label(
                    self.lang,
                    ModuleType::Doc,
                    &self.doc_action,
                ))
                .show_ui(ui, |ui| {
                    let mut actions = [
                        ("Convert", self.lang.doc_convert),
                        ("pdf_annotate", self.lang.doc_pdf_annotate),
                        ("pdf_compress", self.lang.doc_pdf_compress),
                        ("pdf_crop", self.lang.doc_pdf_crop),
                        ("pdf_delete_pages", self.lang.doc_pdf_delete_pages),
                        ("pdf_merge", self.lang.doc_pdf_merge),
                        ("pdf_numbers", self.lang.doc_pdf_number_pages),
                        ("pdf_organize", self.lang.doc_pdf_organize),
                        ("pdf_protect", self.lang.doc_pdf_protect),
                        ("pdf_repair", self.lang.doc_pdf_repair),
                        ("pdf_rotate", self.lang.doc_pdf_rotate),
                        ("pdf_sign", self.lang.doc_pdf_sign),
                        ("pdf_split", self.lang.doc_pdf_split),
                        ("pdf_unlock", self.lang.doc_pdf_unlock),
                        ("pdf_watermark", self.lang.doc_pdf_watermark),
                    ];
                    crate::lang::sort_options(self.lang_id, &mut actions);
                    for (id, label) in actions {
                        ui.selectable_value(&mut self.doc_action, id.into(), label);
                    }
                });
            #[cfg(feature = "screenshots")]
            self.open_shot_combo(ui.ctx(), &action.response);
        });
        ui.separator();
        match self.doc_action.as_str() {
            "Convert" => {
                let input_exts: std::collections::HashSet<String> = self
                    .current_files
                    .iter()
                    .filter_map(|p| {
                        p.extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_lowercase())
                    })
                    .collect();
                let formats_dispo: Vec<&str> =
                    ["docx", "epub", "html", "md", "odt", "pdf", "rtf", "txt"]
                        .into_iter()
                        .filter(|f| !input_exts.contains(*f))
                        .collect();
                if input_exts.contains(self.format_choisi.as_str())
                    && let Some(&premier) = formats_dispo.first()
                {
                    self.format_choisi = premier.to_string();
                }
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("dfmt")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in crate::lang::by_name(formats_dispo.iter().copied()) {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
                if ui
                    .checkbox(&mut self.save_doc_format, self.lang.save_format)
                    .changed()
                {
                    self.save_config();
                }
            }
            "pdf_split" => {
                ui.label(self.lang.doc_split_hint1);
                ui.label(self.lang.doc_split_hint2);
            }
            "pdf_merge" => {
                ui.label(self.lang.doc_merge_hint1);
                ui.label(self.lang.doc_merge_hint2);
            }
            "pdf_rotate" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.angle_label);
                    egui::ComboBox::from_id_salt("pdf_rot")
                        .selected_text(format!("{}°", self.pdf_rotation_angle))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.pdf_rotation_angle, 90, "90°");
                            ui.selectable_value(&mut self.pdf_rotation_angle, 180, "180°");
                            ui.selectable_value(&mut self.pdf_rotation_angle, 270, "270°");
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.pages_hint);
                    ui.text_edit_singleline(&mut self.pdf_pages_spec);
                });
            }
            "pdf_compress" => {
                ui.label(self.lang.doc_compress_hint);
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_compress_niveau);
                    ui.add(egui::Slider::new(&mut self.pdf_compress_niveau, 0..=9));
                });
                ui.checkbox(&mut self.pdf_compress_images, self.lang.doc_compress_images);
            }
            "pdf_crop" => {
                ui.label(self.lang.doc_margins);
                ui.horizontal(|ui| {
                    ui.label("X:");
                    ui.add(egui::Slider::new(&mut self.pdf_crop_x, 0.0..=100.0).fixed_decimals(1));
                    ui.label("Y:");
                    ui.add(egui::Slider::new(&mut self.pdf_crop_y, 0.0..=100.0).fixed_decimals(1));
                });
                ui.horizontal(|ui| {
                    ui.label("W:");
                    ui.add(egui::Slider::new(&mut self.pdf_crop_w, 1.0..=100.0).fixed_decimals(1));
                    ui.label("H:");
                    ui.add(egui::Slider::new(&mut self.pdf_crop_h, 1.0..=100.0).fixed_decimals(1));
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.pages_label);
                    ui.text_edit_singleline(&mut self.pdf_pages_spec);
                    ui.label(self.lang.pages_hint);
                });
            }
            "pdf_organize" => {
                ui.label(self.lang.doc_new_order);
                ui.text_edit_singleline(&mut self.pdf_nouvel_ordre);
            }
            "pdf_delete_pages" => {
                ui.label(self.lang.doc_delete_pages);
                ui.text_edit_singleline(&mut self.pdf_pages_spec);
            }
            "pdf_numbers" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_start);
                    ui.add(egui::Slider::new(&mut self.pdf_num_debut, 1..=999));
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_position);
                    egui::ComboBox::from_id_salt("pdf_numpos")
                        .selected_text(position_label(self.lang, &self.pdf_num_position))
                        .show_ui(ui, |ui| {
                            let mut positions = [
                                "BasCentre",
                                "BasGauche",
                                "BasDroite",
                                "HautCentre",
                                "HautGauche",
                                "HautDroite",
                            ]
                            .map(|pos| (pos, position_label(self.lang, pos)));
                            crate::lang::sort_options(self.lang_id, &mut positions);
                            for (pos, label) in positions {
                                ui.selectable_value(&mut self.pdf_num_position, pos.into(), label);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_size);
                    ui.add(
                        egui::Slider::new(&mut self.pdf_num_taille, 6.0..=36.0).fixed_decimals(0),
                    );
                });
            }
            "pdf_protect" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_owner_password);
                    ui.add(egui::TextEdit::singleline(&mut self.pdf_owner_pass).password(true));
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_user_password);
                    ui.add(egui::TextEdit::singleline(&mut self.pdf_user_pass).password(true));
                });
                ui.checkbox(&mut self.pdf_allow_print, self.lang.doc_allow_print);
                ui.checkbox(&mut self.pdf_allow_copy, self.lang.doc_allow_copy);
            }
            "pdf_unlock" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_password);
                    ui.add(egui::TextEdit::singleline(&mut self.pdf_unlock_pass).password(true));
                });
            }
            "pdf_repair" => {
                ui.label(self.lang.doc_repair_hint1);
                ui.label(self.lang.doc_repair_hint2);
                ui.label(self.lang.doc_repair_hint3);
            }
            "pdf_watermark" => {
                ui.label(self.lang.doc_watermark_hint1);
                ui.label(self.lang.doc_repair_hint3);
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_text);
                    ui.text_edit_singleline(&mut self.pdf_wm_texte);
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_size);
                    ui.add(
                        egui::Slider::new(&mut self.pdf_wm_taille, 12.0..=120.0).fixed_decimals(0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_opacity);
                    ui.add(
                        egui::Slider::new(&mut self.pdf_wm_opacite, 0.05..=1.0).fixed_decimals(2),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.pages_label);
                    ui.text_edit_singleline(&mut self.pdf_pages_spec);
                    ui.label(self.lang.pages_hint);
                });
            }
            "pdf_annotate" => {
                ui.label(self.lang.doc_annotate_hint);
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_text);
                    ui.text_edit_singleline(&mut self.pdf_annot_texte);
                });
                ui.label(self.lang.doc_position_size);
                ui.horizontal(|ui| {
                    ui.label("X:");
                    ui.add(egui::Slider::new(&mut self.pdf_annot_x, 0.0..=100.0).fixed_decimals(1));
                    ui.label("Y:");
                    ui.add(egui::Slider::new(&mut self.pdf_annot_y, 0.0..=100.0).fixed_decimals(1));
                });
                ui.horizontal(|ui| {
                    ui.label("W:");
                    ui.add(egui::Slider::new(&mut self.pdf_annot_w, 1.0..=100.0).fixed_decimals(1));
                    ui.label("H:");
                    ui.add(egui::Slider::new(&mut self.pdf_annot_h, 1.0..=100.0).fixed_decimals(1));
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.pages_label);
                    ui.text_edit_singleline(&mut self.pdf_pages_spec);
                    ui.label(self.lang.pages_hint);
                });
            }
            "pdf_sign" => {
                ui.label(self.lang.doc_sign_hint);
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_name);
                    ui.text_edit_singleline(&mut self.pdf_sign_nom);
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_position);
                    egui::ComboBox::from_id_salt("pdf_signpos")
                        .selected_text(position_label(self.lang, &self.pdf_sign_position))
                        .show_ui(ui, |ui| {
                            let mut positions = [
                                "BasCentre",
                                "BasGauche",
                                "BasDroite",
                                "HautCentre",
                                "HautGauche",
                                "HautDroite",
                            ]
                            .map(|pos| (pos, position_label(self.lang, pos)));
                            crate::lang::sort_options(self.lang_id, &mut positions);
                            for (pos, label) in positions {
                                ui.selectable_value(&mut self.pdf_sign_position, pos.into(), label);
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_size);
                    ui.add(
                        egui::Slider::new(&mut self.pdf_sign_taille, 6.0..=24.0).fixed_decimals(0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.pages_label);
                    ui.text_edit_singleline(&mut self.pdf_pages_spec);
                    ui.label(self.lang.pages_hint);
                });
            }
            _ => {}
        }
    }
}

/// The stored position ids are French; this is what the interface shows for them.
fn position_label(lang: &crate::lang::Lang, id: &str) -> &'static str {
    match id {
        "BasGauche" => lang.pos_bottom_left,
        "BasDroite" => lang.pos_bottom_right,
        "HautCentre" => lang.pos_top_center,
        "HautGauche" => lang.pos_top_left,
        "HautDroite" => lang.pos_top_right,
        _ => lang.pos_bottom_center,
    }
}
