use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

fn log_path() -> std::path::PathBuf {
    crate::utils::default_config_dir().join("oxytools.log")
}

/// Above this size the log is kept as `oxytools.log.old` and a new one is started.
const MAX_LOG_SIZE: u64 = 5 * 1024 * 1024;

fn rotate(path: &Path, max_size: u64) {
    if std::fs::metadata(path).is_ok_and(|m| m.len() >= max_size) {
        let _ = std::fs::rename(path, path.with_extension("log.old"));
    }
}

pub fn log_entry(level: &str, message: &str) {
    let timestamp = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S");
    let thread = std::thread::current();
    let thread_name = thread.name().unwrap_or("worker");
    let log_line = format!(
        "[{}] [{}] [{}] {}\n",
        timestamp, level, thread_name, message
    );
    let path = log_path();
    rotate(&path, MAX_LOG_SIZE);
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(log_line.as_bytes());
    }
}

pub fn log_info(msg: &str) {
    log_entry("INFO", msg);
}
pub fn log_warn(msg: &str) {
    log_entry("WARN", msg);
}
pub fn log_error(msg: &str) {
    log_entry("ERROR", msg);
}

#[cfg(test)]
mod tests {
    use super::rotate;

    #[test]
    fn a_full_log_is_set_aside() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("oxytools_log_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let log = dir.join("oxytools.log");
        let old = dir.join("oxytools.log.old");
        std::fs::write(&old, "earlier")?;
        std::fs::write(&log, "12345")?;
        rotate(&log, 6);
        assert!(log.exists());
        rotate(&log, 5);
        assert!(!log.exists());
        assert_eq!(std::fs::read_to_string(&old)?, "12345");
        std::fs::remove_dir_all(dir)
    }
}
