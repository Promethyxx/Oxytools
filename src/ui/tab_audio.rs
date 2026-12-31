use super::*;
#[cfg(feature = "full")]
use crate::choices::AudioAction;

impl OxytoolsApp {
    pub(super) fn ui_audio(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os = "android")]
        self.ui_action_button(ui);
        match self.audio.action {
            AudioAction::Convert => {
                // Detect codec when files are loaded
                if let Some(f) = self.current_files.first()
                    && ui.button(self.lang.audio_detect_codec).clicked()
                {
                    let codec = modules::audio::detecter_extension(f);
                    let fmts = modules::audio::formats_compatibles(&codec);
                    self.audio.formats_dispo = fmts.iter().map(|s| s.to_string()).collect();
                    crate::log_info(&format!(
                        "Audio: codec detected='{}' | formats compatibles={:?}",
                        codec, self.audio.formats_dispo
                    ));
                    self.audio.codec_detecte = Some((f.clone(), codec));
                }
                if let Some((file, codec)) = &self.audio.codec_detecte
                    && self.current_files.first() == Some(file)
                {
                    ui.label(if codec.is_empty() { "?" } else { codec });
                }
                if !self.audio.formats_dispo.contains(&self.format_choisi) {
                    self.format_choisi = "mp3".into();
                }
                ui.horizontal(|ui| {
                    ui.label(self.lang.format_label);
                    egui::ComboBox::from_id_salt("afmt")
                        .selected_text(&self.format_choisi)
                        .show_ui(ui, |ui| {
                            let names = self.audio.formats_dispo.iter().map(String::as_str);
                            for f in crate::lang::by_name(names) {
                                ui.selectable_value(&mut self.format_choisi, f.into(), f);
                            }
                        });
                });
                // WAV is uncompressed: there is no quality to choose.
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.audio.keep_quality && self.format_choisi != "wav",
                            egui::Slider::new(&mut self.audio.qualite, 0..=9)
                                .text(self.lang.audio_vbr_slider),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                    if ui
                        .checkbox(&mut self.audio.keep_quality, self.lang.keep_quality)
                        .changed()
                    {
                        self.save_config();
                    }
                });
                self.ui_volume(ui);
                if ui
                    .checkbox(&mut self.audio.save_format, self.lang.save_format)
                    .changed()
                {
                    self.save_config();
                }
            }
            AudioAction::Extract => {
                ui.label(self.lang.audio_extract_hint1);
                ui.label(self.lang.audio_extract_hint2);
            }
            AudioAction::Check => {
                ui.label(self.lang.audio_check_hint);
            }
            AudioAction::Volume => {
                ui.label(self.lang.audio_volume_hint);
                self.ui_volume(ui);
            }
        }
    }

    fn ui_volume(&mut self, ui: &mut egui::Ui) {
        if super::loudness_row(
            ui,
            self.lang.loudness_normalize,
            &mut self.audio.normalize,
            &mut self.audio.broadcast,
        ) {
            self.save_config();
        }
        let manual = !self.audio.normalize;
        ui.add_enabled_ui(manual, |ui| self.ui_volume_percent(ui));
    }

    fn ui_volume_percent(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let slider = egui::Slider::new(&mut self.audio.volume, 1..=500)
                .logarithmic(true)
                .suffix(" %")
                .text(self.lang.audio_volume);
            let mut changed = ui.add(slider).changed();
            if ui.button("↺").clicked() {
                self.audio.volume = 100;
                changed = true;
            }
            let limiter = egui::Checkbox::new(&mut self.audio.limiter, self.lang.audio_limiter);
            if ui.add_enabled(self.audio.volume > 100, limiter).changed() || changed {
                self.save_config();
            }
        });
    }
}
