// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Interface rendering (egui)
// ═══════════════════════════════════════════════════════════════
#[cfg(feature = "full")]
use crate::app_state::ScrapeEntry;
use crate::app_state::{ModuleType, OxytoolsApp};
use crate::picker::Target;
use crate::{VERSION, log_error, modules};
use eframe::egui;
#[cfg(feature = "full")]
use std::sync::{Arc, Mutex};
mod actions;
mod dialogs;
#[cfg(not(target_os = "android"))]
mod file_list;
mod info;
#[cfg(not(target_os = "android"))]
mod nav;
mod sections;
#[cfg(feature = "screenshots")]
pub(crate) mod shots;
mod tab_archive;
#[cfg(feature = "full")]
mod tab_audio;
mod tab_doc;
mod tab_image;
mod tab_rename;
#[cfg(feature = "full")]
mod tab_scrapper;
mod tab_settings;
#[cfg(feature = "full")]
mod tab_tag;
#[cfg(feature = "full")]
mod tab_video;
mod tab_workflow;
mod tutorial;
impl OxytoolsApp {
    fn set_lang(&mut self, lang: &'static crate::lang::Lang, lang_id: &'static str) {
        self.translate_idle_status(self.lang, lang);
        self.lang = lang;
        self.lang_id = lang_id;
        self.save_config();
        #[cfg(all(feature = "full", any(windows, target_os = "linux")))]
        if let Err(e) = crate::shell::refresh(lang) {
            crate::log_error(&format!("Shell menu update: {}", e));
        }
    }

    /// Takes the dropped or picked files. They join the list, except in the
    /// scrapper which works on one title, and on Android.
    pub(crate) fn add_files(&mut self, files: Vec<std::path::PathBuf>) {
        #[cfg(feature = "full")]
        let single = self.module_actif == ModuleType::Scrapper;
        #[cfg(not(feature = "full"))]
        let single = false;
        if single || cfg!(target_os = "android") {
            self.current_files.clear();
            self.archive_additions.clear();
        }
        for file in files {
            if !self.current_files.contains(&file) {
                self.current_files.push(file);
            }
        }
        if let Some(first) = self.current_files.first() {
            self.current_stem = first
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
        }
        #[cfg(feature = "full")]
        self.results_ui
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        if !self.current_files.is_empty() {
            *self.status.lock().unwrap_or_else(|e| e.into_inner()) = self
                .lang
                .files_loaded
                .replace("{}", &self.current_files.len().to_string());
        }
    }

    /// Takes one file out of the list.
    fn remove_file(&mut self, index: usize) {
        if index >= self.current_files.len() {
            return;
        }
        self.current_files.remove(index);
        if self.current_files.is_empty() {
            self.clear_queue();
            return;
        }
        // The search results belong to the first file.
        if index == 0 {
            self.current_stem = self.current_files[0]
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            #[cfg(feature = "full")]
            self.clear_scrap();
        }
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = self
            .lang
            .files_loaded
            .replace("{}", &self.current_files.len().to_string());
    }

    /// The status is stored as text, so the idle message is translated by hand.
    fn translate_idle_status(&self, from: &crate::lang::Lang, to: &crate::lang::Lang) {
        let mut status = self.status.lock().unwrap_or_else(|e| e.into_inner());
        if *status == from.drop_files {
            *status = to.drop_files.into();
        }
    }
}

