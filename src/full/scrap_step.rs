use crate::app_state::Core;
use crate::choices::{Choice, ScrapKind};
use crate::jobs::Execution;
use crate::modules::rename::RenameResult;
use crate::modules::scrap::{self, ScrapeResult, VIDEO_EXTENSIONS};
use crate::{log_error, log_info};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

pub enum Reply {
    Pick(Box<ScrapeResult>),
    Search(String),
    Skip,
}

pub struct Pending {
    pub(crate) label: String,
    pub(crate) query: String,
    pub(crate) results: Vec<ScrapeResult>,
    pub(crate) reply: Sender<Reply>,
}

pub type PendingChoice = Arc<Mutex<Option<Pending>>>;

struct Target {
    label: String,
    files: Vec<PathBuf>,
}

struct Searcher {
    is_series: bool,
    tmdb_key: String,
    lang_id: &'static str,
    pending: PendingChoice,
    replies: (Sender<Reply>, Receiver<Reply>),
    exec: Execution,
}

impl Searcher {
    fn choose(&self, label: &str) -> Result<Option<ScrapeResult>, String> {
        let (title, year) = split_year(label);
        let results = scrap::search_tmdb(&title, self.is_series, &self.tmdb_key, self.lang_id)?;
        if let Some(found) = confident_match(&results, &title, year.as_deref()) {
            return Ok(Some(found.clone()));
        }
        self.ask(label, title, results)
    }

    fn ask(
        &self,
        label: &str,
        mut query: String,
        mut results: Vec<ScrapeResult>,
    ) -> Result<Option<ScrapeResult>, String> {
        loop {
            *self.pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(Pending {
                label: label.into(),
                query: query.clone(),
                results,
                reply: self.replies.0.clone(),
            });
            self.exec.repaint();
            match self.replies.1.recv().map_err(|e| e.to_string())? {
                Reply::Pick(result) => return Ok(Some(*result)),
                Reply::Skip => return Ok(None),
                Reply::Search(text) => {
                    query = text.trim().to_string();
                    results = match scrap::parse_tmdb_id(&query) {
                        Some(id) => scrap::fetch_by_tmdb_id(
                            id,
                            self.is_series,
                            &self.tmdb_key,
                            self.lang_id,
                        )?,
                        None => scrap::search_tmdb(
                            &query,
                            self.is_series,
                            &self.tmdb_key,
                            self.lang_id,
                        )?,
                    };
                }
            }
        }
    }
}

pub(crate) fn split_year(label: &str) -> (String, Option<String>) {
    let words: Vec<&str> = label
        .split(|c: char| c.is_whitespace() || "._-()[]".contains(c))
        .filter(|w| !w.is_empty())
        .collect();
    let year_at = words.iter().rposition(|w| {
        w.len() == 4
            && (w.starts_with("19") || w.starts_with("20"))
            && w.chars().all(|c| c.is_ascii_digit())
    });
    match year_at {
        Some(i) if i > 0 => (words[..i].join(" "), Some(words[i].to_string())),
        _ => (words.join(" "), None),
    }
}

fn normalize(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn confident_match<'a>(
    results: &'a [ScrapeResult],
    title: &str,
    year: Option<&str>,
) -> Option<&'a ScrapeResult> {
    let wanted = normalize(title);
    let mut matches = results.iter().filter(|r| {
        (normalize(&r.title) == wanted || normalize(&r.original_title) == wanted)
            && year.is_none_or(|y| r.release_date.starts_with(y))
    });
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

