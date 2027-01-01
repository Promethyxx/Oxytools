use super::widgets::{ITEM_HEIGHT, MARK, rail_item};
use super::*;
use crate::choices::Choice;

/// Height of anything meant to be touched.
const TOUCH: f32 = 44.0;

impl OxytoolsApp {
    /// Name of the tab, with the way to the settings.
    pub(crate) fn ui_header(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().interact_size.y = TOUCH;
        egui::Panel::top("header").resizable(false).show(ui, |ui| {
            ui.add_space(crate::android::TOP_MARGIN);
            ui.horizontal(|ui| {
                let title = if self.core.selection.module_actif == ModuleType::Settings {
                    self.core.lang.settings_heading
                } else {
                    self.modules()
                        .into_iter()
                        .find(|(module, _)| *module == self.core.selection.module_actif)
                        .map_or("", |(_, label)| label)
                };
                ui.heading(title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let settings = self.core.selection.module_actif == ModuleType::Settings;
                    let button =
                        egui::Button::selectable(settings, "⚙").min_size(egui::vec2(TOUCH, TOUCH));
                    let response = ui.add_enabled(self.core.workflow.editing.is_none(), button);
                    if response
                        .on_hover_text(self.core.lang.tab_settings)
                        .clicked()
                    {
                        self.core.selection.module_actif = ModuleType::Settings;
                        self.core.load_config();
                    }
                });
            });
            ui.add_space(4.0);
        });
    }

    /// The tabs, within reach of the thumb. Settings are in the header.
    pub(crate) fn ui_tab_bar(&mut self, ui: &mut egui::Ui) {
        let frame = egui::Frame::side_top_panel(ui.style()).fill(ui.visuals().extreme_bg_color);
        egui::Panel::bottom("tab_bar")
            .resizable(false)
            .frame(frame)
            .show(ui, |ui| {
                let tabs: Vec<_> = self
                    .modules()
                    .into_iter()
                    .filter(|(module, _)| *module != ModuleType::Settings)
                    .collect();
                ui.columns(tabs.len(), |columns| {
                    for (column, (module, label)) in columns.iter_mut().zip(tabs) {
                        column.set_height(ITEM_HEIGHT);
                        if rail_item(column, self.core.selection.module_actif == module, label)
                            .clicked()
                        {
                            self.core.selection.module_actif = module;
                            self.core.load_config();
                        }
                    }
                });
            });
    }

    /// Progress and the buttons, just above the tabs.
    pub(crate) fn ui_mobile_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Panel::bottom("action_bar")
            .resizable(false)
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = TOUCH;
                ui.add_space(4.0);
                // The empty tab already asks for files.
                let idle = *self
                    .core
                    .exec
                    .status
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    == self.core.lang.drop_files;
                if !idle || self.core.batch_running() {
                    self.ui_status(ui, ctx);
                }
                if self.core.batch_running() {
                    ui.horizontal_wrapped(|ui| self.ui_batch_control(ui));
                }
                ui.horizontal_wrapped(|ui| {
                    self.ui_tab_buttons(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.core.selection.module_actif != ModuleType::Settings
                            && ui.button(self.core.lang.browse).clicked()
                        {
                            self.pick(Target::Files);
                        }
                        if self.can_run() {
                            let run = egui::Button::new(self.core.lang.run_all)
                                .fill(ui.visuals().selection.bg_fill);
                            // A second batch would take over the counters of the first.
                            if ui.add_enabled(!self.core.batch_running(), run).clicked() {
                                self.core.lancer_batch();
                            }
                            self.ui_queue_add(ui);
                        }
                        self.ui_cancel(ui);
                    });
                });
                ui.add_space(4.0);
            });
    }

    /// The action of the tab, chosen in a sheet rising from the bottom.
    pub(crate) fn ui_action_button(&mut self, ui: &mut egui::Ui) {
        let actions = self.actions();
        let title = self
            .core
            .lang
            .action_label
            .trim_end_matches([' ', ':', '：']);
        let module = self.core.selection.module_actif;
        let lang = self.core.lang;
        let Some(current) = self.action_mut() else {
            return;
        };
        let id = egui::Id::unique("action_sheet");
        let mut open = ui.data(|data| data.get_temp::<bool>(id).unwrap_or(false));
        let label = format!(
            "{}  ⏷",
            super::tab_workflow::action_label(lang, module, current.id())
        );
        let width = ui.available_width();
        if ui
            .add_sized([width, TOUCH], egui::Button::new(label))
            .clicked()
        {
            open = true;
        }
        if open {
            let screen = ui.ctx().content_rect().size();
            let area =
                egui::Modal::default_area(id).anchor(egui::Align2::CENTER_BOTTOM, [0.0, 0.0]);
            let sheet = egui::Modal::new(id).area(area).show(ui.ctx(), |ui| {
                ui.set_width(screen.x - 32.0);
                ui.strong(title);
                egui::ScrollArea::vertical()
                    .max_height(screen.y * 0.7)
                    .min_scrolled_height(screen.y * 0.7)
                    .show(ui, |ui| {
                        ui.spacing_mut().interact_size.y = TOUCH;
                        let layout =
                            egui::Layout::top_down(egui::Align::LEFT).with_cross_justify(true);
                        ui.with_layout(layout, |ui| {
                            for (key, name) in actions {
                                if ui.selectable_label(current.id() == key, name).clicked() {
                                    current.set_id(key);
                                    open = false;
                                }
                            }
                        });
                    });
            });
            if sheet.should_close() {
                open = false;
            }
        }
        ui.data_mut(|data| data.insert_temp(id, open));
    }

    /// The sections of the tab, side by side, scrolled with the finger.
    pub(crate) fn ui_section_chips(&mut self, ui: &mut egui::Ui) {
        let sections = self.sections();
        let marked = self.marked_sections();
        let Some(current) = self.section_mut() else {
            return;
        };
        egui::ScrollArea::horizontal()
            .id_salt("section_chips")
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = TOUCH;
                ui.horizontal(|ui| {
                    for (id, label) in sections {
                        // Room after the name for the dot of an enabled rule.
                        let enabled = marked.contains(&id);
                        let text = if enabled {
                            format!("{label}     ")
                        } else {
                            label.to_string()
                        };
                        let chip =
                            egui::Button::selectable(current.id() == id, text).corner_radius(22);
                        let response = ui.add(chip);
                        if enabled {
                            let dot = response.rect.right_center() - egui::vec2(12.0, 0.0);
                            ui.painter().circle_filled(dot, 4.0, MARK);
                        }
                        if response.clicked() {
                            current.set_id(id);
                        }
                    }
                });
                ui.add_space(8.0);
            });
        ui.separator();
    }

    /// One file a line: its size, or its new name in the rename tab.
    pub(crate) fn ui_mobile_files(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.y = TOUCH;
            let count = self
                .core
                .lang
                .files_loaded
                .replace("{}", &self.core.selection.current_files.len().to_string());
            ui.strong(count);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.ui_clear_all(ui);
            });
        });
        let mut removed = None;
        for (index, file) in self.core.selection.current_files.iter().enumerate() {
            let size = egui::vec2(ui.available_width(), TOUCH);
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.allocate_ui_with_layout(size, layout, |ui| {
                ui.set_min_height(TOUCH);
                // Only the lines on screen read the disk.
                let visible = ui.is_rect_visible(ui.max_rect());
                if ui
                    .add_sized([TOUCH, TOUCH], egui::Button::new("✖"))
                    .clicked()
                {
                    removed = Some(index);
                }
                if !visible {
                    return;
                }
                let name = file.file_name().unwrap_or_default().to_string_lossy();
                let renamed = self
                    .core
                    .rename
                    .previews
                    .get(index)
                    .filter(|_| self.core.selection.module_actif == ModuleType::Rename);
                ui.vertical(|ui| {
                    ui.add(egui::Label::new(name.as_ref()).truncate());
                    let detail = match renamed {
                        Some((_, new_name)) => {
                            let text = egui::RichText::new(format!("→ {new_name}")).small();
                            if *new_name == name {
                                text.weak()
                            } else if ui.visuals().dark_mode {
                                text.color(egui::Color32::LIGHT_GREEN)
                            } else {
                                text.color(egui::Color32::DARK_GREEN)
                            }
                        }
                        None => {
                            let size = std::fs::metadata(file)
                                .ok()
                                .filter(std::fs::Metadata::is_file)
                                .map(|meta| modules::media_info::size(meta.len()));
                            egui::RichText::new(size.unwrap_or_default()).small().weak()
                        }
                    };
                    ui.add(egui::Label::new(detail).truncate());
                });
            });
            ui.separator();
        }
        if let Some(index) = removed {
            self.remove_file(index);
        }
    }

    /// The saved workflows, side by side.
    pub(crate) fn ui_preset_chips(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::horizontal()
            .id_salt("preset_chips")
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = TOUCH;
                ui.horizontal(|ui| {
                    self.ui_preset_entries(ui, |ui, selected, label| {
                        ui.add(egui::Button::selectable(selected, label).corner_radius(22))
                    });
                });
                ui.add_space(8.0);
            });
        ui.separator();
    }
}
