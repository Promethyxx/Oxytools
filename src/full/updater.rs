//! Updates from the GitHub releases: Windows executable, macOS app and Flatpak.
//! The Microsoft Store package is updated by the Store, a Scoop install by Scoop.

use reqwest::blocking::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

const LATEST: &str = "https://api.github.com/repos/Promethyxx/Oxytools/releases/latest";
const DOWNLOADS: &str = "https://github.com/Promethyxx/Oxytools/releases/download/";
const FLATPAK_ID: &str = "io.github.Promethyxx.OxytoolsFull";

/// Started once the app has closed and cleaned up.
static RELAUNCH: OnceLock<(PathBuf, Vec<String>)> = OnceLock::new();

#[derive(Clone, PartialEq, Eq, Debug)]
enum Install {
    WindowsExe(PathBuf),
    MacApp(PathBuf),
    Flatpak,
}

impl Install {
    fn asset(&self) -> &'static str {
        match self {
            Self::WindowsExe(_) => "Oxytools_Win_x64.exe",
            Self::MacApp(_) => "Oxytools_Mac_ARM64.dmg",
            Self::Flatpak => "Oxytools_Lin_x64.flatpak",
        }
    }
}

/// How this copy was installed, when it is one that can update itself.
fn install() -> Option<Install> {
    let exe = std::env::current_exe().ok()?;
    if cfg!(windows) {
        (!crate::shell::is_store_install() && !is_scoop_install(&exe))
            .then_some(Install::WindowsExe(exe))
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        bundle_of(&exe).map(Install::MacApp)
    } else if std::env::var("FLATPAK_ID").is_ok_and(|id| id == FLATPAK_ID) {
        Some(Install::Flatpak)
    } else {
        None
    }
}

/// Scoop writes these two files next to every app it installs.
fn is_scoop_install(exe: &Path) -> bool {
    exe.parent().is_some_and(|dir| {
        ["install.json", "manifest.json"]
            .iter()
            .all(|name| dir.join(name).is_file())
    })
}

/// `X.app` from `X.app/Contents/MacOS/x`.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let bundle = exe.ancestors().nth(3)?;
    (bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    url: String,
    sha256: String,
    install: Install,
}

#[derive(Default)]
pub enum State {
    #[default]
    Idle,
    Available(Release),
    Installing,
    Failed(String),
    /// Installed: the app has to close so that the new one starts.
    Restart,
}

pub type Shared = Arc<Mutex<State>>;

fn set(state: &Shared, value: State) {
    *state.lock().unwrap_or_else(|e| e.into_inner()) = value;
}

fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent("Oxytools")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(|e| e.to_string())
}

fn numbers(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.split('.').map(|p| p.parse().ok());
    let found = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(found)
}

/// The release to offer: newer than `current`, with a file for this install.
fn newer(json: &Value, current: &str, install: Install) -> Option<Release> {
    let version = json["tag_name"].as_str()?;
    if numbers(version)? <= numbers(current)? {
        return None;
    }
    let asset = json["assets"]
        .as_array()?
        .iter()
        .find(|a| a["name"].as_str() == Some(install.asset()))?;
    Some(Release {
        version: version.to_string(),
        url: asset["browser_download_url"]
            .as_str()
            .filter(|url| url.starts_with(DOWNLOADS))?
            .to_string(),
        sha256: asset["digest"]
            .as_str()?
            .strip_prefix("sha256:")?
            .to_string(),
        install,
    })
}

/// Looks for a newer release in the background.
pub fn check(state: &Shared, ctx: eframe::egui::Context) {
    let Some(install) = install() else {
        return;
    };
    #[cfg(windows)]
    if let Install::WindowsExe(exe) = &install {
        // Left by the previous update, which could not delete the running file.
        let _ = std::fs::remove_file(exe.with_extension("exe.old"));
    }
    let state = Arc::clone(state);
    std::thread::spawn(move || {
        let answer = client().and_then(|client| {
            client
                .get(LATEST)
                .send()
                .and_then(|r| r.error_for_status())
                .and_then(|r| r.json::<Value>())
                .map_err(|e| e.to_string())
        });
        match answer {
            Ok(json) => {
                if let Some(release) = newer(&json, crate::VERSION, install) {
                    set(&state, State::Available(release));
                    ctx.request_repaint();
                }
            }
            Err(e) => crate::log_warn(&format!("update: no release information | {e}")),
        }
    });
}

/// Downloads `release` and puts it in place of this copy, in the background.
pub fn apply(state: &Shared, release: Release, ctx: eframe::egui::Context) {
    set(state, State::Installing);
    let state = Arc::clone(state);
    std::thread::spawn(move || {
        match install_release(&release) {
            Ok(relaunch) => {
                let _ = RELAUNCH.set(relaunch);
                set(&state, State::Restart);
            }
            Err(e) => {
                crate::log_error(&format!("update {}: {e}", release.version));
                set(&state, State::Failed(e));
            }
        }
        ctx.request_repaint();
    });
}

