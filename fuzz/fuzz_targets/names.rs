#![no_main]
#![allow(dead_code)]

#[path = "../../src/modules"]
mod modules {
    pub mod binaries {
        use std::path::PathBuf;
        use std::process::Command;

        pub fn silent_cmd(program: PathBuf) -> Command {
            Command::new(program)
        }
        pub fn get_ffprobe() -> PathBuf {
            PathBuf::new()
        }
        pub fn get_mkvpropedit() -> PathBuf {
            PathBuf::new()
        }
    }
    pub mod rename;
    pub mod scrap;
    pub mod tag;
}

use libfuzzer_sys::fuzz_target;

fn log_info(_: &str) {}
fn log_warn(_: &str) {}
fn log_error(_: &str) {}

fuzz_target!(|text: &str| {
    modules::scrap::parse_tmdb_id(text);
    modules::scrap::extract_series_info(text);
    let nfo = std::env::temp_dir().join(format!("oxyfuzz_{}.nfo", std::process::id()));
    if std::fs::write(&nfo, text).is_ok() {
        let _ = modules::tag::lire_nfo(&nfo);
    }
});
