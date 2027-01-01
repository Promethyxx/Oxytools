// ═══════════════════════════════════════════════════════════════
//  OXYTOOLS — Configuration loading and saving (settings.toml)
// ═══════════════════════════════════════════════════════════════

use crate::app_state::{ModuleType, OxytoolsApp};
#[cfg(feature = "full")]
use crate::choices::Choice;
use crate::modules;
use std::path::PathBuf;

impl OxytoolsApp {
    /// Path of the config folder: next to the exe when writable, otherwise the OS user config folder.
    pub(crate) fn exe_config_dir() -> std::path::PathBuf {
        crate::utils::default_config_dir()
    }

    /// Effective config folder: custom if set, otherwise exe_config_dir.
    pub(crate) fn config_dir(&self) -> std::path::PathBuf {
        if let Some(ref p) = self.custom_config_dir {
            let _ = std::fs::create_dir_all(p);
            p.clone()
        } else {
            Self::exe_config_dir()
        }
    }
    pub(crate) fn load_config(&mut self) {
        // Bootstrap: read custom_config_dir from the settings.toml next to the exe
        if self.custom_config_dir.is_none() {
            let bootstrap = Self::exe_config_dir().join("settings.toml");
            if let Ok(c) = std::fs::read_to_string(&bootstrap)
                && let Ok(parsed) = c.parse::<toml::Table>()
                && let Some(p) = parsed
                    .get("app")
                    .and_then(|a| a.get("config_dir"))
                    .and_then(|v| v.as_str())
            {
                let pb = std::path::PathBuf::from(p);
                if pb.exists() || std::fs::create_dir_all(&pb).is_ok() {
                    self.custom_config_dir = Some(pb);
                }
            }
        }
        match self.module_actif {
            ModuleType::Image => self.format_choisi = String::new(),
            ModuleType::Doc => self.format_choisi = String::new(),
            ModuleType::Rename => {}
            #[cfg(feature = "full")]
            ModuleType::Video => self.format_choisi = String::new(),
            #[cfg(feature = "full")]
            ModuleType::Audio => self.format_choisi = String::new(),
            ModuleType::Archive => self.format_choisi = String::new(),
            _ => (),
        }
        if let Ok(c) = std::fs::read_to_string(self.config_dir().join("settings.toml"))
            && let Ok(parsed) = c.parse::<toml::Table>()
        {
            if let Some(theme) = parsed
                .get("display")
                .and_then(|d| d.get("theme"))
                .and_then(|t| t.as_str())
            {
                self.current_theme = theme.to_string();
            }
            if let Some(max_jobs) = parsed
                .get("performance")
                .and_then(|p| p.get("max_parallel_jobs"))
                .and_then(|j| j.as_integer())
            {
                self.max_parallel_jobs = max_jobs as usize;
            }
            if let Some(hidden) = parsed
                .get("app")
                .and_then(|a| a.get("tutorial_hidden"))
                .and_then(|v| v.as_bool())
            {
                self.view.tutorial_hidden = hidden;
            }
            #[cfg(all(feature = "full", not(target_os = "android")))]
            if let Some(check) = parsed
                .get("app")
                .and_then(|a| a.get("check_updates"))
                .and_then(|v| v.as_bool())
            {
                self.check_updates = check;
            }
            if let Some(lang_str) = parsed
                .get("app")
                .and_then(|a| a.get("lang"))
                .and_then(|l| l.as_str())
            {
                let (lang, lang_id) = crate::lang::get(lang_str);
                self.lang = lang;
                self.lang_id = lang_id;
            }
            // A saved format means its box was ticked.
            let saved = |section: &str| {
                parsed
                    .get(section)
                    .is_some_and(|s| s.get("format").is_some())
            };
            self.doc.save_format = saved("doc");
            self.image.save_format = saved("image");
            self.archive.save_format = saved("archive");
            #[cfg(feature = "full")]
            {
                self.audio.save_format = saved("audio");
                self.video.save_format = saved("video");
            }
            if let Some(doc) = parsed.get("doc")
                && let Some(fmt) = doc.get("format").and_then(|f| f.as_str())
                && self.module_actif == ModuleType::Doc
            {
                self.format_choisi = fmt.to_string();
            }
            if let Some(img) = parsed.get("image") {
                if let Some(fmt) = img.get("format").and_then(|f| f.as_str())
                    && self.module_actif == ModuleType::Image
                {
                    self.format_choisi = fmt.to_string();
                }
                if let Some(ratio) = img.get("ratio_img").and_then(|r| r.as_integer()) {
                    self.image.ratio = ratio as u32;
                }
            }
            if let Some(arc) = parsed.get("archive") {
                if let Some(fmt) = arc.get("format").and_then(|f| f.as_str())
                    && self.module_actif == ModuleType::Archive
                {
                    self.format_choisi = fmt.to_string();
                }
                if let Some(n) = arc.get("niveau").and_then(|v| v.as_integer()) {
                    self.archive.niveau = n as u32;
                }
                if let Some(k) = arc.get("keep_quality").and_then(|v| v.as_bool()) {
                    self.archive.keep_quality = k;
                }
                if let Some(s) = arc.get("backup_source").and_then(|v| v.as_str()) {
                    self.archive.backup_source = s.to_string();
                }
                if let Some(s) = arc.get("backup_dest").and_then(|v| v.as_str()) {
                    self.archive.backup_dest = s.to_string();
                }
                if let Some(s) = arc.get("backup_exclusions").and_then(|v| v.as_str()) {
                    self.archive.backup_exclusions = s.to_string();
                }
                if let Some(s) = arc.get("multi_source").and_then(|v| v.as_str()) {
                    self.archive.multi_source = s.to_string();
                }
            }
            #[cfg(feature = "full")]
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
            #[cfg(feature = "full")]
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
        // ── Load the last multi-replace profile ──────────────────
        if let Ok(c) = std::fs::read_to_string(self.config_dir().join("settings.toml"))
            && let Ok(parsed) = c.parse::<toml::Table>()
            && let Some(rn) = parsed.get("rename")
            && let Some(p) = rn.get("last_list_path").and_then(|v| v.as_str())
        {
            let path = std::path::PathBuf::from(p);
            if path.exists()
                && let Ok(list) = modules::rename::ReplaceList::load(&path)
            {
                self.rename.cfg.replace_list = list;
                self.rename.cfg.multi_replace = true;
                self.rename.last_list_path = Some(path);
            }
        }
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
        #[cfg(feature = "full")]
        {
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
        let env_path = custom_env_path
            .clone()
            .unwrap_or_else(|| self.config_dir().join(".env"));
        if let Some(ref p) = custom_env_path {
            self.keys_env_path = Some(p.clone());
        }
        dotenvy::from_path(&env_path).ok();
        if let Ok(k) = std::env::var("TMDB_API_KEY") {
            self.tmdb_api_key = k;
        }
        if let Ok(k) = std::env::var("FANART_API_KEY") {
            self.fanart_api_key = k;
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
                self.tmdb_api_key = val;
            } else if key.contains("fanart") {
                self.fanart_api_key = val;
            }
        }
        true
    }
    #[cfg(feature = "full")]
    pub(crate) fn import_keys_file(&mut self, path: PathBuf) {
        if self.read_keys_file(&path) {
            self.scrap.status = format!("📂 {}", path.to_string_lossy());
            self.keys_env_path = Some(path);
            self.save_config();
        } else {
            self.scrap.status = format!("⚠️ {}", path.to_string_lossy());
        }
    }
    pub(crate) fn save_config(&self) {
        let mut parsed =
            if let Ok(c) = std::fs::read_to_string(self.config_dir().join("settings.toml")) {
                c.parse::<toml::Table>()
                    .unwrap_or_else(|_| toml::Table::new())
            } else {
                toml::Table::new()
            };
        let display = parsed
            .entry("display")
            .or_insert(toml::Value::Table(toml::Table::new()));
        if let Some(display_table) = display.as_table_mut() {
            display_table.insert(
                "theme".to_string(),
                toml::Value::String(self.current_theme.clone()),
            );
        }
        let perf = parsed
            .entry("performance")
            .or_insert(toml::Value::Table(toml::Table::new()));
        if let Some(perf_table) = perf.as_table_mut() {
            perf_table.insert(
                "max_parallel_jobs".to_string(),
                toml::Value::Integer(self.max_parallel_jobs as i64),
            );
        }
        let app = parsed
            .entry("app")
            .or_insert(toml::Value::Table(toml::Table::new()));
        if let Some(app_table) = app.as_table_mut() {
            app_table.insert(
                "lang".to_string(),
                toml::Value::String(self.lang_id.to_string()),
            );
            app_table.insert(
                "tutorial_hidden".to_string(),
                toml::Value::Boolean(self.view.tutorial_hidden),
            );
            #[cfg(all(feature = "full", not(target_os = "android")))]
            app_table.insert(
                "check_updates".to_string(),
                toml::Value::Boolean(self.check_updates),
            );
        }
        // Persist the custom path of the keys .env file
        let scrapper = parsed
            .entry("scrapper")
            .or_insert(toml::Value::Table(toml::Table::new()));
        if let Some(scrap_table) = scrapper.as_table_mut() {
            if let Some(ref p) = self.keys_env_path {
                scrap_table.insert(
                    "keys_path".to_string(),
                    toml::Value::String(p.to_string_lossy().into_owned()),
                );
            } else {
                scrap_table.remove("keys_path");
            }
            #[cfg(feature = "full")]
            {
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
        }
        if self.doc.save_format
            && !self.format_choisi.is_empty()
            && self.module_actif == ModuleType::Doc
        {
            let doc = parsed
                .entry("doc")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(doc_table) = doc.as_table_mut() {
                doc_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.format_choisi.clone()),
                );
            }
        } else if !self.doc.save_format
            && self.module_actif == ModuleType::Doc
            && let Some(doc_table) = parsed.get_mut("doc").and_then(|v| v.as_table_mut())
        {
            doc_table.remove("format");
        }
        if self.image.save_format
            && !self.format_choisi.is_empty()
            && self.module_actif == ModuleType::Image
        {
            let image = parsed
                .entry("image")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(img_table) = image.as_table_mut() {
                img_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.format_choisi.clone()),
                );
                img_table.insert(
                    "ratio_img".to_string(),
                    toml::Value::Integer(self.image.ratio as i64),
                );
            }
        } else if !self.image.save_format
            && self.module_actif == ModuleType::Image
            && let Some(img_table) = parsed.get_mut("image").and_then(|v| v.as_table_mut())
        {
            img_table.remove("format");
        }
        if self.module_actif == ModuleType::Image {
            let image = parsed
                .entry("image")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(img_table) = image.as_table_mut() {
                img_table.insert(
                    "ratio_img".to_string(),
                    toml::Value::Integer(self.image.ratio as i64),
                );
            }
        }
        if self.archive.save_format
            && !self.format_choisi.is_empty()
            && self.module_actif == ModuleType::Archive
        {
            let archive = parsed
                .entry("archive")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(arc_table) = archive.as_table_mut() {
                arc_table.insert(
                    "format".to_string(),
                    toml::Value::String(self.format_choisi.clone()),
                );
            }
        } else if !self.archive.save_format
            && self.module_actif == ModuleType::Archive
            && let Some(arc_table) = parsed.get_mut("archive").and_then(|v| v.as_table_mut())
        {
            arc_table.remove("format");
        }
        if self.module_actif == ModuleType::Archive {
            let archive = parsed
                .entry("archive")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(arc_table) = archive.as_table_mut() {
                arc_table.insert(
                    "niveau".to_string(),
                    toml::Value::Integer(self.archive.niveau as i64),
                );
                arc_table.insert(
                    "keep_quality".to_string(),
                    toml::Value::Boolean(self.archive.keep_quality),
                );
                arc_table.insert(
                    "backup_source".to_string(),
                    toml::Value::String(self.archive.backup_source.clone()),
                );
                arc_table.insert(
                    "backup_dest".to_string(),
                    toml::Value::String(self.archive.backup_dest.clone()),
                );
                arc_table.insert(
                    "backup_exclusions".to_string(),
                    toml::Value::String(self.archive.backup_exclusions.clone()),
                );
                arc_table.insert(
                    "multi_source".to_string(),
                    toml::Value::String(self.archive.multi_source.clone()),
                );
            }
        }
        #[cfg(feature = "full")]
        {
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
        // ── Persist the last multi-replace profile ───────────────
        {
            let rename_table = parsed
                .entry("rename")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(rt) = rename_table.as_table_mut() {
                if let Some(ref p) = self.rename.last_list_path {
                    rt.insert(
                        "last_list_path".to_string(),
                        toml::Value::String(p.to_string_lossy().to_string()),
                    );
                } else {
                    rt.remove("last_list_path");
                }
            }
        }
        let toml_str = toml::to_string(&parsed).unwrap_or_default();
        // Save in the effective config_dir
        let _ = std::fs::write(self.config_dir().join("settings.toml"), &toml_str);
        // Also save in the exe bootstrap so custom_config_dir survives a restart
        if self.custom_config_dir.is_some() {
            let bootstrap_dir = Self::exe_config_dir();
            let mut bootstrap_parsed = std::fs::read_to_string(bootstrap_dir.join("settings.toml"))
                .ok()
                .and_then(|c| c.parse::<toml::Table>().ok())
                .unwrap_or_default();
            let app = bootstrap_parsed
                .entry("app")
                .or_insert(toml::Value::Table(toml::Table::new()));
            if let Some(t) = app.as_table_mut() {
                if let Some(ref p) = self.custom_config_dir {
                    t.insert(
                        "config_dir".to_string(),
                        toml::Value::String(p.to_string_lossy().into_owned()),
                    );
                } else {
                    t.remove("config_dir");
                }
            }
            let _ = std::fs::write(
                bootstrap_dir.join("settings.toml"),
                toml::to_string(&bootstrap_parsed).unwrap_or_default(),
            );
        }
    }
}
