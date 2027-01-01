//! Title searches, metadata downloads and library checks started from the window.

use crate::app_state::Core;
use crate::full::state::ScrapeEntry;
use crate::modules;
use crate::modules::scrap::{Naming, ScrapeResult};
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Found = Result<Vec<ScrapeResult>, String>;

impl Core {
    pub(crate) fn scrap_naming(&self) -> Naming {
        Naming {
            year: self.full.scrap.year,
            style: self.full.scrap.style,
        }
    }

    /// Language of the titles and summaries: the one chosen, else that of the app.
    pub(crate) fn metadata_language(&self) -> &'static str {
        crate::lang::LANGUAGES
            .iter()
            .find(|l| l.id == self.full.scrap.language)
            .map_or(self.lang_id, |l| l.id)
    }

    /// Searches the title of the loaded files.
    pub(crate) fn search_loaded(&mut self, is_series: bool) {
        if self.full.tmdb_api_key.is_empty() && !self.full.scrap.anime {
            self.set_status(self.lang.scrap_error_no_key.into());
            return;
        }
        self.full.scrap.last_is_series = is_series;
        let query = is_series
            .then(|| modules::scrap::detect_series(&self.selection.current_files))
            .flatten()
            .map_or_else(|| self.selection.current_stem.clone(), |(title, _)| title);
        let anime = self.full.scrap.anime;
        let tmdb_key = self.full.tmdb_api_key.clone();
        let lang_id = self.metadata_language();
        let no_result = Arc::clone(&self.full.scrap.no_result_flag);
        self.spawn_search(
            move || {
                if anime {
                    modules::scrap::search_anilist(&query, is_series)
                } else {
                    modules::scrap::search_tmdb(&query, is_series, &tmdb_key, lang_id)
                }
            },
            move || *no_result.lock().unwrap_or_else(|e| e.into_inner()) = true,
        );
    }

    /// Searches again with a title, a TMDB number or a TMDB address typed by the user.
    pub(crate) fn search_typed(&mut self, query: &str) {
        let query = query.trim().to_string();
        let id = modules::scrap::parse_tmdb_id(&query);
        let is_series = if query.contains("themoviedb.org/tv/") {
            true
        } else if query.contains("themoviedb.org/movie/") {
            false
        } else {
            self.full.scrap.last_is_series
        };
        let anime = self.full.scrap.anime;
        let tmdb_key = self.full.tmdb_api_key.clone();
        let lang_id = self.metadata_language();
        self.spawn_search(
            move || match id {
                Some(id) => modules::scrap::fetch_by_tmdb_id(id, is_series, &tmdb_key, lang_id),
                None if anime => modules::scrap::search_anilist(&query, is_series),
                None => modules::scrap::search_tmdb(&query, is_series, &tmdb_key, lang_id),
            },
            || {},
        );
    }

    fn spawn_search(
        &mut self,
        search: impl FnOnce() -> Found + Send + 'static,
        nothing_found: impl FnOnce() + Send + 'static,
    ) {
        let results = Arc::clone(&self.full.scrap.results);
        results.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let exec = self.exec.clone();
        let lang = self.lang;
        let set_status = move |message: String| {
            *exec.status.lock().unwrap_or_else(|e| e.into_inner()) = message;
        };
        let exec = self.exec.clone();
        std::thread::spawn(move || {
            match search() {
                Ok(found) if found.is_empty() => {
                    set_status(lang.scrap_no_results.into());
                    nothing_found();
                }
                Ok(found) => {
                    for data in found {
                        let poster = data
                            .poster_path
                            .as_ref()
                            .and_then(|p| modules::scrap::download_image_bytes(p))
                            .and_then(|b| image::load_from_memory(&b).ok())
                            .map(|img| Arc::new(img.to_rgba8()));
                        results
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .push(ScrapeEntry { data, poster });
                        exec.repaint();
                    }
                }
                Err(e) => set_status(format!("⚠️ {e}")),
            }
            exec.repaint();
        });
    }

    /// Writes the metadata of the chosen result next to the loaded files.
    pub(crate) fn apply_scrape(&mut self, data: &ScrapeResult) {
        let Some(first) = self.selection.current_files.first().cloned() else {
            return;
        };
        let fanart = self.full.fanart_api_key.clone();
        let fetch_fanart = self.full.scrap.fetch_fanart;
        let fetch_clearlogo = self.full.scrap.fetch_clearlogo;
        let saved = if data.is_series {
            let folder = if first.is_dir() {
                first.clone()
            } else {
                first.parent().unwrap_or(&first).to_path_buf()
            };
            let detected = modules::scrap::collect_season_numbers(&self.selection.current_files);
            modules::scrap::save_series_metadata(
                folder,
                &series_name(&first),
                data.clone(),
                &detected,
                &fanart,
                fetch_fanart,
                fetch_clearlogo,
            )
        } else {
            modules::scrap::save_metadata(
                first,
                data.clone(),
                &fanart,
                fetch_fanart,
                fetch_clearlogo,
            )
        };
        let downloads = match saved {
            Ok(downloads) => downloads,
            Err(e) => {
                crate::log_error(&format!("Scrap: not saved: {e}"));
                self.full.scrap.status = format!("⚠️ {e}");
                return;
            }
        };
        if self.full.scrap.rename {
            self.rename_after(downloads, data);
        }
    }

    fn rename_after(&mut self, downloads: Vec<std::thread::JoinHandle<()>>, data: &ScrapeResult) {
        let videos: Vec<PathBuf> = if data.is_series {
            crate::scrap_step::video_files(&self.selection.current_files)
        } else {
            self.selection
                .current_files
                .first()
                .cloned()
                .into_iter()
                .collect()
        };
        if videos.is_empty() {
            return;
        }
        let episode_titles = self.full.scrap.episode_title;
        let lang_id = self.metadata_language();
        let tmdb_key = self.full.tmdb_api_key.clone();
        let data = data.clone();
        let naming = self.scrap_naming();
        let renamed = Arc::clone(&self.full.scrap.renamed);
        let exec = self.exec.clone();
        {
            let mut batch = self.exec.batch.lock();
            batch.completed = 0;
            batch.total = 1;
        }
        std::thread::spawn(move || {
            for download in downloads {
                if download.join().is_err() {
                    crate::log_error("Scrap: download failed");
                }
            }
            let results = if data.is_series {
                let mut names = |season| {
                    modules::scrap::season_episode_names(data.id, season, &tmdb_key, lang_id)
                };
                modules::scrap::rename_episodes(
                    &videos,
                    &data,
                    naming,
                    (episode_titles && data.source.is_empty()).then_some(&mut names),
                )
            } else {
                videos
                    .iter()
                    .flat_map(|video| modules::scrap::rename_movie(video, &data, naming))
                    .collect()
            };
            for result in &results {
                if let Some(e) = &result.error {
                    crate::log_error(&format!("Scrap: rename {:?}: {e}", result.original));
                    *exec.status.lock().unwrap_or_else(|e| e.into_inner()) = format!("⚠️ {e}");
                }
            }
            *renamed.lock().unwrap_or_else(|e| e.into_inner()) = results;
            exec.batch.lock().completed = 1;
            exec.repaint();
        });
    }

    /// Computes the names the episodes would get. `key` identifies the choices asked for.
    pub(crate) fn preview_series(&mut self, data: &ScrapeResult, key: String) {
        *self
            .full
            .scrap
            .preview
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = Some((key.clone(), None));
        let videos = crate::scrap_step::video_files(&self.selection.current_files);
        let preview = Arc::clone(&self.full.scrap.preview);
        let tmdb_key = self.full.tmdb_api_key.clone();
        let lang_id = self.metadata_language();
        let naming = self.scrap_naming();
        let titles = self.full.scrap.episode_title;
        let data = data.clone();
        let exec = self.exec.clone();
        std::thread::spawn(move || {
            let mut names =
                |season| modules::scrap::season_episode_names(data.id, season, &tmdb_key, lang_id);
            let plan = modules::scrap::plan_episodes(
                &videos,
                &data,
                naming,
                (titles && data.source.is_empty()).then_some(&mut names),
            );
            let lines = plan
                .iter()
                .map(|(video, name)| {
                    let old = video.file_stem().unwrap_or_default().to_string_lossy();
                    match name {
                        Ok(new) => format!("{old} → {new}"),
                        Err(e) => format!("⚠️ {old} : {e}"),
                    }
                })
                .collect();
            let mut shown = preview.lock().unwrap_or_else(|e| e.into_inner());
            if shown.as_ref().is_some_and(|(wanted, _)| *wanted == key) {
                *shown = Some((key, Some(lines)));
            }
            exec.repaint();
        });
    }

    /// Looks for what is missing or odd in the loaded folders.
    pub(crate) fn check_library(&mut self) {
        // A new report replaces the pending one, so a stale scan is dropped.
        self.full.scrap.library_report = Default::default();
        let slot = Arc::clone(&self.full.scrap.library_report);
        *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(None);
        let roots = self.selection.current_files.clone();
        let exec = self.exec.clone();
        std::thread::spawn(move || {
            let issues = modules::library::check(&roots);
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(Some(issues));
            exec.repaint();
        });
    }

    fn set_status(&self, message: String) {
        *self.exec.status.lock().unwrap_or_else(|e| e.into_inner()) = message;
    }
}

/// A folder gives its name; a file gives its title without the episode number.
fn series_name(first: &Path) -> String {
    if first.is_dir() {
        return first
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
    }
    let stem = first.file_stem().unwrap_or_default().to_string_lossy();
    modules::scrap::extract_series_info(&stem)
        .map(|(title, _)| title)
        .unwrap_or_else(|| stem.into_owned())
}