pub(crate) fn video_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in paths {
        if crate::utils::is_loop(path) {
            continue;
        }
        if path.is_dir() {
            match std::fs::read_dir(path) {
                Ok(entries) => {
                    let children: Vec<PathBuf> = entries
                        .filter_map(Result::ok)
                        .map(|e| e.path())
                        .filter(|p| {
                            (p.is_dir() && p.file_name().is_none_or(|n| n != "Extras"))
                                || p.extension().is_some_and(|e| {
                                    VIDEO_EXTENSIONS.iter().any(|v| e.eq_ignore_ascii_case(v))
                                })
                        })
                        .collect();
                    files.extend(video_files(&children));
                }
                Err(e) => log_error(&format!("Workflow: cannot read {path:?}: {e}")),
            }
        } else {
            files.push(path.clone());
        }
    }
    files.sort();
    files
}

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn targets(files: Vec<PathBuf>, is_series: bool) -> Vec<Target> {
    if !is_series {
        return files
            .into_iter()
            .map(|file| Target {
                label: file_stem(&file),
                files: vec![file],
            })
            .collect();
    }
    let mut groups: BTreeMap<(PathBuf, String), Vec<PathBuf>> = BTreeMap::new();
    for file in files {
        let dir = file.parent().unwrap_or(Path::new("")).to_path_buf();
        let title = scrap::extract_series_info(&file_stem(&file)).map_or_else(
            || {
                dir.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            },
            |(title, _)| title,
        );
        groups.entry((dir, title)).or_default().push(file);
    }
    groups
        .into_iter()
        .map(|((_, label), files)| Target { label, files })
        .collect()
}

fn save(
    target: &mut Target,
    data: ScrapeResult,
    is_series: bool,
    fanart_key: &str,
    fetch_fanart: bool,
    fetch_clearlogo: bool,
) -> Result<Vec<JoinHandle<()>>, String> {
    let Some(first) = target.files.first().cloned() else {
        return Ok(Vec::new());
    };
    if is_series {
        let seasons = scrap::collect_season_numbers(&target.files);
        scrap::save_series_metadata(
            first.parent().unwrap_or(Path::new("")).to_path_buf(),
            &target.label,
            data,
            &seasons,
            fanart_key,
            fetch_fanart,
            fetch_clearlogo,
        )
    } else {
        scrap::save_metadata(first, data, fanart_key, fetch_fanart, fetch_clearlogo)
    }
}

impl Core {
    pub(crate) fn record_scrap(&mut self, kind: ScrapKind) -> bool {
        if self.workflow.editing.is_none() {
            return false;
        }
        self.finish_edit(Some(kind.id()));
        true
    }

    /// Points the loaded files at their new names after a rename or its undo.
    pub(crate) fn follow_renames(&mut self, renames: &[RenameResult]) {
        for renamed in renames.iter().filter(|r| r.success) {
            let target = renamed.original.with_file_name(&renamed.new_name);
            for file in &mut self.selection.current_files {
                if *file == renamed.original {
                    file.clone_from(&target);
                    if let Some(stem) = target.file_stem() {
                        self.selection.current_stem = stem.to_string_lossy().into_owned();
                    }
                }
            }
        }
    }

    pub(crate) fn follow_scrap_renames(&mut self) {
        let renames = Arc::clone(&self.full.scrap.renamed);
        self.follow_renames(&renames.lock().unwrap_or_else(|e| e.into_inner()));
    }

    /// Drops the search results, the pending choice and the rename list.
    pub(crate) fn clear_scrap(&mut self) {
        self.full
            .scrap
            .results
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.full.scrap.popup_query = None;
        self.full
            .scrap
            .renamed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        if self.workflow.run.is_some() {
            return;
        }
        let pending = self
            .workflow
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        if let Some(pending) = pending {
            self.full.scrap.stop.store(true, Ordering::Relaxed);
            if let Err(e) = pending.reply.send(Reply::Skip) {
                log_error(&format!("Workflow: scrap choice lost: {e}"));
            }
        }
    }

