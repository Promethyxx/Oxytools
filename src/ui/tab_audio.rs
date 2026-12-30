use super::*;

impl OxytoolsApp {
    pub(super) fn ui_audio(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.lang.action_label);
            #[cfg_attr(not(feature = "screenshots"), allow(unused_variables))]
            let action = egui::ComboBox::from_id_salt("audio_action")
                .selected_text(super::tab_workflow::action_label(
                    self.lang,
                    ModuleType::Audio,
                    &self.audio_action,
                ))
                .show_ui(ui, |ui| {
                    let mut actions = [
                        ("Convert", self.lang.doc_convert),
                        ("extract", self.lang.audio_extract),
                        ("volume", self.lang.audio_volume),
                        ("check", self.lang.audio_check),
                    ];
                    crate::lang::sort_options(self.lang_id, &mut actions);
                    for (id, label) in actions {
                        ui.selectable_value(&mut self.audio_action, id.into(), label);
                    }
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
                            let names = self.audio_formats_dispo.iter().map(String::as_str);
                            for f in crate::lang::by_name(names) {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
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
                self.ui_volume(ui);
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
            "check" => {
                ui.label(self.lang.audio_check_hint);
            }
            "volume" => {
                ui.label(self.lang.audio_volume_hint);
                self.ui_volume(ui);
            }
            _ => {}
        }
    }

    fn ui_volume(&mut self, ui: &mut egui::Ui) {
        if super::loudness_row(
            ui,
            self.lang.loudness_normalize,
            &mut self.audio_normalize,
            &mut self.audio_broadcast,
        ) {
            self.save_config();
        }
        let manual = !self.audio_normalize;
        ui.add_enabled_ui(manual, |ui| self.ui_volume_percent(ui));
    }

    fn ui_volume_percent(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let slider = egui::Slider::new(&mut self.audio_volume, 1..=500)
                .logarithmic(true)
                .suffix(" %")
                .text(self.lang.audio_volume);
            let mut changed = ui.add(slider).changed();
            if ui.button("↺").clicked() {
                self.audio_volume = 100;
                changed = true;
            }
            let limiter = egui::Checkbox::new(&mut self.audio_limiter, self.lang.audio_limiter);
            if ui.add_enabled(self.audio_volume > 100, limiter).changed() || changed {
                self.save_config();
            }
        });
    }
}
