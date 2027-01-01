// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Application state (data only, no logic)
// ═══════════════════════════════════════════════════════════════

use crate::choices::{
    ArchiveAction, DocAction, ImageAction, JxlMode, RenameSection, SettingsSection,
};
use crate::modules;
use crate::modules::doc::PositionNumero;
#[cfg(feature = "full")]
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum ModuleType {
    Archive,
    #[cfg(feature = "full")]
    Audio,
    Doc,
    Image,
    #[cfg(feature = "full")]
    Scrapper,
    #[cfg(feature = "full")]
    Tag,
    #[cfg(feature = "full")]
    Video,
    Rename,
    Workflow,
    Settings,
}

/// Contents of an archive, each file with whether it is to be extracted.
pub struct ArchiveListing {
    pub(crate) path: PathBuf,
    pub(crate) entries: Result<Vec<(modules::archive::Entry, bool)>, String>,
}

pub(crate) struct ArchiveState {
    pub(crate) save_format: bool,
    pub(crate) niveau: u32,
    pub(crate) keep_quality: bool,
    pub(crate) action: ArchiveAction,
    pub(crate) single: bool,
    pub(crate) volume: u32,
    pub(crate) additions: Vec<PathBuf>,
    pub(crate) backup_running: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) progress: Arc<modules::progress::Progress>,
    pub(crate) password: String,
    pub(crate) listing: Arc<Mutex<Option<ArchiveListing>>>,
    pub(crate) backup_source: String,
    pub(crate) backup_dest: String,
    pub(crate) backup_exclusions: String,
    pub(crate) multi_source: String,
}

impl Default for ArchiveState {
    fn default() -> Self {
        Self {
            save_format: false,
            niveau: 6,
            keep_quality: false,
            action: Default::default(),
            single: false,
            volume: 0,
            additions: Vec::new(),
            backup_running: Arc::default(),
            progress: Arc::default(),
            password: String::new(),
            listing: Arc::default(),
            backup_source: String::new(),
            backup_dest: String::new(),
            backup_exclusions: ".git, .github, target".into(),
            multi_source: String::new(),
        }
    }
}

pub(crate) struct DocState {
    pub(crate) save_format: bool,
    pub(crate) action: DocAction,
    pub(crate) pdf_rotation_angle: u16,
    pub(crate) pdf_pages_spec: String,
    pub(crate) pdf_crop_x: f64,
    pub(crate) pdf_crop_y: f64,
    pub(crate) pdf_crop_w: f64,
    pub(crate) pdf_crop_h: f64,
    pub(crate) pdf_num_debut: u32,
    pub(crate) pdf_compress_niveau: u32,
    pub(crate) pdf_compress_images: bool,
    pub(crate) pdf_num_position: PositionNumero,
    pub(crate) pdf_num_taille: f64,
    pub(crate) pdf_owner_pass: String,
    pub(crate) pdf_user_pass: String,
    pub(crate) pdf_allow_print: bool,
    pub(crate) pdf_allow_copy: bool,
    pub(crate) pdf_unlock_pass: String,
    pub(crate) pdf_wm_texte: String,
    pub(crate) pdf_wm_taille: f64,
    pub(crate) pdf_wm_opacite: f64,
    pub(crate) pdf_nouvel_ordre: String,
    pub(crate) pdf_annot_texte: String,
    pub(crate) pdf_annot_x: f64,
    pub(crate) pdf_annot_y: f64,
    pub(crate) pdf_annot_w: f64,
    pub(crate) pdf_annot_h: f64,
    pub(crate) pdf_sign_nom: String,
    pub(crate) pdf_sign_position: PositionNumero,
    pub(crate) pdf_sign_taille: f64,
}

impl Default for DocState {
    fn default() -> Self {
        Self {
            save_format: false,
            action: Default::default(),
            pdf_rotation_angle: 90,
            pdf_pages_spec: "1-end".into(),
            pdf_crop_x: 0.0,
            pdf_crop_y: 0.0,
            pdf_crop_w: 100.0,
            pdf_crop_h: 100.0,
            pdf_num_debut: 1,
            pdf_compress_niveau: 9,
            pdf_compress_images: false,
            pdf_num_position: PositionNumero::BasCentre,
            pdf_num_taille: 10.0,
            pdf_owner_pass: String::new(),
            pdf_user_pass: String::new(),
            pdf_allow_print: true,
            pdf_allow_copy: true,
            pdf_unlock_pass: String::new(),
            pdf_wm_texte: "CONFIDENTIAL".into(),
            pdf_wm_taille: 60.0,
            pdf_wm_opacite: 0.35,
            pdf_nouvel_ordre: String::new(),
            pdf_annot_texte: String::new(),
            pdf_annot_x: 10.0,
            pdf_annot_y: 80.0,
            pdf_annot_w: 30.0,
            pdf_annot_h: 10.0,
            pdf_sign_nom: String::new(),
            pdf_sign_position: PositionNumero::BasDroite,
            pdf_sign_taille: 10.0,
        }
    }
}

