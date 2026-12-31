// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Application state (data only, no logic)
// ═══════════════════════════════════════════════════════════════

use crate::modules;
#[cfg(feature = "full")]
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[cfg(feature = "full")]
#[derive(Clone)]
pub struct ScrapeEntry {
    pub(crate) data: modules::scrap::ScrapeResult,
    pub(crate) texture: Option<egui::TextureHandle>,
}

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

/// Preview of a series renaming: what it was asked for, then its lines once ready.
#[cfg(feature = "full")]
pub(crate) type SeriesPreview = Arc<Mutex<Option<(String, Option<Vec<String>>)>>>;

#[cfg(feature = "full")]
pub(crate) struct VideoState {
    pub(crate) copie_flux: bool,
    pub(crate) save_format: bool,
    pub(crate) speed: u32,
    pub(crate) keep_quality: bool,
    pub(crate) codec: String,
    pub(crate) accel: String,
    pub(crate) action: String,
    pub(crate) rate_mode: String,
    pub(crate) crf: u32,
    pub(crate) bitrate: u32,
    pub(crate) height: u32,
    pub(crate) tonemap: bool,
    pub(crate) audio_langs: String,
    pub(crate) no_subs: bool,
    pub(crate) normalize: bool,
    pub(crate) broadcast: bool,
    pub(crate) trim_start: String,
    pub(crate) trim_end: String,
    pub(crate) thumb_time: String,
    pub(crate) sub_format: String,
    pub(crate) sub_offset: f64,
}

#[cfg(feature = "full")]
impl Default for VideoState {
    fn default() -> Self {
        Self {
            copie_flux: false,
            save_format: false,
            speed: 4,
            keep_quality: false,
            codec: "auto".to_string(),
            accel: "auto".to_string(),
            action: "Convert".into(),
            rate_mode: "preset".into(),
            crf: 20,
            bitrate: 4000,
            height: 0,
            tonemap: false,
            audio_langs: String::new(),
            no_subs: false,
            normalize: false,
            broadcast: false,
            trim_start: String::new(),
            trim_end: String::new(),
            thumb_time: "5".into(),
            sub_format: String::new(),
            sub_offset: 0.0,
        }
    }
}

#[cfg(feature = "full")]
pub(crate) struct AudioState {
    pub(crate) action: String,
    pub(crate) formats_dispo: Vec<String>,
    /// File and codec shown after "Detect codec".
    pub(crate) codec_detecte: Option<(PathBuf, String)>,
    pub(crate) save_format: bool,
    pub(crate) qualite: u32,
    pub(crate) keep_quality: bool,
    pub(crate) volume: u32,
    pub(crate) limiter: bool,
    pub(crate) normalize: bool,
    pub(crate) broadcast: bool,
}

#[cfg(feature = "full")]
impl Default for AudioState {
    fn default() -> Self {
        Self {
            action: "Convert".into(),
            formats_dispo: vec!["aac", "flac", "m4a", "mp3", "ogg", "opus", "wav"]
                .into_iter()
                .map(String::from)
                .collect(),
            codec_detecte: None,
            save_format: false,
            qualite: 2,
            keep_quality: false,
            volume: 100,
            limiter: false,
            normalize: false,
            broadcast: false,
        }
    }
}

#[cfg(feature = "full")]
pub(crate) struct TagState {
    pub(crate) section: String,
    pub(crate) edit_val: String,
    pub(crate) fields: Vec<(String, String)>,
    pub(crate) track_kind: String,
    pub(crate) track_number: u32,
    pub(crate) track_default: Option<bool>,
    pub(crate) track_forced: Option<bool>,
    pub(crate) track_lang: String,
    pub(crate) track_name: String,
    pub(crate) chapter_minutes: u32,
    pub(crate) chapters: String,
    pub(crate) use_custom_nfo: bool,
    pub(crate) custom_nfo_path: Option<std::path::PathBuf>,
    pub(crate) use_custom_poster: bool,
    pub(crate) custom_poster_path: Option<std::path::PathBuf>,
}

#[cfg(feature = "full")]
impl Default for TagState {
    fn default() -> Self {
        Self {
            section: "nfo".into(),
            edit_val: String::new(),
            fields: Vec::new(),
            track_kind: "a".into(),
            track_number: 1,
            track_default: None,
            track_forced: None,
            track_lang: String::new(),
            track_name: String::new(),
            chapter_minutes: 5,
            chapters: String::new(),
            use_custom_nfo: false,
            custom_nfo_path: None,
            use_custom_poster: false,
            custom_poster_path: None,
        }
    }
}

