use super::*;
use crate::choices::DocAction;
use crate::modules::doc::PositionNumero;

impl OxytoolsApp {
    pub(crate) fn ui_doc(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os = "android")]
        self.ui_action_button(ui);
        match self.core.doc.action {
            DocAction::Convert => {
                let input_exts: std::collections::HashSet<String> = self
                    .core
                    .selection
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
                if input_exts.contains(self.core.selection.format_choisi.as_str())
                    && let Some(&premier) = formats_dispo.first()
                {
                    self.core.selection.format_choisi = premier.to_string();
                }
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.format_label);
                    egui::ComboBox::from_id_salt("dfmt")
                        .selected_text(&self.core.selection.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in crate::lang::by_name(formats_dispo.iter().copied()) {
                                ui.selectable_value(
                                    &mut self.core.selection.format_choisi,
                                    f.into(),
                                    f,
                                );
                            }
                        });
                });
                if ui
                    .checkbox(&mut self.core.doc.save_format, self.core.lang.save_format)
                    .changed()
                {
                    self.core.save_config();
                }
            }
            DocAction::Split => {
                ui.label(self.core.lang.doc_split_hint1);
                ui.label(self.core.lang.doc_split_hint2);
            }
            DocAction::Merge => {
                ui.label(self.core.lang.doc_merge_hint1);
                ui.label(self.core.lang.doc_merge_hint2);
            }
            DocAction::Rotate => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.angle_label);
                    egui::ComboBox::from_id_salt("pdf_rot")
                        .selected_text(format!("{}°", self.core.doc.pdf_rotation_angle))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.core.doc.pdf_rotation_angle, 90, "90°");
                            ui.selectable_value(&mut self.core.doc.pdf_rotation_angle, 180, "180°");
                            ui.selectable_value(&mut self.core.doc.pdf_rotation_angle, 270, "270°");
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.pages_hint);
                    ui.text_edit_singleline(&mut self.core.doc.pdf_pages_spec);
                });
            }
            DocAction::Compress => {
                ui.label(self.core.lang.doc_compress_hint);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_compress_niveau);
                    ui.add(egui::Slider::new(
                        &mut self.core.doc.pdf_compress_niveau,
                        0..=9,
                    ));
                });
                ui.checkbox(
                    &mut self.core.doc.pdf_compress_images,
                    self.core.lang.doc_compress_images,
                );
            }
            DocAction::Crop => {
                ui.label(self.core.lang.doc_margins);
                ui.horizontal(|ui| {
                    ui.label("X:");
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_crop_x, 0.0..=100.0)
                            .fixed_decimals(1),
                    );
                    ui.label("Y:");
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_crop_y, 0.0..=100.0)
                            .fixed_decimals(1),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("W:");
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_crop_w, 1.0..=100.0)
                            .fixed_decimals(1),
                    );
                    ui.label("H:");
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_crop_h, 1.0..=100.0)
                            .fixed_decimals(1),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.pages_label);
                    ui.text_edit_singleline(&mut self.core.doc.pdf_pages_spec);
                    ui.label(self.core.lang.pages_hint);
                });
            }
            DocAction::Organize => {
                ui.label(self.core.lang.doc_new_order);
                ui.text_edit_singleline(&mut self.core.doc.pdf_nouvel_ordre);
            }
            DocAction::DeletePages => {
                ui.label(self.core.lang.doc_delete_pages);
                ui.text_edit_singleline(&mut self.core.doc.pdf_pages_spec);
            }
            DocAction::Numbers => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_start);
                    ui.add(egui::Slider::new(&mut self.core.doc.pdf_num_debut, 1..=999));
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_position);
                    egui::ComboBox::from_id_salt("pdf_numpos")
                        .selected_text(position_label(
                            self.core.lang,
                            self.core.doc.pdf_num_position,
                        ))
                        .show_ui(ui, |ui| {
                            let mut positions = [
                                PositionNumero::BasCentre,
                                PositionNumero::BasGauche,
                                PositionNumero::BasDroite,
                                PositionNumero::HautCentre,
                                PositionNumero::HautGauche,
                                PositionNumero::HautDroite,
                            ]
                            .map(|pos| (pos, position_label(self.core.lang, pos)));
                            crate::lang::sort_options(self.core.lang_id, &mut positions);
                            for (pos, label) in positions {
                                ui.selectable_value(
                                    &mut self.core.doc.pdf_num_position,
                                    pos,
                                    label,
                                );
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_size);
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_num_taille, 6.0..=36.0)
                            .fixed_decimals(0),
                    );
                });
            }
            DocAction::Protect => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_owner_password);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.core.doc.pdf_owner_pass)
                            .password(true),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_user_password);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.core.doc.pdf_user_pass).password(true),
                    );
                });
                ui.checkbox(
                    &mut self.core.doc.pdf_allow_print,
                    self.core.lang.doc_allow_print,
                );
                ui.checkbox(
                    &mut self.core.doc.pdf_allow_copy,
                    self.core.lang.doc_allow_copy,
                );
            }
            DocAction::Unlock => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_password);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.core.doc.pdf_unlock_pass)
                            .password(true),
                    );
                });
            }
            DocAction::Repair => {
                ui.label(self.core.lang.doc_repair_hint1);
                ui.label(self.core.lang.doc_repair_hint2);
                ui.label(self.core.lang.doc_repair_hint3);
            }
            DocAction::Watermark => {
                ui.label(self.core.lang.doc_watermark_hint1);
                ui.label(self.core.lang.doc_repair_hint3);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_text);
                    ui.text_edit_singleline(&mut self.core.doc.pdf_wm_texte);
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_size);
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_wm_taille, 12.0..=120.0)
                            .fixed_decimals(0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_opacity);
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_wm_opacite, 0.05..=1.0)
                            .fixed_decimals(2),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.pages_label);
                    ui.text_edit_singleline(&mut self.core.doc.pdf_pages_spec);
                    ui.label(self.core.lang.pages_hint);
                });
            }
            DocAction::Annotate => {
                ui.label(self.core.lang.doc_annotate_hint);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_text);
                    ui.text_edit_singleline(&mut self.core.doc.pdf_annot_texte);
                });
                ui.label(self.core.lang.doc_position_size);
                ui.horizontal(|ui| {
                    ui.label("X:");
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_annot_x, 0.0..=100.0)
                            .fixed_decimals(1),
                    );
                    ui.label("Y:");
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_annot_y, 0.0..=100.0)
                            .fixed_decimals(1),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("W:");
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_annot_w, 1.0..=100.0)
                            .fixed_decimals(1),
                    );
                    ui.label("H:");
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_annot_h, 1.0..=100.0)
                            .fixed_decimals(1),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.pages_label);
                    ui.text_edit_singleline(&mut self.core.doc.pdf_pages_spec);
                    ui.label(self.core.lang.pages_hint);
                });
            }
            DocAction::Sign => {
                ui.label(self.core.lang.doc_sign_hint);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_name);
                    ui.text_edit_singleline(&mut self.core.doc.pdf_sign_nom);
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_position);
                    egui::ComboBox::from_id_salt("pdf_signpos")
                        .selected_text(position_label(
                            self.core.lang,
                            self.core.doc.pdf_sign_position,
                        ))
                        .show_ui(ui, |ui| {
                            let mut positions = [
                                PositionNumero::BasCentre,
                                PositionNumero::BasGauche,
                                PositionNumero::BasDroite,
                                PositionNumero::HautCentre,
                                PositionNumero::HautGauche,
                                PositionNumero::HautDroite,
                            ]
                            .map(|pos| (pos, position_label(self.core.lang, pos)));
                            crate::lang::sort_options(self.core.lang_id, &mut positions);
                            for (pos, label) in positions {
                                ui.selectable_value(
                                    &mut self.core.doc.pdf_sign_position,
                                    pos,
                                    label,
                                );
                            }
                        });
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_size);
                    ui.add(
                        egui::Slider::new(&mut self.core.doc.pdf_sign_taille, 6.0..=24.0)
                            .fixed_decimals(0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.pages_label);
                    ui.text_edit_singleline(&mut self.core.doc.pdf_pages_spec);
                    ui.label(self.core.lang.pages_hint);
                });
            }
        }
    }
}

/// The stored position ids are French; this is what the interface shows for them.
fn position_label(lang: &crate::lang::Lang, position: PositionNumero) -> &'static str {
    match position {
        PositionNumero::BasCentre => lang.pos_bottom_center,
        PositionNumero::BasGauche => lang.pos_bottom_left,
        PositionNumero::BasDroite => lang.pos_bottom_right,
        PositionNumero::HautCentre => lang.pos_top_center,
        PositionNumero::HautGauche => lang.pos_top_left,
        PositionNumero::HautDroite => lang.pos_top_right,
    }
}
