use super::*;

impl OxytoolsApp {
    pub(super) fn ui_image(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.lang.action_label);
            #[cfg_attr(not(feature = "screenshots"), allow(unused_variables))]
            let action = egui::ComboBox::from_id_salt("img_action")
                .selected_text(super::tab_workflow::action_label(
                    self.lang,
                    ModuleType::Image,
                    &self.image_action,
                ))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.image_action,
                        "Convert".into(),
                        self.lang.doc_convert,
                    );
                    ui.selectable_value(&mut self.image_action, "crop".into(), self.lang.img_crop);
                    ui.selectable_value(&mut self.image_action, "exif".into(), self.lang.img_exif);
                    ui.selectable_value(
                        &mut self.image_action,
                        "html_to_image".into(),
                        self.lang.img_html_to_image,
                    );
                    ui.selectable_value(&mut self.image_action, "meme".into(), self.lang.img_meme);
                    ui.selectable_value(
                        &mut self.image_action,
                        "resize".into(),
                        self.lang.img_resize,
                    );
                    ui.selectable_value(
                        &mut self.image_action,
                        "rotate".into(),
                        self.lang.img_rotate,
                    );
                    ui.selectable_value(
                        &mut self.image_action,
                        "upscale".into(),
                        self.lang.img_upscale,
                    );
                    ui.selectable_value(
                        &mut self.image_action,
                        "watermark".into(),
                        self.lang.img_watermark,
                    );
                });
            #[cfg(feature = "screenshots")]
            self.open_shot_combo(ui.ctx(), &action.response);
        });
        ui.separator();
        match self.image_action.as_str() {
            "Convert" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("ifmt")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in [
                                "exr", "gif", "ico", "jpg", "jxl", "pdf", "png", "tiff", "webp",
                            ] {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
                if ui
                    .checkbox(&mut self.save_image_format, self.lang.save_format)
                    .changed()
                {
                    self.save_config();
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            // Only JPEG and WebP can be lossy
                            !self.keep_quality_image
                                && matches!(self.format_choisi.as_str(), "" | "jpg" | "webp"),
                            egui::Slider::new(&mut self.ratio_img, 1..=10)
                                .text(self.lang.img_quality_slider),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                    if ui
                        .checkbox(&mut self.keep_quality_image, self.lang.keep_quality)
                        .changed()
                    {
                        self.save_config();
                    }
                });
                // Output size (optional, for all formats)
                if self.format_choisi.to_uppercase() != "ICO" {
                    ui.separator();
                    ui.label(self.lang.img_output_size);
                    ui.horizontal(|ui| {
                        ui.label("W:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.resize_width)
                                .desired_width(60.0)
                                .hint_text("px"),
                        );
                        ui.label("H:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.resize_height)
                                .desired_width(60.0)
                                .hint_text("px"),
                        );
                    });
                }
                // JXL sub-options
                if self.format_choisi.to_uppercase() == "JXL" {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(self.lang.img_jxl_mode);
                        egui::ComboBox::from_id_salt("jxl_mode")
                            .selected_text(match self.jxl_mode.as_str() {
                                "folder" => self.lang.img_jxl_folder,
                                "pivot" => self.lang.img_jxl_pivot,
                                _ => self.lang.img_jxl_lossless,
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.jxl_mode,
                                    "lossless".into(),
                                    self.lang.img_jxl_lossless,
                                );
                                ui.selectable_value(
                                    &mut self.jxl_mode,
                                    "folder".into(),
                                    self.lang.img_jxl_folder,
                                );
                                ui.selectable_value(
                                    &mut self.jxl_mode,
                                    "pivot".into(),
                                    self.lang.img_jxl_pivot,
                                );
                            });
                    });
                    match self.jxl_mode.as_str() {
                        "folder" => {
                            ui.small(self.lang.img_jxl_folder_hint);
                        }
                        "pivot" => {
                            ui.small(self.lang.img_jxl_pivot_hint);
                        }
                        _ => {
                            ui.small(self.lang.img_jxl_lossless_hint);
                        }
                    }
                }
                // ICO sub-options
                if self.format_choisi.to_uppercase() == "ICO" {
                    ui.separator();
                    ui.label(self.lang.img_ico_sizes);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.ico_size_16, "16×16");
                        ui.checkbox(&mut self.ico_size_32, "32×32");
                        ui.checkbox(&mut self.ico_size_64, "64×64");
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.ico_size_128, "128×128");
                        ui.checkbox(&mut self.ico_size_256, "256×256");
                        ui.checkbox(&mut self.ico_size_512, "512×512");
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.ico_size_custom, self.lang.img_ico_custom);
                        ui.add_enabled(
                            self.ico_size_custom,
                            egui::TextEdit::singleline(&mut self.ico_custom_w)
                                .desired_width(50.0)
                                .hint_text("W"),
                        );
                        ui.label("×");
                        ui.add_enabled(
                            self.ico_size_custom,
                            egui::TextEdit::singleline(&mut self.ico_custom_h)
                                .desired_width(50.0)
                                .hint_text("H"),
                        );
                    });
                    ui.small(self.lang.img_ico_hint);
                }
            }
            "resize" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("ifmt_resize")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in ["exr", "gif", "ico", "jpg", "jxl", "png", "tiff", "webp"] {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
                if ui
                    .checkbox(&mut self.save_image_format, self.lang.save_format)
                    .changed()
                {
                    self.save_config();
                }
                ui.separator();
                ui.label(self.lang.img_resize_px);
                ui.horizontal(|ui| {
                    ui.label(self.lang.img_width);
                    ui.text_edit_singleline(&mut self.resize_width);
                    ui.label(self.lang.img_height);
                    ui.text_edit_singleline(&mut self.resize_height);
                });
                ui.label(self.lang.img_andor);
                ui.horizontal(|ui| {
                    ui.label(self.lang.img_max_size);
                    ui.text_edit_singleline(&mut self.resize_max_kb);
                });
            }
            "rotate" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.angle_label);
                    egui::ComboBox::from_id_salt("rot_angle")
                        .selected_text(format!("{}°", self.rotation_angle))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.rotation_angle, 90, "90°");
                            ui.selectable_value(&mut self.rotation_angle, 180, "180°");
                            ui.selectable_value(&mut self.rotation_angle, 270, "270°");
                        });
                });
            }
            "crop" => {
                ui.label(self.lang.img_coordinates);
                ui.horizontal(|ui| {
                    ui.label("X:");
                    ui.add(egui::Slider::new(&mut self.crop_x, 0..=100));
                    ui.label("Y:");
                    ui.add(egui::Slider::new(&mut self.crop_y, 0..=100));
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.img_width);
                    ui.add(egui::Slider::new(&mut self.crop_width, 1..=100));
                    ui.label(self.lang.img_height);
                    ui.add(egui::Slider::new(&mut self.crop_height, 1..=100));
                });
            }
            "watermark" => {
                ui.label(self.lang.img_watermark_hint);
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_text);
                    ui.text_edit_singleline(&mut self.img_wm_texte);
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_size);
                    ui.add(
                        egui::Slider::new(&mut self.img_wm_taille, 12.0..=120.0).fixed_decimals(0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.doc_opacity);
                    ui.add(
                        egui::Slider::new(&mut self.img_wm_opacite, 0.05..=1.0).fixed_decimals(2),
                    );
                });
            }
            "meme" => {
                ui.label(self.lang.img_meme_hint);
                ui.horizontal(|ui| {
                    ui.label(self.lang.img_top_text);
                    ui.text_edit_singleline(&mut self.img_meme_top);
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.img_bottom_text);
                    ui.text_edit_singleline(&mut self.img_meme_bottom);
                });
            }
            "upscale" => {
                ui.label(self.lang.img_upscale_hint);
                ui.horizontal(|ui| {
                    ui.label(self.lang.img_factor);
                    egui::ComboBox::from_id_salt("upscale_factor")
                        .selected_text(format!("{}x", self.img_upscale_factor))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.img_upscale_factor, 2, "2x");
                            ui.selectable_value(&mut self.img_upscale_factor, 3, "3x");
                            ui.selectable_value(&mut self.img_upscale_factor, 4, "4x");
                            ui.selectable_value(&mut self.img_upscale_factor, 8, "8x");
                        });
                });
            }
            "exif" => self.ui_exif(ui),
            "html_to_image" => {
                ui.label(self.lang.img_html_hint1);
                ui.small(self.lang.img_html_hint2);
            }
            _ => {}
        }
    }

    fn ui_exif(&mut self, ui: &mut egui::Ui) {
        ui.label(self.lang.img_exif_hint);
        let Some(file) = self.current_files.first() else {
            return;
        };
        if self.img_exif.as_ref().is_none_or(|(path, _)| path != file) {
            self.img_exif = Some((file.clone(), modules::pic::lire_exif(file)));
        }
        let Some((path, tags)) = &self.img_exif else {
            return;
        };
        if let Some(name) = path.file_name() {
            ui.strong(name.to_string_lossy());
        }
        if tags.is_empty() {
            ui.label(self.lang.img_exif_none);
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("exif_tags")
            .max_height(220.0)
            .show(ui, |ui| {
                for tag in tags {
                    ui.add(egui::Label::new(tag).truncate());
                }
            });
    }
}