/// Saves the file and refuses it when it is not the published one.
fn download(release: &Release, to: &Path) -> Result<(), String> {
    let mut response = client()?
        .get(&release.url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?;
    let mut file = std::fs::File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = response.read(&mut buffer).map_err(|e| e.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
    }
    let found: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if !found.eq_ignore_ascii_case(&release.sha256) {
        let _ = std::fs::remove_file(to);
        return Err("the download does not match the published checksum".into());
    }
    Ok(())
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

/// Renames `new` to `target`, keeping the old one until that has worked.
fn swap(target: &Path, new: &Path, old: &Path) -> Result<(), String> {
    std::fs::rename(target, old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::rename(new, target) {
        std::fs::rename(old, target).map_err(|e| e.to_string())?;
        return Err(e.to_string());
    }
    Ok(())
}

fn install_release(release: &Release) -> Result<(PathBuf, Vec<String>), String> {
    match &release.install {
        Install::WindowsExe(exe) => {
            let new = exe.with_extension("exe.new");
            download(release, &new)?;
            swap(exe, &new, &exe.with_extension("exe.old"))?;
            Ok((exe.clone(), Vec::new()))
        }
        Install::MacApp(app) => {
            let work = std::env::temp_dir().join("oxytools_update");
            let mount = work.join("volume");
            std::fs::create_dir_all(&mount).map_err(|e| e.to_string())?;
            let dmg = work.join(release.install.asset());
            download(release, &dmg)?;
            run(Command::new("hdiutil")
                .args(["attach", "-nobrowse", "-readonly", "-mountpoint"])
                .arg(&mount)
                .arg(&dmg))?;
            let new = app.with_extension("app.new");
            let old = app.with_extension("app.old");
            let copied = run(Command::new("ditto")
                .arg(mount.join("Oxytools.app"))
                .arg(&new));
            let _ = run(Command::new("hdiutil").arg("detach").arg(&mount));
            let _ = std::fs::remove_file(&dmg);
            copied?;
            swap(app, &new, &old)?;
            let _ = std::fs::remove_dir_all(&old);
            let target = app.to_string_lossy().into_owned();
            Ok((PathBuf::from("open"), vec!["-n".into(), target]))
        }
        Install::Flatpak => {
            // The cache of the sandbox has the same path on the host.
            let cache = std::env::var_os("XDG_CACHE_HOME").ok_or("XDG_CACHE_HOME missing")?;
            let bundle = PathBuf::from(cache).join(release.install.asset());
            download(release, &bundle)?;
            let installed = run(Command::new("flatpak-spawn")
                .args(["--host", "flatpak", "install", "--user", "-y"])
                .args(["--noninteractive", "--reinstall", "--bundle"])
                .arg(&bundle));
            let _ = std::fs::remove_file(&bundle);
            installed?;
            let arguments = ["--host", "flatpak", "run", FLATPAK_ID];
            Ok((
                PathBuf::from("flatpak-spawn"),
                arguments.map(String::from).to_vec(),
            ))
        }
    }
}

/// Starts the updated app, once this one is done.
pub fn relaunch() {
    if let Some((program, arguments)) = RELAUNCH.get()
        && let Err(e) = Command::new(program).args(arguments).spawn()
    {
        crate::log_error(&format!("update: restart failed | {e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_newer_release_with_the_right_file_is_offered() {
        let json = serde_json::json!({
            "tag_name": "1.10.0",
            "assets": [{
                "name": "Oxytools_Win_x64.exe",
                "browser_download_url": format!("{DOWNLOADS}1.10.0/Oxytools_Win_x64.exe"),
                "digest": "sha256:abc",
            }],
        });
        let windows = Install::WindowsExe(PathBuf::from("Oxytools.exe"));
        assert!(newer(&json, "1.9.3", windows.clone()).is_some());
        assert!(newer(&json, "1.10.0", windows.clone()).is_none());
        assert!(newer(&json, "2.0.0", windows).is_none());
        assert!(newer(&json, "1.9.3", Install::Flatpak).is_none());
    }

    #[test]
    fn a_scoop_install_is_recognised() -> std::io::Result<()> {
        let dir = std::env::temp_dir().join(format!("oxytools_scoop_{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let exe = dir.join("Oxytools.exe");
        assert!(!is_scoop_install(&exe));
        std::fs::write(dir.join("install.json"), "{}")?;
        assert!(!is_scoop_install(&exe));
        std::fs::write(dir.join("manifest.json"), "{}")?;
        assert!(is_scoop_install(&exe));
        std::fs::remove_dir_all(&dir)
    }

    #[test]
    fn a_bundle_is_found_from_its_executable() {
        let exe = Path::new("/Applications/Oxytools.app/Contents/MacOS/Oxytools");
        assert_eq!(
            bundle_of(exe),
            Some(PathBuf::from("/Applications/Oxytools.app"))
        );
        assert_eq!(bundle_of(Path::new("/usr/bin/oxytools")), None);
    }
}
