use super::*;

impl OxytoolsApp {
    pub(super) fn ui_video(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.lang.action_label);
            egui::ComboBox::from_id_salt("video_action")
                .selected_text(self.lang.doc_convert)
                .show_ui(ui, |ui| {
                    let _ = ui.selectable_label(true, self.lang.doc_convert);
                });
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(self.lang.format_label);
            egui::ComboBox::from_id_salt("vfmt")
                .selected_text(&self.format_choisi)
                .show_ui(ui, |ui| {
                    for f in ["mkv", "mp4", "webm"] {
                        ui.selectable_value(&mut self.format_choisi, f.into(), f);
                    }
                });
            if ui
                .checkbox(&mut self.copie_flux, self.lang.video_stream_copy)
                .changed()
            {
                self.save_config();
            }
        });
        // Codec/acceleration have no effect in stream copy mode
        // (-c copy keeps the source codec as is).
        ui.add_enabled_ui(!self.copie_flux, |ui| {
            let dispo = modules::video::codecs_et_accelerations_disponibles();
            ui.horizontal(|ui| {
                ui.label(self.lang.video_codec_label);
                egui::ComboBox::from_id_salt("vcodec")
                    .selected_text(&self.video_codec)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.video_codec, "auto".into(), "auto")
                            .changed()
                        {
                            self.save_config();
                        }
                        for (codec, _) in &dispo {
                            if ui
                                .selectable_value(&mut self.video_codec, codec.to_string(), *codec)
                                .changed()
                            {
                                self.save_config();
                            }
                        }
                    });
            });
            // List of accelerations actually usable for the selected codec
            // (or the union of all if "auto"), never offering an option
            // bound to fail on this machine.
            let accels_pour_codec: Vec<&str> = if self.video_codec == "auto" {
                let mut tous: Vec<&str> =
                    dispo.iter().flat_map(|(_, a)| a.iter().copied()).collect();
                tous.sort();
                tous.dedup();
                tous
            } else {
                dispo
                    .iter()
                    .find(|(c, _)| *c == self.video_codec)
                    .map(|(_, a)| a.clone())
                    .unwrap_or_else(|| vec!["software"])
            };
            ui.horizontal(|ui| {
                ui.label(self.lang.video_accel_label);
                egui::ComboBox::from_id_salt("vaccel")
                    .selected_text(&self.video_accel)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.video_accel, "auto".into(), "auto")
                            .changed()
                        {
                            self.save_config();
                        }
                        for accel in &accels_pour_codec {
                            if ui
                                .selectable_value(&mut self.video_accel, accel.to_string(), *accel)
                                .changed()
                            {
                                self.save_config();
                            }
                        }
                    });
            });
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !self.keep_quality_video,
                    egui::Slider::new(&mut self.video_speed, 0..=8)
                        .text(self.lang.video_quality_slider),
                )
                .changed()
            {
                self.save_config();
            }
            if ui
                .checkbox(&mut self.keep_quality_video, self.lang.keep_quality)
                .changed()
            {
                self.save_config();
            }
        });
        if ui
            .checkbox(&mut self.save_video_format, self.lang.save_format)
            .changed()
        {
            self.save_config();
        }
    }
}
