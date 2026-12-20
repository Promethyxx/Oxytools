use crate::app_state::{ModuleType, OxytoolsApp};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const SETTLE_FRAMES: u32 = 8;

const MODULES: [ModuleType; 10] = [
    ModuleType::Archive,
    ModuleType::Audio,
    ModuleType::Doc,
    ModuleType::Image,
    ModuleType::Rename,
    ModuleType::Scrapper,
    ModuleType::Tag,
    ModuleType::Video,
    ModuleType::Workflow,
    ModuleType::Settings,
];

pub(crate) struct Shots {
    pub(crate) open_action: bool,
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
            open_action: false,
            step: 0,
            frames: 0,
            requested: false,
            pending: Arc::new(Mutex::new(None)),
            dir,
        }
    }
}

impl OxytoolsApp {
    pub(super) fn open_shot_combo(&self, ctx: &egui::Context, response: &egui::Response) {
        if self.shots.open_action {
            egui::Popup::open_id(ctx, response.id.with("popup"));
        }
    }

    pub(super) fn drive_screenshots(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        self.tutorial_page = None;
        let languages = crate::lang::sorted();
        let step = self.shots.step;
        if step >= languages.len() * MODULES.len() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        let language = languages[step / MODULES.len()];
        let index = step % MODULES.len();
        let module = MODULES[index];
        let light = index % 2 == 1;

        if self.shots.frames == 0 {
            let (lang, lang_id) = crate::lang::get(language.id);
            self.lang = lang;
            self.lang_id = lang_id;
            self.current_theme = if light { "Light" } else { "Dark" }.into();
            self.module_actif = module;
            self.shots.open_action = matches!(
                module,
                ModuleType::Archive | ModuleType::Audio | ModuleType::Doc | ModuleType::Image
            );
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
            let name = format!("Oxytools_{}_{}.png", language.id, index + 1);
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
