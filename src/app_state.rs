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

pub struct OxytoolsApp {
    #[cfg(feature = "full")]
    pub(crate) copie_flux: bool,
    pub(crate) current_files: Vec<PathBuf>,
    pub(crate) current_stem: String,
    pub(crate) format_choisi: String,
    pub(crate) module_actif: ModuleType,
    pub(crate) process: Option<std::process::Child>,
    pub(crate) ratio_img: u32,
    #[cfg(feature = "full")]
    pub(crate) results_ui: Arc<Mutex<Vec<ScrapeEntry>>>,
    pub(crate) status: Arc<Mutex<String>>,
    pub(crate) deps_manquantes: Vec<String>,
    #[cfg(feature = "full")]
    pub(crate) audio_action: String,
    #[cfg(feature = "full")]
    pub(crate) audio_formats_dispo: Vec<String>,
    /// File and codec shown after "Detect codec".
    #[cfg(feature = "full")]
    pub(crate) audio_codec_detecte: Option<(PathBuf, String)>,
    #[cfg(feature = "full")]
    pub(crate) tag_section: String,
    #[cfg(feature = "full")]
    pub(crate) tag_edit_val: String,
    #[cfg(feature = "full")]
    pub(crate) tag_fields: Vec<(String, String)>,
    #[cfg(feature = "full")]
    pub(crate) tag_track_kind: String,
    #[cfg(feature = "full")]
    pub(crate) tag_track_number: u32,
    #[cfg(feature = "full")]
    pub(crate) tag_track_default: Option<bool>,
    #[cfg(feature = "full")]
    pub(crate) tag_track_forced: Option<bool>,
    #[cfg(feature = "full")]
    pub(crate) tag_track_lang: String,
    #[cfg(feature = "full")]
    pub(crate) tag_track_name: String,
    #[cfg(feature = "full")]
    pub(crate) tag_chapter_minutes: u32,
    #[cfg(feature = "full")]
    pub(crate) tag_chapters: String,
    #[cfg(feature = "full")]
    pub(crate) use_custom_nfo: bool,
    #[cfg(feature = "full")]
    pub(crate) custom_nfo_path: Option<std::path::PathBuf>,
    #[cfg(feature = "full")]
    pub(crate) use_custom_poster: bool,
    #[cfg(feature = "full")]
    pub(crate) custom_poster_path: Option<std::path::PathBuf>,
    pub(crate) current_theme: String,
    #[cfg(feature = "screenshots")]
    pub(crate) shots: crate::ui::shots::Shots,
    pub(crate) window_geometry: Option<crate::window::Geometry>,
    pub(crate) custom_config_dir: Option<std::path::PathBuf>,
    pub(crate) lang: &'static crate::lang::Lang,
    pub(crate) lang_id: &'static str,
    pub(crate) rename_section: String,
    pub(crate) settings_section: String,
    pub(crate) rename_cfg: modules::rename::RenameConfig,
    pub(crate) rename_previews: Vec<(std::path::PathBuf, String)>,
    pub(crate) rename_results: Vec<modules::rename::RenameResult>,
    pub(crate) rename_multi_find: String,
    pub(crate) rename_multi_replace: String,
    pub(crate) rename_ant_sets: Vec<String>,
    pub(crate) rename_ant_path: Option<PathBuf>,
    pub(crate) rename_undo_stack: Vec<Vec<modules::rename::RenameResult>>,
    pub(crate) rename_last_list_path: Option<PathBuf>,
    pub(crate) tmdb_api_key: String,
    pub(crate) fanart_api_key: String,
    pub(crate) keys_env_path: Option<PathBuf>,
    #[cfg(feature = "full")]
    pub(crate) scrap_section: String,
    #[cfg(feature = "full")]
    pub(crate) scrap_status: String,
    #[cfg(feature = "full")]
    pub(crate) fetch_fanart: bool,
    #[cfg(feature = "full")]
    pub(crate) fetch_clearlogo: bool,
    #[cfg(feature = "full")]
    pub(crate) scrap_rename: bool,
    #[cfg(feature = "full")]
    pub(crate) scrap_year: bool,
    #[cfg(feature = "full")]
    pub(crate) scrap_episode_title: bool,
    #[cfg(feature = "full")]
    pub(crate) scrap_anime: bool,
    #[cfg(feature = "full")]
    pub(crate) scrap_language: String,
    #[cfg(feature = "full")]
    pub(crate) library_report: Arc<Mutex<Option<Option<Vec<crate::modules::library::Issue>>>>>,
    #[cfg(feature = "full")]
    pub(crate) scrap_style: modules::scrap::NameStyle,
    #[cfg(feature = "full")]
    pub(crate) scrap_renamed: Arc<Mutex<Vec<modules::rename::RenameResult>>>,
    #[cfg(feature = "full")]
    pub(crate) scrap_preview: SeriesPreview,
    #[cfg(feature = "full")]
    pub(crate) scrap_stop: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(feature = "full")]
    pub(crate) scrap_manual_search_enabled: bool,
    #[cfg(feature = "full")]
    pub(crate) scrap_fullscreen: Option<egui::TextureHandle>,
    #[cfg(feature = "full")]
    pub(crate) scrap_popup_query: Option<String>,
    #[cfg(feature = "full")]
    pub(crate) no_result_flag: Arc<Mutex<bool>>,
    #[cfg(feature = "full")]
    pub(crate) scrap_last_is_series: bool,
    pub(crate) save_doc_format: bool,
    pub(crate) save_image_format: bool,
    pub(crate) save_archive_format: bool,
    pub(crate) archive_niveau: u32,
    pub(crate) keep_quality_archive: bool,
    pub(crate) keep_quality_image: bool,
    pub(crate) archive_action: String,
    pub(crate) archive_single: bool,
    pub(crate) archive_volume: u32,
    pub(crate) archive_additions: Vec<PathBuf>,
    pub(crate) backup_running: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) archive_progress: Arc<modules::progress::Progress>,
    pub(crate) archive_password: String,
    pub(crate) archive_listing: Arc<Mutex<Option<ArchiveListing>>>,
    pub(crate) archive_backup_source: String,
    pub(crate) archive_backup_dest: String,
    pub(crate) archive_backup_exclusions: String,
    pub(crate) archive_multi_source: String,
    #[cfg(feature = "full")]
    pub(crate) save_audio_format: bool,
    #[cfg(feature = "full")]
    pub(crate) audio_qualite: u32,
    #[cfg(feature = "full")]
    pub(crate) keep_quality_audio: bool,
    #[cfg(feature = "full")]
    pub(crate) audio_volume: u32,
    #[cfg(feature = "full")]
    pub(crate) audio_limiter: bool,
    #[cfg(feature = "full")]
    pub(crate) audio_normalize: bool,
    #[cfg(feature = "full")]
    pub(crate) audio_broadcast: bool,
    #[cfg(feature = "full")]
    pub(crate) save_video_format: bool,
    #[cfg(feature = "full")]
    pub(crate) video_speed: u32,
    #[cfg(feature = "full")]
    pub(crate) keep_quality_video: bool,
    #[cfg(feature = "full")]
    pub(crate) video_codec: String,
    #[cfg(feature = "full")]
    pub(crate) video_accel: String,
    #[cfg(feature = "full")]
    pub(crate) video_action: String,
    #[cfg(feature = "full")]
    pub(crate) video_rate_mode: String,
    #[cfg(feature = "full")]
    pub(crate) video_crf: u32,
    #[cfg(feature = "full")]
    pub(crate) video_bitrate: u32,
    #[cfg(feature = "full")]
    pub(crate) video_height: u32,
    #[cfg(feature = "full")]
    pub(crate) video_tonemap: bool,
    #[cfg(feature = "full")]
    pub(crate) video_audio_langs: String,
    #[cfg(feature = "full")]
    pub(crate) video_no_subs: bool,
    #[cfg(feature = "full")]
    pub(crate) video_normalize: bool,
    #[cfg(feature = "full")]
    pub(crate) video_broadcast: bool,
    #[cfg(feature = "full")]
    pub(crate) video_trim_start: String,
    #[cfg(feature = "full")]
    pub(crate) video_trim_end: String,
    #[cfg(feature = "full")]
    pub(crate) video_thumb_time: String,
    #[cfg(feature = "full")]
    pub(crate) video_sub_format: String,
    #[cfg(feature = "full")]
    pub(crate) video_sub_offset: f64,
    pub(crate) image_action: String,
    pub(crate) info_open: bool,
    #[cfg(not(target_os = "android"))]
    pub(crate) file_details: modules::file_details::Cache,
    pub(crate) info_reports: Arc<Mutex<Option<Vec<modules::media_info::Report>>>>,
    pub(crate) jxl_mode: String,
    pub(crate) rotation_angle: u32,
    pub(crate) crop_x: u32,
    pub(crate) crop_y: u32,
    pub(crate) crop_width: u32,
    pub(crate) crop_height: u32,
    pub(crate) resize_width: String,
    pub(crate) resize_height: String,
    pub(crate) resize_max_kb: String,
    pub(crate) doc_action: String,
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
    pub(crate) img_wm_texte: String,
    pub(crate) img_wm_taille: f32,
    pub(crate) img_wm_opacite: f32,
    pub(crate) img_meme_top: String,
    pub(crate) img_meme_bottom: String,
    pub(crate) img_upscale_factor: u32,
    /// Metadata of the file shown in the EXIF panel
    pub(crate) img_exif: Option<(std::path::PathBuf, Vec<String>)>,
    pub(crate) ico_size_16: bool,
    pub(crate) ico_size_32: bool,
    pub(crate) ico_size_64: bool,
    pub(crate) ico_size_128: bool,
    pub(crate) ico_size_256: bool,
    pub(crate) ico_size_512: bool,
    pub(crate) ico_size_custom: bool,
    pub(crate) ico_custom_w: String,
    pub(crate) ico_custom_h: String,
    pub(crate) max_parallel_jobs: usize,
    pub(crate) active_jobs: Arc<Mutex<usize>>,
    pub(crate) completed_jobs: Arc<Mutex<usize>>,
    pub(crate) total_jobs: Arc<Mutex<usize>>,
    pub(crate) job_queue: Arc<Mutex<Vec<PathBuf>>>,
    pub(crate) queue: crate::queue::Queue,
    pub(crate) conv_progress: crate::utils::Progress,
    pub(crate) active_pids: Arc<Mutex<Vec<u32>>>,
    pub(crate) fichiers_produits: Arc<Mutex<Option<Vec<PathBuf>>>>,
    pub(crate) batch_outputs: Arc<Mutex<Vec<PathBuf>>>,
    pub(crate) batch_failures: Arc<Mutex<usize>>,
    pub(crate) batch_errors: Arc<Mutex<Vec<(PathBuf, String)>>>,
    pub(crate) workflow: crate::workflow::Workflow,
    #[cfg(target_os = "android")]
    pub(crate) explorer: Option<crate::picker::Explorer>,
    pub(crate) tutorial_page: Option<usize>,
    pub(crate) tutorial_hidden: bool,
    #[cfg(all(feature = "full", not(target_os = "android")))]
    pub(crate) check_updates: bool,
    #[cfg(all(feature = "full", not(target_os = "android")))]
    pub(crate) update: crate::updater::Shared,
}
impl Default for OxytoolsApp {
    fn default() -> Self {
        Self {
            #[cfg(feature = "full")]
            copie_flux: false,
            current_files: Vec::new(),
            current_stem: String::new(),
            format_choisi: "mp4".into(),
            module_actif: ModuleType::Image,
            process: None,
            ratio_img: 2,
            #[cfg(feature = "full")]
            results_ui: Arc::new(Mutex::new(Vec::new())),
            status: Arc::new(Mutex::new(crate::lang::english().drop_files.into())),
            deps_manquantes: Vec::new(),
            #[cfg(feature = "full")]
            audio_action: "Convert".into(),
            #[cfg(feature = "full")]
            audio_formats_dispo: vec!["aac", "flac", "m4a", "mp3", "ogg", "opus", "wav"]
                .into_iter()
                .map(String::from)
                .collect(),
            #[cfg(feature = "full")]
            audio_codec_detecte: None,
            #[cfg(feature = "full")]
            tag_section: "nfo".into(),
            #[cfg(feature = "full")]
            tag_edit_val: String::new(),
            #[cfg(feature = "full")]
            tag_fields: Vec::new(),
            #[cfg(feature = "full")]
            tag_track_kind: "a".into(),
            #[cfg(feature = "full")]
            tag_track_number: 1,
            #[cfg(feature = "full")]
            tag_track_default: None,
            #[cfg(feature = "full")]
            tag_track_forced: None,
            #[cfg(feature = "full")]
            tag_track_lang: String::new(),
            #[cfg(feature = "full")]
            tag_track_name: String::new(),
            #[cfg(feature = "full")]
            tag_chapter_minutes: 5,
            #[cfg(feature = "full")]
            tag_chapters: String::new(),
            #[cfg(feature = "full")]
            use_custom_nfo: false,
            #[cfg(feature = "full")]
            custom_nfo_path: None,
            #[cfg(feature = "full")]
            use_custom_poster: false,
            #[cfg(feature = "full")]
            custom_poster_path: None,
            current_theme: "Dark".into(),
            #[cfg(feature = "screenshots")]
            shots: crate::ui::shots::Shots::new(),
            window_geometry: None,
            custom_config_dir: None,
            tmdb_api_key: String::new(),
            fanart_api_key: String::new(),
            keys_env_path: None,
            #[cfg(feature = "full")]
            scrap_section: "search".into(),
            #[cfg(feature = "full")]
            scrap_status: String::new(),
            #[cfg(feature = "full")]
            fetch_fanart: false,
            #[cfg(feature = "full")]
            fetch_clearlogo: false,
            #[cfg(feature = "full")]
            scrap_rename: false,
            #[cfg(feature = "full")]
            scrap_year: false,
            #[cfg(feature = "full")]
            scrap_episode_title: true,
            #[cfg(feature = "full")]
            scrap_anime: false,
            #[cfg(feature = "full")]
            scrap_language: String::new(),
            #[cfg(feature = "full")]
            library_report: Default::default(),
            #[cfg(feature = "full")]
            scrap_style: Default::default(),
            #[cfg(feature = "full")]
            scrap_renamed: Arc::new(Mutex::new(Vec::new())),
            #[cfg(feature = "full")]
            scrap_preview: Default::default(),
            #[cfg(feature = "full")]
            scrap_stop: Arc::default(),
            #[cfg(feature = "full")]
            scrap_manual_search_enabled: false,
            #[cfg(feature = "full")]
            scrap_fullscreen: None,
            #[cfg(feature = "full")]
            scrap_popup_query: None,
            #[cfg(feature = "full")]
            no_result_flag: Arc::new(Mutex::new(false)),
            #[cfg(feature = "full")]
            scrap_last_is_series: false,
            save_doc_format: false,
            save_image_format: false,
            save_archive_format: false,
            archive_niveau: 6,
            keep_quality_archive: false,
            keep_quality_image: false,
            archive_action: "compress".into(),
            archive_single: false,
            archive_volume: 0,
            archive_additions: Vec::new(),
            backup_running: Arc::default(),
            archive_progress: Arc::default(),
            archive_password: String::new(),
            archive_listing: Arc::default(),
            archive_backup_source: String::new(),
            archive_backup_dest: String::new(),
            archive_backup_exclusions: ".git, .github, target".into(),
            archive_multi_source: String::new(),
            #[cfg(feature = "full")]
            save_audio_format: false,
            #[cfg(feature = "full")]
            audio_qualite: 2,
            #[cfg(feature = "full")]
            keep_quality_audio: false,
            #[cfg(feature = "full")]
            audio_volume: 100,
            #[cfg(feature = "full")]
            audio_limiter: false,
            #[cfg(feature = "full")]
            audio_normalize: false,
            #[cfg(feature = "full")]
            audio_broadcast: false,
            #[cfg(feature = "full")]
            save_video_format: false,
            #[cfg(feature = "full")]
            video_speed: 4,
            #[cfg(feature = "full")]
            keep_quality_video: false,
            #[cfg(feature = "full")]
            video_codec: "auto".to_string(),
            #[cfg(feature = "full")]
            video_accel: "auto".to_string(),
            #[cfg(feature = "full")]
            video_action: "Convert".into(),
            #[cfg(feature = "full")]
            video_rate_mode: "preset".into(),
            #[cfg(feature = "full")]
            video_crf: 20,
            #[cfg(feature = "full")]
            video_bitrate: 4000,
            #[cfg(feature = "full")]
            video_height: 0,
            #[cfg(feature = "full")]
            video_tonemap: false,
            #[cfg(feature = "full")]
            video_audio_langs: String::new(),
            #[cfg(feature = "full")]
            video_no_subs: false,
            #[cfg(feature = "full")]
            video_normalize: false,
            #[cfg(feature = "full")]
            video_broadcast: false,
            #[cfg(feature = "full")]
            video_trim_start: String::new(),
            #[cfg(feature = "full")]
            video_trim_end: String::new(),
            #[cfg(feature = "full")]
            video_thumb_time: "5".into(),
            #[cfg(feature = "full")]
            video_sub_format: String::new(),
            #[cfg(feature = "full")]
            video_sub_offset: 0.0,
            image_action: "Convert".into(),
            info_open: false,
            #[cfg(not(target_os = "android"))]
            file_details: Default::default(),
            info_reports: Default::default(),
            jxl_mode: "lossless".into(),
            rotation_angle: 90,
            crop_x: 0,
            crop_y: 0,
            crop_width: 100,
            crop_height: 100,
            resize_width: String::new(),
            resize_height: String::new(),
            resize_max_kb: String::new(),
            doc_action: "Convert".into(),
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
            img_wm_texte: "WATERMARK".into(),
            img_wm_taille: 48.0,
            img_wm_opacite: 0.3,
            img_meme_top: String::new(),
            img_meme_bottom: String::new(),
            img_upscale_factor: 2,
            img_exif: None,
            ico_size_16: false,
            ico_size_32: false,
            ico_size_64: false,
            ico_size_128: false,
            ico_size_256: true,
            ico_size_512: false,
            ico_size_custom: false,
            ico_custom_w: String::new(),
            ico_custom_h: String::new(),
            max_parallel_jobs: 4,
            active_jobs: Arc::new(Mutex::new(0)),
            completed_jobs: Arc::new(Mutex::new(0)),
            total_jobs: Arc::new(Mutex::new(0)),
            job_queue: Arc::new(Mutex::new(Vec::new())),
            queue: Default::default(),
            conv_progress: Default::default(),
            active_pids: Arc::new(Mutex::new(Vec::new())),
            fichiers_produits: Arc::new(Mutex::new(None)),
            batch_outputs: Arc::new(Mutex::new(Vec::new())),
            batch_failures: Arc::new(Mutex::new(0)),
            batch_errors: Arc::new(Mutex::new(Vec::new())),
            workflow: crate::workflow::Workflow::default(),
            #[cfg(target_os = "android")]
            explorer: None,
            tutorial_page: None,
            tutorial_hidden: false,
            #[cfg(all(feature = "full", not(target_os = "android")))]
            check_updates: true,
            #[cfg(all(feature = "full", not(target_os = "android")))]
            update: Default::default(),
            rename_section: "replace".into(),
            settings_section: "general".into(),
            rename_cfg: modules::rename::RenameConfig::default(),
            rename_previews: Vec::new(),
            rename_results: Vec::new(),
            rename_multi_find: String::new(),
            rename_multi_replace: String::new(),
            rename_ant_sets: Vec::new(),
            rename_ant_path: None,
            rename_undo_stack: Vec::new(),
            rename_last_list_path: None,
            lang: crate::lang::english(),
            lang_id: "en",
        }
    }
}
