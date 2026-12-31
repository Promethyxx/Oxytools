#![no_main]
#![allow(dead_code, unused_imports)]

#[path = "../../src/modules"]
mod modules {
    pub mod doc;
}

use libfuzzer_sys::fuzz_target;

fn log_info(_: &str) {}
fn log_warn(_: &str) {}
fn log_error(_: &str) {}

const INPUTS: [&str; 7] = ["md", "html", "txt", "docx", "odt", "pdf", "tex"];
const OUTPUTS: [&str; 8] = ["html", "md", "txt", "docx", "odt", "rtf", "epub", "pdf"];

fuzz_target!(|bytes: &[u8]| {
    let [input, output, content @ ..] = bytes else {
        return;
    };
    let id = std::process::id();
    let dir = std::env::temp_dir();
    let source = dir.join(format!(
        "oxyfuzz_{id}.{}",
        INPUTS[usize::from(*input) % INPUTS.len()]
    ));
    let target = dir.join(format!(
        "oxyfuzz_{id}_out.{}",
        OUTPUTS[usize::from(*output) % OUTPUTS.len()]
    ));
    if std::fs::write(&source, content).is_ok() {
        let _ = modules::doc::convertir(&source, &target);
    }
});
