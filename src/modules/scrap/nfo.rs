use super::*;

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
    match &data.collection {
        Some((id, name)) => {
            let name = escape_xml(name);
            xml.push_str(&format!("  <set>\n    <name>{name}</name>\n  </set>\n"));
            xml.push_str(&format!("  <collectionnumber>{id}</collectionnumber>\n"));
        }
        None => xml.push_str("  <set/>\n"),
    }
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
            "  <thumb aspect=\"poster\">{}</thumb>\n",
            image_url(poster)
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
            "    <thumb>{}</thumb>\n",
            image_url(backdrop)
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
    if data.source == ANILIST {
        xml.push_str(&format!(
            "  <uniqueid default=\"true\" type=\"anilist\">{}</uniqueid>\n",
            data.id
        ));
    } else {
        xml.push_str(&format!("  <tmdbid>{}</tmdbid>\n", data.id));
        xml.push_str(&format!(
            "  <uniqueid default=\"false\" type=\"tmdb\">{}</uniqueid>\n",
            data.id
        ));
    }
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
    if let Some((_, name)) = &data.collection {
        let set = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<set>\n  <title>{}</title>\n</set>\n",
            escape_xml(name)
        );
        if let Err(e) = fs::write(posters_dir.join("collection.nfo"), set) {
            crate::log_warn(&format!("scrap: collection not saved | {e}"));
        }
    }

    if let Some(ref path) = data.poster_path {
        let poster_url = image_url(path);
        let out_path = posters_dir.join(format!("{}_poster.jpg", base_name));
        let client_clone = client.clone();
        downloads.push(std::thread::spawn(move || {
            save_image(&client_clone, &poster_url, &out_path);
        }));
    }

    if fetch_fanart && let Some(ref path) = data.backdrop_path {
        let fanart_url = image_url(path);
        let out_path = posters_dir.join(format!("{}_fanart.jpg", base_name));
        let client_clone = client.clone();
        downloads.push(std::thread::spawn(move || {
            save_image(&client_clone, &fanart_url, &out_path);
        }));
    }

    if !fetch_clearlogo || data.source == ANILIST {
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
            if data.source == ANILIST {
                $xml.push_str(&format!(
                    "  <uniqueid default=\"true\" type=\"anilist\">{}</uniqueid>\n",
                    data.id
                ));
            } else {
                $xml.push_str(&format!("  <tmdbid>{}</tmdbid>\n", data.id));
                $xml.push_str(&format!(
                    "  <uniqueid default=\"false\" type=\"tmdb\">{}</uniqueid>\n",
                    data.id
                ));
            }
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
            "  <thumb aspect=\"poster\">{}</thumb>\n",
            image_url(poster)
        ));
    }
    for season in data
        .seasons
        .iter()
        .filter(|s| s.number > 0 && detected_seasons.contains(&s.number))
    {
        if let Some(ref p) = season.poster_path {
            xml.push_str(&format!(
                "  <thumb aspect=\"poster\" type=\"season\" season=\"{}\">{}</thumb>\n",
                season.number, image_url(p)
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
            "    <thumb>{}</thumb>\n",
            image_url(backdrop)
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
                    "  <thumb aspect=\"poster\" type=\"season\" season=\"{}\">{}</thumb>\n",
                    season_num, image_url(p)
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
        let url = image_url(path);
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
        let url = image_url(path);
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
            let url = image_url(pp);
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

    if !fetch_clearlogo || data.source == ANILIST {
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
