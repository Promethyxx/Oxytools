use std::fs::OpenOptions;
use std::io::Write;

/// Path of the log file, next to the executable
/// (`oxytools_config/oxytools.log`).
fn log_path() -> std::path::PathBuf {
    let dir = std::env::current_exe()
        .unwrap_or_default()
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .join("oxytools_config");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("oxytools.log")
}

/// Appends one timestamped line to the log file. Fails silently if
/// the file cannot be opened, so logging never interrupts the app.
pub fn log_entry(level: &str, message: &str) {
    let timestamp = jiff::ZonedDateTime::now().strftime("%Y-%m-%d %H:%M:%S");
    let thread = std::thread::current();
    let thread_name = thread.name().unwrap_or("worker");
    let log_line = format!("[{}] [{}] [{}] {}\n", timestamp, level, thread_name, message);
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path())
    {
        let _ = file.write_all(log_line.as_bytes());
    }
}

/// Logs an informational message.
pub fn log_info(msg: &str)  { log_entry("INFO",  msg); }

/// Logs a warning.
pub fn log_warn(msg: &str)  { log_entry("WARN",  msg); }

/// Logs an error.
pub fn log_error(msg: &str) { log_entry("ERROR", msg); }
