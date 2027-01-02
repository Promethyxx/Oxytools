//! Health check of a media library. Nothing is changed.

use crate::modules::scrap::{self, VIDEO_EXTENSIONS};
use crate::modules::tag;
use crate::utils;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

static RE_BRACKETS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\[[^\]]*\]|\{[^}]*\}").ok());

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    MissingNfo,
    MissingPoster,
    MissingEpisodes,
    Duplicate,
    Name,
    Language,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub kind: Kind,
    pub file: PathBuf,
    pub detail: String,
}

/// What one folder holds: its episodes by title, and its other videos.
#[derive(Default)]
struct Folder<'a> {
    titles: BTreeMap<String, Vec<&'a PathBuf>>,
    others: Vec<&'a PathBuf>,
}

fn videos(path: &Path, found: &mut Vec<PathBuf>) {
    if utils::is_loop(path) {
        return;
    }
    if path.is_dir() {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let child = entry.path();
            // Trailers and bonus videos are not part of the library.
            if !(child.is_dir() && entry.file_name().eq_ignore_ascii_case("Extras")) {
                videos(&child, found);
            }
        }
    } else if path.extension().is_some_and(|e| {
        VIDEO_EXTENSIONS
            .iter()
            .any(|known| e.eq_ignore_ascii_case(known))
    }) {
        found.push(path.to_path_buf());
    }
}

/// A title reduced to its letters and digits, without ID tags.
fn normalized(title: &str) -> String {
    let title = match RE_BRACKETS.as_ref() {
        Some(re) => re.replace_all(title, ""),
        None => title.into(),
    };
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn untagged_tracks(file: &Path) -> Vec<String> {
    utils::probe_streams(file)
        .iter()
        .filter(|s| matches!(s.kind.as_str(), "audio" | "subtitle"))
        .filter(|s| s.language.is_empty() || s.language == "und")
        .map(|s| format!("{} #{}", s.kind, s.index))
        .collect()
}

pub fn check(roots: &[PathBuf]) -> Vec<Issue> {
    let mut files = Vec::new();
    for root in roots {
        videos(root, &mut files);
    }
    files.sort();
    files.dedup();

    let mut issues = Vec::new();
    let mut add = |kind, file: &Path, detail: String| {
        issues.push(Issue {
            kind,
            file: file.to_path_buf(),
            detail,
        })
    };
    // (title, season) → episode → files
    let mut seasons: BTreeMap<(String, u32), BTreeMap<u32, Vec<&PathBuf>>> = BTreeMap::new();
    let mut movies: BTreeMap<String, Vec<&PathBuf>> = BTreeMap::new();
    let mut folders: BTreeMap<&Path, Folder> = BTreeMap::new();

    for file in &files {
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        let parent = file.parent().unwrap_or(Path::new(""));
        let folder = folders.entry(parent).or_default();
        match (
            scrap::extract_series_info(&stem),
            scrap::extract_episodes(&stem),
        ) {
            (Some((title, _)), Some((season, episodes))) => {
                let title = normalized(&title);
                let known = seasons.entry((title.clone(), season)).or_default();
                for episode in episodes {
                    known.entry(episode).or_default().push(file);
                }
                folder.titles.entry(title).or_default().push(file);
            }
            _ => {
                movies.entry(normalized(&stem)).or_default().push(file);
                folder.others.push(file);
            }
        }
        if tag::resolve_nfo(file).is_none() && !parent.join("movie.nfo").exists() {
            add(Kind::MissingNfo, file, String::new());
        }
        if tag::resolve_poster(file).is_none() {
            add(Kind::MissingPoster, file, String::new());
        }
        let untagged = untagged_tracks(file);
        if !untagged.is_empty() {
            add(Kind::Language, file, untagged.join(", "));
        }
    }

    for ((_, season), episodes) in &seasons {
        let present: BTreeSet<u32> = episodes.keys().copied().collect();
        let last = present.last().copied().unwrap_or(0);
        let missing: Vec<String> = (1..last)
            .filter(|n| !present.contains(n))
            .map(|n| format!("S{season:02}E{n:02}"))
            .collect();
        if let Some(first) = episodes.values().flatten().next()
            && !missing.is_empty()
        {
            add(Kind::MissingEpisodes, first, missing.join(", "));
        }
        for (episode, copies) in episodes {
            for copy in copies.iter().skip(1) {
                add(
                    Kind::Duplicate,
                    copy,
                    format!("S{season:02}E{episode:02} = {}", copies[0].display()),
                );
            }
        }
    }
    for copies in movies.values() {
        for copy in copies.iter().skip(1) {
            add(Kind::Duplicate, copy, copies[0].display().to_string());
        }
    }
    for Folder { titles, others } in folders.values() {
        let Some(usual) = titles.values().max_by_key(|files| files.len()) else {
            continue;
        };
        let odd = titles
            .values()
            .filter(|files| !std::ptr::eq(*files, usual))
            .flatten()
            .chain(others);
        for file in odd {
            let expected = usual[0].file_name().unwrap_or_default().to_string_lossy();
            add(Kind::Name, file, format!("≠ {expected}"));
        }
    }
    issues.sort_by(|a, b| (a.kind, &a.file).cmp(&(b.kind, &b.file)));
    issues
}

/// One row per issue, `labels` giving the name of each kind.
pub fn csv(issues: &[Issue], labels: impl Fn(Kind) -> &'static str) -> String {
    let mut out = String::from("\u{feff}");
    for issue in issues {
        out.push_str(&format!(
            "{},{},{}\r\n",
            utils::csv_cell(labels(issue.kind)),
            utils::csv_cell(&issue.file.display().to_string()),
            utils::csv_cell(&issue.detail)
        ));
    }
    out
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
