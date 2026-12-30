use super::*;

const COLUMN: f32 = 90.0;
const DROP_HEIGHT: f32 = 64.0;

impl OxytoolsApp {
    /// The loaded files with their details, then the room to drop others.
    pub(super) fn ui_file_list(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        let count = self
            .lang
            .files_loaded
            .replace("{}", &self.current_files.len().to_string());
        row(
            ui,
            egui::RichText::new(count).strong(),
            [
                self.lang.col_duration,
                trimmed(self.lang.video_codec_label),
                trimmed(self.lang.doc_size),
            ]
            .map(|title| egui::RichText::new(title).strong()),
        );
        let height = ui.text_style_height(&egui::TextStyle::Body);
        let room = (ui.available_height() - DROP_HEIGHT).max(4.0 * height);
        egui::ScrollArea::vertical()
            .id_salt("files")
            .max_height(room)
            .show_rows(ui, height, self.current_files.len(), |ui, rows| {
                for file in &self.current_files[rows] {
                    let ctx = ui.ctx().clone();
                    let details = self.file_details.get(file, move || ctx.request_repaint());
                    let name = file.file_name().unwrap_or_default().to_string_lossy();
                    row(
                        ui,
                        egui::RichText::new(name),
                        [details.duration, details.codec, details.size].map(egui::RichText::new),
                    );
                }
            });
        ui.add_space(8.0);
        ui.vertical_centered(|ui| ui.weak(self.lang.drop_more));
    }
}

/// The name takes what the three columns on its right leave.
fn row(ui: &mut egui::Ui, name: egui::RichText, columns: [egui::RichText; 3]) {
    let height = ui.text_style_height(&egui::TextStyle::Body);
    let spacing = ui.spacing().item_spacing.x;
    let width = (ui.available_width() - 3.0 * (COLUMN + spacing)).max(COLUMN);
    ui.horizontal(|ui| {
        let left = egui::Layout::left_to_right(egui::Align::Center);
        let cells = std::iter::once((name, width)).chain(columns.map(|text| (text, COLUMN)));
        for (text, width) in cells {
            ui.allocate_ui_with_layout(egui::vec2(width, height), left, |ui| {
                ui.set_min_width(width);
                ui.add(egui::Label::new(text).truncate());
            });
        }
    });
}

fn trimmed(label: &str) -> &str {
    label.trim_end_matches([' ', ':', '：'])
}
