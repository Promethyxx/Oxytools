use super::*;

type EpisodeNames = Result<HashMap<u32, String>, String>;

static RE_EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[\s.\-_]+(?:S(\d{1,2})((?:-?E\d{1,3})+)|(\d{1,2})x(\d{1,3}(?:-\d{2})*))(?:$|[^0-9a-z])")
        .expect("valid episode regex")
});

/// Season and episode numbers found in a file name: `S01E02`, `S01E02E03` or `1x02`.
pub fn extract_episodes(filename: &str) -> Option<(u32, Vec<u32>)> {
    let caps = RE_EPISODE.captures(filename)?;
    if let Some(season) = caps.get(1) {
        let episodes = caps
            .get(2)?
            .as_str()
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|n| n.parse().ok())
            .collect();
        Some((season.as_str().parse().ok()?, episodes))
    } else {
        let episodes = caps
            .get(4)?
            .as_str()
            .split('-')
            .filter_map(|n| n.parse().ok())
            .collect();
        Some((caps.get(3)?.as_str().parse().ok()?, episodes))
    }
}

/// `Show 01x02 - (Episode name)` by default; each preset follows its server's own
/// convention, including for files holding several episodes.
fn episode_stem(
    show: &str,
    season: u32,
    episodes: &[u32],
    names: &[String],
    style: NameStyle,
) -> String {
    let numbers: Vec<String> = episodes.iter().map(|e| format!("{e:02}")).collect();
    let stem = match style {
        NameStyle::Current | NameStyle::Cross => {
            format!("{show} {season:02}x{}", numbers.join("-"))
        }
        NameStyle::Sxe | NameStyle::Jellyfin => {
            format!("{show} S{season:02}E{}", numbers.join("-E"))
        }
        NameStyle::Kodi => format!("{show} S{season:02}E{}", numbers.join("E")),
        NameStyle::Plex => format!("{show} - s{season:02}e{}", numbers.join("-e")),
    };
    match clean_name(&names.join(" & ")) {
        Some(name) if style.is_preset() => format!("{stem} - {name}"),
        Some(name) => format!("{stem} - ({name})"),
        None => stem,
    }
}

/// New name, without extension, of each episode, or why it cannot be known.
pub type EpisodePlan = Vec<(PathBuf, Result<String, String>)>;

/// Names the episodes without touching them. `season_names` gives the episode names
/// of a season by number; without it, names are left out.
pub fn plan_episodes(
    videos: &[PathBuf],
    data: &ScrapeResult,
    naming: Naming,
    mut season_names: Option<&mut dyn FnMut(u32) -> EpisodeNames>,
) -> EpisodePlan {
    let show = ScrapeResult {
        title: data.title.replace(':', ""),
        release_date: data.release_date.clone(),
        ..Default::default()
    };
    let Some(show) = movie_stem(&show, naming.with_year()) else {
        return Vec::new();
    };
    let mut seasons: HashMap<u32, EpisodeNames> = HashMap::new();
    let mut plan = Vec::new();
    for video in videos {
        let Some((season, episodes)) = video
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(extract_episodes)
        else {
            continue;
        };
        let mut names = Vec::new();
        if let Some(fetch) = season_names.as_mut() {
            match seasons.entry(season).or_insert_with(|| fetch(season)) {
                Ok(found) => {
                    names = episodes
                        .iter()
                        .filter_map(|e| found.get(e).cloned())
                        .collect();
                }
                Err(e) => {
                    plan.push((video.clone(), Err(e.clone())));
                    continue;
                }
            }
        }
        let new = episode_stem(&show, season, &episodes, &names, naming.style);
        plan.push((video.clone(), Ok(new)));
    }
    plan
}

/// Renames each episode with its subtitles, NFO and images, as planned.
pub fn rename_episodes(
    videos: &[PathBuf],
    data: &ScrapeResult,
    naming: Naming,
    season_names: Option<&mut dyn FnMut(u32) -> EpisodeNames>,
) -> Vec<RenameResult> {
    plan_episodes(videos, data, naming, season_names)
        .into_iter()
        .flat_map(|(video, name)| match name {
            Ok(new) => rename_video(&video, &new),
            Err(error) => vec![RenameResult {
                original: video,
                new_name: String::new(),
                success: false,
                error: Some(error),
            }],
        })
        .collect()
}
