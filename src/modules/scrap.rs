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
#[cfg(feature = "full")]
use std::collections::HashMap;
use std::fs;
#[cfg(feature = "full")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::LazyLock;
#[cfg(feature = "full")]
use std::thread::JoinHandle;

#[cfg(feature = "full")]
mod movie_rename;
#[cfg(feature = "full")]
pub use movie_rename::*;
#[cfg(feature = "full")]
mod episode_rename;
#[cfg(feature = "full")]
pub use episode_rename::*;
mod series;
pub use series::*;
#[cfg(feature = "full")]
mod nfo;
#[cfg(feature = "full")]
pub use nfo::*;
#[cfg(feature = "full")]
mod tmdb;
#[cfg(feature = "full")]
pub use tmdb::*;
#[cfg(feature = "full")]
mod anilist;
#[cfg(feature = "full")]
pub use anilist::*;

static RE_SERIES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(.+?)[\s.\-_]+(?:S(\d{1,2})E\d{1,2}|(\d{1,2})x\d{1,2})")
        .expect("valid series regex")
});

#[cfg(feature = "full")]
static RE_YEAR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\s.\-_\(](19|20)\d{2}[\s.\-_\)]*$").expect("valid year regex"));

#[cfg(feature = "full")]
static RE_ID_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*(?:\[tmdbid-\d+\]|\{tmdb-\d+\})").expect("valid ID tag regex")
});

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

pub const ANILIST: &str = "anilist";

/// TMDB gives a path, AniList a full address.
#[cfg(feature = "full")]
fn image_url(path: &str) -> String {
    if path.starts_with("http") {
        path.to_string()
    } else {
        format!("https://image.tmdb.org/t/p/original{path}")
    }
}

/// A file name turned into a search: no ID tag, no year, spaces between words.
#[cfg(feature = "full")]
fn clean_query(query: &str) -> String {
    // The year is only stripped after a separator, so that "1917" stays a title.
    let untagged = RE_ID_TAG.replace_all(query, "");
    RE_YEAR
        .replace(&untagged, "")
        .replace(['.', '_', '-'], " ")
        .trim()
        .to_string()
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

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct ScrapeResult {
    pub id: i64,
    /// Empty for TMDB.
    #[serde(default)]
    pub source: String,
    /// ID and name of the movie set.
    #[serde(default)]
    pub collection: Option<(i64, String)>,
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

#[cfg(all(test, feature = "full"))]
#[path = "scrap_tests.rs"]
mod tests;
