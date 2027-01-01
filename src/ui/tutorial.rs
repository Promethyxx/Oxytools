use super::*;

impl OxytoolsApp {
    pub(crate) fn ui_tutorial(&mut self, ctx: &egui::Context) {
        let Some(page) = self.view.tutorial_page else {
            return;
        };
        let pages = [
            self.core.lang.tut_welcome,
            self.core.lang.tut_files,
            self.core.lang.tut_actions,
            self.core.lang.tut_output,
            self.core.lang.tut_workflow,
        ];
        let page = page.min(pages.len() - 1);
        let mut open = true;
        let mut target = Some(page);
        let mut hidden = self.core.prefs.tutorial_hidden;
        egui::Window::new(self.core.lang.tut_title)
            .id(egui::Id::unique("tutorial"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_width(320.0);
                ui.label(pages[page]);
                ui.add_space(12.0);
                ui.checkbox(&mut hidden, self.core.lang.tut_hide);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(page > 0, egui::Button::new(self.core.lang.tut_previous))
                        .clicked()
                    {
                        target = Some(page - 1);
                    }
                    ui.label(format!("{} / {}", page + 1, pages.len()));
                    if page + 1 < pages.len() {
                        if ui.button(self.core.lang.tut_next).clicked() {
                            target = Some(page + 1);
                        }
                    } else if ui.button(self.core.lang.tut_close).clicked() {
                        target = None;
                    }
                });
            });
        self.view.tutorial_page = target.filter(|_| open);
        if hidden != self.core.prefs.tutorial_hidden {
            self.core.prefs.tutorial_hidden = hidden;
            self.core.save_config();
        }
    }
}
