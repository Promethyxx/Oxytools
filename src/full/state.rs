//! State of the audio, video, tag and scraper tools.

use crate::choices::{AudioAction, RateMode, ScrapSection, TagSection, VideoAction};
use crate::modules;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub(crate) struct State {
    pub(crate) video: VideoState,
    pub(crate) audio: AudioState,
    pub(crate) tag: TagState,
    pub(crate) scrap: ScrapState,
    pub(crate) tmdb_api_key: String,
    pub(crate) fanart_api_key: String,
    pub(crate) keys_env_path: Option<PathBuf>,
    /// The thread changing the tags, and the request to stop it.
    pub(crate) tag_worker: Option<std::thread::JoinHandle<()>>,
    pub(crate) tag_stop: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(not(target_os = "android"))]
    pub(crate) check_updates: bool,
    #[cfg(not(target_os = "android"))]
    pub(crate) update: crate::updater::Shared,
}

impl Default for State {
    fn default() -> Self {
        Self {
            video: Default::default(),
            audio: Default::default(),
            tag: Default::default(),
            scrap: Default::default(),
            tmdb_api_key: String::new(),
            fanart_api_key: String::new(),
            keys_env_path: None,
            tag_worker: None,
            tag_stop: Default::default(),
            #[cfg(not(target_os = "android"))]
            check_updates: true,
            #[cfg(not(target_os = "android"))]
            update: Default::default(),
        }
    }
}

#[derive(Clone)]
pub struct ScrapeEntry {
    pub(crate) data: modules::scrap::ScrapeResult,
    pub(crate) poster: Option<Arc<image::RgbaImage>>,
}

/// Preview of a series renaming: what it was asked for, then its lines once ready.
pub(crate) type SeriesPreview = Arc<Mutex<Option<(String, Option<Vec<String>>)>>>;

pub(crate) struct VideoState {
    pub(crate) copie_flux: bool,
    pub(crate) save_format: bool,
    pub(crate) speed: u32,
    pub(crate) keep_quality: bool,
    pub(crate) codec: String,
    pub(crate) accel: String,
    pub(crate) action: VideoAction,
    pub(crate) rate_mode: RateMode,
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

impl Default for VideoState {
    fn default() -> Self {
        Self {
            copie_flux: false,
            save_format: false,
            speed: 4,
            keep_quality: false,
            codec: "auto".to_string(),
            accel: "auto".to_string(),
            action: Default::default(),
            rate_mode: Default::default(),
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

pub(crate) struct AudioState {
    pub(crate) action: AudioAction,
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

impl Default for AudioState {
    fn default() -> Self {
        Self {
            action: Default::default(),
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

pub(crate) struct TagState {
    pub(crate) section: TagSection,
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

impl Default for TagState {
    fn default() -> Self {
        Self {
            section: Default::default(),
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

pub(crate) struct ScrapState {
    pub(crate) results: Arc<Mutex<Vec<ScrapeEntry>>>,
    pub(crate) section: ScrapSection,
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
    pub(crate) popup_query: Option<String>,
    pub(crate) no_result_flag: Arc<Mutex<bool>>,
    pub(crate) last_is_series: bool,
}

impl Default for ScrapState {
    fn default() -> Self {
        Self {
            results: Arc::new(Mutex::new(Vec::new())),
            section: Default::default(),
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
            popup_query: None,
            no_result_flag: Arc::new(Mutex::new(false)),
            last_is_series: false,
        }
    }
}
