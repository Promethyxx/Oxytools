use super::*;

impl OxytoolsApp {
    pub(super) fn ui_scrapper(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // ── Key fields ───────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.label(self.lang.scrap_tmdb_key);
            ui.add(egui::TextEdit::singleline(&mut self.tmdb_api_key).password(true));
        });
        ui.horizontal(|ui| {
            ui.label(self.lang.scrap_fanart_key);
            ui.add(egui::TextEdit::singleline(&mut self.fanart_api_key).password(true));
        });
        // ── .env target path ─────────────────────────────────────
        let default_env = self.config_dir().join(".env");
        let save_target = self
            .keys_env_path
            .clone()
            .unwrap_or_else(|| default_env.clone());
        ui.horizontal(|ui| {
            ui.label(self.lang.scrap_keys_path);
            ui.label(
                egui::RichText::new(save_target.to_string_lossy())
                    .weak()
                    .italics(),
            );
            if ui.small_button(self.lang.scrap_browse_keys).clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("env", &["env"])
                    .set_file_name(".env")
                    .save_file()
            {
                self.keys_env_path = Some(p);
                self.save_config();
            }
        });
        // ── Save / Load ──────────────────────────────────────────
        ui.horizontal(|ui| {
            if ui.button(self.lang.scrap_save_keys).clicked() {
                let target = self
                    .keys_env_path
                    .clone()
                    .unwrap_or_else(|| default_env.clone());
                let do_write = if target.exists() {
                    rfd::MessageDialog::new()
                        .set_title("Oxytools")
                        .set_description(format!(
                            "{} — {}",
                            target.to_string_lossy(),
                            if self.lang_id == "fr" {
                                "Ce fichier existe déjà. Écraser ?"
                            } else {
                                "This file already exists. Overwrite?"
                            }
                        ))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        == rfd::MessageDialogResult::Yes
                } else {
                    true
                };
                if do_write {
                    let content = format!(
                        "TMDB_API_KEY={}\nFANART_API_KEY={}\n",
                        self.tmdb_api_key, self.fanart_api_key
                    );
                    match std::fs::write(&target, content) {
                        Ok(_) => self.scrap_status = format!("✅ {}", target.to_string_lossy()),
                        Err(e) => self.scrap_status = format!("⚠️ {}", e),
                    }
                }
            }
            if ui.button(self.lang.scrap_load_keys).clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("env", &["env", "txt"])
                    .pick_file()
            {
                if let Ok(content) = std::fs::read_to_string(&p) {
                    for line in content.lines() {
                        let line = line.trim().trim_matches('\r');
                        if line.starts_with('#') {
                            continue;
                        }
                        let Some((raw_key, raw_val)) = line.split_once('=') else {
                            continue;
                        };
                        let key = raw_key
                            .trim()
                            .trim_matches('\r')
                            .replace([' ', '_'], "")
                            .to_lowercase();
                        let val = raw_val
                            .trim()
                            .trim_matches('\r')
                            .trim_matches('"')
                            .trim_matches('\'')
                            .trim()
                            .to_string();
                        if key.contains("tmdb") {
                            self.tmdb_api_key = val;
                        } else if key.contains("fanart") {
                            self.fanart_api_key = val;
                        }
                    }
                    self.scrap_status = format!("📂 {}", p.to_string_lossy());
                } else {
                    self.scrap_status = format!("⚠️ {}", p.to_string_lossy());
                }
            }
        });
        // ── Save/load status ─────────────────────────────────────
        if !self.scrap_status.is_empty() {
            ui.label(egui::RichText::new(&self.scrap_status).weak().small());
        }
        ui.separator();
        // ── Fanart/clearlogo options (point 2) ───────────────────
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.fetch_fanart, self.lang.scrap_fetch_fanart);
            ui.checkbox(&mut self.fetch_clearlogo, self.lang.scrap_fetch_clearlogo);
            ui.separator();
            let was_enabled = self.scrap_manual_search_enabled;
            ui.checkbox(
                &mut self.scrap_manual_search_enabled,
                self.lang.scrap_manual_search,
            );
            // Open the popup immediately when the box is checked
            if self.scrap_manual_search_enabled && !was_enabled {
                self.scrap_popup_query = Some(self.current_stem.clone());
            }
            // Close it when unchecked
            if !self.scrap_manual_search_enabled && self.scrap_popup_query.is_some() {
                self.scrap_popup_query = None;
            }
        });
        ui.separator();
        // ── Search ───────────────────────────────────────────────
        ui.horizontal(|ui| {
            let status_arc = Arc::clone(&self.status);
            let lang = self.lang;
            let tmdb_key = self.tmdb_api_key.clone();
            let search = |is_series: bool,
                          res_arc: Arc<Mutex<Vec<ScrapeEntry>>>,
                          stem: String,
                          ctx_c: egui::Context,
                          status_c: Arc<Mutex<String>>,
                          tk: String,
                          nrf: Arc<Mutex<bool>>| {
                res_arc.lock().unwrap_or_else(|e| e.into_inner()).clear();
                std::thread::spawn(move || {
                    match modules::scrap::search_tmdb(&stem, is_series, &tk) {
                        Ok(results) if results.is_empty() => {
                            *status_c.lock().unwrap_or_else(|e| e.into_inner()) =
                                lang.scrap_no_results.into();
                            *nrf.lock().unwrap_or_else(|e| e.into_inner()) = true;
                            ctx_c.request_repaint();
                        }
                        Ok(results) => {
                            for r in results {
                                let tex = r
                                    .poster_path
                                    .as_ref()
                                    .and_then(|p| modules::scrap::download_image_bytes(p))
                                    .and_then(|b| image::load_from_memory(&b).ok())
                                    .map(|img| {
                                        let ci = egui::ColorImage::from_rgba_unmultiplied(
                                            [img.width() as usize, img.height() as usize],
                                            img.to_rgba8().as_flat_samples().as_slice(),
                                        );
                                        ctx_c.load_texture(
                                            format!("p_{}", r.id),
                                            ci,
                                            Default::default(),
                                        )
                                    });
                                res_arc.lock().unwrap_or_else(|e| e.into_inner()).push(
                                    ScrapeEntry {
                                        data: r,
                                        texture: tex,
                                    },
                                );
                                ctx_c.request_repaint();
                            }
                        }
                        Err(e) => {
                            *status_c.lock().unwrap_or_else(|e| e.into_inner()) =
                                format!("⚠️ {}", e);
                            ctx_c.request_repaint();
                        }
                    }
                });
            };
            let no_result_flag = Arc::clone(&self.no_result_flag);
            if ui.button(self.lang.scrap_movie).clicked() {
                if tmdb_key.is_empty() {
                    *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                        self.lang.scrap_error_no_key.into();
                } else {
                    self.scrap_last_is_series = false;
                    search(
                        false,
                        Arc::clone(&self.results_ui),
                        self.current_stem.clone(),
                        ctx.clone(),
                        Arc::clone(&status_arc),
                        tmdb_key.clone(),
                        Arc::clone(&no_result_flag),
                    );
                }
            }
            if ui.button(self.lang.scrap_series).clicked() {
                if tmdb_key.is_empty() {
                    *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                        self.lang.scrap_error_no_key.into();
                } else {
                    self.scrap_last_is_series = true;
                    let query = if let Some((title, _)) =
                        modules::scrap::detect_series(&self.current_files)
                    {
                        title
                    } else {
                        self.current_stem.clone()
                    };
                    search(
                        true,
                        Arc::clone(&self.results_ui),
                        query,
                        ctx.clone(),
                        Arc::clone(&status_arc),
                        tmdb_key.clone(),
                        Arc::clone(&no_result_flag),
                    );
                }
            }
        });
        // Check the no_result flag between frames and open the popup
        if *self
            .no_result_flag
            .lock()
            .unwrap_or_else(|e| e.into_inner())
        {
            *self
                .no_result_flag
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = false;
            self.scrap_popup_query = Some(self.current_stem.clone());
        }
        // ── No result popup ──────────────────────────────────────
        if self.scrap_popup_query.is_some() {
            let mut open = true;
            egui::Window::new(self.lang.scrap_retry_hint)
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    let Some(q) = self.scrap_popup_query.as_mut() else {
                        return;
                    };
                    ui.text_edit_singleline(q);
                    let query2 = q.clone();
                    ui.horizontal(|ui| {
                        let status_arc2 = Arc::clone(&self.status);
                        let tmdb_key2 = self.tmdb_api_key.clone();
                        let lang2 = self.lang;
                        let res2 = Arc::clone(&self.results_ui);
                        let ctx2 = ctx.clone();
                        let is_series2 = self.scrap_last_is_series;
                        if ui.button(self.lang.scrap_retry_search).clicked() {
                            self.scrap_popup_query = None;
                            res2.lock().unwrap_or_else(|e| e.into_inner()).clear();
                            // Detect whether it is a numeric ID or a TMDB URL
                            let trimmed = query2.trim().to_string();
                            let tmdb_id: Option<i64> = modules::scrap::parse_tmdb_id(&trimmed);
                            // Detect is_series from the URL if present
                            let is_series_from_url = if trimmed.contains("themoviedb.org/tv/") {
                                Some(true)
                            } else if trimmed.contains("themoviedb.org/movie/") {
                                Some(false)
                            } else {
                                None
                            };
                            let resolved_is_series = is_series_from_url.unwrap_or(is_series2);
                            std::thread::spawn(move || {
                                let result = if let Some(id) = tmdb_id {
                                    modules::scrap::fetch_by_tmdb_id(
                                        id,
                                        resolved_is_series,
                                        &tmdb_key2,
                                    )
                                } else {
                                    modules::scrap::search_tmdb(
                                        &trimmed,
                                        resolved_is_series,
                                        &tmdb_key2,
                                    )
                                };
                                match result {
                                    Ok(results) if results.is_empty() => {
                                        *status_arc2.lock().unwrap_or_else(|e| e.into_inner()) =
                                            lang2.scrap_no_results.into();
                                        ctx2.request_repaint();
                                    }
                                    Ok(results) => {
                                        for r in results {
                                            let tex = r
                                                .poster_path
                                                .as_ref()
                                                .and_then(|p| {
                                                    modules::scrap::download_image_bytes(p)
                                                })
                                                .and_then(|b| image::load_from_memory(&b).ok())
                                                .map(|img| {
                                                    let ci =
                                                        egui::ColorImage::from_rgba_unmultiplied(
                                                            [
                                                                img.width() as usize,
                                                                img.height() as usize,
                                                            ],
                                                            img.to_rgba8()
                                                                .as_flat_samples()
                                                                .as_slice(),
                                                        );
                                                    ctx2.load_texture(
                                                        format!("p_{}", r.id),
                                                        ci,
                                                        Default::default(),
                                                    )
                                                });
                                            res2.lock().unwrap_or_else(|e| e.into_inner()).push(
                                                ScrapeEntry {
                                                    data: r,
                                                    texture: tex,
                                                },
                                            );
                                            ctx2.request_repaint();
                                        }
                                    }
                                    Err(e) => {
                                        *status_arc2.lock().unwrap_or_else(|e| e.into_inner()) =
                                            format!("⚠️ {}", e);
                                        ctx2.request_repaint();
                                    }
                                }
                            });
                        }
                    });
                });
            if !open {
                self.scrap_popup_query = None;
                self.scrap_manual_search_enabled = false;
            }
        }
        // ── Results with year + larger images + fullscreen (point 3) ────────────
        let entries = self
            .results_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        egui::ScrollArea::vertical()
            .max_height(400.0)
            .show(ui, |ui| {
                for entry in &entries {
                    ui.horizontal(|ui| {
                        // Clickable image, size 90x135
                        if let Some(t) = &entry.texture {
                            let img = egui::Image::new((t.id(), egui::vec2(90.0, 135.0)))
                                .sense(egui::Sense::click());
                            let resp = ui.add(img);
                            if resp.clicked() {
                                self.scrap_fullscreen = Some(t.clone());
                            }
                            resp.on_hover_text(if self.lang_id == "fr" {
                                "Cliquer pour agrandir"
                            } else {
                                "Click to enlarge"
                            });
                        } else {
                            ui.allocate_space(egui::vec2(90.0, 135.0));
                        }
                        ui.vertical(|ui| {
                            // Title + year (point 3)
                            let year = entry.data.release_date.split('-').next().unwrap_or("");
                            ui.strong(format!("{} ({})", entry.data.title, year));
                            ui.label(egui::RichText::new(&entry.data.overview).small().weak());
                            if !self.current_files.is_empty()
                                && ui.button(self.lang.scrap_choose).clicked()
                            {
                                let fanart = self.fanart_api_key.clone();
                                let ff = self.fetch_fanart;
                                let fc = self.fetch_clearlogo;
                                if entry.data.is_series {
                                    let series_dir = if self.current_files[0].is_dir() {
                                        self.current_files[0].clone()
                                    } else {
                                        self.current_files[0]
                                            .parent()
                                            .unwrap_or(&self.current_files[0])
                                            .to_path_buf()
                                    };
                                    // Series name: if folder → folder name,
                                    // if file → title extracted by extract_series_info (without S01E01),
                                    // fallback to full stem
                                    let series_name = if self.current_files[0].is_dir() {
                                        self.current_files[0]
                                            .file_name()
                                            .unwrap_or_default()
                                            .to_string_lossy()
                                            .to_string()
                                    } else {
                                        let stem = self.current_files[0]
                                            .file_stem()
                                            .unwrap_or_default()
                                            .to_string_lossy();
                                        modules::scrap::extract_series_info(&stem)
                                            .map(|(title, _)| title)
                                            .unwrap_or_else(|| stem.to_string())
                                    };
                                    let detected =
                                        modules::scrap::collect_season_numbers(&self.current_files);
                                    modules::scrap::save_series_metadata(
                                        series_dir,
                                        &series_name,
                                        entry.data.clone(),
                                        &detected,
                                        &fanart,
                                        ff,
                                        fc,
                                    );
                                } else {
                                    modules::scrap::save_metadata(
                                        self.current_files[0].clone(),
                                        entry.data.clone(),
                                        &fanart,
                                        ff,
                                        fc,
                                    );
                                }
                            }
                        });
                    });
                    ui.separator();
                }
            });
        // ── Fullscreen image (point 3) ───────────────────────────
        if self.scrap_fullscreen.is_some() {
            let mut open = true;
            egui::Window::new("🖼")
                .collapsible(false)
                .resizable(true)
                .open(&mut open)
                .show(ctx, |ui| {
                    if let Some(t) = &self.scrap_fullscreen {
                        let avail = ui.available_size();
                        ui.image((t.id(), avail));
                    }
                });
            if !open {
                self.scrap_fullscreen = None;
            }
        }
    }
}
