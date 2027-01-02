//! The conversions still to do, kept on disk so that nothing is lost on a crash.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FILE: &str = "queue.toml";
const LOCK: &str = "queue.lock";

/// The file being processed, and the output it created.
#[derive(Serialize, Deserialize, Clone)]
struct Running {
    input: PathBuf,
    output: Option<PathBuf>,
}

/// Files to process with the same settings.
#[derive(Serialize, Deserialize, Clone)]
pub struct Entry {
    #[serde(skip)]
    pub id: u64,
    pub module: String,
    /// A merge: its files only make sense together.
    #[serde(default)]
    pub whole: bool,
    pub files: Vec<PathBuf>,
    #[serde(default)]
    running: Vec<Running>,
    pub params: toml::Table,
}

impl Entry {
    pub fn new(module: &str, params: toml::Table, files: Vec<PathBuf>, whole: bool) -> Self {
        Self {
            id: 0,
            module: module.into(),
            whole,
            files,
            running: Vec::new(),
            params,
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    entry: Vec<Entry>,
}

#[derive(Default)]
pub struct Journal {
    pub entries: Vec<Entry>,
    /// Entry of the running batch.
    pub current: Option<u64>,
    next_id: u64,
    /// `None` keeps the queue in memory only.
    file: Option<PathBuf>,
    /// Held so that a second instance does not take over the queue.
    _lock: Option<File>,
}

impl Journal {
    /// Reads the queue left in `dir`. Partial outputs of interrupted files are removed.
    pub fn open(dir: &Path) -> Self {
        let lock = File::create(dir.join(LOCK))
            .ok()
            .filter(|f| f.try_lock().is_ok());
        let Some(lock) = lock else {
            return Self::default();
        };
        let file = dir.join(FILE);
        let read = match std::fs::read_to_string(&file) {
            Ok(text) => toml::from_str(&text).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
            Err(e) => Err(e.to_string()),
        };
        let saved = read.unwrap_or_else(|e| {
            // Kept under another name: the next save would overwrite it.
            let kept = crate::utils::set_aside(&file);
            crate::log_warn(&format!("queue: not read | {e} | kept as {kept:?}"));
            Saved::default()
        });
        let mut journal = Self {
            file: Some(file),
            _lock: Some(lock),
            ..Self::default()
        };
        for mut entry in saved.entry {
            for running in entry.running.drain(..) {
                if let Some(output) = running.output
                    && output != running.input
                    && output.is_file()
                    && let Err(e) = std::fs::remove_file(&output)
                {
                    crate::log_warn(&format!("queue: {output:?} not removed | {e}"));
                }
            }
            journal.push(entry);
        }
        journal
    }

    fn push(&mut self, mut entry: Entry) -> u64 {
        self.next_id += 1;
        entry.id = self.next_id;
        self.entries.push(entry);
        self.next_id
    }

    pub fn add(&mut self, entry: Entry) -> u64 {
        let id = self.push(entry);
        self.save();
        id
    }

    pub fn remove(&mut self, id: u64) {
        self.entries.retain(|e| e.id != id);
        self.save();
    }

    /// The first entry that is not running.
    pub fn waiting(&self) -> Option<&Entry> {
        self.entries.iter().find(|e| Some(e.id) != self.current)
    }

    fn entry(&mut self, id: u64) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    pub fn started(&mut self, id: u64, input: &Path, output: Option<&Path>) {
        if let Some(entry) = self.entry(id) {
            entry.running.push(Running {
                input: input.to_path_buf(),
                output: output.map(Path::to_path_buf),
            });
            self.save();
        }
    }

    pub fn finished(&mut self, id: u64, input: &Path) {
        let Some(entry) = self.entry(id) else {
            return;
        };
        entry.running.retain(|r| r.input != input);
        if !entry.whole {
            entry.files.retain(|f| f != input);
        }
        if entry.whole || entry.files.is_empty() {
            self.remove(id);
        } else {
            self.save();
        }
    }

    /// Forgets the running batch: it was cancelled or replaced.
    pub fn end_current(&mut self) {
        if let Some(id) = self.current.take() {
            self.remove(id);
        }
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let saved = Saved {
            entry: self.entries.clone(),
        };
        // Written aside then renamed: a crash never leaves half a queue.
        let partial = file.with_extension("toml.part");
        let written = toml::to_string(&saved)
            .map_err(|e| e.to_string())
            .and_then(|text| std::fs::write(&partial, text).map_err(|e| e.to_string()))
            .and_then(|()| std::fs::rename(&partial, file).map_err(|e| e.to_string()));
        if let Err(e) = written {
            crate::log_warn(&format!("queue: not saved | {e}"));
        }
    }
}

/// What the estimates of the running batch are made from.
#[derive(Default)]
pub struct Stats {
    started: Option<Instant>,
    paused_since: Option<Instant>,
    paused_for: Duration,
    total_bytes: u64,
    files: usize,
    done_bytes: u64,
    /// Inputs and outputs of the files that wrote one.
    converted: (u64, u64),
}

impl Stats {
    pub fn start(files: &[PathBuf]) -> Self {
        Self {
            started: Some(Instant::now()),
            total_bytes: files.iter().map(|f| size(f)).sum(),
            files: files.len(),
            ..Self::default()
        }
    }

    pub fn done(&mut self, input_bytes: u64, output_bytes: u64) {
        self.done_bytes += input_bytes;
        if output_bytes > 0 {
            self.converted.0 += input_bytes;
            self.converted.1 += output_bytes;
        }
    }

    fn pause(&mut self, paused: bool) {
        match (paused, self.paused_since) {
            (true, None) => self.paused_since = Some(Instant::now()),
            (false, Some(since)) => {
                self.paused_for += since.elapsed();
                self.paused_since = None;
            }
            _ => {}
        }
    }

    /// Time left, `running` being the fractions done of the files in progress.
    pub fn time_left(&self, running: f32) -> Option<Duration> {
        let elapsed = self.started?.elapsed().saturating_sub(self.paused_for);
        let average = self.total_bytes as f64 / self.files.max(1) as f64;
        let done = self.done_bytes as f64 + f64::from(running) * average;
        let left = (self.total_bytes as f64 - done).max(0.0);
        // The first seconds say nothing about the speed.
        (done > 0.0 && elapsed.as_secs() >= 3)
            .then(|| Duration::from_secs_f64(elapsed.as_secs_f64() * left / done))
    }

    /// Size of all the outputs, from the ratio of those already written.
    pub fn output_size(&self) -> Option<u64> {
        let (input, output) = self.converted;
        (input > 0)
            .then_some((self.total_bytes as f64 * output as f64 / input.max(1) as f64) as u64)
    }
}

pub fn size(path: &Path) -> u64 {
    std::fs::metadata(path)
        .ok()
        .filter(std::fs::Metadata::is_file)
        .map_or(0, |m| m.len())
}

/// Shared between the interface and the workers.
#[derive(Default, Clone)]
pub struct Queue {
    pub journal: Arc<Mutex<Journal>>,
    pub stats: Arc<Mutex<Stats>>,
    paused: Arc<AtomicBool>,
    /// The waiting entries are started one after the other.
    pub playing: bool,
}

impl Queue {
    pub fn journal(&self) -> std::sync::MutexGuard<'_, Journal> {
        self.journal.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn stats(&self) -> std::sync::MutexGuard<'_, Stats> {
        self.stats.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// The files in progress end, no other one starts.
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
        self.stats().pause(paused);
    }
}

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;
