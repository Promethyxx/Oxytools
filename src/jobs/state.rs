use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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
