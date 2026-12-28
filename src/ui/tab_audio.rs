use super::*;

impl OxytoolsApp {
    pub(super) fn ui_audio(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.lang.action_label);
            #[cfg_attr(not(feature = "screenshots"), allow(unused_variables))]
            let action = egui::ComboBox::from_id_salt("audio_action")
                .selected_text(match self.audio_action.as_str() {
                    "extract" => self.lang.audio_extract,
                    _ => self.lang.doc_convert,
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.audio_action,
                        "extract".into(),
                        self.lang.audio_extract,
                    );
                    ui.selectable_value(
                        &mut self.audio_action,
                        "Convert".into(),
                        self.lang.doc_convert,
                    );
                });
            #[cfg(feature = "screenshots")]
            self.open_shot_combo(ui.ctx(), &action.response);
        });
        ui.separator();
        match self.audio_action.as_str() {
            "Convert" => {
                // Detect codec when files are loaded
                if let Some(f) = self.current_files.first()
                    && ui.button(self.lang.audio_detect_codec).clicked()
                {
                    let codec = modules::audio::detecter_extension(f);
                    let fmts = modules::audio::formats_compatibles(&codec);
                    self.audio_formats_dispo = fmts.iter().map(|s| s.to_string()).collect();
                    crate::log_info(&format!(
                        "Audio: codec detected='{}' | formats compatibles={:?}",
                        codec, self.audio_formats_dispo
                    ));
                    self.audio_codec_detecte = Some((f.clone(), codec));
                }
                if let Some((file, codec)) = &self.audio_codec_detecte
                    && self.current_files.first() == Some(file)
                {
                    ui.label(if codec.is_empty() { "?" } else { codec });
                }
                if !self.audio_formats_dispo.contains(&self.format_choisi) {
                    self.format_choisi = "mp3".into();
                }
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("afmt")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            for f in &self.audio_formats_dispo {
                                ui.selectable_value(&mut self.format_choisi, f.clone(), f.as_str());
                            }
                        });
                });
                // WAV is uncompressed: there is no quality to choose.
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.keep_quality_audio && self.format_choisi != "wav",
                            egui::Slider::new(&mut self.audio_qualite, 0..=9)
                                .text(self.lang.audio_vbr_slider),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                    if ui
                        .checkbox(&mut self.keep_quality_audio, self.lang.keep_quality)
                        .changed()
                    {
                        self.save_config();
                    }
                });
                if ui
                    .checkbox(&mut self.save_audio_format, self.lang.save_format)
                    .changed()
                {
                    self.save_config();
                }
            }
            "extract" => {
                ui.label(self.lang.audio_extract_hint1);
                ui.label(self.lang.audio_extract_hint2);
            }
            _ => {}
        }
    }
}
