use super::*;

impl OxytoolsApp {
    pub(super) fn ui_tag(&mut self, ui: &mut egui::Ui) {
        let has_files = !self.current_files.is_empty();
        ui.vertical(|ui| {
            ui.add_enabled_ui(has_files, |ui| {
                if ui.button(self.lang.tag_mark_watched).clicked() {
                    let (mut ok, mut err) = (0usize, 0usize);
                    for path in &self.current_files {
                        match modules::tag::marquer_vu(
                            path,
                            &path.with_extension("nfo"),
                            self.lang_id,
                        ) {
                            Ok(_) => ok += 1,
                            Err(e) => {
                                crate::log_error(&format!("marquer_vu {:?}: {}", path, e));
                                err += 1;
                            }
                        }
                    }
                    *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                        format!("✅ {ok} VU | ⚠️ {err}");
                }
                if ui.button(self.lang.tag_inject_nfo).clicked() {
                    let (mut ok, mut err) = (0usize, 0usize);
                    for path in &self.current_files {
                        let nfo = if self.use_custom_nfo {
                            self.custom_nfo_path
                                .clone()
                                .unwrap_or_else(|| path.with_extension("nfo"))
                        } else {
                            path.with_extension("nfo")
                        };
                        match modules::tag::appliquer_tags(path, &nfo) {
                            Ok(_) => ok += 1,
                            Err(e) => {
                                crate::log_error(&format!("appliquer_tags {:?}: {}", path, e));
                                err += 1;
                            }
                        }
                    }
                    *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                        format!("✅ {ok} NFO | ⚠️ {err}");
                }
                if ui.button(self.lang.tag_add_poster).clicked() {
                    let (mut ok, mut err) = (0usize, 0usize);
                    for path in &self.current_files {
                        let result = if self.use_custom_poster {
                            if let Some(ref poster) = self.custom_poster_path {
                                modules::tag::injecter_poster_custom(path, poster)
                            } else {
                                modules::tag::ajouter_images_mkv(path)
                            }
                        } else {
                            modules::tag::ajouter_images_mkv(path)
                        };
                        match result {
                            Ok(_) => ok += 1,
                            Err(e) => {
                                crate::log_error(&format!("ajouter_images {:?}: {}", path, e));
                                err += 1;
                            }
                        }
                    }
                    *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                        format!("✅ {ok} images | ⚠️ {err}");
                }
                // ── Inject NFO + Poster with custom checkboxes ───
                ui.horizontal(|ui| {
                    if ui.button(self.lang.tag_inject_nfo_and_poster).clicked() {
                        let (mut ok, mut err) = (0usize, 0usize);
                        for path in &self.current_files {
                            let nfo = if self.use_custom_nfo {
                                self.custom_nfo_path
                                    .clone()
                                    .unwrap_or_else(|| path.with_extension("nfo"))
                            } else {
                                path.with_extension("nfo")
                            };
                            let r_nfo = modules::tag::appliquer_tags(path, &nfo);
                            let r_poster = if self.use_custom_poster {
                                if let Some(ref poster) = self.custom_poster_path {
                                    modules::tag::injecter_poster_custom(path, poster)
                                } else {
                                    modules::tag::ajouter_images_mkv(path)
                                }
                            } else {
                                modules::tag::ajouter_images_mkv(path)
                            };
                            match (r_nfo, r_poster) {
                                (Ok(_), Ok(_)) => ok += 1,
                                (Err(e), _) | (_, Err(e)) => {
                                    crate::log_error(&format!("{:?}: {}", path, e));
                                    err += 1;
                                }
                            }
                        }
                        *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                            format!("✅ {ok} NFO+poster | ⚠️ {err}");
                    }
                    // Custom NFO checkbox
                    ui.checkbox(&mut self.use_custom_nfo, self.lang.tag_custom_nfo);
                    if self.use_custom_nfo {
                        let label = self
                            .custom_nfo_path
                            .as_ref()
                            .map(|p| {
                                p.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string()
                            })
                            .unwrap_or_else(|| "…".into());
                        if ui.small_button(format!("📄 {}", label)).clicked()
                            && let Some(p) = rfd::FileDialog::new()
                                .add_filter("NFO", &["nfo"])
                                .pick_file()
                        {
                            self.custom_nfo_path = Some(p);
                        }
                    }
                    // Custom poster checkbox
                    ui.checkbox(&mut self.use_custom_poster, self.lang.tag_custom_poster);
                    if self.use_custom_poster {
                        let label = self
                            .custom_poster_path
                            .as_ref()
                            .map(|p| {
                                p.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string()
                            })
                            .unwrap_or_else(|| "…".into());
                        if ui.small_button(format!("🖼 {}", label)).clicked()
                            && let Some(p) = rfd::FileDialog::new()
                                .add_filter("Image", &["jpg", "jpeg", "png"])
                                .pick_file()
                        {
                            self.custom_poster_path = Some(p);
                        }
                    }
                });
                if ui.button(self.lang.tag_reset_tags).clicked() {
                    let (mut ok, mut err) = (0usize, 0usize);
                    let mkv_files = utils::expand_to_mkv(&self.current_files);
                    for path in &mkv_files {
                        match modules::tag::supprimer_tous_tags(path) {
                            Ok(_) => ok += 1,
                            Err(e) => {
                                crate::log_error(&format!("supprimer_tags {:?}: {}", path, e));
                                err += 1;
                            }
                        }
                    }
                    *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                        format!("✅ {ok} reset | ⚠️ {err}");
                }
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.tag_edit_val);
                    if ui.button(self.lang.tag_edit_title).clicked() {
                        let (mut ok, mut err) = (0usize, 0usize);
                        let val = self.tag_edit_val.clone();
                        for path in &self.current_files {
                            match modules::tag::modifier_tag(path, "title", &val) {
                                Ok(_) => ok += 1,
                                Err(e) => {
                                    crate::log_error(&format!("modifier_tag {:?}: {}", path, e));
                                    err += 1;
                                }
                            }
                        }
                        *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                            format!("✅ {ok} title | ⚠️ {err}");
                    }
                });
            });
        });
    }
}