#[cfg(feature = "full")]
pub(crate) struct ScrapState {
    pub(crate) results: Arc<Mutex<Vec<ScrapeEntry>>>,
    pub(crate) section: String,
    pub(crate) status: String,
    pub(crate) fetch_fanart: bool,
    pub(crate) fetch_clearlogo: bool,
    pub(crate) rename: bool,
    pub(crate) year: bool,
    pub(crate) episode_title: bool,
    pub(crate) anime: bool,
    pub(crate) language: String,
    pub(crate) library_report: Arc<Mutex<Option<Option<Vec<crate::modules::library::Issue>>>>>,
    pub(crate) style: modules::scrap::NameStyle,
    pub(crate) renamed: Arc<Mutex<Vec<modules::rename::RenameResult>>>,
    pub(crate) preview: SeriesPreview,
    pub(crate) stop: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) manual_search_enabled: bool,
    pub(crate) fullscreen: Option<egui::TextureHandle>,
    pub(crate) popup_query: Option<String>,
    pub(crate) no_result_flag: Arc<Mutex<bool>>,
    pub(crate) last_is_series: bool,
}

#[cfg(feature = "full")]
impl Default for ScrapState {
    fn default() -> Self {
        Self {
            results: Arc::new(Mutex::new(Vec::new())),
            section: "search".into(),
            status: String::new(),
            fetch_fanart: false,
            fetch_clearlogo: false,
            rename: false,
            year: false,
            episode_title: true,
            anime: false,
            language: String::new(),
            library_report: Default::default(),
            style: Default::default(),
            renamed: Arc::new(Mutex::new(Vec::new())),
            preview: Default::default(),
            stop: Arc::default(),
            manual_search_enabled: false,
            fullscreen: None,
            popup_query: None,
            no_result_flag: Arc::new(Mutex::new(false)),
            last_is_series: false,
        }
    }
}

pub(crate) struct ArchiveState {
    pub(crate) save_format: bool,
    pub(crate) niveau: u32,
    pub(crate) keep_quality: bool,
    pub(crate) action: String,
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
            action: "compress".into(),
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
    pub(crate) action: String,
    pub(crate) pdf_rotation_angle: u16,
    pub(crate) pdf_pages_spec: String,
    pub(crate) pdf_crop_x: f64,
    pub(crate) pdf_crop_y: f64,
    pub(crate) pdf_crop_w: f64,
    pub(crate) pdf_crop_h: f64,
    pub(crate) pdf_num_debut: u32,
    pub(crate) pdf_compress_niveau: u32,
    pub(crate) pdf_compress_images: bool,
    pub(crate) pdf_num_position: String,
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
    pub(crate) pdf_sign_position: String,
    pub(crate) pdf_sign_taille: f64,
}

impl Default for DocState {
    fn default() -> Self {
        Self {
            save_format: false,
            action: "Convert".into(),
            pdf_rotation_angle: 90,
            pdf_pages_spec: "1-end".into(),
            pdf_crop_x: 0.0,
            pdf_crop_y: 0.0,
            pdf_crop_w: 100.0,
            pdf_crop_h: 100.0,
            pdf_num_debut: 1,
            pdf_compress_niveau: 9,
            pdf_compress_images: false,
            pdf_num_position: "BasCentre".into(),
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
            pdf_sign_position: "BasDroite".into(),
            pdf_sign_taille: 10.0,
        }
    }
}

