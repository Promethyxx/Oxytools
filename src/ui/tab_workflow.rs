use super::*;
use crate::lang::Lang;
use crate::workflow::Step;

pub(super) fn action_label(lang: &Lang, module: ModuleType, action: &str) -> &'static str {
    match (module, action) {
        (ModuleType::Archive, "extract") => lang.act_extract,
        (ModuleType::Archive, "backup") => lang.act_backup,
        (ModuleType::Archive, "multi") => lang.act_multi,
        (ModuleType::Archive, "compress") => lang.act_compress,
        #[cfg(feature = "full")]
        (ModuleType::Audio, "extract") => lang.audio_extract,
        #[cfg(feature = "full")]
        (ModuleType::Video, "trim") => lang.video_act_trim,
        #[cfg(feature = "full")]
        (ModuleType::Video, "merge") => lang.video_act_merge,
        #[cfg(feature = "full")]
        (ModuleType::Video, "mux") => lang.video_act_mux,
        #[cfg(feature = "full")]
        (ModuleType::Video, "sub_extract") => lang.video_act_sub_extract,
        #[cfg(feature = "full")]
        (ModuleType::Video, "sub_burn") => lang.video_act_sub_burn,
        #[cfg(feature = "full")]
        (ModuleType::Video, "thumbnail") => lang.video_act_thumbnail,
        (ModuleType::Doc, "pdf_annotate") => lang.doc_pdf_annotate,
        (ModuleType::Doc, "pdf_compress") => lang.doc_pdf_compress,
        (ModuleType::Doc, "pdf_crop") => lang.doc_pdf_crop,
        (ModuleType::Doc, "pdf_delete_pages") => lang.doc_pdf_delete_pages,
        (ModuleType::Doc, "pdf_merge") => lang.doc_pdf_merge,
        (ModuleType::Doc, "pdf_numbers") => lang.doc_pdf_number_pages,
        (ModuleType::Doc, "pdf_organize") => lang.doc_pdf_organize,
        (ModuleType::Doc, "pdf_protect") => lang.doc_pdf_protect,
        (ModuleType::Doc, "pdf_repair") => lang.doc_pdf_repair,
        (ModuleType::Doc, "pdf_rotate") => lang.doc_pdf_rotate,
        (ModuleType::Doc, "pdf_sign") => lang.doc_pdf_sign,
        (ModuleType::Doc, "pdf_split") => lang.doc_pdf_split,
        (ModuleType::Doc, "pdf_unlock") => lang.doc_pdf_unlock,
        (ModuleType::Doc, "pdf_watermark") => lang.doc_pdf_watermark,
        (ModuleType::Image, "crop") => lang.img_crop,
        (ModuleType::Image, "html_to_image") => lang.img_html_to_image,
        (ModuleType::Image, "meme") => lang.img_meme,
        (ModuleType::Image, "resize") => lang.img_resize,
        (ModuleType::Image, "rotate") => lang.img_rotate,
        (ModuleType::Image, "upscale") => lang.img_upscale,
        (ModuleType::Image, "watermark") => lang.img_watermark,
        _ => lang.doc_convert,
    }
}

fn step_label(lang: &Lang, step: &Step) -> String {
    let Some(module) = step.module_type() else {
        return step.module.clone();
    };
    #[cfg(feature = "full")]
    if module == ModuleType::Tag {
        let action = match step.action() {
            "watched" => lang.tag_mark_watched,
            "nfo" => lang.tag_inject_nfo,
            "poster" => lang.tag_add_poster,
            "nfo_poster" => lang.tag_inject_nfo_and_poster,
            "reset" => lang.tag_reset_tags,
            "title" => lang.tag_edit_title,
            other => other,
        };
        return format!("{} · {action}", lang.tab_tag);
    }
    #[cfg(feature = "full")]
    if module == ModuleType::Scrapper {
        let kind = if step.action() == "series" {
            lang.scrap_series
        } else {
            lang.scrap_movie
        };
        return format!("{} · {kind}", lang.tab_scrapper);
    }
    if module == ModuleType::Rename {
        return lang.tab_rename.to_string();
    }
    let tab = match module {
        ModuleType::Archive => lang.tab_archive,
        #[cfg(feature = "full")]
        ModuleType::Audio => lang.tab_audio,
        ModuleType::Doc => lang.tab_doc,
        #[cfg(feature = "full")]
        ModuleType::Video => lang.tab_video,
        _ => lang.tab_image,
    };
    let action = step.action();
    let has_format = match module {
        ModuleType::Archive => matches!(action, "compress" | "convert" | "multi"),
        ModuleType::Doc => action == "Convert",
        ModuleType::Image => matches!(action, "Convert" | "resize"),
        #[cfg(feature = "full")]
        ModuleType::Audio => action != "extract",
        _ => true,
    };
    let mut label = format!("{tab} · {}", action_label(lang, module, action));
    if has_format {
        label.push_str(&format!(" → {}", step.text("format_choisi")));
    }
    label
}

