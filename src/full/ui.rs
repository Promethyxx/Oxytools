use crate::app_state::OxytoolsApp;
use crate::{log_error, modules};
use eframe::egui;

mod tab_audio;
mod tab_scrapper;
mod tab_tag;
mod tab_video;

/// Loudness checkbox followed by its two targets; true when a value changed.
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