impl OxytoolsApp {
    #[cfg(all(feature = "full", not(target_os = "android")))]
    fn ui_update(&mut self, ctx: &egui::Context) {
        use crate::updater::{self, State};
        let busy = self.batch_running();
        let mut chosen = None;
        let mut dismissed = false;
        {
            let state = self.update.lock().unwrap_or_else(|e| e.into_inner());
            if matches!(*state, State::Idle) {
                return;
            }
            if matches!(*state, State::Restart) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            egui::Window::new("Oxytools")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| match &*state {
                    State::Available(release) => {
                        ui.label(self.lang.update_available.replace("{}", &release.version));
                        ui.horizontal(|ui| {
                            // Restarting now would stop the running batch.
                            if ui
                                .add_enabled(!busy, egui::Button::new(self.lang.tag_yes))
                                .clicked()
                            {
                                chosen = Some(release.clone());
                            }
                            dismissed = ui.button(self.lang.tag_no).clicked();
                        });
                    }
                    State::Installing => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(self.lang.update_installing);
                        });
                    }
                    State::Failed(error) => {
                        ui.label(self.lang.update_failed.replace("{}", error));
                        dismissed = ui.button("OK").clicked();
                    }
                    State::Idle | State::Restart => {}
                });
        }
        if let Some(release) = chosen {
            updater::apply(&self.update, release, ctx.clone());
        } else if dismissed {
            *self.update.lock().unwrap_or_else(|e| e.into_inner()) = State::Idle;
        }
    }

    fn ui_batch_errors(&mut self, ui: &mut egui::Ui) {
        let errors = self
            .batch_errors
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if errors.is_empty() {
            return;
        }
        ui.colored_label(
            egui::Color32::RED,
            self.lang
                .failed_files
                .replace("{}", &errors.len().to_string()),
        );
        egui::ScrollArea::vertical()
            .id_salt("batch_errors")
            .max_height(150.0)
            .show(ui, |ui| {
                for (path, reason) in &errors {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    ui.label(name).on_hover_text(reason);
                }
            });
        if ui.button(self.lang.save_report).clicked() {
            self.pick(Target::Report);
        }
    }
}

impl eframe::App for OxytoolsApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::window::track(ctx, &mut self.window_geometry);
    }
    fn on_exit(&mut self) {
        #[cfg(not(feature = "screenshots"))]
        crate::window::save(self.window_geometry);
        // Kill all running ffmpeg processes on exit
        self.kill_processes();
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        if ctx.cumulative_pass_nr() == 0 {
            self.load_config();
            self.translate_idle_status(crate::lang::english(), self.lang);
            self.load_presets();
            if !self.tutorial_hidden {
                self.tutorial_page = Some(0);
            }
            self.apply_theme(ctx);
            self.verifier_deps();
        }
        #[cfg(feature = "screenshots")]
        self.drive_screenshots(ctx);
        // If a background job produced a result that replaces the queue
        // (e.g. a merge combining several PDFs into one), switch to it
        // here, otherwise the next operation would wrongly run on the
        // original files instead of the produced result.
        if let Some(nouveaux) = self
            .fichiers_produits
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            self.current_files = nouveaux;
        }
        self.advance_workflow(ctx);
        self.advance_queue(ctx);
        self.ui_tutorial(ctx);
        #[cfg(all(feature = "full", not(target_os = "android")))]
        self.ui_update(ctx);
        ctx.input(|i| {
            if !i.raw.dropped_files.is_empty() {
                // Since egui 0.36, DroppedFile is a trait: path() returns a
                // &Path directly (absolute on desktop), no more need for the
                // previous bytes/name fallback.
                let mut dropped: Vec<_> = i
                    .raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .collect();
                dropped.sort();
                self.add_files(dropped);
                if !self.current_files.is_empty() {
                    *self.status.lock().unwrap_or_else(|e| e.into_inner()) = self
                        .lang
                        .files_loaded
                        .replace("{}", &self.current_files.len().to_string());
                }
            }
        });
        if let Some(ref mut c) = self.process {
            if let Ok(Some(_)) = c.try_wait() {
                *self.status.lock().unwrap_or_else(|e| e.into_inner()) = self.lang.done.into();
                self.process = None;
            }
            ctx.request_repaint();
        }
        #[cfg(target_os = "android")]
        if self.ui_explorer(ui) {
            return;
        }
        #[cfg(not(target_os = "android"))]
        {
            if self.workflow.editing.is_none() {
                self.ui_rail(ui);
            }
            self.ui_action_column(ui);
            self.ui_action_bar(ui, ctx);
        }
        egui::CentralPanel::default().show(ui, |ui| {
            #[cfg(target_os = "android")]
            {
                ui.add_space(crate::android::TOP_MARGIN);
                ui.vertical_centered(|ui| {
                    ui.heading(format!("{} {}", crate::APP_NAME.to_uppercase(), VERSION))
                });
            }
            if !self.deps_manquantes.is_empty() {
                ui.colored_label(
                    egui::Color32::RED,
                    self.lang
                        .missing
                        .replace("{}", &self.deps_manquantes.join(", ")),
                );
            }
            #[cfg(target_os = "android")]
            ui.separator();
            if self.workflow.editing.is_some() {
                self.ui_edit_header(ui);
                ui.separator();
            } else {
                #[cfg(target_os = "android")]
                {
                    ui.horizontal_wrapped(|ui| {
                        for (m, txt) in self.modules() {
                            if ui
                                .selectable_value(&mut self.module_actif, m, txt)
                                .clicked()
                            {
                                self.load_config();
                            }
                        }
                    });
                    ui.separator();
                }
            }
            let shown = (self.module_actif, self.format_choisi.clone());
            match self.module_actif {
                ModuleType::Archive => self.ui_archive(ui, ctx),
                ModuleType::Doc => self.ui_doc(ui),
                ModuleType::Image => self.ui_image(ui),
                #[cfg(feature = "full")]
                ModuleType::Audio => self.ui_audio(ui),
                #[cfg(feature = "full")]
                ModuleType::Video => self.ui_video(ui),
                #[cfg(feature = "full")]
                ModuleType::Scrapper => self.ui_scrapper(ui, ctx),
                #[cfg(feature = "full")]
                ModuleType::Tag => self.ui_tag(ui),
                ModuleType::Rename => self.ui_rename(ui),
                ModuleType::Workflow => self.ui_workflow(ui, ctx),
                ModuleType::Settings => self.ui_settings(ui, ctx),
            }
            if shown.0 == self.module_actif && shown.1 != self.format_choisi {
                self.save_config();
            }
            self.ui_info(ui);
            #[cfg(target_os = "android")]
            self.ui_edit_buttons(ui);
            #[cfg(target_os = "android")]
            if self.can_run() {
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(self.lang.run_all).clicked() {
                        self.lancer_batch(ctx.clone());
                    }
                    self.ui_queue_add(ui);
                });
            }
            if self.current_files.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(self.lang.drop_here);
                        #[cfg(target_os = "android")]
                        {
                            ui.add_space(5.0);
                            if ui.button(self.lang.browse).clicked() {
                                self.pick(Target::Files);
                            }
                        }
                    });
                });
            }
            #[cfg(target_os = "android")]
            {
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    self.ui_status(ui, ctx);
                    self.ui_cancel(ui);
                    self.ui_batch_control(ui);
                });
            }
            self.ui_batch_errors(ui);
            self.ui_queue(ui, ctx);
            #[cfg(not(target_os = "android"))]
            if !self.current_files.is_empty()
                && !matches!(self.module_actif, ModuleType::Settings | ModuleType::Rename)
            {
                self.ui_file_list(ui);
            }
            #[cfg(target_os = "android")]
            self.ui_clear_all(ui);
        });
    }
}

