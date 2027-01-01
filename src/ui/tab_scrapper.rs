use super::*;
use crate::choices::ScrapKind;

impl OxytoolsApp {
    pub(super) fn ui_scrapper(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.shows("keys") {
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
                                self.lang.scrap_overwrite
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
                            Ok(_) => self.scrap.status = format!("✅ {}", target.to_string_lossy()),
                            Err(e) => self.scrap.status = format!("⚠️ {}", e),
                        }
                    }
                }
                if ui.button(self.lang.scrap_load_keys).clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .add_filter("env", &["env", "txt"])
                        .pick_file()
                {
                    self.import_keys_file(p);
                }
            });
            // ── Save/load status ─────────────────────────────────────
            if !self.scrap.status.is_empty() {
                ui.label(egui::RichText::new(&self.scrap.status).weak().small());
            }
            ui.separator();
        }
        if self.shows("search") {
            // ── Fanart/clearlogo options (point 2) ───────────────────
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.scrap.fetch_fanart, self.lang.scrap_fetch_fanart);
                ui.checkbox(
                    &mut self.scrap.fetch_clearlogo,
                    self.lang.scrap_fetch_clearlogo,
                );
                ui.separator();
                let was_enabled = self.scrap.manual_search_enabled;
                ui.checkbox(
                    &mut self.scrap.manual_search_enabled,
                    self.lang.scrap_manual_search,
                );
                // Open the popup immediately when the box is checked
                if self.scrap.manual_search_enabled && !was_enabled {
                    self.scrap.popup_query = Some(self.current_stem.clone());
                }
                // Close it when unchecked
                if !self.scrap.manual_search_enabled && self.scrap.popup_query.is_some() {
                    self.scrap.popup_query = None;
                }
            });
            self.ui_scrap_source(ui);
        }
        if self.shows("rename") {
            self.ui_scrap_naming(ui);
        }
        #[cfg(target_os = "android")]
        ui.separator();
        if self.shows("search") {
            self.ui_scrap_batch(ui, ctx);
        }
        // A file of the queue waits for a choice, whatever the open section.
        self.ui_scrap_choice(ui);
        if self.shows("search") {
            #[cfg(not(target_os = "android"))]
            ui.separator();
            // ── Search ───────────────────────────────────────────────
            ui.horizontal(|ui| {
                let status_arc = Arc::clone(&self.exec.status);
                let lang = self.lang;
                let tmdb_key = self.tmdb_api_key.clone();
                let lang_id = self.metadata_language();
                let anime = self.scrap.anime;
                let search = |is_series: bool,
                              res_arc: Arc<Mutex<Vec<ScrapeEntry>>>,
                              stem: String,
                              ctx_c: egui::Context,
                              status_c: Arc<Mutex<String>>,
                              tk: String,
                              nrf: Arc<Mutex<bool>>| {
                    res_arc.lock().unwrap_or_else(|e| e.into_inner()).clear();
                    std::thread::spawn(move || {
                        let found = if anime {
                            modules::scrap::search_anilist(&stem, is_series)
                        } else {
                            modules::scrap::search_tmdb(&stem, is_series, &tk, lang_id)
                        };
                        match found {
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
                let no_result_flag = Arc::clone(&self.scrap.no_result_flag);
                if ui.button(self.lang.scrap_movie).clicked()
                    && !self.record_scrap(ScrapKind::Movie)
                {
                    if tmdb_key.is_empty() && !anime {
                        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) =
                            self.lang.scrap_error_no_key.into();
                    } else {
                        self.scrap.last_is_series = false;
                        search(
                            false,
                            Arc::clone(&self.scrap.results),
                            self.current_stem.clone(),
                            ctx.clone(),
                            Arc::clone(&status_arc),
                            tmdb_key.clone(),
                            Arc::clone(&no_result_flag),
                        );
                    }
                }
                if ui.button(self.lang.scrap_series).clicked()
                    && !self.record_scrap(ScrapKind::Series)
                {
                    if tmdb_key.is_empty() && !anime {
                        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) =
                            self.lang.scrap_error_no_key.into();
                    } else {
                        self.scrap.last_is_series = true;
                        let query = if let Some((title, _)) =
                            modules::scrap::detect_series(&self.current_files)
                        {
                            title
                        } else {
                            self.current_stem.clone()
                        };
                        search(
                            true,
                            Arc::clone(&self.scrap.results),
                            query,
                            ctx.clone(),
                            Arc::clone(&status_arc),
                            tmdb_key.clone(),
                            Arc::clone(&no_result_flag),
                        );
                    }
                }
            });
        }
        // Check the no_result flag between frames and open the popup
        if *self
            .scrap
            .no_result_flag
            .lock()
            .unwrap_or_else(|e| e.into_inner())
        {
            *self
                .scrap
                .no_result_flag
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = false;
            self.scrap.popup_query = Some(self.current_stem.clone());
        }
        // ── No result popup ──────────────────────────────────────
        if self.scrap.popup_query.is_some() {
            let mut open = true;
            egui::Window::new(self.lang.scrap_retry_hint)
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    let Some(q) = self.scrap.popup_query.as_mut() else {
                        return;
                    };
                    ui.text_edit_singleline(q);
                    let query2 = q.clone();
                    ui.horizontal(|ui| {
                        let status_arc2 = Arc::clone(&self.exec.status);
                        let tmdb_key2 = self.tmdb_api_key.clone();
                        let lang_id = self.metadata_language();
                        let anime = self.scrap.anime;
                        let lang2 = self.lang;
                        let res2 = Arc::clone(&self.scrap.results);
                        let ctx2 = ctx.clone();
                        let is_series2 = self.scrap.last_is_series;
                        if ui.button(self.lang.scrap_retry_search).clicked() {
                            self.scrap.popup_query = None;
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
                                let result = if anime && tmdb_id.is_none() {
                                    modules::scrap::search_anilist(&trimmed, resolved_is_series)
                                } else if let Some(id) = tmdb_id {
                                    modules::scrap::fetch_by_tmdb_id(
                                        id,
                                        resolved_is_series,
                                        &tmdb_key2,
                                        lang_id,
                                    )
                                } else {
                                    modules::scrap::search_tmdb(
                                        &trimmed,
                                        resolved_is_series,
                                        &tmdb_key2,
                                        lang_id,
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
                self.scrap.popup_query = None;
                self.scrap.manual_search_enabled = false;
            }
        }
        if self.shows("library") {
            self.ui_library(ui, ctx);
            if cfg!(not(target_os = "android")) && !self.scrap.status.is_empty() {
                ui.label(egui::RichText::new(&self.scrap.status).weak().small());
            }
        }
        if self.shows("search") {
            ui.separator();
            // ── Results with year + larger images + fullscreen (point 3) ────────────
            let entries = self
                .scrap
                .results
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
                                    self.scrap.fullscreen = Some(t.clone());
                                }
                                resp.on_hover_text(self.lang.scrap_enlarge);
                            } else {
                                ui.allocate_space(egui::vec2(90.0, 135.0));
                            }
                            ui.vertical(|ui| {
                                // Title + year (point 3)
                                let year = entry.data.release_date.split('-').next().unwrap_or("");
                                ui.strong(format!("{} ({})", entry.data.title, year));
                                ui.label(egui::RichText::new(&entry.data.overview).small().weak());
                                if self.scrap.rename
                                    && !entry.data.is_series
                                    && let Some(file) = self.current_files.first()
                                    && file.is_file()
                                    && let Some(name) =
                                        modules::scrap::video_stem(&entry.data, self.scrap_naming())
                                {
                                    let old =
                                        file.file_stem().unwrap_or_default().to_string_lossy();
                                    ui.label(format!("{old} → {name}"));
                                }
                                if self.scrap.rename
                                    && entry.data.is_series
                                    && !self.current_files.is_empty()
                                {
                                    self.ui_series_preview(ui, &entry.data);
                                }
                                if !self.current_files.is_empty()
                                    && !self.batch_running()
                                    && self.workflow.editing.is_none()
                                    && ui.button(self.lang.scrap_choose).clicked()
                                {
                                    let fanart = self.fanart_api_key.clone();
                                    let ff = self.scrap.fetch_fanart;
                                    let fc = self.scrap.fetch_clearlogo;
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
                                        let detected = modules::scrap::collect_season_numbers(
                                            &self.current_files,
                                        );
                                        let downloads = modules::scrap::save_series_metadata(
                                            series_dir,
                                            &series_name,
                                            entry.data.clone(),
                                            &detected,
                                            &fanart,
                                            ff,
                                            fc,
                                        );
                                        if self.scrap.rename {
                                            self.rename_after(downloads, &entry.data, ctx.clone());
                                        }
                                    } else {
                                        let downloads = modules::scrap::save_metadata(
                                            self.current_files[0].clone(),
                                            entry.data.clone(),
                                            &fanart,
                                            ff,
                                            fc,
                                        );
                                        if self.scrap.rename {
                                            self.rename_after(downloads, &entry.data, ctx.clone());
                                        }
                                    }
                                }
                            });
                        });
                        ui.separator();
                    }
                });
        }
        // ── Fullscreen image (point 3) ───────────────────────────
        if self.scrap.fullscreen.is_some() {
            let mut open = true;
            egui::Window::new("🖼")
                .collapsible(false)
                .resizable(true)
                .open(&mut open)
                .show(ctx, |ui| {
                    if let Some(t) = &self.scrap.fullscreen {
                        let avail = ui.available_size();
                        ui.image((t.id(), avail));
                    }
                });
            if !open {
                self.scrap.fullscreen = None;
            }
        }
    }

    fn ui_scrap_source(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let anime = ui.checkbox(&mut self.scrap.anime, self.lang.scrap_anime);
            ui.separator();
            ui.label(self.lang.scrap_language);
            let before = self.scrap.language.clone();
            let same = self.lang.scrap_language_app;
            let selected = crate::lang::LANGUAGES
                .iter()
                .find(|l| l.id == self.scrap.language)
                .map_or(same, |l| l.name);
            egui::ComboBox::from_id_salt("scrap_language")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.scrap.language, String::new(), same);
                    for language in crate::lang::LANGUAGES {
                        ui.selectable_value(
                            &mut self.scrap.language,
                            language.id.into(),
                            language.name,
                        );
                    }
                });
            if anime.changed() || self.scrap.language != before {
                self.save_config();
            }
        });
    }

    /// Language of the titles and summaries: the one chosen, else that of the app.
    pub(crate) fn metadata_language(&self) -> &'static str {
        crate::lang::LANGUAGES
            .iter()
            .find(|l| l.id == self.scrap.language)
            .map_or(self.lang_id, |l| l.id)
    }

    fn ui_library(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        use modules::library::Kind;
        let lang = self.lang;
        let label = move |kind| match kind {
            Kind::MissingNfo => lang.lib_missing_nfo,
            Kind::MissingPoster => lang.lib_missing_poster,
            Kind::MissingEpisodes => lang.lib_missing_episodes,
            Kind::Duplicate => lang.lib_duplicate,
            Kind::Name => lang.lib_name,
            Kind::Language => lang.lib_language,
        };
        let running = self
            .scrap
            .library_report
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(Option::is_none);
        let report = self
            .scrap
            .library_report
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !running && !self.current_files.is_empty(),
                    egui::Button::new(lang.lib_check),
                )
                .clicked()
            {
                // A new report replaces the pending one, so a stale scan is dropped.
                self.scrap.library_report = Default::default();
                let slot = Arc::clone(&self.scrap.library_report);
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(None);
                let roots = self.current_files.clone();
                let ctx = ctx.clone();
                std::thread::spawn(move || {
                    let issues = modules::library::check(&roots);
                    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(Some(issues));
                    ctx.request_repaint();
                });
            }
            if running {
                ui.spinner();
            }
            if let Some(Some(issues)) = &report
                && !issues.is_empty()
                && ui.button(lang.media_info_export).clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_file_name("library.csv")
                    .add_filter("CSV", &["csv"])
                    .save_file()
                && let Err(e) = std::fs::write(&path, modules::library::csv(issues, label))
            {
                self.scrap.status = format!("⚠️ {e}");
            }
        });
        let Some(Some(issues)) = report else {
            return;
        };
        if issues.is_empty() {
            ui.label(lang.lib_none);
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("library_report")
            .max_height(200.0)
            .show(ui, |ui| {
                for issue in &issues {
                    let name = issue.file.file_name().unwrap_or_default();
                    ui.label(format!(
                        "{} · {} {}",
                        label(issue.kind),
                        name.to_string_lossy(),
                        issue.detail
                    ))
                    .on_hover_text(issue.file.display().to_string());
                }
            });
    }

    fn rename_after(
        &mut self,
        downloads: Vec<std::thread::JoinHandle<()>>,
        data: &modules::scrap::ScrapeResult,
        ctx: egui::Context,
    ) {
        let videos = if data.is_series {
            crate::workflow::scrap_step::video_files(&self.current_files)
        } else {
            self.current_files.first().cloned().into_iter().collect()
        };
        if videos.is_empty() {
            return;
        }
        let episode_titles = self.scrap.episode_title;
        let lang_id = self.metadata_language();
        let tmdb_key = self.tmdb_api_key.clone();
        let data = data.clone();
        let naming = self.scrap_naming();
        let renamed = Arc::clone(&self.scrap.renamed);
        let status = Arc::clone(&self.exec.status);
        {
            let mut batch = self.exec.batch.lock();
            batch.completed = 0;
            batch.total = 1;
        }
        let batch = self.exec.batch.clone();
        std::thread::spawn(move || {
            for download in downloads {
                if download.join().is_err() {
                    crate::log_error("Scrap: download failed");
                }
            }
            let results = if data.is_series {
                let mut names = |season| {
                    modules::scrap::season_episode_names(data.id, season, &tmdb_key, lang_id)
                };
                modules::scrap::rename_episodes(
                    &videos,
                    &data,
                    naming,
                    (episode_titles && data.source.is_empty()).then_some(&mut names),
                )
            } else {
                videos
                    .iter()
                    .flat_map(|video| modules::scrap::rename_movie(video, &data, naming))
                    .collect()
            };
            for result in &results {
                if let Some(e) = &result.error {
                    crate::log_error(&format!("Scrap: rename {:?}: {e}", result.original));
                    *status.lock().unwrap_or_else(|e| e.into_inner()) = format!("⚠️ {e}");
                }
            }
            *renamed.lock().unwrap_or_else(|e| e.into_inner()) = results;
            batch.lock().completed = 1;
            ctx.request_repaint();
        });
    }

    fn ui_series_preview(&mut self, ui: &mut egui::Ui, data: &modules::scrap::ScrapeResult) {
        let naming = self.scrap_naming();
        let titles = self.scrap.episode_title;
        // A preview made with other choices is no longer shown.
        let key = format!(
            "{}|{naming:?}|{titles}|{}|{:?}",
            data.id,
            self.metadata_language(),
            self.current_files
        );
        if ui.button(self.lang.scrap_preview).clicked() {
            *self.scrap.preview.lock().unwrap_or_else(|e| e.into_inner()) =
                Some((key.clone(), None));
            let videos = crate::workflow::scrap_step::video_files(&self.current_files);
            let preview = Arc::clone(&self.scrap.preview);
            let tmdb_key = self.tmdb_api_key.clone();
            let lang_id = self.metadata_language();
            let data = data.clone();
            let asked = key.clone();
            let ctx = ui.ctx().clone();
            std::thread::spawn(move || {
                let mut names = |season| {
                    modules::scrap::season_episode_names(data.id, season, &tmdb_key, lang_id)
                };
                let plan = modules::scrap::plan_episodes(
                    &videos,
                    &data,
                    naming,
                    (titles && data.source.is_empty()).then_some(&mut names),
                );
                let lines = plan
                    .iter()
                    .map(|(video, name)| {
                        let old = video.file_stem().unwrap_or_default().to_string_lossy();
                        match name {
                            Ok(new) => format!("{old} → {new}"),
                            Err(e) => format!("⚠️ {old} : {e}"),
                        }
                    })
                    .collect();
                let mut shown = preview.lock().unwrap_or_else(|e| e.into_inner());
                if shown.as_ref().is_some_and(|(wanted, _)| *wanted == asked) {
                    *shown = Some((asked, Some(lines)));
                }
                ctx.request_repaint();
            });
        }
        let preview = self.scrap.preview.lock().unwrap_or_else(|e| e.into_inner());
        match preview.as_ref() {
            Some((wanted, lines)) if *wanted == key => match lines {
                Some(lines) => {
                    egui::ScrollArea::vertical()
                        .id_salt(("series_preview", data.id))
                        .max_height(160.0)
                        .show(ui, |ui| {
                            for line in lines {
                                ui.label(line);
                            }
                        });
                }
                None => {
                    ui.spinner();
                }
            },
            _ => {}
        }
    }

    pub(crate) fn scrap_naming(&self) -> modules::scrap::Naming {
        modules::scrap::Naming {
            year: self.scrap.year,
            style: self.scrap.style,
        }
    }

    /// At most one box is ticked; none keeps the default naming.
    fn ui_scrap_style(&mut self, ui: &mut egui::Ui) {
        use modules::scrap::NameStyle;
        let before = self.scrap.style;
        ui.horizontal(|ui| {
            let mut boxes = |ui: &mut egui::Ui, styles: &[(NameStyle, &str)]| {
                for &(style, label) in styles {
                    let mut ticked = self.scrap.style == style;
                    if ui.checkbox(&mut ticked, label).changed() {
                        self.scrap.style = if ticked { style } else { NameStyle::Current };
                    }
                }
            };
            boxes(ui, &NameStyle::NUMBERINGS);
            ui.separator();
            boxes(ui, &NameStyle::PRESETS);
        });
        if self.scrap.style != before {
            self.save_config();
        }
    }

    fn ui_scrap_naming(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let rename = ui.checkbox(&mut self.scrap.rename, self.lang.scrap_rename);
            let preset = self.scrap.style.is_preset();
            let mut with_year = self.scrap.year || preset;
            let year = ui.add_enabled(
                self.scrap.rename && !preset,
                egui::Checkbox::new(&mut with_year, self.lang.scrap_year),
            );
            if year.changed() {
                self.scrap.year = with_year;
            }
            let titles = ui.add_enabled(
                self.scrap.rename,
                egui::Checkbox::new(&mut self.scrap.episode_title, self.lang.scrap_episode_title),
            );
            if rename.changed() || year.changed() || titles.changed() {
                self.save_config();
            }
        });
        if self.scrap.rename {
            self.ui_scrap_style(ui);
        }
    }

    fn ui_scrap_batch(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.workflow.editing.is_some() {
            return;
        }
        ui.add_enabled_ui(!self.batch_running(), |ui| {
            ui.horizontal(|ui| {
                if ui.button(self.lang.scrap_folder).clicked()
                    && let Some(folder) = rfd::FileDialog::new().pick_folder()
                {
                    self.current_stem = folder
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    self.current_files = vec![folder];
                    self.scrap
                        .results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clear();
                }
                if ui
                    .add_enabled(
                        !self.current_files.is_empty(),
                        egui::Button::new(self.lang.scrap_queue),
                    )
                    .clicked()
                {
                    if self.tmdb_api_key.is_empty() {
                        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) =
                            self.lang.scrap_error_no_key.into();
                    } else {
                        self.start_scrap_step(ScrapKind::Movie, ctx.clone());
                    }
                }
            });
        });
        if self.batch_running() {
            return;
        }
        self.follow_scrap_renames();
        let results = self
            .scrap
            .renamed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if results.is_empty() {
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("scrap_renamed")
            .max_height(120.0)
            .show(ui, |ui| {
                for result in &results {
                    let old = result.original.file_name().unwrap_or_default();
                    let line = format!("{} → {}", old.to_string_lossy(), result.new_name);
                    match &result.error {
                        Some(e) => ui.label(format!("⚠️ {line} : {e}")),
                        None => ui.label(line),
                    };
                }
            });
        #[cfg(target_os = "android")]
        self.ui_scrap_undo(ui);
    }

    /// Gives back their name to the files renamed by the last search.
    pub(super) fn ui_scrap_undo(&mut self, ui: &mut egui::Ui) {
        if self.batch_running() || self.workflow.editing.is_some() {
            return;
        }
        let results = self
            .scrap
            .renamed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let count = results.iter().filter(|r| r.success).count();
        if count > 0
            && ui
                .button(self.lang.rename_undo.replace("{}", &count.to_string()))
                .clicked()
        {
            let undone = modules::scrap::undo_movie_renames(&results);
            self.follow_renames(&undone);
            let failed: Vec<_> = undone.into_iter().filter(|r| !r.success).collect();
            *self.scrap.renamed.lock().unwrap_or_else(|e| e.into_inner()) = failed;
        }
    }
}