    pub(crate) fn start_scrap_step(&mut self, kind: ScrapKind) {
        let is_series = kind == ScrapKind::Series;
        let targets = targets(video_files(&self.selection.current_files), is_series);
        let rename = self.full.scrap.rename.then_some(self.scrap_naming());
        let episode_titles = self.full.scrap.episode_title;
        let lang_id = self.metadata_language();
        let tmdb_key = self.full.tmdb_api_key.clone();
        self.full.scrap.stop.store(false, Ordering::Relaxed);
        self.full
            .scrap
            .renamed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        let stop = Arc::clone(&self.full.scrap.stop);
        let renamed = Arc::clone(&self.full.scrap.renamed);
        {
            let mut batch = self.exec.batch.lock();
            batch.completed = 0;
            batch.total = targets.len();
            batch.failures = 0;
            batch.outputs.clear();
        }
        let batch = self.exec.batch.clone();
        let status = Arc::clone(&self.exec.status);
        let searcher = Searcher {
            lang_id: self.metadata_language(),
            is_series,
            tmdb_key: self.full.tmdb_api_key.clone(),
            pending: Arc::clone(&self.workflow.pending),
            replies: channel(),
            exec: self.exec.clone(),
        };
        let fanart_key = self.full.fanart_api_key.clone();
        let fetch_fanart = self.full.scrap.fetch_fanart;
        let fetch_clearlogo = self.full.scrap.fetch_clearlogo;
        let total = targets.len();
        std::thread::spawn(move || {
            let mut chosen: HashMap<String, Option<ScrapeResult>> = HashMap::new();
            for mut target in targets {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let key = normalize(&target.label);
                let choice = match chosen.get(&key) {
                    Some(choice) => Ok(choice.clone()),
                    None => searcher.choose(&target.label),
                };
                match choice {
                    Ok(choice) => {
                        chosen.insert(key, choice.clone());
                        if let Some(data) = choice {
                            let downloads = match save(
                                &mut target,
                                data.clone(),
                                is_series,
                                &fanart_key,
                                fetch_fanart,
                                fetch_clearlogo,
                            ) {
                                Ok(downloads) => downloads,
                                Err(e) => {
                                    log_error(&format!("Workflow: scrap not saved: {e}"));
                                    *status.lock().unwrap_or_else(|e| e.into_inner()) =
                                        format!("⚠️ {e}");
                                    let mut state = batch.lock();
                                    state.failures += 1;
                                    state.completed += 1;
                                    continue;
                                }
                            };
                            for download in downloads {
                                if download.join().is_err() {
                                    log_error(&format!(
                                        "Workflow: download failed {}",
                                        target.label
                                    ));
                                }
                            }
                            if let Some(naming) = rename {
                                let results = if is_series {
                                    let mut names = |season| {
                                        scrap::season_episode_names(
                                            data.id, season, &tmdb_key, lang_id,
                                        )
                                    };
                                    scrap::rename_episodes(
                                        &target.files,
                                        &data,
                                        naming,
                                        (episode_titles && data.source.is_empty())
                                            .then_some(&mut names),
                                    )
                                } else {
                                    target
                                        .files
                                        .iter()
                                        .flat_map(|file| scrap::rename_movie(file, &data, naming))
                                        .collect()
                                };
                                for result in &results {
                                    if let Some(i) =
                                        target.files.iter().position(|f| *f == result.original)
                                    {
                                        if let Some(e) = &result.error {
                                            log_error(&format!(
                                                "Scrap: rename {:?}: {e}",
                                                result.original
                                            ));
                                            *status.lock().unwrap_or_else(|e| e.into_inner()) =
                                                format!("⚠️ {e}");
                                            batch.lock().failures += 1;
                                        } else {
                                            target.files[i] =
                                                result.original.with_file_name(&result.new_name);
                                        }
                                    }
                                }
                                renamed
                                    .lock()
                                    .unwrap_or_else(|e| e.into_inner())
                                    .extend(results);
                            }
                            batch.lock().outputs.extend(target.files);
                        } else {
                            log_info(&format!("Workflow: scrap skipped {}", target.label));
                        }
                    }
                    Err(e) => {
                        log_error(&format!("Workflow: scrap {}: {e}", target.label));
                        *status.lock().unwrap_or_else(|e| e.into_inner()) = format!("⚠️ {e}");
                        batch.lock().failures += 1;
                    }
                }
                batch.lock().completed += 1;
                searcher.exec.repaint();
            }
            batch.lock().completed = total;
            searcher.exec.repaint();
        });
    }
}

#[cfg(all(test, feature = "full"))]
#[path = "scrap_tests.rs"]
mod tests;
