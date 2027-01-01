// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Interface rendering (egui)
// ═══════════════════════════════════════════════════════════════
use crate::app_state::{ModuleType, OxytoolsApp};
#[cfg(feature = "full")]
use crate::choices::{TagAction, TagSection};
use crate::picker::Target;
use crate::{VERSION, log_error, modules};
use eframe::egui;
mod actions;
mod dialogs;
#[cfg(not(target_os = "android"))]
mod file_list;
mod info;
#[cfg(target_os = "android")]
mod mobile;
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
mod widgets;

impl OxytoolsApp {
    #[cfg(all(feature = "full", not(target_os = "android")))]
    fn ui_update(&mut self, ctx: &egui::Context) {
        use crate::updater::{self, State};
        let busy = self.core.batch_running();
        let mut chosen = None;
        let mut dismissed = false;
        {
            let state = self.core.update.lock().unwrap_or_else(|e| e.into_inner());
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
                        ui.label(
                            self.core
                                .lang
                                .update_available
                                .replace("{}", &release.version),
                        );
                        ui.horizontal(|ui| {
                            // Restarting now would stop the running batch.
                            if ui
                                .add_enabled(!busy, egui::Button::new(self.core.lang.tag_yes))
                                .clicked()
                            {
                                chosen = Some(release.clone());
                            }
                            dismissed = ui.button(self.core.lang.tag_no).clicked();
                        });
                    }
                    State::Installing => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(self.core.lang.update_installing);
                        });
                    }
                    State::Failed(error) => {
                        ui.label(self.core.lang.update_failed.replace("{}", error));
                        dismissed = ui.button("OK").clicked();
                    }
                    State::Idle | State::Restart => {}
                });
        }
        if let Some(release) = chosen {
            updater::apply(&self.core.update, release, ctx.clone());
        } else if dismissed {
            *self.core.update.lock().unwrap_or_else(|e| e.into_inner()) = State::Idle;
        }
    }

    fn ui_batch_errors(&mut self, ui: &mut egui::Ui) {
        let errors = self.core.exec.batch.lock().errors.clone();
        if errors.is_empty() {
            return;
        }
        ui.colored_label(
            egui::Color32::RED,
            self.core
                .lang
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
        if ui.button(self.core.lang.save_report).clicked() {
            self.pick(Target::Report);
        }
    }
}

impl eframe::App for OxytoolsApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        crate::window::track(ctx, &mut self.view.window_geometry);
        let window = ctx.clone();
        self.core.exec.connect(move || window.request_repaint());
    }
    fn on_exit(&mut self) {
        #[cfg(not(feature = "screenshots"))]
        crate::window::save(self.view.window_geometry);
        // Kill all running ffmpeg processes on exit
        self.core.kill_processes();
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        if ctx.cumulative_pass_nr() == 0 {
            self.core.load_config();
            self.core
                .translate_idle_status(crate::lang::english(), self.core.lang);
            self.core.load_presets();
            if !self.core.tutorial_hidden {
                self.view.tutorial_page = Some(0);
            }
            self.apply_theme(ctx);
        }
        #[cfg(feature = "screenshots")]
        self.drive_screenshots(ctx);
        // If a background job produced a result that replaces the queue
        // (e.g. a merge combining several PDFs into one), switch to it
        // here, otherwise the next operation would wrongly run on the
        // original files instead of the produced result.
        if let Some(nouveaux) = self
            .core
            .exec
            .produced
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            self.core.current_files = nouveaux;
        }
        self.core.advance_workflow();
        self.core.advance_queue();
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
                self.core.add_files(dropped);
                if !self.core.current_files.is_empty() {
                    *self
                        .core
                        .exec
                        .status
                        .lock()
                        .unwrap_or_else(|e| e.into_inner()) = self
                        .core
                        .lang
                        .files_loaded
                        .replace("{}", &self.core.current_files.len().to_string());
                }
            }
        });
        #[cfg(target_os = "android")]
        if self.ui_explorer(ui) {
            return;
        }
        #[cfg(target_os = "android")]
        {
            self.ui_header(ui);
            if self.core.workflow.editing.is_none() {
                self.ui_tab_bar(ui);
            }
            self.ui_mobile_bar(ui, ctx);
        }
        #[cfg(not(target_os = "android"))]
        {
            if self.core.workflow.editing.is_none() {
                self.ui_rail(ui);
            }
            self.ui_action_column(ui);
            self.ui_action_bar(ui, ctx);
        }
        egui::CentralPanel::default().show(ui, |ui| {
            // A phone screen is short, the whole tab scrolls under the finger.
            if cfg!(target_os = "android") {
                egui::ScrollArea::vertical().show(ui, |ui| self.ui_tab(ui, ctx));
            } else {
                self.ui_tab(ui, ctx);
            }
        });
    }
}

