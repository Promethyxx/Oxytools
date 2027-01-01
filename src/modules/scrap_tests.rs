use std::collections::BTreeSet;

use serde_json::json;

use super::*;

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn folder(name: &str) -> std::io::Result<std::path::PathBuf> {
    let dir = std::env::temp_dir().join(format!("oxytools_scrap_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn details(extra: Value) -> Value {
    let mut base = json!({
        "title": "Film & Co", "original_title": "Original", "name": "Series",
        "original_name": "Original series", "overview": "Story", "tagline": "Line",
        "release_date": "2001-02-03", "first_air_date": "2002-03-04",
        "vote_average": 7.46, "vote_count": 12, "runtime": 100, "episode_run_time": [42],
        "genres": [{"name": "Action"}],
        "production_companies": [{"name": "Studio"}], "networks": [{"name": "Network"}],
        "production_countries": [{"iso_3166_1": "FR"}],
        "spoken_languages": [{"english_name": "French"}],
        "external_ids": {"imdb_id": "tt1", "wikidata_id": "Q1", "tvdb_id": 5},
        "credits": {
            "cast": [{"name": "Actor", "character": "Role", "id": 1}],
            "crew": [
                {"job": "Director", "name": "Director", "id": 2},
                {"job": "Writer", "name": "Writer", "id": 3},
                {"job": "Producer", "name": "Producer", "id": 4}
            ]
        },
        "created_by": [{"name": "Creator", "id": 6}],
        "release_dates": {"results": [{"iso_3166_1": "FR", "release_dates": [{"certification": "12"}]}]},
        "content_ratings": {"results": [{"iso_3166_1": "FR", "rating": "16"}]},
        "videos": {"results": [{"site": "YouTube", "type": "Trailer", "key": "abc"}]},
        "seasons": [{"season_number": 1, "name": "One", "episode_count": 8}]
    });
    if let (Some(base), Some(extra)) = (base.as_object_mut(), extra.as_object()) {
        base.extend(extra.clone());
    }
    base
}

#[test]
fn a_movie_is_read_and_written_as_nfo() -> Outcome {
    let d = details(json!({"keywords": {"keywords": [{"name": "tag"}]}}));
    let movie = parse_detail(&d, 9, false).ok_or("no result")?;
    assert_eq!(movie.title, "Film & Co");
    assert_eq!(movie.director.as_deref(), Some("Director"));
    assert_eq!(movie.certification.as_deref(), Some("FR:12"));
    assert_eq!((movie.writers.len(), movie.producers.len()), (1, 1));

    let dir = folder("movie")?;
    for handle in save_metadata(dir.join("Film (2001).mkv"), movie, "", false, false)? {
        let _ = handle.join();
    }
    let nfo = std::fs::read_to_string(dir.join("Extras/Film (2001).nfo"))?;
    for expected in [
        "Film &amp; Co",
        "<year>2001</year>",
        "tt1",
        "Actor",
        "Studio",
    ] {
        assert!(nfo.contains(expected), "{expected}");
    }
    Ok(())
}

#[test]
fn a_series_is_read_and_written_as_nfo() -> Outcome {
    let d = details(json!({"keywords": {"results": [{"name": "tag"}]}}));
    let series = parse_detail(&d, 9, true).ok_or("no result")?;
    assert_eq!(series.title, "Series");
    assert_eq!(series.director.as_deref(), Some("Creator"));
    assert_eq!((series.runtime, series.seasons.len()), (42, 1));

    let dir = folder("series")?;
    let seasons = BTreeSet::from([1]);
    for handle in save_series_metadata(dir.clone(), "Series", series, &seasons, "", false, false)? {
        let _ = handle.join();
    }
    let written: Vec<_> = walk_dir(&dir);
    assert!(
        written
            .iter()
            .any(|p| p.extension().is_some_and(|e| e == "nfo"))
    );
    Ok(())
}

fn answer_once(status: &'static str, body: &'static str) -> std::io::Result<String> {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}/?api_key=secret", server.local_addr()?);
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = server.accept() {
            let _ = stream.read(&mut [0; 2048]);
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    Ok(url)
}

#[test]
fn an_http_error_is_neither_a_result_nor_an_image() -> Outcome {
    let client = Client::builder().no_proxy().build()?;
    let url = answer_once(
        "401 Unauthorized",
        r#"{"status_message":"Invalid API key"}"#,
    )?;
    assert_eq!(
        get_json(client.get(url)),
        Err("HTTP 401: Invalid API key".to_string())
    );
    let url = answer_once("404 Not Found", "<html>")?;
    let error = get_bytes(&client, &url).err().ok_or("no error")?;
    assert!(
        error.contains("404") && !error.contains("secret"),
        "{error}"
    );
    let url = answer_once("200 OK", "bytes")?;
    assert_eq!(get_bytes(&client, &url)?, b"bytes");
    Ok(())
}

#[test]
fn an_nfo_that_cannot_be_written_is_reported() -> Outcome {
    let movie = parse_detail(&details(json!({})), 9, false).ok_or("no result")?;
    let dir = folder("unwritable")?;
    std::fs::write(dir.join("Extras"), "a file where the folder goes")?;
    let saved = save_metadata(dir.join("Film (2001).mkv"), movie, "", false, false);
    assert!(saved.is_err());
    Ok(())
}

#[test]
fn a_movie_stem_is_a_valid_file_name() {
    let mut data = ScrapeResult {
        title: "Mission: Impossible / Fallout?".into(),
        release_date: "2018-07-25".into(),
        ..Default::default()
    };
    assert_eq!(
        movie_stem(&data, true).as_deref(),
        Some("Mission - Impossible - Fallout (2018)")
    );
    data.title = "?".into();
    assert_eq!(movie_stem(&data, false), None);
}

#[test]
fn a_preset_forces_the_year_and_tags_the_movie() {
    let data = ScrapeResult {
        id: 438631,
        title: "Dune".into(),
        release_date: "2021-09-15".into(),
        ..Default::default()
    };
    for (style, expected) in [
        (NameStyle::Current, "Dune"),
        (NameStyle::Sxe, "Dune"),
        (NameStyle::Jellyfin, "Dune (2021) [tmdbid-438631]"),
        (NameStyle::Kodi, "Dune (2021)"),
        (NameStyle::Plex, "Dune (2021) {tmdb-438631}"),
    ] {
        let naming = Naming { year: false, style };
        assert_eq!(video_stem(&data, naming).as_deref(), Some(expected));
        assert_eq!(NameStyle::from_key(style.key()), style);
    }
    assert_eq!(
        RE_ID_TAG.replace_all("Dune (2021) [tmdbid-438631]", ""),
        "Dune (2021)"
    );
}

#[test]
fn every_style_numbers_double_episodes_its_own_way() -> Outcome {
    let data = ScrapeResult {
        title: "Show".into(),
        release_date: "2005-01-01".into(),
        is_series: true,
        ..Default::default()
    };
    for (style, expected) in [
        (NameStyle::Current, "Show 01x02-03"),
        (NameStyle::Sxe, "Show S01E02-E03"),
        (NameStyle::Jellyfin, "Show (2005) S01E02-E03"),
        (NameStyle::Kodi, "Show (2005) S01E02E03"),
        (NameStyle::Plex, "Show (2005) - s01e02-e03"),
    ] {
        let dir = folder(&format!("style-{}", style.key()))?;
        let video = dir.join("show.S01E02E03.mkv");
        std::fs::write(&video, "x")?;
        let naming = Naming { year: false, style };
        rename_episodes(&[video], &data, naming, None);
        let renamed = dir.join(format!("{expected}.mkv"));
        assert!(renamed.exists(), "{expected}");
        assert_eq!(
            extract_episodes(expected),
            Some((1, vec![2, 3])),
            "{expected}"
        );
    }
    Ok(())
}

#[test]
fn a_movie_is_renamed_with_its_files_and_restored() -> Outcome {
    let dir = folder("rename")?;
    std::fs::create_dir_all(dir.join("Extras"))?;
    for name in [
        "dune.mkv",
        "dune.fr.srt",
        "dune.2.mkv",
        "dune.2.srt",
        "Extras/dune_poster.jpg",
    ] {
        std::fs::write(dir.join(name), "x")?;
    }
    std::fs::write(dir.join("Extras/dune.nfo"), "<a>dune_clearlogo.png</a>")?;
    let data = ScrapeResult {
        title: "Dune".into(),
        release_date: "2021-09-15".into(),
        ..Default::default()
    };
    let results = rename_movie(
        &dir.join("dune.mkv"),
        &data,
        Naming {
            year: true,
            ..Default::default()
        },
    );
    assert!(results.iter().all(|r| r.success));
    assert_eq!(results.len(), 4);
    for name in [
        "Dune (2021).mkv",
        "Dune (2021).fr.srt",
        "dune.2.srt",
        "Extras/Dune (2021)_poster.jpg",
    ] {
        assert!(dir.join(name).exists(), "{name}");
    }
    assert!(
        std::fs::read_to_string(dir.join("Extras/Dune (2021).nfo"))?
            .contains(">Dune (2021)_clearlogo.png<")
    );
    assert!(undo_movie_renames(&results).iter().all(|r| r.success));
    assert!(dir.join("dune.mkv").exists() && dir.join("dune.fr.srt").exists());
    Ok(())
}

#[test]
fn anilist_media_becomes_a_result() -> Result<(), String> {
    let media = serde_json::json!({
        "id": 1,
        "title": { "romaji": "Kaubooi", "english": null, "native": "native" },
        "description": "A<br><i>story</i>",
        "startDate": { "year": 1998, "month": 4, "day": null },
        "averageScore": 86,
    });
    let result = anilist::parse_media(&media, true).ok_or("not read")?;
    assert_eq!(result.title, "Kaubooi");
    assert_eq!(result.overview, "Astory");
    assert_eq!(result.release_date, "1998-04-01");
    assert_eq!(result.source, ANILIST);
    Ok(())
}
