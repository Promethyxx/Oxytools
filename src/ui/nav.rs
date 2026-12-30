use super::*;
use crate::picker::Target;

const RAIL_WIDTH: f32 = 88.0;
const ITEM_HEIGHT: f32 = 56.0;
const ACTIONS_WIDTH: f32 = 220.0;
const MARK: egui::Color32 = egui::Color32::from_rgb(80, 190, 120);

impl OxytoolsApp {
    pub(super) fn ui_rail(&mut self, ui: &mut egui::Ui) {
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
            if rail_item(ui, self.module_actif == module, label).clicked() {
                self.module_actif = module;
                self.load_config();
            }
        }
    }

    /// Second column: the actions or the sections of the current tab.
    pub(super) fn ui_action_column(&mut self, ui: &mut egui::Ui) {
        if self.module_actif == ModuleType::Workflow {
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
                let response = column_item(ui, current == id, label);
                if marked.contains(&id) {
                    let dot = response.rect.right_center() - egui::vec2(12.0, 0.0);
                    ui.painter().circle_filled(dot, 4.0, MARK);
                }
                if response.clicked() {
                    *current = id.into();
                }
            }
        });
    }

    /// A new workflow, then the saved ones.
    fn ui_preset_column(&mut self, ui: &mut egui::Ui) {
        self.column(ui, |app, ui| {
            if app.workflow.run.is_some() {
                ui.disable();
            }
            let open = app
                .workflow
                .presets
                .iter()
                .position(|p| p.name == app.workflow.name);
            if column_item(ui, open.is_none(), app.lang.section_new).clicked() {
                app.workflow.steps.clear();
                app.workflow.name.clear();
                app.workflow.message.clear();
            }
            let mut load = None;
            for (i, preset) in app.workflow.presets.iter().enumerate() {
                let label = format!("{} ({})", preset.name, preset.steps.len());
                if column_item(ui, open == Some(i), &label).clicked() {
                    load = Some(i);
                }
            }
            if let Some(i) = load {
                app.load_preset(i);
            }
        });
    }

    fn column(&mut self, ui: &mut egui::Ui, body: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let title = self
            .modules()
            .into_iter()
            .find(|(module, _)| *module == self.module_actif)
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

    /// Left of the bottom bar: apply, undo and reset, where the tab has them.
    fn ui_tab_buttons(&mut self, ui: &mut egui::Ui) {
        match self.module_actif {
            ModuleType::Rename => self.ui_rename_buttons(ui),
            #[cfg(feature = "full")]
            ModuleType::Scrapper => self.ui_scrap_undo(ui),
            #[cfg(feature = "full")]
            ModuleType::Tag => {
                let ready = !self.current_files.is_empty() || self.workflow.editing.is_some();
                ui.add_enabled_ui(ready, |ui| {
                    ui.horizontal(|ui| {
                        match self.tag_section.as_str() {
                            "fields" => self.ui_tag_apply(ui, "fields"),
                            "tracks" => self.ui_tag_apply(ui, "track"),
                            "chapters" => self.ui_tag_apply(ui, "chapters"),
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

    pub(super) fn ui_action_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Panel::bottom("action_bar")
            .resizable(false)
            .show(ui, |ui| {
                ui.add_space(8.0);
                self.ui_status(ui, ctx);
                ui.horizontal(|ui| self.ui_batch_control(ui));
                ui.horizontal(|ui| {
                    self.ui_tab_buttons(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.module_actif != ModuleType::Settings
                            && ui.button(self.lang.browse).clicked()
                        {
                            self.pick(Target::Files);
                        }
                        if self.can_run() {
                            let run = egui::Button::new(self.lang.run_all)
                                .fill(ui.visuals().selection.bg_fill);
                            if ui.add(run).clicked() {
                                self.lancer_batch(ctx.clone());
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

fn column_item(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    ui.add(egui::Button::selectable(selected, label).wrap())
}

/// Icon above the tab name; the two come from the same translated label.
fn rail_item(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    let size = egui::vec2(ui.available_width(), ITEM_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let enabled = ui.is_enabled();
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let visuals = ui.style().interact_selectable(&response, selected);
    if selected || response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, visuals.corner_radius, visuals.weak_bg_fill);
    }
    let (icon, name) = label.split_once(' ').unwrap_or(("", label));
    ui.painter().text(
        rect.center_top() + egui::vec2(0.0, 18.0),
        egui::Align2::CENTER_CENTER,
        icon,
        egui::FontId::proportional(18.0),
        visuals.text_color(),
    );
    let mut job = egui::text::LayoutJob::simple(
        name.to_owned(),
        egui::FontId::proportional(11.0),
        visuals.text_color(),
        rect.width() - 4.0,
    );
    job.halign = egui::Align::Center;
    job.wrap.max_rows = 2;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        rect.center_top() + egui::vec2(0.0, 32.0),
        galley,
        visuals.text_color(),
    );
    response
}
