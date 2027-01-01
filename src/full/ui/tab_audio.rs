use super::*;
#[cfg(feature = "full")]
use crate::choices::AudioAction;

impl OxytoolsApp {
    pub(crate) fn ui_audio(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os = "android")]
        self.ui_action_button(ui);
        match self.core.full.audio.action {
            AudioAction::Convert => {
                // Detect codec when files are loaded
                if let Some(f) = self.core.selection.current_files.first()
                    && ui.button(self.core.lang.audio_detect_codec).clicked()
                {
                    let codec = modules::audio::detecter_extension(f);
                    let fmts = modules::audio::formats_compatibles(&codec);
                    self.core.full.audio.formats_dispo =
                        fmts.iter().map(|s| s.to_string()).collect();
                    crate::log_info(&format!(
                        "Audio: codec detected='{}' | formats compatibles={:?}",
                        codec, self.core.full.audio.formats_dispo
                    ));
                    self.core.full.audio.codec_detecte = Some((f.clone(), codec));
                }
                if let Some((file, codec)) = &self.core.full.audio.codec_detecte
                    && self.core.selection.current_files.first() == Some(file)
                {
                    ui.label(if codec.is_empty() { "?" } else { codec });
                }
                if !self
                    .core
                    .full
                    .audio
                    .formats_dispo
                    .contains(&self.core.selection.format_choisi)
                {
                    self.core.selection.format_choisi = "mp3".into();
                }
                ui.horizontal(|ui| {
                    ui.label(self.core.lang.format_label);
                    egui::ComboBox::from_id_salt("afmt")
                        .selected_text(&self.core.selection.format_choisi)
                        .show_ui(ui, |ui| {
                            let names = self
                                .core
                                .full
                                .audio
                                .formats_dispo
                                .iter()
                                .map(String::as_str);
                            for f in crate::lang::by_name(names) {
                                ui.selectable_value(
                                    &mut self.core.selection.format_choisi,
                                    f.into(),
                                    f,
                                );
                            }
                        });
                });
                // WAV is uncompressed: there is no quality to choose.
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !self.core.full.audio.keep_quality
                                && self.core.selection.format_choisi != "wav",
                            egui::Slider::new(&mut self.core.full.audio.qualite, 0..=9)
                                .text(self.core.lang.audio_vbr_slider),
                        )
                        .changed()
                    {
                        self.core.save_config();
                    }
                    if ui
                        .checkbox(
                            &mut self.core.full.audio.keep_quality,
                            self.core.lang.keep_quality,
                        )
                        .changed()
                    {
                        self.core.save_config();
                    }
                });
                self.ui_volume(ui);
                if ui
                    .checkbox(
                        &mut self.core.full.audio.save_format,
                        self.core.lang.save_format,
                    )
                    .changed()
                {
                    self.core.save_config();
                }
            }
            AudioAction::Extract => {
                ui.label(self.core.lang.audio_extract_hint1);
                ui.label(self.core.lang.audio_extract_hint2);
            }
            AudioAction::Check => {
                ui.label(self.core.lang.audio_check_hint);
            }
            AudioAction::Volume => {
                ui.label(self.core.lang.audio_volume_hint);
                self.ui_volume(ui);
            }
        }
    }

    fn ui_volume(&mut self, ui: &mut egui::Ui) {
        if super::loudness_row(
            ui,
            self.core.lang.loudness_normalize,
            &mut self.core.full.audio.normalize,
            &mut self.core.full.audio.broadcast,
        ) {
            self.core.save_config();
        }
        let manual = !self.core.full.audio.normalize;
        ui.add_enabled_ui(manual, |ui| self.ui_volume_percent(ui));
    }

    fn ui_volume_percent(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let slider = egui::Slider::new(&mut self.core.full.audio.volume, 1..=500)
                .logarithmic(true)
                .suffix(" %")
                .text(self.core.lang.audio_volume);
            let mut changed = ui.add(slider).changed();
            if ui.button("↺").clicked() {
                self.core.full.audio.volume = 100;
                changed = true;
            }
            let limiter = egui::Checkbox::new(
                &mut self.core.full.audio.limiter,
                self.core.lang.audio_limiter,
            );
            if ui
                .add_enabled(self.core.full.audio.volume > 100, limiter)
                .changed()
                || changed
            {
                self.core.save_config();
            }
        });
    }
}
