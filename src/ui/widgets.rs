use eframe::egui;

pub(super) const ITEM_HEIGHT: f32 = 56.0;
#[cfg(not(target_os = "android"))]
pub(super) const MARK: egui::Color32 = egui::Color32::from_rgb(80, 190, 120);

#[cfg(not(target_os = "android"))]
pub(super) fn column_item(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
    ui.add(egui::Button::selectable(selected, label).wrap())
}

/// Icon above the tab name; the two come from the same translated label.
pub(super) fn rail_item(ui: &mut egui::Ui, selected: bool, label: &str) -> egui::Response {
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
