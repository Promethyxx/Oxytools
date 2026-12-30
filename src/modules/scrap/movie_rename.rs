use super::*;

#[cfg(feature = "full")]
/// How the numbering or the whole name is written. `Current` keeps `01x02`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NameStyle {
    #[default]
    Current,
    Cross,
    Sxe,
    Jellyfin,
    Kodi,
    Plex,
}

#[cfg(feature = "full")]
impl NameStyle {
    pub const NUMBERINGS: [(Self, &'static str); 2] =
        [(Self::Cross, "01x01"), (Self::Sxe, "S01E01")];
    pub const PRESETS: [(Self, &'static str); 3] = [
        (Self::Jellyfin, "Jellyfin"),
        (Self::Kodi, "Kodi"),
        (Self::Plex, "Plex"),
    ];

    /// Name stored in the settings.
    pub fn key(self) -> &'static str {
        Self::NUMBERINGS
            .iter()
            .chain(&Self::PRESETS)
            .find(|(style, _)| *style == self)
            .map_or("", |(_, name)| name)
    }

    pub fn from_key(key: &str) -> Self {
        Self::NUMBERINGS
            .iter()
            .chain(&Self::PRESETS)
            .find(|(_, name)| *name == key)
            .map_or(Self::Current, |(style, _)| *style)
    }

    pub fn is_preset(self) -> bool {
        Self::PRESETS.iter().any(|(style, _)| *style == self)
    }
}

#[cfg(feature = "full")]
#[derive(Debug, Clone, Copy, Default)]
pub struct Naming {
    pub year: bool,
    pub style: NameStyle,
}

#[cfg(feature = "full")]
impl Naming {
    /// Every media server preset expects the year.
    pub fn with_year(self) -> bool {
        self.year || self.style.is_preset()
    }
}

#[cfg(feature = "full")]
/// File name without extension for a movie: `Title` or `Title (2021)`.
pub fn movie_stem(data: &ScrapeResult, with_year: bool) -> Option<String> {
    let title = clean_name(&data.title)?;
    let year = data.release_date.split('-').next().unwrap_or("");
    Some(if with_year && !year.is_empty() {
        format!("{title} ({year})")
    } else {
        title
    })
}

#[cfg(feature = "full")]
/// Movie name in the chosen style, with the TMDB ID where the server reads it.
pub fn video_stem(data: &ScrapeResult, naming: Naming) -> Option<String> {
    let stem = movie_stem(data, naming.with_year())?;
    Some(match naming.style {
        NameStyle::Jellyfin if data.id > 0 => format!("{stem} [tmdbid-{}]", data.id),
        NameStyle::Plex if data.id > 0 => format!("{stem} {{tmdb-{}}}", data.id),
        _ => stem,
    })
}

#[cfg(feature = "full")]
/// Turns a title into something every file system accepts.
pub(super) fn clean_name(title: &str) -> Option<String> {
    let title: String = title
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
    (!title.is_empty()).then(|| title.to_string())
}

#[cfg(feature = "full")]
pub(super) fn sidecars(video: &Path, old: &str, new: &str) -> Vec<(PathBuf, String)> {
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
pub fn rename_movie(video: &Path, data: &ScrapeResult, naming: Naming) -> Vec<RenameResult> {
    video_stem(data, naming).map_or_else(Vec::new, |new| rename_video(video, &new))
}

#[cfg(feature = "full")]
pub(super) fn rename_video(video: &Path, new: &str) -> Vec<RenameResult> {
    let Some(old) = video.file_stem().and_then(|s| s.to_str()) else {
        return Vec::new();
    };
    if new == old || !video.is_file() {
        return Vec::new();
    }
    let name = match video.extension().and_then(|e| e.to_str()) {
        Some(extension) => format!("{new}.{extension}"),
        None => new.to_string(),
    };
    let others = sidecars(video, old, new);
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
pub(super) fn retarget_nfo(results: &[RenameResult]) {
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
