use crate::app_state::{ModuleType, OxytoolsApp};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const SETTLE_FRAMES: u32 = 8;

pub(crate) struct Shots {
    step: usize,
    frames: u32,
    requested: bool,
    pending: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    dir: PathBuf,
}

impl Shots {
    pub(crate) fn new() -> Self {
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

impl OxytoolsApp {
    pub(super) fn drive_screenshots(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        self.tutorial_page = None;
        let languages = crate::lang::sorted();
        let step = self.shots.step;
        if step >= languages.len() * 2 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let language = languages[step / 2];
        let second = step % 2 == 1;

        if self.shots.frames == 0 {
            let (lang, lang_id) = crate::lang::get(language.id);
            self.lang = lang;
            self.lang_id = lang_id;
            self.current_theme = if second { "Light" } else { "Dark" }.into();
            self.module_actif = if second {
                ModuleType::Image
            } else {
                ModuleType::Rename
            };
            self.apply_theme(ctx);
            crate::fonts::apply(ctx, lang_id);
        }
        self.shots.frames += 1;

        if self.shots.frames == SETTLE_FRAMES && !self.shots.requested {
            self.shots.requested = true;
            let pending = self.shots.pending.clone();
            ctx.request_screenshot(move |image| {
                if let Ok(mut slot) = pending.lock() {
                    *slot = Some(image);
                }
            });
        }

        let taken = self.shots.pending.lock().ok().and_then(|mut s| s.take());
        if let Some(image) = taken {
            let name = format!("Oxytools_{}_{}.png", language.id, u8::from(second) + 1);
            let raw: Vec<u8> = image.pixels().iter().flat_map(|p| p.to_array()).collect();
            let [w, h] = image.resolution();
            let saved = image::save_buffer(
                self.shots.dir.join(&name),
                &raw,
                w as u32,
                h as u32,
                image::ExtendedColorType::Rgba8,
            );
            match saved {
                Ok(()) => println!("{name}"),
                Err(e) => eprintln!("{name}: {e}"),
            }
            self.shots.step += 1;
            self.shots.frames = 0;
            self.shots.requested = false;
        }
    }
}
