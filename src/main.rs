#![windows_subsystem = "windows"]

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result {
    oxytools_and::run()
}

#[cfg(target_os = "android")]
fn main() {}
