//! Settings of the complete version: audio, video and the scraper.

use super::secrets;
use crate::app_state::{Core, ModuleType};
use crate::choices::Choice;
use crate::modules;
use std::path::PathBuf;

impl Core {
    pub(crate) fn load_media_settings(&mut self, parsed: &toml::Table) {
        // A saved format means its box was ticked.
        let saved = |section: &str| {
            parsed
                .get(section)
                .is_some_and(|s| s.get("format").is_some())
        };

        self.full.audio.save_format = saved("audio");
        self.full.video.save_format = saved("video");
        if let Some(aud) = parsed.get("audio") {
            if let Some(fmt) = aud.get("format").and_then(|f| f.as_str())
                && self.selection.module_actif == ModuleType::Audio
            {
                self.selection.format_choisi = fmt.to_string();
            }
            if let Some(q) = aud.get("qualite").and_then(|v| v.as_integer()) {
                self.full.audio.qualite = q as u32;
            }
            if let Some(k) = aud.get("keep_quality").and_then(|v| v.as_bool()) {
                self.full.audio.keep_quality = k;
            }
            if let Some(v) = aud.get("volume").and_then(|v| v.as_integer()) {
                self.full.audio.volume = v.clamp(1, 500) as u32;
            }
            if let Some(l) = aud.get("limiter").and_then(|v| v.as_bool()) {
                self.full.audio.limiter = l;
            }
            if let Some(n) = aud.get("normalize").and_then(|v| v.as_bool()) {
                self.full.audio.normalize = n;
            }
            if let Some(v) = aud.get("broadcast").and_then(|v| v.as_bool()) {
                self.full.audio.broadcast = v;
            }
        }
        if let Some(vid) = parsed.get("video") {
            if let Some(fmt) = vid.get("format").and_then(|f| f.as_str())
                && self.selection.module_actif == ModuleType::Video
            {
                self.selection.format_choisi = fmt.to_string();
            }
            if let Some(copie) = vid.get("copie_flux").and_then(|c| c.as_bool()) {
                self.full.video.copie_flux = copie;
            }
            if let Some(speed) = vid.get("speed").and_then(|s| s.as_integer()) {
                self.full.video.speed = speed as u32;
            }
            if let Some(k) = vid.get("keep_quality").and_then(|v| v.as_bool()) {
                self.full.video.keep_quality = k;
            }
            if let Some(codec) = vid.get("codec").and_then(|c| c.as_str()) {
                self.full.video.codec = codec.to_string();
            }
            if let Some(accel) = vid.get("accel").and_then(|a| a.as_str()) {
                self.full.video.accel = accel.to_string();
            }
            if let Some(v) = vid.get("rate_mode").and_then(|v| v.as_str()) {
                self.full.video.rate_mode.set_id(v);
            }
            if let Some(v) = vid.get("crf").and_then(|v| v.as_integer()) {
                self.full.video.crf = v as u32;
            }
            if let Some(v) = vid.get("bitrate").and_then(|v| v.as_integer()) {
                self.full.video.bitrate = v as u32;
            }
            if let Some(v) = vid.get("height").and_then(|v| v.as_integer()) {
                self.full.video.height = v as u32;
            }
            if let Some(v) = vid.get("tonemap").and_then(|v| v.as_bool()) {
                self.full.video.tonemap = v;
            }
            if let Some(v) = vid.get("audio_langs").and_then(|v| v.as_str()) {
                self.full.video.audio_langs = v.to_string();
            }
            if let Some(v) = vid.get("no_subs").and_then(|v| v.as_bool()) {
                self.full.video.no_subs = v;
            }
            if let Some(v) = vid.get("normalize").and_then(|v| v.as_bool()) {
                self.full.video.normalize = v;
            }
            if let Some(v) = vid.get("broadcast").and_then(|v| v.as_bool()) {
                self.full.video.broadcast = v;
            }
        }
    }