impl OxytoolsApp {
    /// The tabs in display order, settings last.
    fn modules(&self) -> Vec<(ModuleType, &'static str)> {
        let mut mods = vec![
            (ModuleType::Archive, self.lang.tab_archive),
            #[cfg(feature = "full")]
            (ModuleType::Audio, self.lang.tab_audio),
            (ModuleType::Doc, self.lang.tab_doc),
            (ModuleType::Image, self.lang.tab_image),
            (ModuleType::Rename, self.lang.tab_rename),
            #[cfg(feature = "full")]
            (ModuleType::Scrapper, self.lang.tab_scrapper),
            #[cfg(feature = "full")]
            (ModuleType::Tag, self.lang.tab_tag),
            #[cfg(feature = "full")]
            (ModuleType::Video, self.lang.tab_video),
        ];
        crate::lang::sort_options(self.lang_id, &mut mods);
        mods.push((ModuleType::Workflow, self.lang.tab_workflow));
        mods.push((ModuleType::Settings, self.lang.tab_settings));
        mods
    }

    /// Whether the current tab can run the queued files as a batch.
    fn can_run(&self) -> bool {
        #[cfg(not(feature = "full"))]
        let hide_exec = matches!(
            self.module_actif,
            ModuleType::Settings | ModuleType::Workflow | ModuleType::Rename
        );
        #[cfg(feature = "full")]
        let hide_exec = matches!(
            self.module_actif,
            ModuleType::Settings
                | ModuleType::Workflow
                | ModuleType::Rename
                | ModuleType::Scrapper
                | ModuleType::Tag
        );
        !self.current_files.is_empty()
            && !hide_exec
            && self.workflow.editing.is_none()
            && self.workflow.run.is_none()
    }