impl OxytoolsApp {
    /// Shown under the other tabs while a workflow is being recorded.
    pub(super) fn ui_add_step(&mut self, ui: &mut egui::Ui) {
        if !self.workflow.recording {
            return;
        }
        let Some(step) = self.current_step() else {
            #[cfg(feature = "full")]
            let records_itself = matches!(
                self.module_actif,
                ModuleType::Rename | ModuleType::Tag | ModuleType::Scrapper
            );
            #[cfg(not(feature = "full"))]
            let records_itself = self.module_actif == ModuleType::Rename;
            if records_itself {
                ui.small(&self.workflow.message);
            }
            return;
        };
        ui.separator();
        let number = (self.workflow.steps.len() + 1).to_string();
        if ui
            .button(self.lang.wf_add_step.replace("{}", &number))
            .clicked()
        {
            self.workflow.steps.push(step);
            self.workflow.message = self.lang.wf_step_added.replace("{}", &number);
        }
        ui.small(&self.workflow.message);
    }

    pub(super) fn ui_workflow(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let height = ui.available_height() * 0.65;
        egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| {
                let idle = self.workflow.run.is_none();
                ui.add_enabled_ui(idle, |ui| self.ui_workflow_editor(ui, ctx));
                #[cfg(feature = "full")]
                self.ui_scrap_choice(ui);
                if !self.workflow.message.is_empty() {
                    ui.separator();
                    ui.label(&self.workflow.message);
                }
            });
    }

    fn ui_workflow_editor(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.workflow.recording {
            if ui.button(self.lang.wf_stop).clicked() {
                self.workflow.recording = false;
                self.workflow.message.clear();
            }
        } else if ui.button(self.lang.wf_start).clicked() {
            self.workflow.recording = true;
            self.workflow.steps.clear();
            self.workflow.name.clear();
            self.workflow.message.clear();
        }
        ui.small(self.lang.wf_hint);

        let count = self.workflow.steps.len();
        let mut swap = None;
        let mut remove = None;
        for (i, step) in self.workflow.steps.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.strong(format!("{}.", i + 1));
                ui.label(step_label(self.lang, step));
                if ui.add_enabled(i > 0, egui::Button::new("⬆")).clicked() {
                    swap = Some((i, i - 1));
                }
                if ui
                    .add_enabled(i + 1 < count, egui::Button::new("⬇"))
                    .clicked()
                {
                    swap = Some((i, i + 1));
                }
                if ui.button("✖").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some((a, b)) = swap {
            self.workflow.steps.swap(a, b);
        }
        if let Some(i) = remove {
            self.workflow.steps.remove(i);
        }

        if count > 0 {
            ui.horizontal(|ui| {
                ui.label(self.lang.wf_name);
                ui.add(egui::TextEdit::singleline(&mut self.workflow.name).desired_width(180.0));
                let named = !self.workflow.name.trim().is_empty();
                if ui
                    .add_enabled(named, egui::Button::new(self.lang.rename_save))
                    .clicked()
                {
                    self.save_preset();
                }
            });
            if self.needs_files() {
                ui.small(self.lang.wf_need_files);
            } else if ui
                .add_enabled(!self.batch_running(), egui::Button::new(self.lang.wf_run))
                .clicked()
            {
                self.start_workflow(ctx);
            }
        }

        if self.workflow.presets.is_empty() {
            return;
        }
        ui.separator();
        ui.strong(self.lang.wf_presets);
        let mut load = None;
        let mut delete = None;
        for (i, preset) in self.workflow.presets.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("{} ({})", preset.name, preset.steps.len()));
                if ui.button(self.lang.rename_load).clicked() {
                    load = Some(i);
                }
                if ui.button("✖").clicked() {
                    delete = Some(i);
                }
            });
        }
        if let Some(preset) = load.and_then(|i| self.workflow.presets.get(i)) {
            self.workflow.steps = preset.steps.clone();
            self.workflow.name = preset.name.clone();
            self.workflow.recording = false;
            self.workflow.message.clear();
        }
        if let Some(i) = delete {
            self.delete_preset(i);
        }
    }
}
