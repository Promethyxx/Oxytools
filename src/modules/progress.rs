use std::cell::RefCell;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Bytes handled by the running jobs, and the request to stop them.
#[derive(Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
}

impl Progress {
    pub fn reset(&self) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(0, Ordering::Relaxed);
        self.cancelled.store(false, Ordering::Relaxed);
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    /// Bytes done and bytes expected. Headers can make `done` slightly larger.
    pub fn bytes(&self) -> (u64, u64) {
        let total = self.total.load(Ordering::Relaxed);
        (self.done.load(Ordering::Relaxed).min(total), total)
    }
}

thread_local! {
    static FOLLOWED: RefCell<Option<Arc<Progress>>> = const { RefCell::new(None) };
}

/// Reports what this thread reads and writes to `progress`.
pub fn follow(progress: Arc<Progress>) {
    FOLLOWED.with(|followed| *followed.borrow_mut() = Some(progress));
}

pub fn current() -> Option<Arc<Progress>> {
    FOLLOWED.with(|followed| followed.borrow().clone())
}

pub fn cancelled() -> bool {
    current().is_some_and(|progress| progress.is_cancelled())
}

/// Announces the bytes about to be handled.
pub fn expect(bytes: u64) {
    if let Some(progress) = current() {
        progress.total.fetch_add(bytes, Ordering::Relaxed);
    }
}

/// Size of a file, or of every file below a folder, links left out.
pub fn size_of(path: &Path) -> u64 {
    let Ok(data) = fs::symlink_metadata(path) else {
        return 0;
    };
    if data.is_file() {
        data.len()
    } else if data.is_dir() {
        fs::read_dir(path).map_or(0, |entries| {
            entries.flatten().map(|entry| size_of(&entry.path())).sum()
        })
    } else {
        0
    }
}

/// Counts what goes through, and fails once the job is cancelled.
pub struct Counted<T> {
    inner: T,
    progress: Option<Arc<Progress>>,
}

impl<T> Counted<T> {
    pub fn new(inner: T) -> Self {
        Self {
            inner,
            progress: current(),
        }
    }

    /// Same as `new` for a stream opened on another thread than the job's.
    pub fn following(inner: T, progress: Option<Arc<Progress>>) -> Self {
        Self { inner, progress }
    }

    fn check(&self) -> io::Result<()> {
        match &self.progress {
            // Not `Interrupted`: that one is retried.
            Some(progress) if progress.is_cancelled() => Err(io::Error::other("Cancelled")),
            _ => Ok(()),
        }
    }

    fn count(&self, bytes: usize) {
        if let Some(progress) = &self.progress {
            progress.done.fetch_add(bytes as u64, Ordering::Relaxed);
        }
    }
}

impl<T: Read> Read for Counted<T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.check()?;
        let read = self.inner.read(buf)?;
        self.count(read);
        Ok(read)
    }
}

impl<T: Write> Write for Counted<T> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.check()?;
        let written = self.inner.write(buf)?;
        self.count(written);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl<T: Seek> Seek for Counted<T> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.inner.seek(position)
    }
}
