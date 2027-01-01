use super::*;
#[cfg(feature = "full")]
use crate::choices::{ScrapKind, TagAction};
use crate::lang::Lang;
use crate::workflow::{Module, Step};

pub(super) fn action_label(lang: &Lang, module: ModuleType, action: &str) -> &'static str {
    match (module, action) {
        (ModuleType::Archive, "extract") => lang.act_extract,
        (ModuleType::Archive, "test") => lang.act_test,
        (ModuleType::Archive, "modify") => lang.act_modify,
        (ModuleType::Archive, "backup") => lang.act_backup,
        (ModuleType::Archive, "multi") => lang.act_multi,
        (ModuleType::Archive, "compress") => lang.act_compress,
        #[cfg(feature = "full")]
        (ModuleType::Audio, "extract") => lang.audio_extract,
        #[cfg(feature = "full")]
        (ModuleType::Audio, "volume") => lang.audio_volume,
        #[cfg(feature = "full")]
        (ModuleType::Audio | ModuleType::Video, "check") => lang.audio_check,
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
        (ModuleType::Video, "sub_convert") => lang.video_act_sub_convert,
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
        (ModuleType::Image, "exif") => lang.img_exif,
        (ModuleType::Image, "html_to_image") => lang.img_html_to_image,
        (ModuleType::Image, "meme") => lang.img_meme,
        (ModuleType::Image, "resize") => lang.img_resize,
        (ModuleType::Image, "rotate") => lang.img_rotate,
        (ModuleType::Image, "upscale") => lang.img_upscale,
        (ModuleType::Image, "watermark") => lang.img_watermark,
        _ => lang.doc_convert,
    }
}

/// The tabs a step can open.
const TABS: &[Module] = &[
    Module::Archive,
    #[cfg(feature = "full")]
    Module::Audio,
    Module::Doc,
    Module::Image,
    Module::Rename,
    #[cfg(feature = "full")]
    Module::Scrap,
    #[cfg(feature = "full")]
    Module::Tag,
    #[cfg(feature = "full")]
    Module::Video,
];

fn tab_name(lang: &Lang, module: ModuleType) -> &'static str {
    match module {
        ModuleType::Archive => lang.tab_archive,
        #[cfg(feature = "full")]
        ModuleType::Audio => lang.tab_audio,
        ModuleType::Doc => lang.tab_doc,
        ModuleType::Rename => lang.tab_rename,
        #[cfg(feature = "full")]
        ModuleType::Scrapper => lang.tab_scrapper,
        #[cfg(feature = "full")]
        ModuleType::Tag => lang.tab_tag,
        #[cfg(feature = "full")]
        ModuleType::Video => lang.tab_video,
        _ => lang.tab_image,
    }
}

fn operation_name(lang: &Lang, module: ModuleType, action: &str) -> &'static str {
    match module {
        ModuleType::Rename => lang.tab_rename,
        #[cfg(feature = "full")]
        ModuleType::Scrapper if ScrapKind::from_id(action) == Some(ScrapKind::Series) => {
            lang.scrap_series
        }
        #[cfg(feature = "full")]
        ModuleType::Scrapper => lang.scrap_movie,
        #[cfg(feature = "full")]
        ModuleType::Tag => match TagAction::from_id(action) {
            Some(TagAction::Watched) => lang.tag_mark_watched,
            Some(TagAction::Nfo) => lang.tag_inject_nfo,
            Some(TagAction::Poster) => lang.tag_add_poster,
            Some(TagAction::NfoPoster) => lang.tag_inject_nfo_and_poster,
            Some(TagAction::Reset) => lang.tag_reset_tags,
            Some(TagAction::Fields) => lang.tag_fields,
            Some(TagAction::Track) => lang.tag_tracks,
            Some(TagAction::Chapters | TagAction::ChaptersAuto | TagAction::ChaptersRemove) => {
                lang.tag_chapters
            }
            _ => lang.tag_edit_title,
        },
        _ => action_label(lang, module, action),
    }
}

