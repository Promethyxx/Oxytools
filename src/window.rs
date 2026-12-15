use eframe::egui;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
pub struct Geometry {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    maximized: bool,
}

fn path() -> PathBuf {
    crate::utils::default_config_dir().join("window.json")
}

pub fn load() -> Option<Geometry> {
    serde_json::from_str(&std::fs::read_to_string(path()).ok()?).ok()
}

/// Opens maximized the first time, then the way the window was last closed.
/// Wayland compositors ignore the position.
pub fn restore(viewport: egui::ViewportBuilder, saved: Option<Geometry>) -> egui::ViewportBuilder {
    let Some(g) = saved else {
        return viewport.with_maximized(true);
    };
    let mut viewport = viewport
        .with_position([g.x, g.y])
        .with_maximized(g.maximized);
    if g.width > 0.0 && g.height > 0.0 {
        viewport = viewport.with_inner_size([g.width, g.height]);
    }
    viewport
}

pub fn track(ctx: &egui::Context, geometry: &mut Option<Geometry>) {
    ctx.input(|i| {
        let info = i.viewport();
        if info.minimized == Some(true) || info.fullscreen == Some(true) {
            return;
        }
        let g = geometry.get_or_insert_default();
        g.maximized = info.maximized == Some(true);
        if let Some(outer) = info.outer_rect {
            g.x = outer.min.x;
            g.y = outer.min.y;
        }
        if !g.maximized
            && let Some(inner) = info.inner_rect
        {
            g.width = inner.width();
            g.height = inner.height();
        }
    });
}

pub fn save(geometry: Option<Geometry>) {
    let Some(g) = geometry else { return };
    let path = path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(&g) {
        let _ = std::fs::write(path, json);
    }
}
