use super::widgets::{ITEM_HEIGHT, MARK, column_item, rail_item};
use super::*;
use crate::picker::Target;

const RAIL_WIDTH: f32 = 88.0;
const ACTIONS_WIDTH: f32 = 220.0;

impl OxytoolsApp {
    pub(crate) fn ui_rail(&mut self, ui: &mut egui::Ui) {
        let frame = egui::Frame::side_top_panel(ui.style()).fill(ui.visuals().extreme_bg_color);
        egui::Panel::left("rail")
            .resizable(false)
            .exact_size(RAIL_WIDTH)
            .frame(frame)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(4.0);
                    ui.vertical_centered(|ui| ui.small(VERSION));
                    ui.add_space(4.0);
                    let modules = self.modules();
                    let (main, last) = modules.split_at(modules.len().saturating_sub(2));
                    self.ui_rail_group(ui, main);
                    let spacing = ui.spacing().item_spacing.y;
                    let needed = last.len() as f32 * (ITEM_HEIGHT + spacing) + 2.0 * spacing;
                    ui.add_space((ui.available_height() - needed).max(8.0));
                    self.ui_rail_group(ui, last);
                });
            });
    }

    fn ui_rail_group(&mut self, ui: &mut egui::Ui, items: &[(ModuleType, &str)]) {
        for &(module, label) in items {
            if rail_item(ui, self.core.selection.module_actif == module, label).clicked() {
                self.core.selection.module_actif = module;
                self.core.load_config();
            }
        }
    }

    /// Second column: the actions or the sections of the current tab.
    pub(crate) fn ui_action_column(&mut self, ui: &mut egui::Ui) {
        if self.core.selection.module_actif == ModuleType::Workflow {
            self.ui_preset_column(ui);
            return;
        }
        let actions = self.actions();
        let is_action = !actions.is_empty();
        let entries = if is_action { actions } else { self.sections() };
        if entries.is_empty() {
            return;
        }
        let marked = self.marked_sections();
        self.column(ui, |app, ui| {
            let current = if is_action {
                app.action_mut()
            } else {
                app.section_mut()
            };
            let Some(current) = current else {
                return;
            };
            for (id, label) in entries {
                let response = column_item(ui, current.id() == id, label);
                if marked.contains(&id) {
                    let dot = response.rect.right_center() - egui::vec2(12.0, 0.0);
                    ui.painter().circle_filled(dot, 4.0, MARK);
                }
                if response.clicked() {
                    current.set_id(id);
                }
            }
        });
    }

    /// A new workflow, then the saved ones.
    fn ui_preset_column(&mut self, ui: &mut egui::Ui) {
        self.column(ui, |app, ui| app.ui_preset_entries(ui, column_item));
    }

    fn column(&mut self, ui: &mut egui::Ui, body: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let title = self
            .modules()
            .into_iter()
            .find(|(module, _)| *module == self.core.selection.module_actif)
            .map_or("", |(_, label)| label);
        egui::Panel::left("actions")
            .resizable(false)
            .exact_size(ACTIONS_WIDTH)
            .show(ui, |ui| {
                ui.add_space(4.0);
                ui.heading(title);
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let layout = egui::Layout::top_down(egui::Align::LEFT).with_cross_justify(true);
                    ui.with_layout(layout, |ui| {
                        ui.spacing_mut().interact_size.y = 32.0;
                        body(self, ui);
                    });
                });
            });
    }

    pub(crate) fn ui_action_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Panel::bottom("action_bar")
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(8.0);
                self.ui_status(ui, ctx);
                ui.horizontal(|ui| self.ui_batch_control(ui));
                ui.horizontal(|ui| {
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
                        self.ui_clear_all(ui);
                    });
                });
                ui.add_space(8.0);
            });
    }
}