fn step_label(lang: &Lang, step: &Step) -> String {
    if step.is_empty() {
        return lang.wf_choose.to_string();
    }
    let Some(module) = step.module_type() else {
        return step.module.id().to_string();
    };
    if module == ModuleType::Rename {
        return lang.tab_rename.to_string();
    }
    let action = step.action();
    let has_format = match module {
        ModuleType::Archive => matches!(action, "compress" | "convert" | "multi"),
        ModuleType::Doc => action == "Convert",
        ModuleType::Image => matches!(action, "Convert" | "resize"),
        #[cfg(feature = "full")]
        ModuleType::Audio => !matches!(action, "extract" | "check"),
        #[cfg(feature = "full")]
        ModuleType::Scrapper | ModuleType::Tag => false,
        #[cfg(feature = "full")]
        ModuleType::Video => action != "check",
        _ => true,
    };
    let mut label = format!(
        "{} · {}",
        tab_name(lang, module),
        operation_name(lang, module, action)
    );
    if has_format {
        label.push_str(&format!(" → {}", step.text("format_choisi")));
    }
    label
}

impl OxytoolsApp {
    /// Replaces the tab bar while the settings of a step are open.
    pub(super) fn ui_edit_header(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.core.workflow.editing.as_ref().map(|e| e.index) else {
            return;
        };
        let title = self
            .core
            .lang
            .wf_editing
            .replace("{}", &(index + 1).to_string());
        let module = self
            .core
            .workflow
            .steps
            .get(index)
            .and_then(Step::module_type);
        if let Some(module) = module {
            ui.strong(format!("{title} · {}", tab_name(self.core.lang, module)));
        }
    }

    pub(super) fn ui_edit_buttons(&mut self, ui: &mut egui::Ui) {
        let Some(index) = self.core.workflow.editing.as_ref().map(|e| e.index) else {
            return;
        };
        #[cfg(target_os = "android")]
        ui.separator();
        ui.horizontal(|ui| {
            let validate = self
                .core
                .lang
                .wf_validate
                .replace("{}", &(index + 1).to_string());
            // Tags and scraping get their action from a button of the tab.
            let chosen = self.core.workflow.steps.get(index).is_some_and(|s| {
                !matches!(s.module, Module::Tag | Module::Scrap) || !s.action().is_empty()
            });
            if chosen && ui.button(validate).clicked() {
                self.core.finish_edit(None);
            }
            if ui.button(self.core.lang.wf_cancel).clicked() {
                self.core.close_edit();
            }
        });
    }

    fn ui_tab_list(&self, ui: &mut egui::Ui, index: usize, step: &Step) -> Option<Module> {
        let mut picked = None;
        let width = if cfg!(target_os = "android") {
            (ui.available_width() - 80.0).max(160.0)
        } else {
            320.0
        };
        egui::ComboBox::from_id_salt(("wf_step", index))
            .width(width)
            .height(400.0)
            .selected_text(step_label(self.core.lang, step))
            .show_ui(ui, |ui| {
                let mut tabs: Vec<(Module, &str)> = TABS
                    .iter()
                    .filter_map(|key| {
                        Some((key.clone(), tab_name(self.core.lang, key.module_type()?)))
                    })
                    .collect();
                crate::lang::sort_options(self.core.lang_id, &mut tabs);
                for (key, name) in tabs {
                    if ui.selectable_label(step.module == key, name).clicked() {
                        picked = Some(key);
                    }
                }
            });
        picked
    }

    pub(super) fn ui_workflow(&mut self, ui: &mut egui::Ui) {
        #[cfg(target_os = "android")]
        self.ui_preset_chips(ui);
        let height = ui.available_height() * 0.65;
        egui::ScrollArea::vertical()
            .max_height(height)
            .show(ui, |ui| {
                let idle = self.core.workflow.run.is_none();
                ui.add_enabled_ui(idle, |ui| self.ui_workflow_editor(ui));
                #[cfg(feature = "full")]
                self.ui_scrap_choice(ui);
                if !self.core.workflow.message.is_empty() {
                    ui.separator();
                    ui.label(&self.core.workflow.message);
                }
            });
    }

