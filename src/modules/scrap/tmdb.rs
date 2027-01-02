use super::*;
use std::io::Read;

#[cfg(feature = "full")]
pub(super) fn request_error(e: reqwest::Error) -> String {
    e.without_url().to_string()
}

#[cfg(feature = "full")]
/// TMDB language tag for an application language.
pub(super) fn tmdb_language(lang_id: &str) -> &str {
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
pub(super) fn get_json(request: RequestBuilder) -> Result<Value, String> {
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
    serde_json::from_slice(&read_capped(response, MAX_ANSWER)?).map_err(|e| e.to_string())
}

#[cfg(feature = "full")]
/// Far above what a metadata answer or a picture weighs.
const MAX_ANSWER: u64 = 64 * 1024 * 1024;

#[cfg(feature = "full")]
pub(super) fn read_capped(source: impl Read, limit: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    source
        .take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err("answer too large".to_string());
    }
    Ok(data)
}

#[cfg(feature = "full")]
/// Downloads a file. An error page is never taken for the file.
pub(super) fn get_bytes(client: &Client, url: &str) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(request_error)?;
    read_capped(response, MAX_ANSWER)
}

#[cfg(feature = "full")]
pub(super) fn save_image(client: &Client, url: &str, out_path: &Path) {
    let saved = https_only(url)
        .and_then(|()| get_bytes(client, url))
        .and_then(|bytes| fs::write(out_path, bytes).map_err(|e| e.to_string()));
    if let Err(e) = saved {
        crate::log_warn(&format!("scrap: image not saved | {out_path:?}: {e}"));
    }
}

#[cfg(feature = "full")]
/// Picture addresses come from the answers of the services: nothing else is followed.
fn https_only(url: &str) -> Result<(), String> {
    url.starts_with("https://")
        .then_some(())
        .ok_or_else(|| "not an https address".to_string())
}

#[cfg(feature = "full")]
pub fn download_image_bytes(poster_path: &str) -> Option<Vec<u8>> {
    let url = if poster_path.starts_with("http") {
        poster_path.to_string()
    } else {
        format!("https://image.tmdb.org/t/p/w92{poster_path}")
    };
    https_only(&url)
        .and_then(|()| get_bytes(&Client::new(), &url))
        .inspect_err(|e| crate::log_warn(&format!("scrap: no poster preview | {e}")))
        .ok()
}

#[cfg(feature = "full")]
/// Parses a TMDB detail JSON object (movie or series) into a ScrapeResult.
pub(super) fn parse_detail(d: &Value, id: i64, is_series: bool) -> Option<ScrapeResult> {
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

    let collection = d["belongs_to_collection"]["id"]
        .as_i64()
        .zip(d["belongs_to_collection"]["name"].as_str())
        .map(|(id, name)| (id, name.to_string()));

    Some(ScrapeResult {
        id,
        source: String::new(),
        collection,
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
pub(super) fn tmdb_client() -> Result<Client, String> {
    Client::builder()
        .user_agent("OXYON/2.1")
        .build()
        .map_err(request_error)
}

#[cfg(feature = "full")]
pub(super) fn api_key(tmdb_key: &str) -> Result<String, String> {
    if tmdb_key.is_empty() {
        std::env::var("TMDB_API_KEY").map_err(|_| "TMDB_API_KEY missing".to_string())
    } else {
        Ok(tmdb_key.to_string())
    }
}

#[cfg(feature = "full")]
/// All the data of one movie or series.
pub(super) fn detail(
    client: &Client,
    id: i64,
    is_series: bool,
    api_key: &str,
    lang_id: &str,
) -> Result<Value, String> {
    let kind = if is_series { "tv" } else { "movie" };
    let request = |lang_id: &str| {
        client
            .get(format!("https://api.themoviedb.org/3/{kind}/{id}"))
            .query(&[
                ("api_key", api_key),
                ("language", tmdb_language(lang_id)),
                (
                    "append_to_response",
                    "credits,external_ids,keywords,videos,release_dates,content_ratings",
                ),
            ])
    };
    let mut found = get_json(request(lang_id))?;
    let texts = ["overview", "tagline"];
    if tmdb_language(lang_id) != "en-US" && texts.iter().any(|k| is_blank(&found[*k])) {
        // English fills what is not translated.
        match get_json(request("en")) {
            Ok(english) => fill_blanks(&mut found, &english, &texts),
            Err(e) => crate::log_warn(&format!("scrap: no English text | {e}")),
        }
    }
    Ok(found)
}

#[cfg(feature = "full")]
fn is_blank(value: &Value) -> bool {
    value.as_str().is_none_or(str::is_empty)
}

#[cfg(feature = "full")]
pub(super) fn fill_blanks(found: &mut Value, english: &Value, keys: &[&str]) {
    for key in keys {
        if is_blank(&found[*key]) && !is_blank(&english[*key]) {
            found[*key] = english[*key].clone();
        }
    }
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
/// Episode names of one season, by episode number.
pub fn season_episode_names(
    id: i64,
    season: u32,
    tmdb_key: &str,
    lang_id: &str,
) -> Result<HashMap<u32, String>, String> {
    let request = tmdb_client()?
        .get(format!(
            "https://api.themoviedb.org/3/tv/{id}/season/{season}"
        ))
        .query(&[
            ("api_key", api_key(tmdb_key)?.as_str()),
            ("language", tmdb_language(lang_id)),
        ]);
    Ok(get_json(request)?["episodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let number = u32::try_from(e["episode_number"].as_u64()?).ok()?;
            Some((number, e["name"].as_str()?.to_string()))
        })
        .collect())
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

    let kind = if is_series { "tv" } else { "movie" };
    let res = get_json(
        client
            .get(format!("https://api.themoviedb.org/3/search/{kind}"))
            .query(&[
                ("api_key", api_key.as_str()),
                ("language", tmdb_language(lang_id)),
                ("query", clean_query(query).as_str()),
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
