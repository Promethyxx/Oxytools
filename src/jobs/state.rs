use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// What a running batch shares with the window. A clone points to the same data.
#[derive(Clone, Default)]
pub(crate) struct Execution {
    pub(crate) batch: SharedBatch,
    /// Message of the status bar.
    pub(crate) status: Arc<Mutex<String>>,
    /// Progress of the current file.
    pub(crate) progress: crate::utils::Progress,
    /// Child processes to stop when the app closes.
    pub(crate) pids: Arc<Mutex<Vec<u32>>>,
    /// Files written by a job that names its own outputs.
    pub(crate) produced: Arc<Mutex<Option<Vec<PathBuf>>>>,
    window: Arc<OnceLock<Box<dyn Fn() + Send + Sync>>>,
}

impl Execution {
    pub(crate) fn new(status: &str) -> Self {
        Self {
            status: Arc::new(Mutex::new(status.into())),
            ..Self::default()
        }
    }

    /// Sets how the window is woken up. Only the first call counts.
    pub(crate) fn connect(&self, repaint: impl Fn() + Send + Sync + 'static) {
        self.window.get_or_init(|| Box::new(repaint));
    }

    /// Tells the window, if there is one, that there is something new to show.
    pub(crate) fn repaint(&self) {
        if let Some(repaint) = self.window.get() {
            repaint();
        }
    }
}

/// Counters, waiting files and results of the running batch.
#[derive(Default)]
pub(crate) struct BatchState {
    pub(crate) waiting: Vec<PathBuf>,
    pub(crate) total: usize,
    pub(crate) completed: usize,
    pub(crate) active: usize,
    pub(crate) outputs: Vec<PathBuf>,
    pub(crate) failures: usize,
    pub(crate) errors: Vec<(PathBuf, String)>,
}

impl BatchState {
    /// Empties the previous batch and queues the files of the new one.
    pub(crate) fn start(&mut self, files: Vec<PathBuf>) {
        *self = Self {
            total: files.len(),
            waiting: files,
            ..Self::default()
        };
    }

    /// Counts a file as done and returns what is done out of the total.
    pub(crate) fn finish_one(&mut self) -> (usize, usize) {
        self.active = self.active.saturating_sub(1);
        self.completed += 1;
        (self.completed, self.total)
    }

    /// Drops the files not started yet.
    pub(crate) fn drop_waiting(&mut self) {
        self.total = self.total.saturating_sub(self.waiting.len());
        self.waiting.clear();
    }

    pub(crate) fn running(&self) -> bool {
        self.completed < self.total
    }
}

/// The batch state shared between the window and the workers.
#[derive(Clone, Default)]
pub(crate) struct SharedBatch(Arc<Mutex<BatchState>>);

impl SharedBatch {
    pub(crate) fn lock(&self) -> MutexGuard<'_, BatchState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