    fn ui_workflow_editor(&mut self, ui: &mut egui::Ui) {
        if self.core.workflow.steps.is_empty() {
            self.core.workflow.steps.push(Step::empty());
        }
        ui.small(self.core.lang.wf_hint);

        let count = self.core.workflow.steps.len();
        let mut pick = None;
        let mut edit = None;
        let mut swap = None;
        let mut remove = None;
        for (i, step) in self.core.workflow.steps.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{}.", i + 1));
                if let Some(picked) = self.ui_tab_list(ui, i, step) {
                    pick = Some((i, picked));
                }
                if cfg!(target_os = "android") {
                    if ui.button("✖").clicked() {
                        remove = Some(i);
                    }
                    ui.end_row();
                }
                if ui
                    .add_enabled(!step.is_empty(), egui::Button::new("⚙"))
                    .clicked()
                {
                    edit = Some(i);
                }
                if ui.add_enabled(i > 0, egui::Button::new("⬆")).clicked() {
                    swap = Some((i, i - 1));
                }
                if ui
                    .add_enabled(i + 1 < count, egui::Button::new("⬇"))
                    .clicked()
                {
                    swap = Some((i, i + 1));
                }
                if cfg!(not(target_os = "android")) && ui.button("✖").clicked() {
                    remove = Some(i);
                }
            });
        }
        let filled = self
            .core
            .workflow
            .steps
            .last()
            .is_some_and(|s| !s.is_empty());
        if ui.add_enabled(filled, egui::Button::new("➕")).clicked() {
            self.core.workflow.steps.push(Step::empty());
        }
        if let Some((i, module)) = pick {
            self.core.choose_tab(i, module);
        }
        if let Some((a, b)) = swap {
            self.core.workflow.steps.swap(a, b);
        }
        if let Some(i) = remove {
            self.core.workflow.steps.remove(i);
        }
        if let Some(i) = edit {
            self.core.edit_step(i);
        }

        let complete = self.core.steps_complete();
        if complete {
            ui.horizontal_wrapped(|ui| {
                ui.label(self.core.lang.wf_name);
                ui.add(
                    egui::TextEdit::singleline(&mut self.core.workflow.name).desired_width(180.0),
                );
                let named = !self.core.workflow.name.trim().is_empty();
                if ui
                    .add_enabled(named, egui::Button::new(self.core.lang.rename_save))
                    .clicked()
                {
                    self.core.save_preset();
                }
                if let Some(i) = self
                    .core
                    .workflow
                    .presets
                    .iter()
                    .position(|p| p.name == self.core.workflow.name)
                    && ui.button("🗑").clicked()
                {
                    self.core.delete_preset(i);
                }
            });
            if self.core.needs_files() {
                ui.small(self.core.lang.wf_need_files);
            } else if ui
                .add_enabled(
                    !self.core.batch_running(),
                    egui::Button::new(self.core.lang.wf_run),
                )
                .clicked()
            {
                self.core.start_workflow();
            }
        }
    }

    pub(super) fn load_preset(&mut self, index: usize) {
        if let Some(preset) = self.core.workflow.presets.get(index) {
            self.core.workflow.steps = preset.steps.clone();
            self.core.workflow.name = preset.name.clone();
            self.core.workflow.message.clear();
        }
    }

    /// A new workflow, then the saved ones, each drawn by `item`.
    pub(super) fn ui_preset_entries(
        &mut self,
        ui: &mut egui::Ui,
        item: impl Fn(&mut egui::Ui, bool, &str) -> egui::Response,
    ) {
        if self.core.workflow.run.is_some() {
            ui.disable();
        }
        let open = self
            .core
            .workflow
            .presets
            .iter()
            .position(|p| p.name == self.core.workflow.name);
        if item(ui, open.is_none(), self.core.lang.section_new).clicked() {
            self.core.workflow.steps.clear();
            self.core.workflow.name.clear();
            self.core.workflow.message.clear();
        }
        let mut load = None;
        for (i, preset) in self.core.workflow.presets.iter().enumerate() {
            let label = format!("{} ({})", preset.name, preset.steps.len());
            if item(ui, open == Some(i), &label).clicked() {
                load = Some(i);
            }
        }
        if let Some(i) = load {
            self.load_preset(i);
        }
    }
}