impl OxytoolsApp {
    /// What the current tab shows between the bars.
    fn ui_tab(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.core.workflow.editing.is_some() {
            self.ui_edit_header(ui);
            ui.separator();
        }
        let shown = (self.core.module_actif, self.core.format_choisi.clone());
        match self.core.module_actif {
            ModuleType::Archive => self.ui_archive(ui),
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
            ModuleType::Workflow => self.ui_workflow(ui),
            ModuleType::Settings => self.ui_settings(ui, ctx),
        }
        if shown.0 == self.core.module_actif && shown.1 != self.core.format_choisi {
            self.core.save_config();
        }
        self.ui_info(ui);
        let needs_files =
            !cfg!(target_os = "android") || self.core.module_actif != ModuleType::Settings;
        if needs_files && self.core.current_files.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.label(self.core.lang.drop_here);
                });
            });
        }
        self.ui_batch_errors(ui);
        self.ui_queue(ui);
        #[cfg(not(target_os = "android"))]
        if !self.core.current_files.is_empty()
            && !matches!(
                self.core.module_actif,
                ModuleType::Settings | ModuleType::Rename
            )
        {
            self.ui_file_list(ui);
        }
        #[cfg(target_os = "android")]
        if !self.core.current_files.is_empty()
            && !matches!(
                self.core.module_actif,
                ModuleType::Settings | ModuleType::Rename
            )
        {
            self.ui_mobile_files(ui);
        }
    }
}

impl OxytoolsApp {
    /// The tabs in display order, settings last.
    fn modules(&self) -> Vec<(ModuleType, &'static str)> {
        let mut mods = vec![
            (ModuleType::Archive, self.core.lang.tab_archive),
            #[cfg(feature = "full")]
            (ModuleType::Audio, self.core.lang.tab_audio),
            (ModuleType::Doc, self.core.lang.tab_doc),
            (ModuleType::Image, self.core.lang.tab_image),
            (ModuleType::Rename, self.core.lang.tab_rename),
            #[cfg(feature = "full")]
            (ModuleType::Scrapper, self.core.lang.tab_scrapper),
            #[cfg(feature = "full")]
            (ModuleType::Tag, self.core.lang.tab_tag),
            #[cfg(feature = "full")]
            (ModuleType::Video, self.core.lang.tab_video),
        ];
        crate::lang::sort_options(self.core.lang_id, &mut mods);
        mods.push((ModuleType::Workflow, self.core.lang.tab_workflow));
        mods.push((ModuleType::Settings, self.core.lang.tab_settings));
        mods
    }

    /// Whether the current tab can run the queued files as a batch.
    fn can_run(&self) -> bool {
        #[cfg(not(feature = "full"))]
        let hide_exec = matches!(
            self.core.module_actif,
            ModuleType::Settings | ModuleType::Workflow | ModuleType::Rename
        );
        #[cfg(feature = "full")]
        let hide_exec = matches!(
            self.core.module_actif,
            ModuleType::Settings
                | ModuleType::Workflow
                | ModuleType::Rename
                | ModuleType::Scrapper
                | ModuleType::Tag
        );
        !self.core.current_files.is_empty()
            && !hide_exec
            && self.core.workflow.editing.is_none()
            && self.core.workflow.run.is_none()
    }

    /// Left of the bottom bar: apply, undo and reset, where the tab has them.
    fn ui_tab_buttons(&mut self, ui: &mut egui::Ui) {
        match self.core.module_actif {
            ModuleType::Rename => self.ui_rename_buttons(ui),
            #[cfg(feature = "full")]
            ModuleType::Scrapper => self.ui_scrap_undo(ui),
            #[cfg(feature = "full")]
            ModuleType::Tag => {
                let ready =
                    !self.core.current_files.is_empty() || self.core.workflow.editing.is_some();
                ui.add_enabled_ui(ready, |ui| {
                    ui.horizontal(|ui| {
                        match self.core.tag.section {
                            TagSection::Fields => self.ui_tag_apply(ui, TagAction::Fields),
                            TagSection::Tracks => self.ui_tag_apply(ui, TagAction::Track),
                            TagSection::Chapters => self.ui_tag_apply(ui, TagAction::Chapters),
                            _ => {}
                        }
                        self.ui_tag_undo(ui);
                    });
                });
            }
            _ => {}
        }
        self.ui_edit_buttons(ui);
    }

    fn ui_queue_add(&mut self, ui: &mut egui::Ui) {
        if let Some(entry) = self.core.queue_entry()
            && ui.button(self.core.lang.queue_add).clicked()
        {
            self.core.queue.journal().add(entry);
        }
    }

    fn ui_clear_all(&mut self, ui: &mut egui::Ui) {
        if !self.core.current_files.is_empty() && ui.button(self.core.lang.clear_all).clicked() {
            self.clear_queue();
        }
    }

    fn ui_cancel(&mut self, ui: &mut egui::Ui) {
        let converting = !self
            .core
            .exec
            .pids
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty();
        if converting
            && self.core.workflow.run.is_none()
            && ui.button(self.core.lang.wf_cancel).clicked()
        {
            self.core.cancel_conversions();
        }
    }