    pub(crate) fn load_scrap_settings(&mut self) {
        let scrapper = std::fs::read_to_string(self.config_dir().join("settings.toml"))
            .ok()
            .and_then(|c| c.parse::<toml::Table>().ok())
            .and_then(|mut t| t.remove("scrapper"));
        let flag = |key: &str| {
            scrapper
                .as_ref()
                .and_then(|s| s.get(key))
                .and_then(toml::Value::as_bool)
                .unwrap_or(false)
        };
        self.full.scrap.rename = flag("rename");
        self.full.scrap.year = flag("year");
        self.full.scrap.anime = flag("anime");
        self.full.scrap.language = scrapper
            .as_ref()
            .and_then(|s| s.get("language"))
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
            .to_string();
        self.full.scrap.episode_title = scrapper
            .as_ref()
            .and_then(|s| s.get("episode_title"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(true);
        self.full.scrap.style = modules::scrap::NameStyle::from_key(
            scrapper
                .as_ref()
                .and_then(|s| s.get("style"))
                .and_then(toml::Value::as_str)
                .unwrap_or_default(),
        );
    }

    pub(crate) fn save_scrap_settings(&self, scrap_table: &mut toml::Table) {
        scrap_table.insert(
            "rename".into(),
            toml::Value::Boolean(self.full.scrap.rename),
        );
        scrap_table.insert("year".into(), toml::Value::Boolean(self.full.scrap.year));
        scrap_table.insert("anime".into(), toml::Value::Boolean(self.full.scrap.anime));
        scrap_table.insert(
            "language".into(),
            toml::Value::String(self.full.scrap.language.clone()),
        );
        scrap_table.insert(
            "episode_title".into(),
            toml::Value::Boolean(self.full.scrap.episode_title),
        );
        scrap_table.insert(
            "style".into(),
            toml::Value::String(self.full.scrap.style.key().into()),
        );
    }

    pub(crate) fn save_media_settings(&self, parsed: &mut toml::Table) {
        if self.full.audio.save_format
            && !self.selection.format_choisi.is_empty()
            && self.selection.module_actif == ModuleType::Audio
        {
            let audio = parsed
                .entry("audio")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(aud_table) = audio.as_table_mut() {
                aud_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.selection.format_choisi.clone()),
                );
            }
        } else if !self.full.audio.save_format
            && self.selection.module_actif == ModuleType::Audio
            && let Some(aud_table) = parsed.get_mut("audio").and_then(|v| v.as_table_mut())
        {
            aud_table.remove("format");
        }
        if self.selection.module_actif == ModuleType::Audio {
            let audio = parsed
                .entry("audio")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(aud_table) = audio.as_table_mut() {
                aud_table.insert(
                    "qualite".to_string(),
                    toml::Value::Integer(self.full.audio.qualite as i64),
                );
                aud_table.insert(
                    "keep_quality".to_string(),
                    toml::Value::Boolean(self.full.audio.keep_quality),
                );
                aud_table.insert(
                    "volume".to_string(),
                    toml::Value::Integer(self.full.audio.volume.into()),
                );
                aud_table.insert(
                    "limiter".to_string(),
                    toml::Value::Boolean(self.full.audio.limiter),
                );
                aud_table.insert(
                    "normalize".to_string(),
                    toml::Value::Boolean(self.full.audio.normalize),
                );
                aud_table.insert(
                    "broadcast".to_string(),
                    toml::Value::Boolean(self.full.audio.broadcast),
                );
            }
        }
        if self.full.video.save_format
            && !self.selection.format_choisi.is_empty()
            && self.selection.module_actif == ModuleType::Video
        {
            let video = parsed
                .entry("video")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(vid_table) = video.as_table_mut() {
                vid_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.selection.format_choisi.clone()),
                );
            }
        } else if !self.full.video.save_format
            && self.selection.module_actif == ModuleType::Video
            && let Some(vid_table) = parsed.get_mut("video").and_then(|v| v.as_table_mut())
        {
            vid_table.remove("format");
        }
        if self.selection.module_actif == ModuleType::Video {
            let video = parsed
                .entry("video")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(vid_table) = video.as_table_mut() {
                vid_table.insert(
                    "copie_flux".to_string(),
                    toml::Value::Boolean(self.full.video.copie_flux),
                );
                vid_table.insert(
                    "speed".to_string(),
                    toml::Value::Integer(self.full.video.speed as i64),
                );
                vid_table.insert(
                    "keep_quality".to_string(),
                    toml::Value::Boolean(self.full.video.keep_quality),
                );
                vid_table.insert(
                    "codec".to_string(),
                    toml::Value::String(self.full.video.codec.clone()),
                );
                vid_table.insert(
                    "accel".to_string(),
                    toml::Value::String(self.full.video.accel.clone()),
                );
                vid_table.insert(
                    "rate_mode".to_string(),
                    toml::Value::String(self.full.video.rate_mode.id().into()),
                );
                vid_table.insert(
                    "crf".to_string(),
                    toml::Value::Integer(self.full.video.crf as i64),
                );
                vid_table.insert(
                    "bitrate".to_string(),
                    toml::Value::Integer(self.full.video.bitrate as i64),
                );
                vid_table.insert(
                    "height".to_string(),
                    toml::Value::Integer(self.full.video.height as i64),
                );
                vid_table.insert(
                    "tonemap".to_string(),
                    toml::Value::Boolean(self.full.video.tonemap),
                );
                vid_table.insert(
                    "audio_langs".to_string(),
                    toml::Value::String(self.full.video.audio_langs.clone()),
                );
                vid_table.insert(
                    "no_subs".to_string(),
                    toml::Value::Boolean(self.full.video.no_subs),
                );
                vid_table.insert(
                    "normalize".to_string(),
                    toml::Value::Boolean(self.full.video.normalize),
                );
                vid_table.insert(
                    "broadcast".to_string(),
                    toml::Value::Boolean(self.full.video.broadcast),
                );
            }
        }
    }

    pub(crate) fn import_keys_file(&mut self, path: PathBuf) {
        if self.read_keys_file(&path) {
            self.full.scrap.status = format!("📂 {}", path.to_string_lossy());
            self.full.keys_env_path = Some(path);
            self.save_config();
        } else {
            self.full.scrap.status = format!("⚠️ {}", path.to_string_lossy());
        }
    }

    /// The scraper's settings, and the keys: a chosen `.env` file, else the system store.
    pub(crate) fn load_scraper(&mut self) {
        // Load the custom .env path if saved in settings.toml
        let custom_env_path: Option<PathBuf> = {
            std::fs::read_to_string(self.config_dir().join("settings.toml"))
                .ok()
                .and_then(|c| c.parse::<toml::Table>().ok())
                .and_then(|t| {
                    t.get("scrapper")?
                        .as_table()?
                        .get("keys_path")?
                        .as_str()
                        .map(PathBuf::from)
                })
        };
        self.load_scrap_settings();
        let env_path = custom_env_path
            .clone()
            .unwrap_or_else(|| self.config_dir().join(".env"));
        if let Some(ref p) = custom_env_path {
            self.full.keys_env_path = Some(p.clone());
        }
        dotenvy::from_path(&env_path).ok();
        if let Ok(k) = std::env::var("TMDB_API_KEY") {
            self.full.tmdb_api_key = k;
        }
        if let Ok(k) = std::env::var("FANART_API_KEY") {
            self.full.fanart_api_key = k;
        }
        if let Some(k) = secrets::get(secrets::TMDB) {
            self.full.tmdb_api_key = k;
        }
        if let Some(k) = secrets::get(secrets::FANART) {
            self.full.fanart_api_key = k;
        }
        if let Some(ref p) = custom_env_path {
            self.read_keys_file(p);
        }
    }

    fn read_keys_file(&mut self, path: &std::path::Path) -> bool {
        let Ok(content) = std::fs::read_to_string(path) else {
            return false;
        };
        for line in content.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            let Some((raw_key, raw_val)) = line.split_once('=') else {
                continue;
            };
            let key = raw_key.trim().replace([' ', '_'], "").to_lowercase();
            let val = raw_val
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string();
            if key.contains("tmdb") {
                self.full.tmdb_api_key = val;
            } else if key.contains("fanart") {
                self.full.fanart_api_key = val;
            }
        }
        true
    }

    pub(crate) fn save_scraper(&self, parsed: &mut toml::Table) {
        // Persist the custom path of the keys .env file
        let scrapper = parsed
            .entry("scrapper")
            .or_insert(toml::Value::Table(toml::Table::new()));
        if let Some(scrap_table) = scrapper.as_table_mut() {
            if let Some(ref p) = self.full.keys_env_path {
                scrap_table.insert(
                    "keys_path".to_string(),
                    toml::Value::String(p.to_string_lossy().into_owned()),
                );
            } else {
                scrap_table.remove("keys_path");
            }
            self.save_scrap_settings(scrap_table);
        }
    }
}
