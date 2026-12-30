//! AniList as a second source, for anime. It needs no key.

use super::*;

const URL: &str = "https://graphql.anilist.co";

const QUERY: &str = "query ($search: String, $formats: [MediaFormat]) {
  Page(perPage: 10) {
    media(search: $search, type: ANIME, format_in: $formats) {
      id
      title { romaji english native }
      description(asHtml: false)
      coverImage { extraLarge }
      bannerImage
      startDate { year month day }
      averageScore
      popularity
      genres
      duration
      countryOfOrigin
      studios(isMain: true) { nodes { name } }
    }
  }
}";

fn plain(description: &str) -> String {
    description
        .replace("<br>", "")
        .replace("<i>", "")
        .replace("</i>", "")
        .replace("<b>", "")
        .replace("</b>", "")
        .trim()
        .to_string()
}

pub(super) fn parse_media(media: &Value, is_series: bool) -> Option<ScrapeResult> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let title = &media["title"];
    let date = &media["startDate"];
    let release_date = match date["year"].as_u64() {
        Some(year) => format!(
            "{year:04}-{:02}-{:02}",
            date["month"].as_u64().unwrap_or(1),
            date["day"].as_u64().unwrap_or(1)
        ),
        None => String::new(),
    };
    Some(ScrapeResult {
        id: media["id"].as_i64()?,
        source: ANILIST.into(),
        title: title["english"]
            .as_str()
            .or_else(|| title["romaji"].as_str())?
            .to_string(),
        original_title: text(&title["native"]),
        overview: plain(media["description"].as_str().unwrap_or_default()),
        poster_path: media["coverImage"]["extraLarge"]
            .as_str()
            .map(str::to_string),
        backdrop_path: media["bannerImage"].as_str().map(str::to_string),
        release_date,
        vote_average: media["averageScore"].as_f64().unwrap_or(0.0) / 10.0,
        vote_count: media["popularity"].as_u64().unwrap_or(0),
        genres: media["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .map(text)
            .collect(),
        studios: media["studios"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| text(&s["name"]))
            .collect(),
        runtime: media["duration"].as_u64().unwrap_or(0) as u32,
        country: text(&media["countryOfOrigin"]),
        is_series,
        ..Default::default()
    })
}

pub fn search_anilist(query: &str, is_series: bool) -> Result<Vec<ScrapeResult>, String> {
    let formats: &[&str] = if is_series {
        &["TV", "TV_SHORT", "ONA", "OVA", "SPECIAL"]
    } else {
        &["MOVIE"]
    };
    let body = serde_json::json!({
        "query": QUERY,
        "variables": { "search": clean_query(query), "formats": formats },
    });
    let answer = get_json(tmdb_client()?.post(URL).json(&body))?;
    Ok(answer["data"]["Page"]["media"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|media| parse_media(media, is_series))
        .collect())
}