    /// Progress of the running batch, or the last status message.
    fn ui_status(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (completed, total, active, pending) = {
            let batch = self.core.exec.batch.lock();
            (
                batch.completed,
                batch.total,
                batch.active,
                batch.waiting.len(),
            )
        };
        let running: Vec<f32> = self
            .core
            .exec
            .progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .copied()
            .collect();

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
                self.core.lang.processing_pct,
                &completed.to_string(),
                &total.to_string(),
                &((progress * 100.0).round() as u32).to_string(),
            ));
            ui.add(egui::ProgressBar::new(progress).animate(false));
        } else if total > 0 && completed < total {
            let pct = (completed as f32 / total as f32 * 100.0).round() as u32;
            ui.heading(crate::lang::fmt3(
                self.core.lang.processing_pct,
                &completed.to_string(),
                &total.to_string(),
                &pct.to_string(),
            ));
            ui.add(egui::ProgressBar::new(completed as f32 / total as f32).animate(true));
            self.ui_archive_progress(ui, ctx);
            ui.small(crate::lang::fmt2(
                self.core.lang.active_pending,
                &active.to_string(),
                &pending.to_string(),
            ));
        } else if self
            .core
            .archive
            .backup_running
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            self.ui_archive_progress(ui, ctx);
        } else if total > 0 && completed >= total {
            ui.heading(
                self.core
                    .lang
                    .done_processed
                    .replace("{}", &total.to_string()),
            );
        } else {
            ui.heading(
                &*self
                    .core
                    .exec
                    .status
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()),
            );
        }
        if ff_progress {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

impl OxytoolsApp {
    /// Pause, resume and what is left of the running batch.
    fn ui_batch_control(&mut self, ui: &mut egui::Ui) {
        if !self.core.batch_running() {
            return;
        }
        let waiting = !self.core.exec.batch.lock().waiting.is_empty();
        let paused = self.core.queue.paused();
        if paused && ui.button(self.core.lang.queue_resume).clicked() {
            self.core.queue.set_paused(false);
        } else if !paused && waiting && ui.button(self.core.lang.queue_pause).clicked() {
            self.core.queue.set_paused(true);
        }
        #[cfg(feature = "full")]
        let running: f32 = self
            .core
            .exec
            .progress
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .sum();
        #[cfg(not(feature = "full"))]
        let running = 0.0;
        let stats = self.core.queue.stats();
        if !paused && let Some(left) = stats.time_left(running) {
            let secs = left.as_secs();
            let left = format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60);
            ui.small(self.core.lang.queue_time.replace("{}", &left));
        }
        if let Some(bytes) = stats.output_size() {
            let size = format!("{:.1} MB", bytes as f64 / 1_048_576.0);
            ui.small(self.core.lang.queue_size.replace("{}", &size));
        }
    }

    /// The batches waiting, including those left by the previous session.
    fn ui_queue(&mut self, ui: &mut egui::Ui) {
        let entries: Vec<(u64, String, usize)> = {
            let journal = self.core.queue.journal();
            journal
                .entries
                .iter()
                .filter(|e| Some(e.id) != journal.current || !self.core.batch_running())
                .map(|e| (e.id, e.module.clone(), e.files.len()))
                .collect()
        };
        if entries.is_empty() {
            return;
        }
        ui.separator();
        ui.strong(self.core.lang.queue_title);
        let mut removed = None;
        for (id, module, files) in &entries {
            let tab = match module.as_str() {
                "archive" => self.core.lang.tab_archive,
                "audio" => self.core.lang.tab_audio,
                "video" => self.core.lang.tab_video,
                "doc" => self.core.lang.tab_doc,
                _ => self.core.lang.tab_image,
            };
            ui.horizontal(|ui| {
                ui.label(format!("{tab} · {files}"));
                if ui.small_button("✖").clicked() {
                    removed = Some(*id);
                }
            });
        }
        if let Some(id) = removed {
            self.core.queue.journal().remove(id);
        }
        if !self.core.batch_running() && ui.button(self.core.lang.queue_start).clicked() {
            // A batch interrupted in this session waits like the others.
            self.core.queue.journal().current = None;
            self.core.queue.playing = true;
            self.core.start_queued();
        }
    }

    /// Bytes handled by the running archive work, with a button to stop it.
    fn ui_archive_progress(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (done, expected) = self.core.archive.progress.bytes();
        if expected > 0 {
            let mb = |bytes: u64| bytes as f64 / 1_048_576.0;
            ui.add(
                egui::ProgressBar::new(done as f32 / expected as f32).text(format!(
                    "{:.1} / {:.1} MB",
                    mb(done),
                    mb(expected)
                )),
            );
            if ui.button(self.core.lang.wf_cancel).clicked() {
                self.core.cancel_archive_jobs();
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

impl OxytoolsApp {
    /// The enlarged poster goes with the files it was found for.
    pub(crate) fn clear_queue(&mut self) {
        #[cfg(feature = "full")]
        {
            self.view.fullscreen = None;
        }
        self.core.clear_queue();
    }

    fn remove_file(&mut self, index: usize) {
        #[cfg(feature = "full")]
        if index == 0 {
            self.view.fullscreen = None;
        }
        self.core.remove_file(index);
    }
}
