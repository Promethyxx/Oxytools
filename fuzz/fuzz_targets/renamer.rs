#![no_main]
#![allow(dead_code)]

#[path = "../../src/modules/rename.rs"]
mod rename;

use libfuzzer_sys::fuzz_target;
use std::path::PathBuf;

fuzz_target!(|text: &str| {
    let Some((name, config)) = text.split_once('\n') else {
        return;
    };
    if let Ok(config) = serde_json::from_str::<rename::RenameConfig>(config) {
        rename::preview(&[PathBuf::from(name), PathBuf::from(name)], &config);
    }
});