    fn ui_queue_add(&mut self, ui: &mut egui::Ui) {
        if let Some(entry) = self.queue_entry()
            && ui.button(self.lang.queue_add).clicked()
        {
            self.queue.journal().add(entry);
        }
    }

    fn ui_clear_all(&mut self, ui: &mut egui::Ui) {
        // On Android the rename tab has its own button next to the rules.
        let shown = cfg!(not(target_os = "android")) || self.module_actif != ModuleType::Rename;
        if shown && !self.current_files.is_empty() && ui.button(self.lang.clear_all).clicked() {
            self.clear_queue();
        }
    }

    fn ui_cancel(&mut self, ui: &mut egui::Ui) {
        let converting = !self
            .active_pids
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty();
        if converting && self.workflow.run.is_none() && ui.button(self.lang.wf_cancel).clicked() {
            self.cancel_conversions();
        }
    }

    /// Progress of the running batch, or the last status message.
    fn ui_status(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let completed = *self
            .completed_jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let total = *self.total_jobs.lock().unwrap_or_else(|e| e.into_inner());
        let running: Vec<f32> = self
            .conv_progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .copied()
            .collect();
        let active = *self.active_jobs.lock().unwrap_or_else(|e| e.into_inner());
        let ff_progress = !running.is_empty();
        if ff_progress && active <= 1 {
            // ffmpeg conversion running, progress bar for the current file
            let progress: f32 = running.iter().sum();
            let pct = (progress * 100.0).round() as u32;
            ui.heading(format!("⚙️ {} {}%", completed + 1, pct));
            ui.add(egui::ProgressBar::new(progress).animate(false));
        } else if ff_progress && total > 0 {
            // Several at once: one bar for the whole batch.
            let done = completed as f32 + running.iter().sum::<f32>();
            let progress = (done / total as f32).min(1.0);
            ui.heading(crate::lang::fmt3(
                self.lang.processing_pct,
                &completed.to_string(),
                &total.to_string(),
                &((progress * 100.0).round() as u32).to_string(),
            ));
            ui.add(egui::ProgressBar::new(progress).animate(false));
        } else if total > 0 && completed < total {
            let pct = (completed as f32 / total as f32 * 100.0).round() as u32;
            ui.heading(crate::lang::fmt3(
                self.lang.processing_pct,
                &completed.to_string(),
                &total.to_string(),
                &pct.to_string(),
            ));
            ui.add(egui::ProgressBar::new(completed as f32 / total as f32).animate(true));
            self.ui_archive_progress(ui, ctx);
            ui.small(crate::lang::fmt2(
                self.lang.active_pending,
                &active.to_string(),
                &self
                    .job_queue
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .len()
                    .to_string(),
            ));
        } else if self
            .backup_running
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            self.ui_archive_progress(ui, ctx);
        } else if total > 0 && completed >= total {
            ui.heading(self.lang.done_processed.replace("{}", &total.to_string()));
        } else {
            ui.heading(&*self.status.lock().unwrap_or_else(|e| e.into_inner()));
        }
        if ff_progress {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

impl OxytoolsApp {
    /// Empties the file list and forgets what was shown about those files.
    pub(crate) fn clear_queue(&mut self) {
        self.current_files.clear();
        self.current_stem.clear();
        self.archive_additions.clear();
        #[cfg(feature = "full")]
        self.clear_scrap();
        if !self.batch_running() {
            *self.total_jobs.lock().unwrap_or_else(|e| e.into_inner()) = 0;
            *self
                .completed_jobs
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = 0;
            *self.status.lock().unwrap_or_else(|e| e.into_inner()) = self.lang.drop_files.into();
        }
    }

    /// Stops the running ffmpeg and mkvmerge processes.
    fn kill_processes(&self) {
        let pids = std::mem::take(&mut *self.active_pids.lock().unwrap_or_else(|e| e.into_inner()));
        for pid in pids {
            #[cfg(unix)]
            {
                let _ = std::process::Command::new("kill")
                    .arg(pid.to_string())
                    .status();
            }
            #[cfg(windows)]
            {
                let _ = crate::modules::binaries::silent_cmd("taskkill".into())
                    .args(["/PID", &pid.to_string(), "/F"])
                    .status();
            }
        }
    }

    /// Drops the waiting files and stops the conversions in progress.
    pub(crate) fn cancel_conversions(&mut self) {
        let mut queue = self.job_queue.lock().unwrap_or_else(|e| e.into_inner());
        let dropped = queue.len();
        queue.clear();
        let mut total = self.total_jobs.lock().unwrap_or_else(|e| e.into_inner());
        *total = total.saturating_sub(dropped);
        drop(total);
        drop(queue);
        self.stop_queue();
        self.kill_processes();
    }

    /// Pause, resume and what is left of the running batch.
    fn ui_batch_control(&mut self, ui: &mut egui::Ui) {
        if !self.batch_running() {
            return;
        }
        let waiting = !self
            .job_queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty();
        let paused = self.queue.paused();
        if paused && ui.button(self.lang.queue_resume).clicked() {
            self.queue.set_paused(false);
        } else if !paused && waiting && ui.button(self.lang.queue_pause).clicked() {
            self.queue.set_paused(true);
        }
        #[cfg(feature = "full")]
        let running: f32 = self
            .conv_progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .sum();
        #[cfg(not(feature = "full"))]
        let running = 0.0;
        let stats = self.queue.stats();
        if !paused && let Some(left) = stats.time_left(running) {
            let secs = left.as_secs();
            let left = format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60);
            ui.small(self.lang.queue_time.replace("{}", &left));
        }
        if let Some(bytes) = stats.output_size() {
            let size = format!("{:.1} MB", bytes as f64 / 1_048_576.0);
            ui.small(self.lang.queue_size.replace("{}", &size));
        }
    }

    /// The batches waiting, including those left by the previous session.
    fn ui_queue(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let entries: Vec<(u64, String, usize)> = {
            let journal = self.queue.journal();
            journal
                .entries
                .iter()
                .filter(|e| Some(e.id) != journal.current || !self.batch_running())
                .map(|e| (e.id, e.module.clone(), e.files.len()))
                .collect()
        };
        if entries.is_empty() {
            return;
        }
        ui.separator();
        ui.strong(self.lang.queue_title);
        let mut removed = None;
        for (id, module, files) in &entries {
            let tab = match module.as_str() {
                "archive" => self.lang.tab_archive,
                "audio" => self.lang.tab_audio,
                "video" => self.lang.tab_video,
                "doc" => self.lang.tab_doc,
                _ => self.lang.tab_image,
            };
            ui.horizontal(|ui| {
                ui.label(format!("{tab} · {files}"));
                if ui.small_button("✖").clicked() {
                    removed = Some(*id);
                }
            });
        }
        if let Some(id) = removed {
            self.queue.journal().remove(id);
        }
        if !self.batch_running() && ui.button(self.lang.queue_start).clicked() {
            // A batch interrupted in this session waits like the others.
            self.queue.journal().current = None;
            self.queue.playing = true;
            self.start_queued(ctx);
        }
    }

    /// Bytes handled by the running archive work, with a button to stop it.
    fn ui_archive_progress(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (done, expected) = self.archive_progress.bytes();
        if expected > 0 {
            let mb = |bytes: u64| bytes as f64 / 1_048_576.0;
            ui.add(
                egui::ProgressBar::new(done as f32 / expected as f32).text(format!(
                    "{:.1} / {:.1} MB",
                    mb(done),
                    mb(expected)
                )),
            );
            if ui.button(self.lang.wf_cancel).clicked() {
                self.cancel_archive_jobs();
            }
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// Loudness checkbox followed by its two targets; true when a value changed.
#[cfg(feature = "full")]
fn loudness_row(ui: &mut egui::Ui, label: &str, enabled: &mut bool, broadcast: &mut bool) -> bool {
    ui.horizontal(|ui| {
        let mut changed = ui.checkbox(enabled, label).changed();
        ui.add_enabled_ui(*enabled, |ui| {
            changed |= ui.radio_value(broadcast, false, "-16 LUFS").changed();
            changed |= ui.radio_value(broadcast, true, "-23 LUFS").changed();
        });
        changed
    })
    .inner
}
