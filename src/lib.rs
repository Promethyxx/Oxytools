pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const APP_NAME: &str = if cfg!(feature = "full") {
    "Oxytools"
} else {
    "Oxytools Pro"
};
pub(crate) const APP_ID: &str = if cfg!(feature = "full") {
    "io.github.Promethyxx.OxytoolsFull"
} else {
    "io.github.Promethyxx.OxytoolsPro"
};
#[cfg(target_os = "android")]
mod android;
pub mod lang;
pub mod logging;
pub use logging::{log_error, log_info, log_warn};
pub mod app_state;
#[cfg(feature = "full")]
mod full;
#[cfg(feature = "full")]
pub(crate) use full::scrap_step;
#[cfg(feature = "full")]
pub use full::shell;
#[cfg(all(feature = "full", not(target_os = "android")))]
pub use full::updater;
mod choices;
mod fonts;
pub mod jobs;
pub mod modules;
pub mod picker;
pub mod queue;
pub mod session;
pub mod settings;
#[cfg(target_os = "android")]
mod storage;
pub mod ui;
pub mod utils;
pub mod window;
pub mod workflow;
use app_state::OxytoolsApp;
#[cfg(test)]
mod test;
#[cfg(all(test, feature = "full"))]
mod test_app;
use eframe::egui;

impl OxytoolsApp {
    fn apply_theme(&self, ctx: &egui::Context) {
        match self.core.prefs.current_theme.as_str() {
            "Light" => ctx.set_visuals(egui::Visuals::light()),
            "Dark" => ctx.set_visuals(egui::Visuals::dark()),
            _ => ctx.set_visuals(egui::Visuals::default()),
        }
    }
}
#[cfg(not(target_os = "android"))]
pub fn run() -> eframe::Result {
    #[cfg(feature = "full")]
    let launch = shell::launch_from_args();
    #[cfg(feature = "full")]
    if matches!(launch, shell::Launch::Exit) {
        return Ok(());
    }
    log_info(&format!("=== OXYTOOLS {} START ===", VERSION));
    let _ = modules::binaries::extraire_deps();
    #[cfg(feature = "full")]
    if let shell::Launch::Tag(action, files) = &launch {
        let mut app = OxytoolsApp::default();
        app.core.load_config();
        shell::run_tag(*action, files, app.core.lang_id, &app.core.tag_backups());
        log_info("=== OXYTOOLS FERMETURE ===");
        modules::binaries::cleanup();
        return Ok(());
    }
    let mut options = eframe::NativeOptions::default();
    options.viewport.app_id = Some(APP_ID.into());
    #[cfg(target_os = "windows")]
    let icon_bytes: &[u8] = include_bytes!("../assets/Oxytools_icon.ico");
    #[cfg(not(target_os = "windows"))]
    let icon_bytes: &[u8] = include_bytes!("../assets/Oxytools_icon.png");
    if let Ok(icon_data) = image::load_from_memory(icon_bytes) {
        let icon_rgba = icon_data.to_rgba8();
        let (width, height) = icon_rgba.dimensions();
        options.viewport.icon = Some(std::sync::Arc::new(egui::IconData {
            rgba: icon_rgba.into_raw(),
            width,
            height,
        }));
    }
    let geometry = window::load();
    #[cfg(not(feature = "screenshots"))]
    {
        options.viewport = window::restore(options.viewport, geometry);
    }
    #[cfg(feature = "screenshots")]
    {
        options.viewport = options.viewport.with_inner_size([1000.0, 800.0]);
    }
    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| {
            let mut app = OxytoolsApp::default();
            app.core.load_config();
            app.view.window_geometry = geometry;
            *app.core.queue.journal() = queue::Journal::open(&app.core.config_dir());
            #[cfg(feature = "full")]
            if let shell::Launch::Scrap(files) = launch {
                app.core.open_scrap(files);
            }
            #[cfg(all(feature = "full", not(feature = "screenshots")))]
            if app.core.full.check_updates {
                updater::check(&app.core.full.update, cc.egui_ctx.clone());
            }
            app.apply_theme(&cc.egui_ctx);
            fonts::apply(&cc.egui_ctx, app.core.lang_id);
            Ok(Box::new(app))
        }),
    );
    log_info("=== OXYTOOLS FERMETURE ===");
    modules::binaries::cleanup();
    #[cfg(feature = "full")]
    updater::relaunch();
    result
}
