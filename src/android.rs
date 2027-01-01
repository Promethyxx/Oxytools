//! Android entry point.

use android_activity::AndroidApp;
use std::path::PathBuf;

pub use crate::storage::{
    has_access as has_storage_access, request_access as request_storage_access,
};

/// Keeps the first line clear of the status bar.
pub const TOP_MARGIN: f32 = 32.0;

pub fn storage_root() -> PathBuf {
    PathBuf::from("/storage/emulated/0")
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    if let Some(dir) = app.internal_data_path() {
        crate::utils::set_default_config_dir(dir);
    }
    crate::log_info(&format!("=== OXYTOOLS {} START ===", crate::VERSION));
    let _ = crate::modules::binaries::extraire_deps();
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    let result = eframe::run_native(
        crate::APP_NAME,
        options,
        Box::new(|cc| {
            let mut app = crate::app_state::OxytoolsApp::default();
            app.core.load_config();
            app.apply_theme(&cc.egui_ctx);
            crate::fonts::apply(&cc.egui_ctx, app.core.lang_id);
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = result {
        crate::log_error(&format!("Interface: {}", e));
    }
}
