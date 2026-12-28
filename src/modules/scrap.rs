#[cfg(feature = "full")]
use crate::modules::rename::{RenameResult, apply_renames, undo_renames};
#[cfg(feature = "full")]
use jiff::ZonedDateTime;
use regex::Regex;
#[cfg(feature = "full")]
use reqwest::blocking::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};
#[cfg(feature = "full")]
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
#[cfg(feature = "full")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::LazyLock;
#[cfg(feature = "full")]
use std::thread::JoinHandle;

static RE_SERIES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(.+?)[\s.\-_]+(?:S(\d{1,2})E\d{1,2}|(\d{1,2})x\d{1,2})")
        .expect("valid series regex")
});

#[cfg(feature = "full")]
static RE_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\s.\-_\(](19|20)\d{2}[\s.\-_\)]*$").expect("valid year regex"));

static RE_TMDB_URL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"themoviedb\.org/(?:tv|movie)/(\d+)").expect("valid TMDB URL regex")
});

pub fn parse_tmdb_id(input: &str) -> Option<i64> {
    let trimmed = input.trim();
    trimmed.parse::<i64>().ok().or_else(|| {
        RE_TMDB_URL
            .captures(trimmed)
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse().ok())
    })
}

#[cfg(feature = "full")]
fn request_error(e: reqwest::Error) -> String {
    e.without_url().to_string()
}

#[cfg(feature = "full")]
/// TMDB language tag for an application language.
fn tmdb_language(lang_id: &str) -> &str {
    match lang_id {
        "en" | "pcm" => "en-US",
        "fr" => "fr-FR",
        "zh" => "zh-CN",
        other => other,
    }
}

#[cfg(feature = "full")]
/// Sends the request and reads the JSON answer. An HTTP error becomes a message,
/// so that a wrong API key is not reported as "no result".
fn get_json(request: RequestBuilder) -> Result<Value, String> {
    let response = request.send().map_err(request_error)?;
    let status = response.status();
    if !status.is_success() {
        let detail = response
            .json::<Value>()
            .ok()
            .and_then(|body| body["status_message"].as_str().map(str::to_string));
        return Err(match detail {
            Some(detail) => format!("HTTP {}: {detail}", status.as_u16()),
            None => format!("HTTP {status}"),
        });
    }
    response.json::<Value>().map_err(request_error)
}

#[cfg(feature = "full")]
/// Downloads a file. An error page is never taken for the file.
fn get_bytes(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    client
        .get(url)
        .send()
        .and_then(|response| response.error_for_status())
        .and_then(|response| response.bytes())
        .map(|bytes| bytes.to_vec())
        .map_err(request_error)
}

#[cfg(feature = "full")]
fn save_image(client: &Client, url: &str, out_path: &Path) {
    let saved = get_bytes(client, url)
        .and_then(|bytes| fs::write(out_path, bytes).map_err(|e| e.to_string()));
    if let Err(e) = saved {
        crate::log_warn(&format!("scrap: image not saved | {out_path:?}: {e}"));
    }
}

// XML escaping helper
#[cfg(feature = "full")]
fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(feature = "full")]
pub(crate) const VIDEO_EXTENSIONS: [&str; 8] =
    ["mkv", "mp4", "avi", "m4v", "mov", "ts", "webm", "wmv"];

#[cfg(feature = "full")]
const SUBTITLE_EXTENSIONS: [&str; 6] = ["srt", "ass", "ssa", "sub", "idx", "vtt"];

#[cfg(feature = "full")]
/// File name without extension for a movie: `Title` or `Title (2021)`.
pub fn movie_stem(data: &ScrapeResult, with_year: bool) -> Option<String> {
    let title: String = data
        .title
        .replace(": ", " - ")
        .chars()
        .filter_map(|c| match c {
            ':' | '/' | '\\' | '|' => Some('-'),
            '"' => Some('\''),
            '<' | '>' | '?' | '*' => None,
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect();
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = title.trim_matches(['.', ' ']);
    if title.is_empty() {
        return None;
    }
    let year = data.release_date.split('-').next().unwrap_or("");
    Some(if with_year && !year.is_empty() {
        format!("{title} ({year})")
    } else {
        title.to_string()
    })
}

#[cfg(feature = "full")]
fn sidecars(video: &Path, old: &str, new: &str) -> Vec<(PathBuf, String)> {
    let parent = video.parent().unwrap_or(Path::new(""));
    let listed = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let files = |dir: &Path| -> Vec<PathBuf> {
        fs::read_dir(dir)
            .map(|entries| entries.flatten().map(|e| e.path()).collect())
            .unwrap_or_default()
    };
    let neighbours = files(listed);
    // Files of another video whose name starts like this one stay with it.
    let longer: Vec<String> = neighbours
        .iter()
        .filter(|p| {
            p.extension()
                .is_some_and(|e| VIDEO_EXTENSIONS.iter().any(|v| e.eq_ignore_ascii_case(v)))
        })
        .filter_map(|p| p.file_stem()?.to_str().map(String::from))
        .filter(|stem| stem.len() > old.len() && stem.starts_with(old))
        .collect();
    let belongs = |name: &str, suffix: &str| {
        !longer.iter().any(|stem| name.starts_with(stem.as_str()))
            && suffix.rsplit('.').next().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("nfo")
                    || SUBTITLE_EXTENSIONS
                        .iter()
                        .any(|s| ext.eq_ignore_ascii_case(s))
            })
    };
    let beside = neighbours.iter().filter_map(|path| {
        let name = path.file_name()?.to_str()?;
        let suffix = name.strip_prefix(old)?;
        (suffix.starts_with('.') && belongs(name, suffix))
            .then(|| (parent.join(name), format!("{new}{suffix}")))
    });
    let extras_dir = parent.join("Extras");
    let extras = files(&extras_dir).into_iter().filter_map(|path| {
        let name = path.file_name()?.to_str()?;
        let suffix = name.strip_prefix(old)?;
        (suffix.eq_ignore_ascii_case(".nfo")
            || ["_poster.", "_fanart.", "_clearlogo."]
                .iter()
                .any(|kind| suffix.starts_with(kind)))
        .then(|| (extras_dir.join(name), format!("{new}{suffix}")))
    });
    beside.chain(extras).collect()
}

