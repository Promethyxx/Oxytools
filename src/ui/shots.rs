use crate::app_state::{ModuleType, OxytoolsApp};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const SETTLE_FRAMES: u32 = 8;

const MODULES: [ModuleType; 3] = [ModuleType::Rename, ModuleType::Image, ModuleType::Tag];

pub(crate) struct Shots {
    step: usize,
    frames: u32,
    requested: bool,
    pending: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    dir: PathBuf,
}

impl Default for Shots {
    fn default() -> Self {
        let dir = std::env::var_os("OXYTOOLS_SHOTS_DIR")
            .map_or_else(|| PathBuf::from("screenshots"), PathBuf::from);
        let _ = std::fs::create_dir_all(&dir);
        Self {
            step: 0,
            frames: 0,
            requested: false,
            pending: Arc::new(Mutex::new(None)),
            dir,
        }
    }
}

impl Shots {}

impl OxytoolsApp {
    pub(crate) fn drive_screenshots(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        self.view.tutorial_page = None;
        let languages = crate::lang::sorted();
        let step = self.view.shots.step;
        if step >= languages.len() * MODULES.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let language = languages[step / MODULES.len()];
        let index = step % MODULES.len();
        let module = MODULES[index];
        let light = index % 2 == 1;

        if self.view.shots.frames == 0 {
            let (lang, lang_id) = crate::lang::get(language.id);
            self.core.translate_idle_status(self.core.lang, lang);
            self.core.lang = lang;
            self.core.lang_id = lang_id;
            self.core.prefs.current_theme = if light { "Light" } else { "Dark" }.into();
            self.core.selection.module_actif = module;
            self.apply_theme(ctx);
            crate::fonts::apply(ctx, lang_id);
        }
        self.view.shots.frames += 1;

        if self.view.shots.frames == SETTLE_FRAMES && !self.view.shots.requested {
            self.view.shots.requested = true;
            let pending = self.view.shots.pending.clone();
            ctx.request_screenshot(move |image| {
                if let Ok(mut slot) = pending.lock() {
                    *slot = Some(image);
                }
            });
        }

        let taken = self
            .view
            .shots
            .pending
            .lock()
            .ok()
            .and_then(|mut s| s.take());
        if let Some(image) = taken {
            let name = format!("Oxytools_{}_{}.png", language.id, index + 1);
            let raw: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
            let [w, h] = image.resolution();
            let saved = image::save_buffer(
                self.view.shots.dir.join(&name),
                &raw,
                w as u32,
                h as u32,
                image::ExtendedColorType::Rgba8,
            );
            match saved {
                Ok(()) => println!("{name}"),
                Err(e) => eprintln!("{name}: {e}"),
            }
            self.view.shots.step += 1;
            self.view.shots.frames = 0;
            self.view.shots.requested = false;
        }
    }
}
