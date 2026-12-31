use super::*;
#[cfg(feature = "full")]
use crate::choices::{RateMode, VideoAction};

impl OxytoolsApp {
    pub(super) fn ui_video(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os = "android")]
        self.ui_action_button(ui);
        match self.video.action {
            VideoAction::Trim => {
                self.video_format_row(ui, &["mkv", "mp4", "webm", "mov", "ts"]);
                ui.horizontal(|ui| {
                    ui.label(self.lang.video_trim_start);
                    ui.text_edit_singleline(&mut self.video.trim_start);
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.video_trim_end);
                    ui.text_edit_singleline(&mut self.video.trim_end);
                });
            }
            VideoAction::Merge => {
                self.video_format_row(ui, &["mkv", "mp4", "webm", "mov", "ts"]);
                ui.label(self.lang.video_merge_hint);
            }
            VideoAction::Mux => {
                ui.label(self.lang.video_mux_hint);
            }
            VideoAction::SubExtract => {
                ui.label(self.lang.video_sub_extract_hint);
            }
            VideoAction::SubBurn => {
                self.video_format_row(ui, &["mkv", "mp4", "webm"]);
                ui.label(self.lang.video_sub_burn_hint);
            }
            VideoAction::SubConvert => self.ui_sub_convert(ui),
            VideoAction::Thumbnail => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.video_thumb_time);
                    ui.text_edit_singleline(&mut self.video.thumb_time);
                });
            }
            VideoAction::Check => {
                ui.label(self.lang.video_check_hint);
            }
            _ => self.ui_video_convert(ui),
        }
    }

    fn ui_sub_convert(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.lang.format_label);
            let same = self.lang.sub_same_format;
            egui::ComboBox::from_id_salt("sub_format")
                .selected_text(if self.video.sub_format.is_empty() {
                    same
                } else {
                    &self.video.sub_format
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.video.sub_format, String::new(), same);
                    for f in modules::subtitle::FORMATS {
                        ui.selectable_value(&mut self.video.sub_format, f.into(), f);
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label(self.lang.sub_offset);
            ui.add(
                egui::DragValue::new(&mut self.video.sub_offset)
                    .speed(0.1)
                    .fixed_decimals(3)
                    .suffix(" s"),
            );
        });
        ui.label(self.lang.video_sub_convert_hint);
    }

    fn video_format_row(&mut self, ui: &mut egui::Ui, formats: &[&str]) {
        self.keep_format_among(formats);
        ui.horizontal(|ui| {
            ui.label(self.lang.format_label);
            egui::ComboBox::from_id_salt("vfmt")
                .selected_text(&self.format_choisi)
                .show_ui(ui, |ui| {
                    for f in crate::lang::by_name(formats.iter().copied()) {
                        ui.selectable_value(&mut self.format_choisi, f.into(), f);
                    }
                });
        });
    }

    /// The format may come from another action or tab which offered more of them.
    fn keep_format_among(&mut self, formats: &[&str]) {
        if let Some(first) = formats.first()
            && !formats.contains(&self.format_choisi.as_str())
        {
            self.format_choisi = (*first).into();
        }
    }

    fn ui_video_convert(&mut self, ui: &mut egui::Ui) {
        const FORMATS: [&str; 7] = ["mkv", "mp4", "webm", "mov", "ts", "avi", "gif"];
        self.keep_format_among(&FORMATS);
        ui.horizontal(|ui| {
            ui.label(self.lang.format_label);
            egui::ComboBox::from_id_salt("vfmt")
                .selected_text(&self.format_choisi)
                .show_ui(ui, |ui| {
                    for f in crate::lang::by_name(FORMATS) {
                        ui.selectable_value(&mut self.format_choisi, f.into(), f);
                    }
                });
            if ui
                .checkbox(&mut self.video.copie_flux, self.lang.video_stream_copy)
                .changed()
            {
                self.save_config();
            }
        });
        // Codec/acceleration have no effect in stream copy mode
        // (-c copy keeps the source codec as is).
        ui.add_enabled_ui(!self.video.copie_flux, |ui| {
            let conteneur = modules::video::codecs_pour_conteneur(&self.format_choisi);
            let mut dispo = modules::video::codecs_et_accelerations_disponibles();
            dispo.retain(|(codec, _)| conteneur.contains(codec));
            if self.video.codec != "auto" && !conteneur.contains(&self.video.codec.as_str()) {
                self.video.codec = "auto".into();
            }
            ui.horizontal(|ui| {
                ui.label(self.lang.video_codec_label);
                egui::ComboBox::from_id_salt("vcodec")
                    .selected_text(&self.video.codec)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.video.codec, "auto".into(), "auto")
                            .changed()
                        {
                            self.save_config();
                        }
                        for codec in crate::lang::by_name(dispo.iter().map(|(codec, _)| *codec)) {
                            if ui
                                .selectable_value(&mut self.video.codec, codec.to_string(), codec)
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
            let accels_pour_codec: Vec<&str> = if self.video.codec == "auto" {
                let mut tous: Vec<&str> =
                    dispo.iter().flat_map(|(_, a)| a.iter().copied()).collect();
                tous.sort();
                tous.dedup();
                tous
            } else {
                dispo
                    .iter()
                    .find(|(c, _)| *c == self.video.codec)
                    .map(|(_, a)| a.clone())
                    .unwrap_or_else(|| vec!["software"])
            };
            ui.horizontal(|ui| {
                ui.label(self.lang.video_accel_label);
                egui::ComboBox::from_id_salt("vaccel")
                    .selected_text(&self.video.accel)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_value(&mut self.video.accel, "auto".into(), "auto")
                            .changed()
                        {
                            self.save_config();
                        }
                        for accel in crate::lang::by_name(accels_pour_codec.iter().copied()) {
                            if ui
                                .selectable_value(&mut self.video.accel, accel.to_string(), accel)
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
                    !self.video.keep_quality,
                    egui::Slider::new(&mut self.video.speed, 0..=8)
                        .text(self.lang.video_quality_slider),
                )
                .changed()
            {
                self.save_config();
            }
            if ui
                .checkbox(&mut self.video.keep_quality, self.lang.keep_quality)
                .changed()
            {
                self.save_config();
            }
        });
        ui.add_enabled_ui(!self.video.copie_flux, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.lang.video_rate_label);
                egui::ComboBox::from_id_salt("vrate")
                    .selected_text(match self.video.rate_mode {
                        RateMode::Crf => self.lang.video_rate_crf,
                        RateMode::Bitrate => self.lang.video_rate_bitrate,
                        _ => self.lang.video_rate_preset,
                    })
                    .show_ui(ui, |ui| {
                        let mut modes = [
                            (RateMode::Preset, self.lang.video_rate_preset),
                            (RateMode::Crf, self.lang.video_rate_crf),
                            (RateMode::Bitrate, self.lang.video_rate_bitrate),
                        ];
                        crate::lang::sort_options(self.lang_id, &mut modes);
                        for (cle, texte) in modes {
                            if ui
                                .selectable_value(&mut self.video.rate_mode, cle, texte)
                                .changed()
                            {
                                self.save_config();
                            }
                        }
                    });
            });
            match self.video.rate_mode {
                RateMode::Crf => {
                    if ui
                        .add(
                            egui::Slider::new(&mut self.video.crf, 0..=51)
                                .text(self.lang.video_crf_slider),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                }
                RateMode::Bitrate => {
                    ui.horizontal(|ui| {
                        ui.label(self.lang.video_bitrate_label);
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.video.bitrate)
                                    .range(100..=100_000)
                                    .speed(50),
                            )
                            .changed()
                        {
                            self.save_config();
                        }
                    });
                }
                _ => {}
            }
            ui.horizontal(|ui| {
                ui.label(self.lang.video_height_label);
                egui::ComboBox::from_id_salt("vheight")
                    .selected_text(if self.video.height == 0 {
                        self.lang.video_height_original.to_string()
                    } else {
                        format!("{}p", self.video.height)
                    })
                    .show_ui(ui, |ui| {
                        for h in [0u32, 2160, 1440, 1080, 720, 480] {
                            let texte = if h == 0 {
                                self.lang.video_height_original.to_string()
                            } else {
                                format!("{h}p")
                            };
                            if ui
                                .selectable_value(&mut self.video.height, h, texte)
                                .changed()
                            {
                                self.save_config();
                            }
                        }
                    });
            });
            if ui
                .checkbox(&mut self.video.tonemap, self.lang.video_tonemap)
                .changed()
            {
                self.save_config();
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.lang.video_audio_langs);
            if ui
                .text_edit_singleline(&mut self.video.audio_langs)
                .changed()
            {
                self.save_config();
            }
        });
        if ui
            .checkbox(&mut self.video.no_subs, self.lang.video_no_subs)
            .changed()
        {
            self.save_config();
        }
        if super::loudness_row(
            ui,
            self.lang.loudness_normalize,
            &mut self.video.normalize,
            &mut self.video.broadcast,
        ) {
            self.save_config();
        }
        if ui
            .checkbox(&mut self.video.save_format, self.lang.save_format)
            .changed()
        {
            self.save_config();
        }
        egui::CollapsingHeader::new(self.lang.video_cmd_preview).show(ui, |ui| {
            let input = self
                .current_files
                .first()
                .cloned()
                .unwrap_or_else(|| std::path::PathBuf::from("input"));
            let output = std::path::PathBuf::from(format!(
                "output_oxytools.{}",
                self.format_choisi.to_lowercase()
            ));
            let opts = modules::video::ConvertOpts {
                rate_mode: self.video.rate_mode,
                crf: self.video.crf,
                bitrate_kbps: self.video.bitrate,
                height: self.video.height,
                tonemap: self.video.tonemap,
                audio_langs: self.video.audio_langs.clone(),
                no_subs: self.video.no_subs,
                normalize: self
                    .video
                    .normalize
                    .then(|| modules::loudness::target(self.video.broadcast)),
                loudness: Vec::new(),
            };
            let ligne = modules::video::apercu_commande(
                &input,
                &output,
                self.video.copie_flux,
                self.video.speed,
                &self.video.codec,
                &self.video.accel,
                self.video.keep_quality,
                &opts,
            );
            ui.add(egui::Label::new(egui::RichText::new(ligne).monospace()).selectable(true));
        });
    }
}