pub(crate) struct ImageState {
    pub(crate) ratio: u32,
    pub(crate) save_format: bool,
    pub(crate) keep_quality: bool,
    pub(crate) action: String,
    pub(crate) jxl_mode: String,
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
            action: "Convert".into(),
            jxl_mode: "lossless".into(),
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

pub(crate) struct RenameState {
    pub(crate) section: String,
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

impl Default for RenameState {
    fn default() -> Self {
        Self {
            section: "replace".into(),
            cfg: modules::rename::RenameConfig::default(),
            previews: Vec::new(),
            results: Vec::new(),
            multi_find: String::new(),
            multi_replace: String::new(),
            ant_sets: Vec::new(),
            ant_path: None,
            undo_stack: Vec::new(),
            last_list_path: None,
        }
    }
}

pub struct OxytoolsApp {
    pub(crate) current_files: Vec<PathBuf>,
    pub(crate) current_stem: String,
    pub(crate) format_choisi: String,
    pub(crate) module_actif: ModuleType,
    pub(crate) process: Option<std::process::Child>,
    pub(crate) status: Arc<Mutex<String>>,
    pub(crate) deps_manquantes: Vec<String>,
    pub(crate) current_theme: String,
    #[cfg(feature = "screenshots")]
    pub(crate) shots: crate::ui::shots::Shots,
    pub(crate) window_geometry: Option<crate::window::Geometry>,
    pub(crate) custom_config_dir: Option<std::path::PathBuf>,
    pub(crate) lang: &'static crate::lang::Lang,
    pub(crate) lang_id: &'static str,
    pub(crate) settings_section: String,
    pub(crate) tmdb_api_key: String,
    pub(crate) fanart_api_key: String,
    pub(crate) keys_env_path: Option<PathBuf>,
    pub(crate) info_open: bool,
    #[cfg(not(target_os = "android"))]
    pub(crate) file_details: modules::file_details::Cache,
    pub(crate) info_reports: Arc<Mutex<Option<Vec<modules::media_info::Report>>>>,
    pub(crate) max_parallel_jobs: usize,
    pub(crate) run_state: crate::jobs::SharedBatch,
    pub(crate) queue: crate::queue::Queue,
    pub(crate) conv_progress: crate::utils::Progress,
    pub(crate) active_pids: Arc<Mutex<Vec<u32>>>,
    pub(crate) fichiers_produits: Arc<Mutex<Option<Vec<PathBuf>>>>,
    pub(crate) workflow: crate::workflow::Workflow,
    #[cfg(target_os = "android")]
    pub(crate) explorer: Option<crate::picker::Explorer>,
    pub(crate) tutorial_page: Option<usize>,
    pub(crate) tutorial_hidden: bool,
    #[cfg(all(feature = "full", not(target_os = "android")))]
    pub(crate) check_updates: bool,
    #[cfg(all(feature = "full", not(target_os = "android")))]
    pub(crate) update: crate::updater::Shared,
    #[cfg(feature = "full")]
    pub(crate) video: VideoState,
    #[cfg(feature = "full")]
    pub(crate) audio: AudioState,
    #[cfg(feature = "full")]
    pub(crate) tag: TagState,
    #[cfg(feature = "full")]
    pub(crate) scrap: ScrapState,
    pub(crate) archive: ArchiveState,
    pub(crate) doc: DocState,
    pub(crate) image: ImageState,
    pub(crate) rename: RenameState,
}
impl Default for OxytoolsApp {
    fn default() -> Self {
        Self {
            current_files: Vec::new(),
            current_stem: String::new(),
            format_choisi: "mp4".into(),
            module_actif: ModuleType::Image,
            process: None,
            status: Arc::new(Mutex::new(crate::lang::english().drop_files.into())),
            deps_manquantes: Vec::new(),
            current_theme: "Dark".into(),
            #[cfg(feature = "screenshots")]
            shots: crate::ui::shots::Shots::new(),
            window_geometry: None,
            custom_config_dir: None,
            lang: crate::lang::english(),
            lang_id: "en",
            settings_section: "general".into(),
            tmdb_api_key: String::new(),
            fanart_api_key: String::new(),
            keys_env_path: None,
            info_open: false,
            #[cfg(not(target_os = "android"))]
            file_details: Default::default(),
            info_reports: Default::default(),
            max_parallel_jobs: 4,
            run_state: Default::default(),
            queue: Default::default(),
            conv_progress: Default::default(),
            active_pids: Arc::new(Mutex::new(Vec::new())),
            fichiers_produits: Arc::new(Mutex::new(None)),
            workflow: crate::workflow::Workflow::default(),
            #[cfg(target_os = "android")]
            explorer: None,
            tutorial_page: None,
            tutorial_hidden: false,
            #[cfg(all(feature = "full", not(target_os = "android")))]
            check_updates: true,
            #[cfg(all(feature = "full", not(target_os = "android")))]
            update: Default::default(),
            #[cfg(feature = "full")]
            video: Default::default(),
            #[cfg(feature = "full")]
            audio: Default::default(),
            #[cfg(feature = "full")]
            tag: Default::default(),
            #[cfg(feature = "full")]
            scrap: Default::default(),
            archive: Default::default(),
            doc: Default::default(),
            image: Default::default(),
            rename: Default::default(),
        }
    }
}
