use super::*;
use crate::choices::{ImageAction, JxlMode};

impl OxytoolsApp {
    pub(crate) fn ui_image(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os = "android")]
        self.ui_action_button(ui);
        match self.core.image.action {
            ImageAction::Convert => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.format_label);
                    egui::ComboBox::from_id_salt("ifmt")
                        .selected_text(&self.core.selection.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in [
                                "exr", "gif", "ico", "jpg", "jxl", "pdf", "png", "tiff", "webp",
                            ] {
                                ui.selectable_value(
                                    &mut self.core.selection.format_choisi,
                                    f.into(),
                                    f,
                                );
                            }
                        });
                });
                if ui
                    .checkbox(&mut self.core.image.save_format, self.core.lang.save_format)
                    .changed()
                {
                    self.core.save_config();
                }
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            // Only JPEG and WebP can be lossy
                            !self.core.image.keep_quality
                                && matches!(
                                    self.core.selection.format_choisi.as_str(),
                                    "" | "jpg" | "webp"
                                ),
                            egui::Slider::new(&mut self.core.image.ratio, 1..=10)
                                .text(self.core.lang.img_quality_slider),
                        )
                        .changed()
                    {
                        self.core.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut self.core.image.keep_quality,
                            self.core.lang.keep_quality,
                        )
                        .changed()
                    {
                        self.core.save_config();
                    }
                });
                // Output size (optional, for all formats)
                if self.core.selection.format_choisi.to_uppercase() != "ICO" {
                    ui.separator();
                    ui.label(self.core.lang.img_output_size);
                    ui.horizontal(|ui| {
                        ui.label("W:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.core.image.resize_width)
                                .desired_width(60.0)
                                .hint_text("px"),
                        );
                        ui.label("H:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.core.image.resize_height)
                                .desired_width(60.0)
                                .hint_text("px"),
                        );
                    });
                }
                // JXL sub-options
                if self.core.selection.format_choisi.to_uppercase() == "JXL" {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(self.core.lang.img_jxl_mode);
                        egui::ComboBox::from_id_salt("jxl_mode")
                            .selected_text(match self.core.image.jxl_mode {
                                JxlMode::Folder => self.core.lang.img_jxl_folder,
                                JxlMode::Pivot => self.core.lang.img_jxl_pivot,
                                _ => self.core.lang.img_jxl_lossless,
                            })
                            .show_ui(ui, |ui| {
                                let mut modes = [
                                    (JxlMode::Lossless, self.core.lang.img_jxl_lossless),
                                    (JxlMode::Folder, self.core.lang.img_jxl_folder),
                                    (JxlMode::Pivot, self.core.lang.img_jxl_pivot),
                                ];
                                crate::lang::sort_options(self.core.lang_id, &mut modes);
                                for (id, label) in modes {
                                    ui.selectable_value(&mut self.core.image.jxl_mode, id, label);
                                }
                            });
                    });
                    match self.core.image.jxl_mode {
                        JxlMode::Folder => {
                            ui.small(self.core.lang.img_jxl_folder_hint);
                        }
                        JxlMode::Pivot => {
                            ui.small(self.core.lang.img_jxl_pivot_hint);
                        }
                        _ => {
                            ui.small(self.core.lang.img_jxl_lossless_hint);
                        }
                    }
                }
                // ICO sub-options
                if self.core.selection.format_choisi.to_uppercase() == "ICO" {
                    ui.separator();
                    ui.label(self.core.lang.img_ico_sizes);
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.core.image.ico_size_16, "16×16");
                        ui.checkbox(&mut self.core.image.ico_size_32, "32×32");
                        ui.checkbox(&mut self.core.image.ico_size_64, "64×64");
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.core.image.ico_size_128, "128×128");
                        ui.checkbox(&mut self.core.image.ico_size_256, "256×256");
                        ui.checkbox(&mut self.core.image.ico_size_512, "512×512");
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(
                            &mut self.core.image.ico_size_custom,
                            self.core.lang.img_ico_custom,
                        );
                        ui.add_enabled(
                            self.core.image.ico_size_custom,
                            egui::TextEdit::singleline(&mut self.core.image.ico_custom_w)
                                .desired_width(50.0)
                                .hint_text("W"),
                        );
                        ui.label("×");
                        ui.add_enabled(
                            self.core.image.ico_size_custom,
                            egui::TextEdit::singleline(&mut self.core.image.ico_custom_h)
                                .desired_width(50.0)
                                .hint_text("H"),
                        );
                    });
                    ui.small(self.core.lang.img_ico_hint);
                }
            }
            ImageAction::Resize => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.format_label);
                    egui::ComboBox::from_id_salt("ifmt_resize")
                        .selected_text(&self.core.selection.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in ["exr", "gif", "ico", "jpg", "jxl", "png", "tiff", "webp"] {
                                ui.selectable_value(
                                    &mut self.core.selection.format_choisi,
                                    f.into(),
                                    f,
                                );
                            }
                        });
                });
                if ui
                    .checkbox(&mut self.core.image.save_format, self.core.lang.save_format)
                    .changed()
                {
                    self.core.save_config();
                }
                ui.separator();
                ui.label(self.core.lang.img_resize_px);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.img_width);
                    ui.text_edit_singleline(&mut self.core.image.resize_width);
                    ui.label(self.core.lang.img_height);
                    ui.text_edit_singleline(&mut self.core.image.resize_height);
                });
                ui.label(self.core.lang.img_andor);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.img_max_size);
                    ui.text_edit_singleline(&mut self.core.image.resize_max_kb);
                });
            }
            ImageAction::Rotate => {
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.angle_label);
                    egui::ComboBox::from_id_salt("rot_angle")
                        .selected_text(format!("{}°", self.core.image.rotation_angle))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.core.image.rotation_angle, 90, "90°");
                            ui.selectable_value(&mut self.core.image.rotation_angle, 180, "180°");
                            ui.selectable_value(&mut self.core.image.rotation_angle, 270, "270°");
                        });
                });
            }
            ImageAction::Crop => {
                ui.label(self.core.lang.img_coordinates);
                ui.horizontal(|ui| {
                    ui.label("X:");
                    ui.add(egui::Slider::new(&mut self.core.image.crop_x, 0..=100));
                    ui.label("Y:");
                    ui.add(egui::Slider::new(&mut self.core.image.crop_y, 0..=100));
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.img_width);
                    ui.add(egui::Slider::new(&mut self.core.image.crop_width, 1..=100));
                    ui.label(self.core.lang.img_height);
                    ui.add(egui::Slider::new(&mut self.core.image.crop_height, 1..=100));
                });
            }
            ImageAction::Watermark => {
                ui.label(self.core.lang.img_watermark_hint);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_text);
                    ui.text_edit_singleline(&mut self.core.image.wm_texte);
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_size);
                    ui.add(
                        egui::Slider::new(&mut self.core.image.wm_taille, 12.0..=120.0)
                            .fixed_decimals(0),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.doc_opacity);
                    ui.add(
                        egui::Slider::new(&mut self.core.image.wm_opacite, 0.05..=1.0)
                            .fixed_decimals(2),
                    );
                });
            }
            ImageAction::Meme => {
                ui.label(self.core.lang.img_meme_hint);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.img_top_text);
                    ui.text_edit_singleline(&mut self.core.image.meme_top);
                });
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.img_bottom_text);
                    ui.text_edit_singleline(&mut self.core.image.meme_bottom);
                });
            }
            ImageAction::Upscale => {
                ui.label(self.core.lang.img_upscale_hint);
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.img_factor);
                    egui::ComboBox::from_id_salt("upscale_factor")
                        .selected_text(format!("{}x", self.core.image.upscale_factor))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut self.core.image.upscale_factor, 2, "2x");
                            ui.selectable_value(&mut self.core.image.upscale_factor, 3, "3x");
                            ui.selectable_value(&mut self.core.image.upscale_factor, 4, "4x");
                            ui.selectable_value(&mut self.core.image.upscale_factor, 8, "8x");
                        });
                });
            }
            ImageAction::Exif => self.ui_exif(ui),
            ImageAction::HtmlToImage => {
                ui.label(self.core.lang.img_html_hint1);
                ui.small(self.core.lang.img_html_hint2);
            }
        }
    }

    fn ui_exif(&mut self, ui: &mut egui::Ui) {
        ui.label(self.core.lang.img_exif_hint);
        let Some(file) = self.core.selection.current_files.first() else {
            return;
        };
        if self
            .core
            .image
            .exif
            .as_ref()
            .is_none_or(|(path, _)| path != file)
        {
            self.core.image.exif = Some((file.clone(), modules::pic::lire_exif(file)));
        }
        let Some((path, tags)) = &self.core.image.exif else {
            return;
        };
        if let Some(name) = path.file_name() {
            ui.strong(name.to_string_lossy());
        }
        if tags.is_empty() {
            ui.label(self.core.lang.img_exif_none);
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