#[cfg(feature = "full")]
/// Renames a movie, then its subtitles, NFO and images. The video comes first in the
/// result; nothing else is touched when it cannot be renamed.
pub fn rename_movie(video: &Path, data: &ScrapeResult, with_year: bool) -> Vec<RenameResult> {
    let (Some(new), Some(old)) = (
        movie_stem(data, with_year),
        video.file_stem().and_then(|s| s.to_str()),
    ) else {
        return Vec::new();
    };
    if new == old || !video.is_file() {
        return Vec::new();
    }
    let name = match video.extension().and_then(|e| e.to_str()) {
        Some(extension) => format!("{new}.{extension}"),
        None => new.clone(),
    };
    let others = sidecars(video, old, &new);
    let mut results = apply_renames(&[(video.to_path_buf(), name)]);
    if results.iter().all(|r| r.success) {
        results.extend(apply_renames(&others));
        retarget_nfo(&results);
    }
    results
}

#[cfg(feature = "full")]
pub fn undo_movie_renames(results: &[RenameResult]) -> Vec<RenameResult> {
    let undone = undo_renames(results);
    retarget_nfo(&undone);
    undone
}

#[cfg(feature = "full")]
/// Keeps the clearlogo named in a renamed NFO pointing at the renamed image.
fn retarget_nfo(results: &[RenameResult]) {
    for renamed in results.iter().filter(|r| r.success) {
        let target = renamed.original.with_file_name(&renamed.new_name);
        if target.extension().is_none_or(|e| e != "nfo") {
            continue;
        }
        let (Some(old), Some(new)) = (
            renamed.original.file_stem().and_then(|s| s.to_str()),
            target.file_stem().and_then(|s| s.to_str()),
        ) else {
            continue;
        };
        let written = fs::read_to_string(&target).and_then(|xml| {
            let from = format!(">{}_clearlogo.png<", escape_xml(old));
            let to = format!(">{}_clearlogo.png<", escape_xml(new));
            fs::write(&target, xml.replace(&from, &to))
        });
        if let Err(e) = written {
            crate::log_warn(&format!("scrap: NFO not updated | {target:?}: {e}"));
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ScrapeResult {
    pub id: i64,
    pub title: String,
    pub original_title: String,
    pub overview: String,
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    pub release_date: String,
    pub vote_average: f64,
    pub vote_count: u64,
    pub genres: Vec<String>,
    pub studios: Vec<String>,
    pub actors: Vec<Actor>,
    pub director: Option<String>,
    pub director_tmdbid: Option<i64>,
    pub writers: Vec<Writer>,
    pub producers: Vec<Producer>,
    pub runtime: u32,
    pub tagline: String,
    pub imdb_id: Option<String>,
    pub wikidata_id: Option<String>,
    pub tvdb_id: Option<i64>,
    pub country: String,
    pub certification: Option<String>,
    pub tags: Vec<String>,
    pub trailer_key: Option<String>,
    pub languages: Vec<String>,
    pub is_series: bool,
    pub seasons: Vec<Season>,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Season {
    pub number: u32,
    pub name: String,
    pub overview: String,
    pub poster_path: Option<String>,
    pub air_date: String,
    pub episode_count: u32,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Actor {
    pub name: String,
    pub role: String,
    pub thumb: Option<String>,
    pub profile: String,
    pub id: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Writer {
    pub name: String,
    pub tmdbid: i64,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Producer {
    pub name: String,
    pub role: String,
    pub thumb: Option<String>,
    pub profile: String,
    pub tmdbid: i64,
}

#[cfg(feature = "full")]
pub fn download_image_bytes(poster_path: &str) -> Option<Vec<u8>> {
    let url = format!("https://image.tmdb.org/t/p/w92{}", poster_path);
    get_bytes(&Client::new(), &url)
        .inspect_err(|e| crate::log_warn(&format!("scrap: no poster preview | {e}")))
        .ok()
}

/// Parses a file name and returns (cleaned_title, season_number)
/// Supports S01E01, s01e01, 01x01, 1x01
/// Returns None if no series pattern is detected.
pub fn extract_series_info(filename: &str) -> Option<(String, u32)> {
    if let Some(caps) = RE_SERIES.captures(filename) {
        let raw_title = caps.get(1)?.as_str();
        let season_num: u32 = if let Some(s) = caps.get(2) {
            s.as_str().parse().unwrap_or(1)
        } else if let Some(s) = caps.get(3) {
            s.as_str().parse().unwrap_or(1)
        } else {
            1
        };
        // Clean the title: replace . _ - with spaces, trim
        let title = raw_title
            .replace(['.', '_', '-'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        Some((title, season_num))
    } else {
        None
    }
}

/// Collects the unique season numbers found in a list of files.
/// If `paths` contains a folder, scans it recursively.
pub fn collect_season_numbers(paths: &[PathBuf]) -> BTreeSet<u32> {
    let mut seasons = BTreeSet::new();
    for path in paths {
        if path.is_dir() {
            if let Ok(entries) = fs::read_dir(path) {
                let subpaths: Vec<PathBuf> =
                    entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
                seasons.extend(collect_season_numbers(&subpaths));
            }
        } else {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            if let Some((_, n)) = extract_series_info(&stem) {
                seasons.insert(n);
            }
        }
    }
    seasons
}

/// Recursively scans a folder and returns all files.
fn walk_dir(dir: &PathBuf) -> Vec<PathBuf> {
    let mut result = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() {
                result.extend(walk_dir(&path));
            } else {
                result.push(path);
            }
        }
    }
    result
}

/// Detects whether a list of files/folders is a series.
/// Returns (cleaned_title, seasons_present) or None if no series pattern.
pub fn detect_series(paths: &[PathBuf]) -> Option<(String, BTreeSet<u32>)> {
    // Flatten: folders → all their files recursively
    let mut all_files: Vec<PathBuf> = Vec::new();
    for path in paths {
        if path.is_dir() {
            all_files.extend(walk_dir(path));
        } else {
            all_files.push(path.clone());
        }
    }

    // Find the first matching file and collect all seasons
    let mut title_found: Option<String> = None;
    let mut seasons = BTreeSet::new();
    for file in &all_files {
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        if let Some((title, season_num)) = extract_series_info(&stem) {
            if title_found.is_none() {
                title_found = Some(title);
            }
            seasons.insert(season_num);
        }
    }

    if let Some(title) = title_found
        && !seasons.is_empty()
    {
        return Some((title, seasons));
    }
    None
}

#[cfg(feature = "full")]
pub fn save_metadata(
    input_path: PathBuf,
    data: ScrapeResult,
    fanart_key: &str,
    fetch_fanart: bool,
    fetch_clearlogo: bool,
) -> Vec<JoinHandle<()>> {
    let mut downloads = Vec::new();
    let _ = dotenvy::dotenv();
    let now = ZonedDateTime::now()
        .strftime("%Y-%m-%d %H:%M:%S")
        .to_string();
    let year = data
        .release_date
        .split('-')
        .next()
        .unwrap_or("")
        .to_string();
    let tag = if data.is_series { "tvshow" } else { "movie" };
    let filename = input_path.file_name().unwrap_or_default().to_string_lossy();
    let base_name = input_path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let parent_dir = input_path.parent().unwrap_or(&input_path);

    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    xml.push_str(&format!("<!--created on {} by oxytools for KODI-->\n", now));
    xml.push_str(&format!("<{}>\n", tag));
    xml.push_str(&format!("  <title>{}</title>\n", escape_xml(&data.title)));
    xml.push_str(&format!(
        "  <originaltitle>{}</originaltitle>\n",
        escape_xml(&data.original_title)
    ));
    xml.push_str("  <sorttitle/>\n");
    xml.push_str("  <epbookmark/>\n");
    xml.push_str(&format!("  <year>{}</year>\n", year));

    // Ratings, rounded to 1 decimal
    let tmdb_rating = (data.vote_average * 10.0).round() / 10.0;
    xml.push_str("  <ratings>\n    <rating default=\"false\" max=\"10\" name=\"themoviedb\">\n");
    xml.push_str(&format!("      <value>{:.1}</value>\n", tmdb_rating));
    xml.push_str(&format!("      <votes>{}</votes>\n", data.vote_count));
    xml.push_str("    </rating>\n  </ratings>\n");

    xml.push_str("  <userrating>0</userrating>\n  <top250>0</top250>\n");
    xml.push_str("  <set/>\n");
    xml.push_str(&format!("  <plot>{}</plot>\n", escape_xml(&data.overview)));
    xml.push_str(&format!(
        "  <outline>{}</outline>\n",
        escape_xml(&data.overview)
    ));
    xml.push_str(&format!(
        "  <tagline>{}</tagline>\n",
        escape_xml(&data.tagline)
    ));
    xml.push_str(&format!("  <runtime>{}</runtime>\n", data.runtime));

    // Poster
    if let Some(poster) = &data.poster_path {
        xml.push_str(&format!(
            "  <thumb aspect=\"poster\">https://image.tmdb.org/t/p/original{}</thumb>\n",
            poster
        ));
    }

    // Local clearlogo (downloaded from fanart.tv)
    xml.push_str(&format!(
        "  <thumb aspect=\"clearlogo\">{}_clearlogo.png</thumb>\n",
        escape_xml(&base_name)
    ));

    // Fanart
    if let Some(backdrop) = &data.backdrop_path {
        xml.push_str("  <fanart>\n");
        xml.push_str(&format!(
            "    <thumb>https://image.tmdb.org/t/p/original{}</thumb>\n",
            backdrop
        ));
        xml.push_str("  </fanart>\n");
    }

    // Certification
    if let Some(cert) = &data.certification
        && cert != "N/A"
    {
        xml.push_str(&format!("  <mpaa>{}</mpaa>\n", escape_xml(cert)));
        xml.push_str(&format!(
            "  <certification>{}</certification>\n",
            escape_xml(cert)
        ));
    }

    // IDs
    if let Some(imdb) = &data.imdb_id {
        xml.push_str(&format!("  <id>{}</id>\n", escape_xml(imdb)));
    }
    xml.push_str(&format!("  <tmdbid>{}</tmdbid>\n", data.id));

    // UniqueIDs
    xml.push_str(&format!(
        "  <uniqueid default=\"false\" type=\"tmdb\">{}</uniqueid>\n",
        data.id
    ));
    if let Some(imdb) = &data.imdb_id {
        xml.push_str(&format!(
            "  <uniqueid default=\"true\" type=\"imdb\">{}</uniqueid>\n",
            escape_xml(imdb)
        ));
    }
    if let Some(tvdb) = data.tvdb_id {
        xml.push_str(&format!(
            "  <uniqueid default=\"false\" type=\"tvdb\">{}</uniqueid>\n",
            tvdb
        ));
    }
    if let Some(wiki) = &data.wikidata_id {
        xml.push_str(&format!(
            "  <uniqueid default=\"false\" type=\"wikidata\">{}</uniqueid>\n",
            escape_xml(wiki)
        ));
    }

    // Country
    if !data.country.is_empty() {
        xml.push_str(&format!(
            "  <country>{}</country>\n",
            escape_xml(&data.country)
        ));
    }
    xml.push_str("  <status/>\n  <code/>\n");
    xml.push_str(&format!("  <premiered>{}</premiered>\n", data.release_date));
    xml.push_str("  <watched>false</watched>\n  <playcount>0</playcount>\n");

    // Genres
    for genre in &data.genres {
        xml.push_str(&format!("  <genre>{}</genre>\n", escape_xml(genre)));
    }
    // Studios
    for studio in &data.studios {
        xml.push_str(&format!("  <studio>{}</studio>\n", escape_xml(studio)));
    }
    // Writers (credits)
    for w in &data.writers {
        xml.push_str(&format!(
            "  <credits tmdbid=\"{}\">{}</credits>\n",
            w.tmdbid,
            escape_xml(&w.name)
        ));
    }
    // Director
    if let Some(d) = &data.director {
        if let Some(did) = data.director_tmdbid {
            xml.push_str(&format!(
                "  <director tmdbid=\"{}\">{}</director>\n",
                did,
                escape_xml(d)
            ));
        } else {
            xml.push_str(&format!("  <director>{}</director>\n", escape_xml(d)));
        }
    }
    // Tags (keywords)
    for t in &data.tags {
        xml.push_str(&format!("  <tag>{}</tag>\n", escape_xml(t)));
    }
    // Actors, all of them, not limited to 15
    for actor in &data.actors {
        xml.push_str("  <actor>\n");
        xml.push_str(&format!("    <name>{}</name>\n", escape_xml(&actor.name)));
        xml.push_str(&format!("    <role>{}</role>\n", escape_xml(&actor.role)));
        if let Some(t) = &actor.thumb {
            xml.push_str(&format!("    <thumb>{}</thumb>\n", t));
        }
        xml.push_str(&format!(
            "    <profile>{}</profile>\n",
            escape_xml(&actor.profile)
        ));
        xml.push_str(&format!("    <tmdbid>{}</tmdbid>\n", actor.id));
        xml.push_str("  </actor>\n");
    }
    // Producers
    for p in &data.producers {
        xml.push_str(&format!("  <producer tmdbid=\"{}\">\n", p.tmdbid));
        xml.push_str(&format!("    <name>{}</name>\n", escape_xml(&p.name)));
        xml.push_str(&format!("    <role>{}</role>\n", escape_xml(&p.role)));
        if let Some(t) = &p.thumb {
            xml.push_str(&format!("    <thumb>{}</thumb>\n", t));
        }
        xml.push_str(&format!(
            "    <profile>{}</profile>\n",
            escape_xml(&p.profile)
        ));
        xml.push_str("  </producer>\n");
    }
    // Trailer
    if let Some(key) = &data.trailer_key {
        xml.push_str(&format!(
            "  <trailer>plugin://plugin.video.youtube/play/?video_id={}</trailer>\n",
            key
        ));
    }
    // Languages
    if !data.languages.is_empty() {
        xml.push_str(&format!(
            "  <languages>{}</languages>\n",
            escape_xml(&data.languages.join(", "))
        ));
    }
    // Date added
    xml.push_str(&format!("  <dateadded>{}</dateadded>\n", now));
    // Fileinfo (empty for now, could be filled by ffprobe)
    xml.push_str("  <fileinfo>\n    <streamdetails>\n    </streamdetails>\n  </fileinfo>\n");
    xml.push_str(&format!(
        "  <original_filename>{}</original_filename>\n",
        escape_xml(&filename)
    ));
    xml.push_str(&format!("</{}>\n", tag));

    // Everything in Extras/
    let client = Client::new();
    let posters_dir = parent_dir.join("Extras");
    let _ = fs::create_dir_all(&posters_dir);

    let _ = fs::write(posters_dir.join(format!("{}.nfo", base_name)), xml);

    if let Some(ref path) = data.poster_path {
        let poster_url = format!("https://image.tmdb.org/t/p/original{}", path);
        let out_path = posters_dir.join(format!("{}_poster.jpg", base_name));
        let client_clone = client.clone();
        downloads.push(std::thread::spawn(move || {
            save_image(&client_clone, &poster_url, &out_path);
        }));
    }

    if fetch_fanart && let Some(ref path) = data.backdrop_path {
        let fanart_url = format!("https://image.tmdb.org/t/p/original{}", path);
        let out_path = posters_dir.join(format!("{}_fanart.jpg", base_name));
        let client_clone = client.clone();
        downloads.push(std::thread::spawn(move || {
            save_image(&client_clone, &fanart_url, &out_path);
        }));
    }

    if !fetch_clearlogo {
        return downloads;
    }
    let fanart_api_key = if fanart_key.is_empty() {
        match std::env::var("FANART_API_KEY") {
            Ok(k) => k,
            Err(_) => return downloads,
        }
    } else {
        fanart_key.to_string()
    };

    let tmdb_id = data.id;
    let tvdb_id = data.tvdb_id;
    let is_series = data.is_series;
    let logo_url = if is_series {
        if let Some(tvdb) = tvdb_id {
            format!(
                "https://webservice.fanart.tv/v3/tv/{}?api_key={}",
                tvdb, fanart_api_key
            )
        } else {
            format!(
                "https://webservice.fanart.tv/v3/tv/{}?api_key={}",
                tmdb_id, fanart_api_key
            )
        }
    } else {
        format!(
            "https://webservice.fanart.tv/v3/movies/{}?api_key={}",
            tmdb_id, fanart_api_key
        )
    };

    let out_logo_path = posters_dir.join(format!("{}_clearlogo.png", base_name));
    downloads.push(std::thread::spawn(move || {
        if let Ok(json) = get_json(client.get(&logo_url))
            .inspect_err(|e| crate::log_warn(&format!("scrap: no logo | {e}")))
        {
            let logo_path = if is_series {
                json["hdtvlogo"]
                    .as_array()
                    .or_else(|| json["clearlogo"].as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v["url"].as_str())
            } else {
                json["hdmovielogo"]
                    .as_array()
                    .or_else(|| json["hdclearlogo"].as_array())
                    .or_else(|| json["movielogo"].as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v["url"].as_str())
            };

            if let Some(url) = logo_path {
                save_image(&Client::new(), url, &out_logo_path);
            }
        }
    }));
    downloads
}

#[cfg(feature = "full")]
/// Saves tvshow.nfo + one seasonXX.nfo per detected season + images.
/// `series_dir`      : series root folder
/// `detected_seasons`: season numbers detected in the dropped files
pub fn save_series_metadata(
    series_dir: PathBuf,
    series_name: &str,
    data: ScrapeResult,
    detected_seasons: &BTreeSet<u32>,
    fanart_key: &str,
    fetch_fanart: bool,
    fetch_clearlogo: bool,
) -> Vec<JoinHandle<()>> {
    let mut downloads = Vec::new();
    let now = ZonedDateTime::now()
        .strftime("%Y-%m-%d %H:%M:%S")
        .to_string();
    let year = data
        .release_date
        .split('-')
        .next()
        .unwrap_or("")
        .to_string();
    let base_name = series_name.to_string();
    let tmdb_rating = (data.vote_average * 10.0).round() / 10.0;

    // ── Macro-like: builds the common header+ids+body block into a String ─────
    macro_rules! push_common {
        ($xml:ident) => {
            $xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
            $xml.push_str(&format!("<!--created on {} by oxytools for KODI-->\n", now));
            $xml.push_str("<tvshow>\n");
            $xml.push_str(&format!("  <title>{}</title>\n", escape_xml(&data.title)));
            $xml.push_str(&format!(
                "  <originaltitle>{}</originaltitle>\n",
                escape_xml(&data.original_title)
            ));
            $xml.push_str("  <sorttitle/>\n");
            $xml.push_str(&format!("  <year>{}</year>\n", year));
            $xml.push_str(
                "  <ratings>\n    <rating default=\"false\" max=\"10\" name=\"themoviedb\">\n",
            );
            $xml.push_str(&format!("      <value>{:.1}</value>\n", tmdb_rating));
            $xml.push_str(&format!("      <votes>{}</votes>\n", data.vote_count));
            $xml.push_str("    </rating>\n  </ratings>\n");
            $xml.push_str("  <userrating>0</userrating>\n  <top250>0</top250>\n  <set/>\n");
            $xml.push_str(&format!("  <plot>{}</plot>\n", escape_xml(&data.overview)));
            $xml.push_str(&format!(
                "  <outline>{}</outline>\n",
                escape_xml(&data.overview)
            ));
            $xml.push_str(&format!(
                "  <tagline>{}</tagline>\n",
                escape_xml(&data.tagline)
            ));
            $xml.push_str(&format!("  <runtime>{}</runtime>\n", data.runtime));
        };
    }

    macro_rules! push_ids {
        ($xml:ident) => {
            if let Some(ref imdb) = data.imdb_id {
                $xml.push_str(&format!("  <id>{}</id>\n", escape_xml(imdb)));
            }
            $xml.push_str(&format!("  <tmdbid>{}</tmdbid>\n", data.id));
            $xml.push_str(&format!(
                "  <uniqueid default=\"false\" type=\"tmdb\">{}</uniqueid>\n",
                data.id
            ));
            if let Some(ref imdb) = data.imdb_id {
                $xml.push_str(&format!(
                    "  <uniqueid default=\"true\" type=\"imdb\">{}</uniqueid>\n",
                    escape_xml(imdb)
                ));
            }
            if let Some(tvdb) = data.tvdb_id {
                $xml.push_str(&format!(
                    "  <uniqueid default=\"false\" type=\"tvdb\">{}</uniqueid>\n",
                    tvdb
                ));
            }
            if let Some(ref wiki) = data.wikidata_id {
                $xml.push_str(&format!(
                    "  <uniqueid default=\"false\" type=\"wikidata\">{}</uniqueid>\n",
                    escape_xml(wiki)
                ));
            }
        };
    }

    macro_rules! push_body {
        ($xml:ident) => {
            if let Some(ref cert) = data.certification {
                if cert != "N/A" {
                    $xml.push_str(&format!("  <mpaa>{}</mpaa>\n", escape_xml(cert)));
                    $xml.push_str(&format!(
                        "  <certification>{}</certification>\n",
                        escape_xml(cert)
                    ));
                }
            }
            if !data.country.is_empty() {
                $xml.push_str(&format!(
                    "  <country>{}</country>\n",
                    escape_xml(&data.country)
                ));
            }
            $xml.push_str("  <status/>\n  <code/>\n");
            $xml.push_str(&format!("  <premiered>{}</premiered>\n", data.release_date));
            $xml.push_str("  <watched>false</watched>\n  <playcount>0</playcount>\n");
            for genre in &data.genres {
                $xml.push_str(&format!("  <genre>{}</genre>\n", escape_xml(genre)));
            }
            for studio in &data.studios {
                $xml.push_str(&format!("  <studio>{}</studio>\n", escape_xml(studio)));
            }
            for w in &data.writers {
                $xml.push_str(&format!(
                    "  <credits tmdbid=\"{}\">{}</credits>\n",
                    w.tmdbid,
                    escape_xml(&w.name)
                ));
            }
            if let Some(ref d) = data.director {
                if let Some(did) = data.director_tmdbid {
                    $xml.push_str(&format!(
                        "  <director tmdbid=\"{}\">{}</director>\n",
                        did,
                        escape_xml(d)
                    ));
                } else {
                    $xml.push_str(&format!("  <director>{}</director>\n", escape_xml(d)));
                }
            }
            for t in &data.tags {
                $xml.push_str(&format!("  <tag>{}</tag>\n", escape_xml(t)));
            }
            for actor in &data.actors {
                $xml.push_str("  <actor>\n");
                $xml.push_str(&format!("    <name>{}</name>\n", escape_xml(&actor.name)));
                $xml.push_str(&format!("    <role>{}</role>\n", escape_xml(&actor.role)));
                if let Some(ref t) = actor.thumb {
                    $xml.push_str(&format!("    <thumb>{}</thumb>\n", t));
                }
                $xml.push_str(&format!(
                    "    <profile>{}</profile>\n",
                    escape_xml(&actor.profile)
                ));
                $xml.push_str(&format!("    <tmdbid>{}</tmdbid>\n", actor.id));
                $xml.push_str("  </actor>\n");
            }
            for p in &data.producers {
                $xml.push_str(&format!("  <producer tmdbid=\"{}\">\n", p.tmdbid));
                $xml.push_str(&format!("    <name>{}</name>\n", escape_xml(&p.name)));
                $xml.push_str(&format!("    <role>{}</role>\n", escape_xml(&p.role)));
                if let Some(ref t) = p.thumb {
                    $xml.push_str(&format!("    <thumb>{}</thumb>\n", t));
                }
                $xml.push_str(&format!(
                    "    <profile>{}</profile>\n",
                    escape_xml(&p.profile)
                ));
                $xml.push_str("  </producer>\n");
            }
            if let Some(ref key) = data.trailer_key {
                $xml.push_str(&format!(
                    "  <trailer>plugin://plugin.video.youtube/play/?video_id={}</trailer>\n",
                    key
                ));
            }
            if !data.languages.is_empty() {
                $xml.push_str(&format!(
                    "  <languages>{}</languages>\n",
                    escape_xml(&data.languages.join(", "))
                ));
            }
            $xml.push_str(&format!("  <dateadded>{}</dateadded>\n", now));
            $xml.push_str(
                "  <fileinfo>\n    <streamdetails>\n    </streamdetails>\n  </fileinfo>\n",
            );
            $xml.push_str("</tvshow>\n");
        };
    }

    // ── Extras/ folder, created first for NFO and images ────────────────────
    let extras_dir = series_dir.join("Extras");
    let _ = fs::create_dir_all(&extras_dir);

    // ── tvshow.nfo ───────────────────────────────────────────────────────────
    let mut xml = String::new();
    push_common!(xml);
    if let Some(ref poster) = data.poster_path {
        xml.push_str(&format!(
            "  <thumb aspect=\"poster\">https://image.tmdb.org/t/p/original{}</thumb>\n",
            poster
        ));
    }
    for season in data
        .seasons
        .iter()
        .filter(|s| s.number > 0 && detected_seasons.contains(&s.number))
    {
        if let Some(ref p) = season.poster_path {
            xml.push_str(&format!(
                "  <thumb aspect=\"poster\" type=\"season\" season=\"{}\">https://image.tmdb.org/t/p/original{}</thumb>\n",
                season.number, p
            ));
        }
    }
    xml.push_str(&format!(
        "  <thumb aspect=\"clearlogo\">{}_clearlogo.png</thumb>\n",
        base_name
    ));
    if let Some(ref backdrop) = data.backdrop_path {
        xml.push_str("  <fanart>\n");
        xml.push_str(&format!(
            "    <thumb>https://image.tmdb.org/t/p/original{}</thumb>\n",
            backdrop
        ));
        xml.push_str("  </fanart>\n");
    }
    push_ids!(xml);
    push_body!(xml);
    let _ = fs::write(extras_dir.join(format!("{}.nfo", base_name)), &xml);

    // ── seasonXX.nfo, one per detected season ────────────────────────────────
    for &season_num in detected_seasons {
        let season_data = data.seasons.iter().find(|s| s.number == season_num);
        let mut sxml = String::new();
        push_common!(sxml);
        if let Some(s) = season_data {
            if let Some(ref p) = s.poster_path {
                sxml.push_str(&format!(
                    "  <thumb aspect=\"poster\" type=\"season\" season=\"{}\">https://image.tmdb.org/t/p/original{}</thumb>\n",
                    season_num, p
                ));
            }
            if !s.overview.is_empty() {
                sxml.push_str(&format!(
                    "  <seasondesc>{}</seasondesc>\n",
                    escape_xml(&s.overview)
                ));
            }
            sxml.push_str(&format!("  <season>{}</season>\n", season_num));
            if !s.air_date.is_empty() {
                sxml.push_str(&format!("  <premiered>{}</premiered>\n", s.air_date));
            }
            sxml.push_str(&format!(
                "  <episodecount>{}</episodecount>\n",
                s.episode_count
            ));
        } else {
            sxml.push_str(&format!("  <season>{}</season>\n", season_num));
        }
        push_ids!(sxml);
        push_body!(sxml);
        let _ = fs::write(
            extras_dir.join(format!("{}_season{:02}.nfo", base_name, season_num)),
            &sxml,
        );
    }

    // ── Images in parallel → Extras/ folder ────────────────────────────────
    let client = Client::new();
    // extras_dir already created above

    if let Some(ref path) = data.poster_path {
        let url = format!("https://image.tmdb.org/t/p/original{}", path);
        let out = extras_dir.join(format!("{}_poster.jpg", base_name));
        let c = client.clone();
        downloads.push(std::thread::spawn(move || {
            if let Ok(res) = c.get(url).send()
                && let Ok(bytes) = res.bytes()
            {
                let _ = fs::write(out, bytes);
            }
        }));
    }
    if fetch_fanart && let Some(ref path) = data.backdrop_path {
        let url = format!("https://image.tmdb.org/t/p/original{}", path);
        let out = extras_dir.join(format!("{}_fanart.jpg", base_name));
        let c = client.clone();
        downloads.push(std::thread::spawn(move || {
            if let Ok(res) = c.get(url).send()
                && let Ok(bytes) = res.bytes()
            {
                let _ = fs::write(out, bytes);
            }
        }));
    }
    for season in data
        .seasons
        .iter()
        .filter(|s| s.number > 0 && detected_seasons.contains(&s.number))
    {
        if let Some(ref pp) = season.poster_path {
            let url = format!("https://image.tmdb.org/t/p/original{}", pp);
            let out = extras_dir.join(format!(
                "{}_season{:02}_poster.jpg",
                base_name, season.number
            ));
            let c = client.clone();
            downloads.push(std::thread::spawn(move || {
                if let Ok(res) = c.get(url).send()
                    && let Ok(bytes) = res.bytes()
                {
                    let _ = fs::write(out, bytes);
                }
            }));
        }
    }

    if !fetch_clearlogo {
        return downloads;
    }
    let fanart_api_key = if fanart_key.is_empty() {
        match std::env::var("FANART_API_KEY") {
            Ok(k) => k,
            Err(_) => return downloads,
        }
    } else {
        fanart_key.to_string()
    };
    let tmdb_id = data.id;
    let tvdb_id = data.tvdb_id;
    let logo_url = if let Some(tvdb) = tvdb_id {
        format!(
            "https://webservice.fanart.tv/v3/tv/{}?api_key={}",
            tvdb, fanart_api_key
        )
    } else {
        format!(
            "https://webservice.fanart.tv/v3/tv/{}?api_key={}",
            tmdb_id, fanart_api_key
        )
    };
    let out_logo = extras_dir.join(format!("{}_clearlogo.png", base_name));
    downloads.push(std::thread::spawn(move || {
        if let Ok(json) = get_json(client.get(&logo_url))
            .inspect_err(|e| crate::log_warn(&format!("scrap: no logo | {e}")))
        {
            let url = json["hdtvlogo"]
                .as_array()
                .or_else(|| json["clearlogo"].as_array())
                .and_then(|arr| arr.first())
                .and_then(|v| v["url"].as_str());
            if let Some(u) = url {
                save_image(&Client::new(), u, &out_logo);
            }
        }
    }));
    downloads
}

#[cfg(feature = "full")]
/// Parses a TMDB detail JSON object (movie or series) into a ScrapeResult.
fn parse_detail(d: &Value, id: i64, is_series: bool) -> Option<ScrapeResult> {
    let imdb_id = d["external_ids"]["imdb_id"].as_str().map(|s| s.to_string());
    let wikidata_id = d["external_ids"]["wikidata_id"]
        .as_str()
        .map(|s| s.to_string());
    let tvdb_id = d["external_ids"]["tvdb_id"].as_i64();

    let mut actors = Vec::new();
    if let Some(cast) = d["credits"]["cast"].as_array() {
        for a in cast.iter() {
            actors.push(Actor {
                name: a["name"].as_str().unwrap_or("").to_string(),
                role: a["character"].as_str().unwrap_or("").to_string(),
                thumb: a["profile_path"]
                    .as_str()
                    .map(|s| format!("https://image.tmdb.org/t/p/h632{}", s)),
                profile: format!(
                    "https://www.themoviedb.org/person/{}",
                    a["id"].as_i64().unwrap_or(0)
                ),
                id: a["id"].as_i64().unwrap_or(0),
            });
        }
    }

    let (director, director_tmdbid) = if !is_series {
        let dir = d["credits"]["crew"]
            .as_array()
            .and_then(|crew| crew.iter().find(|m| m["job"] == "Director"));
        (
            dir.and_then(|m| m["name"].as_str()).map(|s| s.to_string()),
            dir.and_then(|m| m["id"].as_i64()),
        )
    } else {
        let creator = d["created_by"].as_array().and_then(|c| c.first());
        (
            creator
                .and_then(|m| m["name"].as_str())
                .map(|s| s.to_string()),
            creator.and_then(|m| m["id"].as_i64()),
        )
    };

    let mut writers = Vec::new();
    if let Some(crew) = d["credits"]["crew"].as_array() {
        for c in crew {
            let job = c["job"].as_str().unwrap_or("");
            if job == "Screenplay" || job == "Writer" || job == "Story" {
                let w = Writer {
                    name: c["name"].as_str().unwrap_or("").to_string(),
                    tmdbid: c["id"].as_i64().unwrap_or(0),
                };
                if !writers
                    .iter()
                    .any(|existing: &Writer| existing.tmdbid == w.tmdbid)
                {
                    writers.push(w);
                }
            }
        }
    }

    let mut producers = Vec::new();
    if let Some(crew) = d["credits"]["crew"].as_array() {
        for c in crew {
            let job = c["job"].as_str().unwrap_or("");
            if job == "Producer"
                || job == "Executive Producer"
                || job == "Co-Producer"
                || job == "Associate Producer"
            {
                producers.push(Producer {
                    name: c["name"].as_str().unwrap_or("").to_string(),
                    role: job.to_string(),
                    thumb: c["profile_path"]
                        .as_str()
                        .map(|s| format!("https://image.tmdb.org/t/p/h632{}", s)),
                    profile: format!(
                        "https://www.themoviedb.org/person/{}",
                        c["id"].as_i64().unwrap_or(0)
                    ),
                    tmdbid: c["id"].as_i64().unwrap_or(0),
                });
            }
        }
    }

    let runtime = if is_series {
        d["episode_run_time"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|v| v.as_u64())
            .unwrap_or(45)
    } else {
        d["runtime"].as_u64().unwrap_or(0)
    };

    let country = d["production_countries"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|c| c["iso_3166_1"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();

    let certification = if is_series {
        d["content_ratings"]["results"]
            .as_array()
            .and_then(|arr| arr.iter().find(|c| c["iso_3166_1"].as_str() == Some("FR")))
            .and_then(|c| c["rating"].as_str())
            .map(|r| format!("FR:{}", r))
    } else {
        d["release_dates"]["results"]
            .as_array()
            .and_then(|arr| arr.iter().find(|c| c["iso_3166_1"].as_str() == Some("FR")))
            .and_then(|c| c["release_dates"].as_array())
            .and_then(|releases| {
                releases
                    .iter()
                    .find(|r| r["certification"].as_str().is_some_and(|s| !s.is_empty()))
            })
            .and_then(|r| r["certification"].as_str())
            .map(|r| format!("FR:{}", r))
    };

    let keywords_key = if is_series { "results" } else { "keywords" };
    let tags = d["keywords"][keywords_key]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|kw| kw["name"].as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let trailer_key = d["videos"]["results"]
        .as_array()
        .and_then(|arr| {
            arr.iter().find(|v| {
                v["site"].as_str() == Some("YouTube") && v["type"].as_str() == Some("Trailer")
            })
        })
        .and_then(|v| v["key"].as_str())
        .map(|s| s.to_string());

    let languages = d["spoken_languages"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|l| l["english_name"].as_str().map(|s| s.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let studios = if is_series {
        d["networks"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s["name"].as_str().map(|n| n.to_string()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    } else {
        d["production_companies"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| s["name"].as_str().map(|n| n.to_string()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    };

    let seasons = if is_series {
        d["seasons"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| {
                        let number = s["season_number"].as_u64()? as u32;
                        Some(Season {
                            number,
                            name: s["name"].as_str().unwrap_or("").to_string(),
                            overview: s["overview"].as_str().unwrap_or("").to_string(),
                            poster_path: s["poster_path"].as_str().map(|p| p.to_string()),
                            air_date: s["air_date"].as_str().unwrap_or("").to_string(),
                            episode_count: s["episode_count"].as_u64().unwrap_or(0) as u32,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        vec![]
    };

    Some(ScrapeResult {
        id,
        title: d[if is_series { "name" } else { "title" }]
            .as_str()
            .unwrap_or("Unknown")
            .to_string(),
        original_title: d[if is_series {
            "original_name"
        } else {
            "original_title"
        }]
        .as_str()
        .unwrap_or("")
        .to_string(),
        overview: d["overview"].as_str().unwrap_or("").to_string(),
        poster_path: d["poster_path"].as_str().map(|s| s.to_string()),
        backdrop_path: d["backdrop_path"].as_str().map(|s| s.to_string()),
        release_date: d[if is_series {
            "first_air_date"
        } else {
            "release_date"
        }]
        .as_str()
        .unwrap_or("")
        .to_string(),
        vote_average: d["vote_average"].as_f64().unwrap_or(0.0),
        vote_count: d["vote_count"].as_u64().unwrap_or(0),
        runtime: runtime as u32,
        tagline: d["tagline"].as_str().unwrap_or("").to_string(),
        genres: d["genres"]
            .as_array()
            .unwrap_or(&vec![])
            .iter()
            .map(|g| g["name"].as_str().unwrap_or("").to_string())
            .collect(),
        studios,
        actors,
        director,
        director_tmdbid,
        writers,
        producers,
        imdb_id,
        wikidata_id,
        tvdb_id,
        country,
        certification,
        tags,
        trailer_key,
        languages,
        is_series,
        seasons,
    })
}

#[cfg(feature = "full")]
fn tmdb_client() -> Result<Client, String> {
    Client::builder()
        .user_agent("OXYON/2.1")
        .build()
        .map_err(request_error)
}

#[cfg(feature = "full")]
fn api_key(tmdb_key: &str) -> Result<String, String> {
    if tmdb_key.is_empty() {
        std::env::var("TMDB_API_KEY").map_err(|_| "TMDB_API_KEY missing".to_string())
    } else {
        Ok(tmdb_key.to_string())
    }
}

#[cfg(feature = "full")]
/// All the data of one movie or series.
fn detail(
    client: &Client,
    id: i64,
    is_series: bool,
    api_key: &str,
    lang_id: &str,
) -> Result<Value, String> {
    let kind = if is_series { "tv" } else { "movie" };
    get_json(
        client
            .get(format!("https://api.themoviedb.org/3/{kind}/{id}"))
            .query(&[
                ("api_key", api_key),
                ("language", tmdb_language(lang_id)),
                (
                    "append_to_response",
                    "credits,external_ids,keywords,videos,release_dates,content_ratings",
                ),
            ]),
    )
}

#[cfg(feature = "full")]
/// Fetches a TMDB entry directly by ID.
/// Used when the user enters a numeric ID or a TMDB URL in the alternative search.
pub fn fetch_by_tmdb_id(
    id: i64,
    is_series: bool,
    tmdb_key: &str,
    lang_id: &str,
) -> Result<Vec<ScrapeResult>, String> {
    let api_key = api_key(tmdb_key)?;
    let d = detail(&tmdb_client()?, id, is_series, &api_key, lang_id)
        .map_err(|e| format!("ID {id}: {e}"))?;
    Ok(parse_detail(&d, id, is_series).into_iter().collect())
}

#[cfg(feature = "full")]
pub fn search_tmdb(
    query: &str,
    is_series: bool,
    tmdb_key: &str,
    lang_id: &str,
) -> Result<Vec<ScrapeResult>, String> {
    let api_key = api_key(tmdb_key)?;
    let client = tmdb_client()?;

    // Only strip the year if preceded by a separator (space, dot, dash, parenthesis)
    // to avoid wiping a title like "1917" or "2001"
    let clean_query = RE_YEAR
        .replace(query, "")
        .to_string()
        .replace(['.', '_', '-'], " ");

    let kind = if is_series { "tv" } else { "movie" };
    let res = get_json(
        client
            .get(format!("https://api.themoviedb.org/3/search/{kind}"))
            .query(&[
                ("api_key", api_key.as_str()),
                ("language", tmdb_language(lang_id)),
                ("query", clean_query.trim()),
            ]),
    )?;

    let ids: Vec<i64> = res["results"]
        .as_array()
        .map(|results| results.iter().filter_map(|r| r["id"].as_i64()).collect())
        .unwrap_or_default();

    // The details are fetched at the same time, and kept in the order of the search.
    Ok(std::thread::scope(|scope| {
        let requests: Vec<_> = ids
            .iter()
            .map(|&id| {
                let (client, api_key) = (&client, api_key.as_str());
                scope.spawn(move || {
                    detail(client, id, is_series, api_key, lang_id)
                        .inspect_err(|e| crate::log_warn(&format!("scrap: ID {id} | {e}")))
                        .ok()
                        .and_then(|d| parse_detail(&d, id, is_series))
                })
            })
            .collect();
        requests
            .into_iter()
            .filter_map(|request| request.join().ok().flatten())
            .collect()
    }))
}

#[cfg(all(test, feature = "full"))]
#[path = "scrap_tests.rs"]
mod tests;
