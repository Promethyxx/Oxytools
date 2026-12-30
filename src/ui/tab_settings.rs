use super::*;

impl OxytoolsApp {
    pub(super) fn ui_settings(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.vertical(|ui| {
            #[cfg(target_os = "android")]
            ui.heading(self.lang.settings_heading);
            if self.shows("general") {
                if ui.button(self.lang.tut_open).clicked() {
                    self.tutorial_page = Some(0);
                }
                let old_theme = self.current_theme.clone();
                ui.horizontal(|ui| {
                    ui.label(self.lang.settings_theme);
                    egui::ComboBox::from_id_salt("theme_sel")
                        .selected_text(match self.current_theme.as_str() {
                            "Light" => self.lang.settings_theme_light,
                            "Dark" => self.lang.settings_theme_dark,
                            _ => self.lang.settings_theme_auto,
                        })
                        .show_ui(ui, |ui| {
                            let mut themes = [
                                ("Auto", self.lang.settings_theme_auto),
                                ("Light", self.lang.settings_theme_light),
                                ("Dark", self.lang.settings_theme_dark),
                            ];
                            crate::lang::sort_options(self.lang_id, &mut themes);
                            for (id, label) in themes {
                                ui.selectable_value(&mut self.current_theme, id.into(), label);
                            }
                        });
                });
                if self.current_theme != old_theme {
                    self.apply_theme(ctx);
                    self.save_config();
                }
                ui.horizontal(|ui| {
                    ui.label(self.lang.settings_language);
                    let lang_label = crate::lang::LANGUAGES
                        .iter()
                        .find(|l| l.id == self.lang_id)
                        .map_or_else(|| "English".to_string(), crate::lang::Language::label);
                    egui::ComboBox::from_id_salt("lang_sel")
                        .selected_text(&lang_label)
                        .show_ui(ui, |ui| {
                            for language in crate::lang::sorted() {
                                if ui
                                    .selectable_label(self.lang_id == language.id, language.label())
                                    .clicked()
                                {
                                    let (lang, lang_id) = crate::lang::get(language.id);
                                    self.set_lang(lang, lang_id);
                                    crate::fonts::apply(ctx, lang_id);
                                }
                            }
                        });
                });
                #[cfg(all(feature = "full", not(target_os = "android")))]
                if ui
                    .checkbox(&mut self.check_updates, self.lang.settings_updates)
                    .changed()
                {
                    self.save_config();
                }
            }
            #[cfg(target_os = "android")]
            ui.separator();
            if self.shows("performance") {
                ui.heading(self.lang.settings_performance);
                ui.horizontal(|ui| {
                    ui.label(self.lang.settings_max_jobs);
                    if ui
                        .add(
                            egui::Slider::new(&mut self.max_parallel_jobs, 1..=16)
                                .text(self.lang.settings_threads),
                        )
                        .changed()
                    {
                        self.save_config();
                    }
                });
                ui.label(self.lang.settings_jobs_hint);
            }
            #[cfg(target_os = "android")]
            ui.separator();
            if self.shows("config") {
                ui.heading(self.lang.settings_config_dir);
                ui.horizontal(|ui| {
                    let current = self.config_dir();
                    ui.label(
                        egui::RichText::new(current.to_string_lossy())
                            .weak()
                            .italics(),
                    );
                });
                ui.horizontal(|ui| {
                    if ui
                        .button(format!("📁 {}", self.lang.scrap_browse_keys))
                        .clicked()
                    {
                        self.pick(Target::ConfigDir);
                    }
                    if self.custom_config_dir.is_some()
                        && ui.button(self.lang.settings_config_dir_reset).clicked()
                    {
                        self.custom_config_dir = None;
                        // Remove config_dir from the bootstrap
                        let bootstrap_dir = Self::exe_config_dir();
                        if let Ok(c) = std::fs::read_to_string(bootstrap_dir.join("settings.toml"))
                            && let Ok(mut parsed) = c.parse::<toml::Table>()
                        {
                            if let Some(app) = parsed.get_mut("app").and_then(|a| a.as_table_mut())
                            {
                                app.remove("config_dir");
                            }
                            let _ = std::fs::write(
                                bootstrap_dir.join("settings.toml"),
                                toml::to_string(&parsed).unwrap_or_default(),
                            );
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(self.lang.settings_config_dir_hint)
                        .small()
                        .weak(),
                );
            }
            if self.shows("menu") {
                #[cfg(all(feature = "full", any(windows, target_os = "linux")))]
                {
                    if !crate::shell::is_store_install() {
                        #[cfg(target_os = "android")]
                        ui.separator();
                        let (heading, hint) = if cfg!(windows) {
                            (
                                self.lang.settings_shell_heading,
                                self.lang.settings_shell_hint,
                            )
                        } else {
                            (
                                self.lang.settings_dolphin_heading,
                                self.lang.settings_dolphin_hint,
                            )
                        };
                        ui.heading(heading);
                        let installed = crate::shell::is_installed();
                        ui.horizontal(|ui| {
                            let label = if installed {
                                self.lang.settings_shell_update
                            } else {
                                self.lang.settings_shell_install
                            };
                            if ui.button(label).clicked() {
                                let msg = match crate::shell::install(self.lang) {
                                    Ok(_) => self.lang.settings_shell_done_installed.to_string(),
                                    Err(e) => format!("⚠️ {}", e),
                                };
                                *self.status.lock().unwrap_or_else(|e| e.into_inner()) = msg;
                            }
                            if installed && ui.button(self.lang.settings_shell_remove).clicked() {
                                let msg = match crate::shell::uninstall() {
                                    Ok(_) => self.lang.settings_shell_done_removed.to_string(),
                                    Err(e) => format!("⚠️ {}", e),
                                };
                                *self.status.lock().unwrap_or_else(|e| e.into_inner()) = msg;
                            }
                        });
                        ui.label(egui::RichText::new(hint).small().weak());
                    }
                }
            }
            #[cfg(target_os = "android")]
            ui.separator();
            if self.shows("logs") {
                #[cfg(not(target_os = "android"))]
                ui.heading(self.lang.settings_logs);
                #[cfg(not(target_os = "android"))]
                if ui.button(self.lang.settings_open_log).clicked() {
                    let log_path = self.config_dir().join("oxytools.log");
                    if log_path.exists() {
                        let _ = open::that(&log_path);
                    } else {
                        *self.status.lock().unwrap_or_else(|e| e.into_inner()) =
                            self.lang.settings_no_log.into();
                    }
                }
            }
        });
    }
}
