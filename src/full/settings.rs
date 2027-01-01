//! Settings of the complete version: audio, video and the scraper.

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

        self.audio.save_format = saved("audio");
        self.video.save_format = saved("video");
        if let Some(aud) = parsed.get("audio") {
            if let Some(fmt) = aud.get("format").and_then(|f| f.as_str())
                && self.module_actif == ModuleType::Audio
            {
                self.format_choisi = fmt.to_string();
            }
            if let Some(q) = aud.get("qualite").and_then(|v| v.as_integer()) {
                self.audio.qualite = q as u32;
            }
            if let Some(k) = aud.get("keep_quality").and_then(|v| v.as_bool()) {
                self.audio.keep_quality = k;
            }
            if let Some(v) = aud.get("volume").and_then(|v| v.as_integer()) {
                self.audio.volume = v.clamp(1, 500) as u32;
            }
            if let Some(l) = aud.get("limiter").and_then(|v| v.as_bool()) {
                self.audio.limiter = l;
            }
            if let Some(n) = aud.get("normalize").and_then(|v| v.as_bool()) {
                self.audio.normalize = n;
            }
            if let Some(v) = aud.get("broadcast").and_then(|v| v.as_bool()) {
                self.audio.broadcast = v;
            }
        }
        if let Some(vid) = parsed.get("video") {
            if let Some(fmt) = vid.get("format").and_then(|f| f.as_str())
                && self.module_actif == ModuleType::Video
            {
                self.format_choisi = fmt.to_string();
            }
            if let Some(copie) = vid.get("copie_flux").and_then(|c| c.as_bool()) {
                self.video.copie_flux = copie;
            }
            if let Some(speed) = vid.get("speed").and_then(|s| s.as_integer()) {
                self.video.speed = speed as u32;
            }
            if let Some(k) = vid.get("keep_quality").and_then(|v| v.as_bool()) {
                self.video.keep_quality = k;
            }
            if let Some(codec) = vid.get("codec").and_then(|c| c.as_str()) {
                self.video.codec = codec.to_string();
            }
            if let Some(accel) = vid.get("accel").and_then(|a| a.as_str()) {
                self.video.accel = accel.to_string();
            }
            if let Some(v) = vid.get("rate_mode").and_then(|v| v.as_str()) {
                self.video.rate_mode.set_id(v);
            }
            if let Some(v) = vid.get("crf").and_then(|v| v.as_integer()) {
                self.video.crf = v as u32;
            }
            if let Some(v) = vid.get("bitrate").and_then(|v| v.as_integer()) {
                self.video.bitrate = v as u32;
            }
            if let Some(v) = vid.get("height").and_then(|v| v.as_integer()) {
                self.video.height = v as u32;
            }
            if let Some(v) = vid.get("tonemap").and_then(|v| v.as_bool()) {
                self.video.tonemap = v;
            }
            if let Some(v) = vid.get("audio_langs").and_then(|v| v.as_str()) {
                self.video.audio_langs = v.to_string();
            }
            if let Some(v) = vid.get("no_subs").and_then(|v| v.as_bool()) {
                self.video.no_subs = v;
            }
            if let Some(v) = vid.get("normalize").and_then(|v| v.as_bool()) {
                self.video.normalize = v;
            }
            if let Some(v) = vid.get("broadcast").and_then(|v| v.as_bool()) {
                self.video.broadcast = v;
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
        self.scrap.rename = flag("rename");
        self.scrap.year = flag("year");
        self.scrap.anime = flag("anime");
        self.scrap.language = scrapper
            .as_ref()
            .and_then(|s| s.get("language"))
            .and_then(toml::Value::as_str)
            .unwrap_or_default()
            .to_string();
        self.scrap.episode_title = scrapper
            .as_ref()
            .and_then(|s| s.get("episode_title"))
            .and_then(toml::Value::as_bool)
            .unwrap_or(true);
        self.scrap.style = modules::scrap::NameStyle::from_key(
            scrapper
                .as_ref()
                .and_then(|s| s.get("style"))
                .and_then(toml::Value::as_str)
                .unwrap_or_default(),
        );
    }

    pub(crate) fn save_scrap_settings(&self, scrap_table: &mut toml::Table) {
        scrap_table.insert("rename".into(), toml::Value::Boolean(self.scrap.rename));
        scrap_table.insert("year".into(), toml::Value::Boolean(self.scrap.year));
        scrap_table.insert("anime".into(), toml::Value::Boolean(self.scrap.anime));
        scrap_table.insert(
            "language".into(),
            toml::Value::String(self.scrap.language.clone()),
        );
        scrap_table.insert(
            "episode_title".into(),
            toml::Value::Boolean(self.scrap.episode_title),
        );
        scrap_table.insert(
            "style".into(),
            toml::Value::String(self.scrap.style.key().into()),
        );
    }

    pub(crate) fn save_media_settings(&self, parsed: &mut toml::Table) {
        if self.audio.save_format
            && !self.format_choisi.is_empty()
            && self.module_actif == ModuleType::Audio
        {
            let audio = parsed
                .entry("audio")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(aud_table) = audio.as_table_mut() {
                aud_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.format_choisi.clone()),
                );
            }
        } else if !self.audio.save_format
            && self.module_actif == ModuleType::Audio
            && let Some(aud_table) = parsed.get_mut("audio").and_then(|v| v.as_table_mut())
        {
            aud_table.remove("format");
        }
        if self.module_actif == ModuleType::Audio {
            let audio = parsed
                .entry("audio")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(aud_table) = audio.as_table_mut() {
                aud_table.insert(
                    "qualite".to_string(),
                    toml::Value::Integer(self.audio.qualite as i64),
                );
                aud_table.insert(
                    "keep_quality".to_string(),
                    toml::Value::Boolean(self.audio.keep_quality),
                );
                aud_table.insert(
                    "volume".to_string(),
                    toml::Value::Integer(self.audio.volume.into()),
                );
                aud_table.insert(
                    "limiter".to_string(),
                    toml::Value::Boolean(self.audio.limiter),
                );
                aud_table.insert(
                    "normalize".to_string(),
                    toml::Value::Boolean(self.audio.normalize),
                );
                aud_table.insert(
                    "broadcast".to_string(),
                    toml::Value::Boolean(self.audio.broadcast),
                );
            }
        }
        if self.video.save_format
            && !self.format_choisi.is_empty()
            && self.module_actif == ModuleType::Video
        {
            let video = parsed
                .entry("video")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(vid_table) = video.as_table_mut() {
                vid_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.format_choisi.clone()),
                );
            }
        } else if !self.video.save_format
            && self.module_actif == ModuleType::Video
            && let Some(vid_table) = parsed.get_mut("video").and_then(|v| v.as_table_mut())
        {
            vid_table.remove("format");
        }
        if self.module_actif == ModuleType::Video {
            let video = parsed
                .entry("video")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(vid_table) = video.as_table_mut() {
                vid_table.insert(
                    "copie_flux".to_string(),
                    toml::Value::Boolean(self.video.copie_flux),
                );
                vid_table.insert(
                    "speed".to_string(),
                    toml::Value::Integer(self.video.speed as i64),
                );
                vid_table.insert(
                    "keep_quality".to_string(),
                    toml::Value::Boolean(self.video.keep_quality),
                );
                vid_table.insert(
                    "codec".to_string(),
                    toml::Value::String(self.video.codec.clone()),
                );
                vid_table.insert(
                    "accel".to_string(),
                    toml::Value::String(self.video.accel.clone()),
                );
                vid_table.insert(
                    "rate_mode".to_string(),
                    toml::Value::String(self.video.rate_mode.id().into()),
                );
                vid_table.insert(
                    "crf".to_string(),
                    toml::Value::Integer(self.video.crf as i64),
                );
                vid_table.insert(
                    "bitrate".to_string(),
                    toml::Value::Integer(self.video.bitrate as i64),
                );
                vid_table.insert(
                    "height".to_string(),
                    toml::Value::Integer(self.video.height as i64),
                );
                vid_table.insert(
                    "tonemap".to_string(),
                    toml::Value::Boolean(self.video.tonemap),
                );
                vid_table.insert(
                    "audio_langs".to_string(),
                    toml::Value::String(self.video.audio_langs.clone()),
                );
                vid_table.insert(
                    "no_subs".to_string(),
                    toml::Value::Boolean(self.video.no_subs),
                );
                vid_table.insert(
                    "normalize".to_string(),
                    toml::Value::Boolean(self.video.normalize),
                );
                vid_table.insert(
                    "broadcast".to_string(),
                    toml::Value::Boolean(self.video.broadcast),
                );
            }
        }
    }

    pub(crate) fn import_keys_file(&mut self, path: PathBuf) {
        if self.read_keys_file(&path) {
            self.scrap.status = format!("📂 {}", path.to_string_lossy());
            self.keys_env_path = Some(path);
            self.save_config();
        } else {
            self.scrap.status = format!("⚠️ {}", path.to_string_lossy());
        }
    }
}
