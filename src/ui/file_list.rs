use super::*;

const COLUMN: f32 = 90.0;
const DROP_HEIGHT: f32 = 64.0;
const REMOVE: f32 = 24.0;

impl OxytoolsApp {
    /// The loaded files with their details, then the room to drop others.
    pub(crate) fn ui_file_list(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let count = self
            .core
            .lang
            .files_loaded
            .replace("{}", &self.core.selection.current_files.len().to_string());
        let mut removed = None;
        row(
            ui,
            None,
            egui::RichText::new(count).strong(),
            [
                self.core.lang.col_duration,
                trimmed(self.core.lang.video_codec_label),
                trimmed(self.core.lang.doc_size),
            ]
            .map(|title| egui::RichText::new(title).strong()),
        );
        let height = ui
            .text_style_height(&egui::TextStyle::Body)
            .max(ui.spacing().interact_size.y);
        let room = (ui.available_height() - DROP_HEIGHT).max(4.0 * height);
        egui::ScrollArea::vertical()
            .id_salt("files")
            .max_height(room)
            .show_rows(
                ui,
                height,
                self.core.selection.current_files.len(),
                |ui, rows| {
                    for index in rows {
                        let Some(file) = self.core.selection.current_files.get(index) else {
                            break;
                        };
                        let ctx = ui.ctx().clone();
                        let details = self
                            .view
                            .file_details
                            .get(file, move || ctx.request_repaint());
                        let name = file.file_name().unwrap_or_default().to_string_lossy();
                        let mut remove = false;
                        row(
                            ui,
                            Some(&mut remove),
                            egui::RichText::new(name),
                            [details.duration, details.codec, details.size]
                                .map(egui::RichText::new),
                        );
                        if remove {
                            removed = Some(index);
                        }
                    }
                },
            );
        if let Some(index) = removed {
            self.remove_file(index);
        }
        ui.add_space(8.0);
        ui.vertical_centered(|ui| ui.weak(self.core.lang.drop_more));
    }
}

/// The name takes what the other columns leave. `remove` is absent on the header.
fn row(
    ui: &mut egui::Ui,
    remove: Option<&mut bool>,
    name: egui::RichText,
    columns: [egui::RichText; 3],
) {
    let height = ui
        .text_style_height(&egui::TextStyle::Body)
        .max(ui.spacing().interact_size.y);
    let spacing = ui.spacing().item_spacing.x;
    let size = egui::vec2(ui.available_width(), height);
    let (line, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let others = 3.0 * (COLUMN + spacing) + REMOVE + spacing;
    let width = (line.width() - others).max(COLUMN);
    let mut x = line.left();
    // Each cell has its own place, whatever the length of the text before it.
    let mut cell = |ui: &mut egui::Ui, width: f32, body: &mut dyn FnMut(&mut egui::Ui)| {
        let rect = egui::Rect::from_min_size(egui::pos2(x, line.top()), egui::vec2(width, height));
        let layout = egui::Layout::left_to_right(egui::Align::Center);
        let builder = egui::UiBuilder::new().max_rect(rect).layout(layout);
        ui.scope_builder(builder, |ui| body(ui));
        x += width + spacing;
    };
    let mut remove = remove;
    cell(ui, REMOVE, &mut |ui| {
        if let Some(remove) = remove.as_deref_mut() {
            *remove = ui.small_button("✖").clicked();
        }
    });
    let cells = std::iter::once((name, width)).chain(columns.map(|text| (text, COLUMN)));
    for (text, width) in cells {
        cell(ui, width, &mut |ui| {
            ui.add(egui::Label::new(text.clone()).truncate());
        });
    }
}

fn trimmed(label: &str) -> &str {
    label.trim_end_matches([' ', ':', '：'])
}