pub(crate) struct ImageState {
    pub(crate) ratio: u32,
    pub(crate) save_format: bool,
    pub(crate) keep_quality: bool,
    pub(crate) action: ImageAction,
    pub(crate) jxl_mode: JxlMode,
    pub(crate) rotation_angle: u32,
    pub(crate) crop_x: u32,
    pub(crate) crop_y: u32,
    pub(crate) crop_width: u32,
    pub(crate) crop_height: u32,
    pub(crate) resize_width: String,
    pub(crate) resize_height: String,
    pub(crate) resize_max_kb: String,
    pub(crate) wm_texte: String,
    pub(crate) wm_taille: f32,
    pub(crate) wm_opacite: f32,
    pub(crate) meme_top: String,
    pub(crate) meme_bottom: String,
    pub(crate) upscale_factor: u32,
    /// Metadata of the file shown in the EXIF panel
    pub(crate) exif: Option<(std::path::PathBuf, Vec<String>)>,
    pub(crate) ico_size_16: bool,
    pub(crate) ico_size_32: bool,
    pub(crate) ico_size_64: bool,
    pub(crate) ico_size_128: bool,
    pub(crate) ico_size_256: bool,
    pub(crate) ico_size_512: bool,
    pub(crate) ico_size_custom: bool,
    pub(crate) ico_custom_w: String,
    pub(crate) ico_custom_h: String,
}

impl Default for ImageState {
    fn default() -> Self {
        Self {
            ratio: 2,
            save_format: false,
            keep_quality: false,
            action: Default::default(),
            jxl_mode: Default::default(),
            rotation_angle: 90,
            crop_x: 0,
            crop_y: 0,
            crop_width: 100,
            crop_height: 100,
            resize_width: String::new(),
            resize_height: String::new(),
            resize_max_kb: String::new(),
            wm_texte: "WATERMARK".into(),
            wm_taille: 48.0,
            wm_opacite: 0.3,
            meme_top: String::new(),
            meme_bottom: String::new(),
            upscale_factor: 2,
            exif: None,
            ico_size_16: false,
            ico_size_32: false,
            ico_size_64: false,
            ico_size_128: false,
            ico_size_256: true,
            ico_size_512: false,
            ico_size_custom: false,
            ico_custom_w: String::new(),
            ico_custom_h: String::new(),
        }
    }
}

#[derive(Default)]
pub(crate) struct RenameState {
    pub(crate) section: RenameSection,
    pub(crate) cfg: modules::rename::RenameConfig,
    pub(crate) previews: Vec<(std::path::PathBuf, String)>,
    pub(crate) results: Vec<modules::rename::RenameResult>,
    pub(crate) multi_find: String,
    pub(crate) multi_replace: String,
    pub(crate) ant_sets: Vec<String>,
    pub(crate) ant_path: Option<PathBuf>,
    pub(crate) undo_stack: Vec<Vec<modules::rename::RenameResult>>,
    pub(crate) last_list_path: Option<PathBuf>,
}

/// State that only matters to the window.
#[derive(Default)]
pub(crate) struct ViewState {
    /// Posters already uploaded to the window, by address.
    #[cfg(feature = "full")]
    pub(crate) posters: std::collections::HashMap<String, egui::TextureHandle>,
    #[cfg(feature = "full")]
    pub(crate) fullscreen: Option<egui::TextureHandle>,
    #[cfg(feature = "screenshots")]
    pub(crate) shots: crate::ui::shots::Shots,
    pub(crate) window_geometry: Option<crate::window::Geometry>,
    pub(crate) settings_section: SettingsSection,
    pub(crate) info_open: bool,
    #[cfg(not(target_os = "android"))]
    pub(crate) file_details: modules::file_details::Cache,
    #[cfg(target_os = "android")]
    pub(crate) explorer: Option<crate::picker::Explorer>,
    pub(crate) tutorial_page: Option<usize>,
}

/// The window: what the application knows and does, and how it is shown.
#[derive(Default)]
pub struct OxytoolsApp {
    pub(crate) core: Core,
    pub(crate) view: ViewState,
}

/// State and behaviour of the application, independent of the window.
pub struct Core {
    pub(crate) lang: &'static crate::lang::Lang,
    pub(crate) lang_id: &'static str,
    pub(crate) prefs: Preferences,
    pub(crate) selection: Selection,
    pub(crate) exec: crate::jobs::Execution,
    pub(crate) queue: crate::queue::Queue,
    pub(crate) workflow: crate::workflow::Workflow,
    pub(crate) info_reports: Arc<Mutex<Option<Vec<modules::media_info::Report>>>>,
    pub(crate) archive: ArchiveState,
    pub(crate) doc: DocState,
    pub(crate) image: ImageState,
    pub(crate) rename: RenameState,
    #[cfg(feature = "full")]
    pub(crate) full: crate::full::state::State,
}

/// What the user chose in the settings.
pub(crate) struct Preferences {
    pub(crate) current_theme: String,
    pub(crate) custom_config_dir: Option<PathBuf>,
    pub(crate) max_parallel_jobs: usize,
    pub(crate) tutorial_hidden: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            current_theme: "Dark".into(),
            custom_config_dir: None,
            max_parallel_jobs: 4,
            tutorial_hidden: false,
        }
    }
}

/// The files being worked on, and what is to be done with them.
pub(crate) struct Selection {
    pub(crate) current_files: Vec<PathBuf>,
    pub(crate) current_stem: String,
    pub(crate) format_choisi: String,
    pub(crate) module_actif: ModuleType,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            current_files: Vec::new(),
            current_stem: String::new(),
            format_choisi: "mp4".into(),
            module_actif: ModuleType::Image,
        }
    }
}

impl Default for Core {
    fn default() -> Self {
        Self {
            lang: crate::lang::english(),
            lang_id: "en",
            prefs: Default::default(),
            selection: Default::default(),
            exec: crate::jobs::Execution::new(crate::lang::english().drop_files),
            queue: Default::default(),
            workflow: crate::workflow::Workflow::default(),
            info_reports: Default::default(),
            archive: Default::default(),
            doc: Default::default(),
            image: Default::default(),
            rename: Default::default(),
            #[cfg(feature = "full")]
            full: Default::default(),
        }
    }
}
