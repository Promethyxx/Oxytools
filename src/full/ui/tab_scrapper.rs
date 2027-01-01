use super::*;
use crate::choices::ScrapKind;
use crate::full::state::ScrapeEntry;
use crate::scrap_step::Reply;

impl OxytoolsApp {
    pub(crate) fn ui_scrapper(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.shows("keys") {
            // ── Key fields ───────────────────────────────────────────
            ui.horizontal(|ui| {
                ui.label(self.core.lang.scrap_tmdb_key);
                ui.add(egui::TextEdit::singleline(&mut self.core.full.tmdb_api_key).password(true));
            });
            ui.horizontal(|ui| {
                ui.label(self.core.lang.scrap_fanart_key);
                ui.add(
                    egui::TextEdit::singleline(&mut self.core.full.fanart_api_key).password(true),
                );
            });
            // ── .env target path ─────────────────────────────────────
            let default_env = self.core.config_dir().join(".env");
            let save_target = self
                .core
                .full
                .keys_env_path
                .clone()
                .unwrap_or_else(|| default_env.clone());
            ui.horizontal(|ui| {
                ui.label(self.core.lang.scrap_keys_path);
                ui.label(
                    egui::RichText::new(save_target.to_string_lossy())
                        .weak()
                        .italics(),
                );
                if ui.small_button(self.core.lang.scrap_browse_keys).clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .add_filter("env", &["env"])
                        .set_file_name(".env")
                        .save_file()
                {
                    self.core.full.keys_env_path = Some(p);
                    self.core.save_config();
                }
            });
            // ── Save / Load ──────────────────────────────────────────
            ui.horizontal(|ui| {
                if ui.button(self.core.lang.scrap_save_keys).clicked() {
                    let target = self
                        .core
                        .full
                        .keys_env_path
                        .clone()
                        .unwrap_or_else(|| default_env.clone());
                    let do_write = if target.exists() {
                        rfd::MessageDialog::new()
                            .set_title("Oxytools")
                            .set_description(format!(
                                "{} — {}",
                                target.to_string_lossy(),
                                self.core.lang.scrap_overwrite
                            ))
                            .set_buttons(rfd::MessageButtons::YesNo)
                            .show()
                            == rfd::MessageDialogResult::Yes
                    } else {
                        true
                    };
                    if do_write {
                        self.core.save_keys(&target);
                    }
                }
                if ui.button(self.core.lang.scrap_load_keys).clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .add_filter("env", &["env", "txt"])
                        .pick_file()
                {
                    self.core.import_keys_file(p);
                }
            });
            // ── Save/load status ─────────────────────────────────────
            if !self.core.full.scrap.status.is_empty() {
                ui.label(
                    egui::RichText::new(&self.core.full.scrap.status)
                        .weak()
                        .small(),
                );
            }
            ui.separator();
        }
        if self.shows("search") {
            // ── Fanart/clearlogo options (point 2) ───────────────────
            ui.horizontal(|ui| {
                ui.checkbox(
                    &mut self.core.full.scrap.fetch_fanart,
                    self.core.lang.scrap_fetch_fanart,
                );
                ui.checkbox(
                    &mut self.core.full.scrap.fetch_clearlogo,
                    self.core.lang.scrap_fetch_clearlogo,
                );
                ui.separator();
                let was_enabled = self.core.full.scrap.manual_search_enabled;
                ui.checkbox(
                    &mut self.core.full.scrap.manual_search_enabled,
                    self.core.lang.scrap_manual_search,
                );
                // Open the popup immediately when the box is checked
                if self.core.full.scrap.manual_search_enabled && !was_enabled {
                    self.core.full.scrap.popup_query =
                        Some(self.core.selection.current_stem.clone());
                }
                // Close it when unchecked
                if !self.core.full.scrap.manual_search_enabled
                    && self.core.full.scrap.popup_query.is_some()
                {
                    self.core.full.scrap.popup_query = None;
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
            self.ui_scrap_batch(ui);
        }
        // A file of the queue waits for a choice, whatever the open section.
        self.ui_scrap_choice(ui);
        if self.shows("search") {
            #[cfg(not(target_os = "android"))]
            ui.separator();
            // ── Search ───────────────────────────────────────────────
            ui.horizontal(|ui| {
                if ui.button(self.core.lang.scrap_movie).clicked()
                    && !self.core.record_scrap(ScrapKind::Movie)
                {
                    self.core.search_loaded(false);
                }
                if ui.button(self.core.lang.scrap_series).clicked()
                    && !self.core.record_scrap(ScrapKind::Series)
                {
                    self.core.search_loaded(true);
                }
            });
        }
        // Check the no_result flag between frames and open the popup
        if *self
            .core
            .full
            .scrap
            .no_result_flag
            .lock()
            .unwrap_or_else(|e| e.into_inner())
        {
            *self
                .core
                .full
                .scrap
                .no_result_flag
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = false;
            self.core.full.scrap.popup_query = Some(self.core.selection.current_stem.clone());
        }
        // ── No result popup ──────────────────────────────────────
        if self.core.full.scrap.popup_query.is_some() {
            let mut open = true;
            egui::Window::new(self.core.lang.scrap_retry_hint)
                .collapsible(false)
                .resizable(false)
                .open(&mut open)
                .show(ctx, |ui| {
                    let Some(q) = self.core.full.scrap.popup_query.as_mut() else {
                        return;
                    };
                    ui.text_edit_singleline(q);
                    let query = q.clone();
                    ui.horizontal(|ui| {
                        if ui.button(self.core.lang.scrap_retry_search).clicked() {
                            self.core.full.scrap.popup_query = None;
                            self.core.search_typed(&query);
                        }
                    });
                });
            if !open {
                self.core.full.scrap.popup_query = None;
                self.core.full.scrap.manual_search_enabled = false;
            }
        }
        if self.shows("library") {
            self.ui_library(ui);
            if cfg!(not(target_os = "android")) && !self.core.full.scrap.status.is_empty() {
                ui.label(
                    egui::RichText::new(&self.core.full.scrap.status)
                        .weak()
                        .small(),
                );
            }
        }
        if self.shows("search") {
            ui.separator();
            // ── Results with year + larger images + fullscreen (point 3) ────────────
            let entries = self
                .core
                .full
                .scrap
                .results
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            egui::ScrollArea::vertical()
                .max_height(400.0)
                .show(ui, |ui| {
                    for entry in &entries {
                        let texture = self.poster_texture(ui.ctx(), entry);
                        ui.horizontal(|ui| {
                            // Clickable image, size 90x135
                            if let Some(t) = &texture {
                                let img = egui::Image::new((t.id(), egui::vec2(90.0, 135.0)))
                                    .sense(egui::Sense::click());
                                let resp = ui.add(img);
                                if resp.clicked() {
                                    self.view.fullscreen = Some(t.clone());
                                }
                                resp.on_hover_text(self.core.lang.scrap_enlarge);
                            } else {
                                ui.allocate_space(egui::vec2(90.0, 135.0));
                            }
                            ui.vertical(|ui| {
                                // Title + year (point 3)
                                let year = entry.data.release_date.split('-').next().unwrap_or("");
                                ui.strong(format!("{} ({})", entry.data.title, year));
                                ui.label(egui::RichText::new(&entry.data.overview).small().weak());
                                if self.core.full.scrap.rename
                                    && !entry.data.is_series
                                    && let Some(file) = self.core.selection.current_files.first()
                                    && file.is_file()
                                    && let Some(name) = modules::scrap::video_stem(
                                        &entry.data,
                                        self.core.scrap_naming(),
                                    )
                                {
                                    let old =
                                        file.file_stem().unwrap_or_default().to_string_lossy();
                                    ui.label(format!("{old} → {name}"));
                                }
                                if self.core.full.scrap.rename
                                    && entry.data.is_series
                                    && !self.core.selection.current_files.is_empty()
                                {
                                    self.ui_series_preview(ui, &entry.data);
                                }
                                if !self.core.selection.current_files.is_empty()
                                    && !self.core.batch_running()
                                    && self.core.workflow.editing.is_none()
                                    && ui.button(self.core.lang.scrap_choose).clicked()
                                {
                                    self.core.apply_scrape(&entry.data);
                                }
                            });
                        });
                        ui.separator();
                    }
                });
        }
        // ── Fullscreen image (point 3) ───────────────────────────
        if self.view.fullscreen.is_some() {
            let mut open = true;
            egui::Window::new("🖼")
                .collapsible(false)
                .resizable(true)
                .open(&mut open)
                .show(ctx, |ui| {
                    if let Some(t) = &self.view.fullscreen {
                        let avail = ui.available_size();
                        ui.image((t.id(), avail));
                    }
                });
            if !open {
                self.view.fullscreen = None;
            }
        }
    }

    pub(crate) fn ui_scrap_choice(&mut self, ui: &mut egui::Ui) {
        let lang = self.core.lang;
        let rename = self
            .core
            .full
            .scrap
            .rename
            .then_some(self.core.scrap_naming());
        let mut slot = self
            .core
            .workflow
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let Some(pending) = slot.as_mut() else {
            return;
        };
        let mut reply = None;
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(&pending.label);
            if ui.button("✖").clicked() {
                reply = Some(Reply::Skip);
            }
            if ui.button(lang.scrap_stop).clicked() {
                self.core
                    .full
                    .scrap
                    .stop
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                reply = Some(Reply::Skip);
            }
        });
        ui.horizontal(|ui| {
            ui.text_edit_singleline(&mut pending.query);
            if ui.button(lang.scrap_retry_search).clicked() {
                reply = Some(Reply::Search(pending.query.clone()));
            }
        });
        if pending.results.is_empty() {
            ui.label(lang.scrap_no_results);
        }
        egui::ScrollArea::vertical()
            .id_salt("wf_scrap_choice")
            .max_height(250.0)
            .show(ui, |ui| {
                for result in &pending.results {
                    let year = result.release_date.split('-').next().unwrap_or("");
                    ui.strong(format!("{} ({year})", result.title));
                    if let Some(name) = rename
                        .filter(|_| !result.is_series)
                        .and_then(|naming| modules::scrap::video_stem(result, naming))
                    {
                        ui.label(format!("→ {name}"));
                    }
                    ui.label(egui::RichText::new(&result.overview).small().weak());
                    if ui.button(lang.scrap_choose).clicked() {
                        reply = Some(Reply::Pick(Box::new(result.clone())));
                    }
                    ui.separator();
                }
            });
        if let Some(reply) = reply {
            if let Err(e) = pending.reply.send(reply) {
                log_error(&format!("Workflow: scrap choice lost: {e}"));
            }
            *slot = None;
        }
    }

    fn ui_scrap_source(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let anime = ui.checkbox(&mut self.core.full.scrap.anime, self.core.lang.scrap_anime);
            ui.separator();
            ui.label(self.core.lang.scrap_language);
            let before = self.core.full.scrap.language.clone();
            let same = self.core.lang.scrap_language_app;
            let selected = crate::lang::LANGUAGES
                .iter()
                .find(|l| l.id == self.core.full.scrap.language)
                .map_or(same, |l| l.name);
            egui::ComboBox::from_id_salt("scrap_language")
                .selected_text(selected)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.core.full.scrap.language, String::new(), same);
                    for language in crate::lang::LANGUAGES {
                        ui.selectable_value(
                            &mut self.core.full.scrap.language,
                            language.id.into(),
                            language.name,
                        );
                    }
                });
            if anime.changed() || self.core.full.scrap.language != before {
                self.core.save_config();
            }
        });
    }

    fn ui_library(&mut self, ui: &mut egui::Ui) {
        use modules::library::Kind;
        let lang = self.core.lang;
        let label = move |kind| match kind {
            Kind::MissingNfo => lang.lib_missing_nfo,
            Kind::MissingPoster => lang.lib_missing_poster,
            Kind::MissingEpisodes => lang.lib_missing_episodes,
            Kind::Duplicate => lang.lib_duplicate,
            Kind::Name => lang.lib_name,
            Kind::Language => lang.lib_language,
        };
        let running = self
            .core
            .full
            .scrap
            .library_report
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(Option::is_none);
        let report = self
            .core
            .full
            .scrap
            .library_report
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !running && !self.core.selection.current_files.is_empty(),
                    egui::Button::new(lang.lib_check),
                )
                .clicked()
            {
                self.core.check_library();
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
            {
                self.core.export_library(&path, issues, label);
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

    /// The poster of a result, uploaded to the window the first time it is shown.
    fn poster_texture(
        &mut self,
        ctx: &egui::Context,
        entry: &ScrapeEntry,
    ) -> Option<egui::TextureHandle> {
        let (key, poster) = entry.data.poster_path.as_ref().zip(entry.poster.as_ref())?;
        let texture = self.view.posters.entry(key.clone()).or_insert_with(|| {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [poster.width() as usize, poster.height() as usize],
                poster.as_flat_samples().as_slice(),
            );
            ctx.load_texture(format!("p_{}", entry.data.id), image, Default::default())
        });
        Some(texture.clone())
    }

    fn ui_series_preview(&mut self, ui: &mut egui::Ui, data: &modules::scrap::ScrapeResult) {
        let naming = self.core.scrap_naming();
        let titles = self.core.full.scrap.episode_title;
        // A preview made with other choices is no longer shown.
        let key = format!(
            "{}|{naming:?}|{titles}|{}|{:?}",
            data.id,
            self.core.metadata_language(),
            self.core.selection.current_files
        );
        if ui.button(self.core.lang.scrap_preview).clicked() {
            self.core.preview_series(data, key.clone());
        }
        let preview = self
            .core
            .full
            .scrap
            .preview
            .lock()
            .unwrap_or_else(|e| e.into_inner());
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

    /// At most one box is ticked; none keeps the default naming.
    fn ui_scrap_style(&mut self, ui: &mut egui::Ui) {
        use modules::scrap::NameStyle;
        let before = self.core.full.scrap.style;
        ui.horizontal(|ui| {
            let mut boxes = |ui: &mut egui::Ui, styles: &[(NameStyle, &str)]| {
                for &(style, label) in styles {
                    let mut ticked = self.core.full.scrap.style == style;
                    if ui.checkbox(&mut ticked, label).changed() {
                        self.core.full.scrap.style =
                            if ticked { style } else { NameStyle::Current };
                    }
                }
            };
            boxes(ui, &NameStyle::NUMBERINGS);
            ui.separator();
            boxes(ui, &NameStyle::PRESETS);
        });
        if self.core.full.scrap.style != before {
            self.core.save_config();
        }
    }

    fn ui_scrap_naming(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let rename = ui.checkbox(
                &mut self.core.full.scrap.rename,
                self.core.lang.scrap_rename,
            );
            let preset = self.core.full.scrap.style.is_preset();
            let mut with_year = self.core.full.scrap.year || preset;
            let year = ui.add_enabled(
                self.core.full.scrap.rename && !preset,
                egui::Checkbox::new(&mut with_year, self.core.lang.scrap_year),
            );
            if year.changed() {
                self.core.full.scrap.year = with_year;
            }
            let titles = ui.add_enabled(
                self.core.full.scrap.rename,
                egui::Checkbox::new(
                    &mut self.core.full.scrap.episode_title,
                    self.core.lang.scrap_episode_title,
                ),
            );
            if rename.changed() || year.changed() || titles.changed() {
                self.core.save_config();
            }
        });
        if self.core.full.scrap.rename {
            self.ui_scrap_style(ui);
        }
    }

    fn ui_scrap_batch(&mut self, ui: &mut egui::Ui) {
        if self.core.workflow.editing.is_some() {
            return;
        }
        ui.add_enabled_ui(!self.core.batch_running(), |ui| {
            ui.horizontal(|ui| {
                if ui.button(self.core.lang.scrap_folder).clicked()
                    && let Some(folder) = rfd::FileDialog::new().pick_folder()
                {
                    self.core.selection.current_stem = folder
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    self.core.selection.current_files = vec![folder];
                    self.core
                        .full
                        .scrap
                        .results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clear();
                }
                if ui
                    .add_enabled(
                        !self.core.selection.current_files.is_empty(),
                        egui::Button::new(self.core.lang.scrap_queue),
                    )
                    .clicked()
                {
                    if self.core.full.tmdb_api_key.is_empty() {
                        *self
                            .core
                            .exec
                            .status
                            .lock()
                            .unwrap_or_else(|e| e.into_inner()) =
                            self.core.lang.scrap_error_no_key.into();
                    } else {
                        self.core.start_scrap_step(ScrapKind::Movie);
                    }
                }
            });
        });
        if self.core.batch_running() {
            return;
        }
        self.core.follow_scrap_renames();
        let results = self
            .core
            .full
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
    pub(crate) fn ui_scrap_undo(&mut self, ui: &mut egui::Ui) {
        if self.core.batch_running() || self.core.workflow.editing.is_some() {
            return;
        }
        let results = self
            .core
            .full
            .scrap
            .renamed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let count = results.iter().filter(|r| r.success).count();
        if count > 0
            && ui
                .button(self.core.lang.rename_undo.replace("{}", &count.to_string()))
                .clicked()
        {
            let undone = modules::scrap::undo_movie_renames(&results);
            self.core.follow_renames(&undone);
            let failed: Vec<_> = undone.into_iter().filter(|r| !r.success).collect();
            *self
                .core
                .full
                .scrap
                .renamed
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = failed;
        }
    }
}
