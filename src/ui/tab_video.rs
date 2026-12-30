use super::*;

impl OxytoolsApp {
    pub(super) fn ui_video(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(self.lang.action_label);
            egui::ComboBox::from_id_salt("video_action")
                .selected_text(super::tab_workflow::action_label(
                    self.lang,
                    ModuleType::Video,
                    &self.video_action,
                ))
                .show_ui(ui, |ui| {
                    let mut actions = [
                        ("Convert", self.lang.doc_convert),
                        ("trim", self.lang.video_act_trim),
                        ("merge", self.lang.video_act_merge),
                        ("mux", self.lang.video_act_mux),
                        ("sub_extract", self.lang.video_act_sub_extract),
                        ("sub_burn", self.lang.video_act_sub_burn),
                        ("sub_convert", self.lang.video_act_sub_convert),
                        ("thumbnail", self.lang.video_act_thumbnail),
                        ("check", self.lang.audio_check),
                    ];
                    crate::lang::sort_options(self.lang_id, &mut actions);
                    for (cle, texte) in actions {
                        ui.selectable_value(&mut self.video_action, cle.into(), texte);
                    }
                });
        });
        ui.separator();
        match self.video_action.clone().as_str() {
            "trim" => {
                self.video_format_row(ui, &["mkv", "mp4", "webm", "mov", "ts"]);
                ui.horizontal(|ui| {
                    ui.label(self.lang.video_trim_start);
                    ui.text_edit_singleline(&mut self.video_trim_start);
                });
                ui.horizontal(|ui| {
                    ui.label(self.lang.video_trim_end);
                    ui.text_edit_singleline(&mut self.video_trim_end);
                });
            }
            "merge" => {
                self.video_format_row(ui, &["mkv", "mp4", "webm", "mov", "ts"]);
                ui.label(self.lang.video_merge_hint);
            }
            "mux" => {
                ui.label(self.lang.video_mux_hint);
            }
            "sub_extract" => {
                ui.label(self.lang.video_sub_extract_hint);
            }
            "sub_burn" => {
                self.video_format_row(ui, &["mkv", "mp4", "webm"]);
                ui.label(self.lang.video_sub_burn_hint);
            }
            "sub_convert" => self.ui_sub_convert(ui),
            "thumbnail" => {
                ui.horizontal(|ui| {
                    ui.label(self.lang.video_thumb_time);
                    ui.text_edit_singleline(&mut self.video_thumb_time);
                });
            }
            "check" => {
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
                .selected_text(if self.video_sub_format.is_empty() {
                    same
                } else {
                    &self.video_sub_format
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.video_sub_format, String::new(), same);
                    for f in modules::subtitle::FORMATS {
                        ui.selectable_value(&mut self.video_sub_format, f.into(), f);
                    }
                });
        });
        ui.horizontal(|ui| {
            ui.label(self.lang.sub_offset);
            ui.add(
                egui::DragValue::new(&mut self.video_sub_offset)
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
                .checkbox(&mut self.copie_flux, self.lang.video_stream_copy)
                .changed()
            {
                self.save_config();
            }
        });
        // Codec/acceleration have no effect in stream copy mode
        // (-c copy keeps the source codec as is).
        ui.add_enabled_ui(!self.copie_flux, |ui| {
            let conteneur = modules::video::codecs_pour_conteneur(&self.format_choisi);
            let mut dispo = modules::video::codecs_et_accelerations_disponibles();
            dispo.retain(|(codec, _)| conteneur.contains(codec));
            if self.video_codec != "auto" && !conteneur.contains(&self.video_codec.as_str()) {
                self.video_codec = "auto".into();
            }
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
                        for codec in crate::lang::by_name(dispo.iter().map(|(codec, _)| *codec)) {
                            if ui
                                .selectable_value(&mut self.video_codec, codec.to_string(), codec)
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
                        for accel in crate::lang::by_name(accels_pour_codec.iter().copied()) {
                            if ui
                                .selectable_value(&mut self.video_accel, accel.to_string(), accel)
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
        ui.add_enabled_ui(!self.copie_flux, |ui| {
            ui.horizontal(|ui| {
                ui.label(self.lang.video_rate_label);
                egui::ComboBox::from_id_salt("vrate")
                    .selected_text(match self.video_rate_mode.as_str() {
                        "crf" => self.lang.video_rate_crf,
                        "bitrate" => self.lang.video_rate_bitrate,
                        _ => self.lang.video_rate_preset,
                    })
                    .show_ui(ui, |ui| {
                        let mut modes = [
                            ("preset", self.lang.video_rate_preset),
                            ("crf", self.lang.video_rate_crf),
                            ("bitrate", self.lang.video_rate_bitrate),
                        ];
                        crate::lang::sort_options(self.lang_id, &mut modes);
                        for (cle, texte) in modes {
                            if ui
                                .selectable_value(&mut self.video_rate_mode, cle.into(), texte)
                                .changed()
                            {
                                self.save_config();
                            }
                        }
                    });
            });
            match self.video_rate_mode.as_str() {
                "crf" => {
                    if ui
                        .add(
                            egui::Slider::new(&mut self.video_crf, 0..=51)
                                .text(self.lang.video_crf_slider),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                }
                "bitrate" => {
                    ui.horizontal(|ui| {
                        ui.label(self.lang.video_bitrate_label);
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.video_bitrate)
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
                    .selected_text(if self.video_height == 0 {
                        self.lang.video_height_original.to_string()
                    } else {
                        format!("{}p", self.video_height)
                    })
                    .show_ui(ui, |ui| {
                        for h in [0u32, 2160, 1440, 1080, 720, 480] {
                            let texte = if h == 0 {
                                self.lang.video_height_original.to_string()
                            } else {
                                format!("{h}p")
                            };
                            if ui
                                .selectable_value(&mut self.video_height, h, texte)
                                .changed()
                            {
                                self.save_config();
                            }
                        }
                    });
            });
            if ui
                .checkbox(&mut self.video_tonemap, self.lang.video_tonemap)
                .changed()
            {
                self.save_config();
            }
        });
        ui.horizontal(|ui| {
            ui.label(self.lang.video_audio_langs);
            if ui
                .text_edit_singleline(&mut self.video_audio_langs)
                .changed()
            {
                self.save_config();
            }
        });
        if ui
            .checkbox(&mut self.video_no_subs, self.lang.video_no_subs)
            .changed()
        {
            self.save_config();
        }
        if super::loudness_row(
            ui,
            self.lang.loudness_normalize,
            &mut self.video_normalize,
            &mut self.video_broadcast,
        ) {
            self.save_config();
        }
        if ui
            .checkbox(&mut self.save_video_format, self.lang.save_format)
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
                rate_mode: self.video_rate_mode.clone(),
                crf: self.video_crf,
                bitrate_kbps: self.video_bitrate,
                height: self.video_height,
                tonemap: self.video_tonemap,
                audio_langs: self.video_audio_langs.clone(),
                no_subs: self.video_no_subs,
                normalize: self
                    .video_normalize
                    .then(|| modules::loudness::target(self.video_broadcast)),
                loudness: Vec::new(),
            };
            let ligne = modules::video::apercu_commande(
                &input,
                &output,
                self.copie_flux,
                self.video_speed,
                &self.video_codec,
                &self.video_accel,
                self.keep_quality_video,
                &opts,
            );
            ui.add(egui::Label::new(egui::RichText::new(ligne).monospace()).selectable(true));
        });
    }
}
