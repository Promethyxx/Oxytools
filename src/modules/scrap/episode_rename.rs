use super::*;

type EpisodeNames = Result<HashMap<u32, String>, String>;

static RE_EPISODE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[\s.\-_]+(?:S(\d{1,2})((?:-?E\d{1,3})+)|(\d{1,2})x(\d{1,3}))(?:$|[^0-9a-z])")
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
        Some((
            caps.get(3)?.as_str().parse().ok()?,
            vec![caps.get(4)?.as_str().parse().ok()?],
        ))
    }
}

/// `Show 01x02 - (Episode name)`, or `Show 01x02` without a name.
fn episode_stem(show: &str, season: u32, episodes: &[u32], names: &[String]) -> String {
    let numbers: Vec<String> = episodes.iter().map(|e| format!("{e:02}")).collect();
    let stem = format!("{show} {season:02}x{}", numbers.join("-"));
    match clean_name(&names.join(" & ")) {
        Some(name) => format!("{stem} - ({name})"),
        None => stem,
    }
}

/// Renames each episode with its subtitles, NFO and images. `season_names` gives the
/// episode names of a season by number; without it, names are left out.
pub fn rename_episodes(
    videos: &[PathBuf],
    data: &ScrapeResult,
    with_year: bool,
    mut season_names: Option<&mut dyn FnMut(u32) -> EpisodeNames>,
) -> Vec<RenameResult> {
    let show = ScrapeResult {
        title: data.title.replace(':', ""),
        release_date: data.release_date.clone(),
        ..Default::default()
    };
    let Some(show) = movie_stem(&show, with_year) else {
        return Vec::new();
    };
    let mut seasons: HashMap<u32, EpisodeNames> = HashMap::new();
    let mut results = Vec::new();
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
                    results.push(RenameResult {
                        original: video.clone(),
                        new_name: String::new(),
                        success: false,
                        error: Some(e.clone()),
                    });
                    continue;
                }
            }
        }
        let new = episode_stem(&show, season, &episodes, &names);
        results.extend(rename_video(video, &new));
    }
    results
}
