use std::path::PathBuf;
use std::process::Command;

#[cfg(target_os = "windows")]
const EXT: &str = ".exe";
#[cfg(not(target_os = "windows"))]
const EXT: &str = "";

// ════════════════════════════════════════════════════════════════════════
//  EMBEDDED BINARIES PER PLATFORM
// ════════════════════════════════════════════════════════════════════════
#[cfg(all(feature = "full", target_os = "windows", target_arch = "x86_64"))]
mod embedded {
    pub const FFMPEG: &[u8] = include_bytes!("../../bin/ffmpeg.exe");
    pub const FFPROBE: &[u8] = include_bytes!("../../bin/ffprobe.exe");
    pub const MKVPROPEDIT: &[u8] = include_bytes!("../../bin/mkvpropedit.exe");
    pub const MKVMERGE: &[u8] = include_bytes!("../../bin/mkvmerge.exe");
}
#[cfg(all(feature = "full", target_os = "linux", target_arch = "x86_64"))]
mod embedded {
    pub const FFMPEG: &[u8] = include_bytes!("../../bin-linux-x64/ffmpeg");
    pub const FFPROBE: &[u8] = include_bytes!("../../bin-linux-x64/ffprobe");
    pub const MKVPROPEDIT: &[u8] = include_bytes!("../../bin-linux-x64/mkvpropedit");
    pub const MKVMERGE: &[u8] = include_bytes!("../../bin-linux-x64/mkvmerge");
}
#[cfg(all(feature = "full", target_os = "macos", target_arch = "aarch64"))]
mod embedded {
    pub const FFMPEG: &[u8] = include_bytes!("../../bin-mac-arm/ffmpeg");
    pub const FFPROBE: &[u8] = include_bytes!("../../bin-mac-arm/ffprobe");
    pub const MKVPROPEDIT: &[u8] = include_bytes!("../../bin-mac-arm/mkvpropedit");
    pub const MKVMERGE: &[u8] = include_bytes!("../../bin-mac-arm/mkvmerge");
    pub const QT_CORE: &[u8] = include_bytes!("../../bin-mac-arm/libQt6Core.6.dylib");
}

// ════════════════════════════════════════════════════════════════════════
//  EXTRACTION — each tool on its first use, kept from one launch to the next
// ════════════════════════════════════════════════════════════════════════
#[cfg(feature = "full")]
mod extraction {
    use super::{EXT, embedded};
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::OnceLock;

    /// The folder of this version, and the shared lock held while this instance uses it.
    struct Folder {
        path: PathBuf,
        _lock: File,
    }

    /// Where the tools can go. Temporary folders are often kept in memory outside
    /// Windows, so the cache of the user comes first there.
    fn roots() -> Vec<PathBuf> {
        let mut bases = Vec::new();
        if !cfg!(windows) {
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let cache = if cfg!(target_os = "macos") {
                home.map(|h| h.join("Library/Caches"))
            } else {
                std::env::var_os("XDG_CACHE_HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .or_else(|| home.map(|h| h.join(".cache")))
            };
            bases.extend(cache);
        }
        bases.push(std::env::temp_dir());
        bases.iter().map(|b| b.join("oxytools_tools")).collect()
    }

    fn open_lock(path: &Path) -> std::io::Result<File> {
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
    }

    /// One folder per version, so that two versions never replace each other's tools.
    fn open_folder(root: &Path) -> std::io::Result<Folder> {
        std::fs::create_dir_all(root)?;
        // Only the owner may read or replace the tools. Fails when the folder
        // was created beforehand by another user of the machine.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))?;
        }
        let path = root.join(crate::VERSION);
        let lock = open_lock(&root.join(format!("{}.lock", crate::VERSION)))?;
        if lock.try_lock().is_ok() {
            // Nobody else is extracting: what is half written was interrupted.
            remove_partial(&path);
            lock.unlock()?;
        }
        lock.lock_shared()?;
        std::fs::create_dir_all(&path)?;
        Ok(Folder { path, _lock: lock })
    }

    fn remove_partial(folder: &Path) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.path().extension().is_some_and(|e| e == "part") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    fn folder() -> Option<&'static Path> {
        static FOLDER: OnceLock<Option<Folder>> = OnceLock::new();
        FOLDER
            .get_or_init(|| {
                roots().iter().find_map(|root| {
                    open_folder(root)
                        .inspect_err(|e| crate::log_warn(&format!("Tools: {root:?}: {e}")))
                        .ok()
                })
            })
            .as_ref()
            .map(|folder| folder.path.as_path())
    }

    /// Whether the file on disk is exactly the embedded one.
    pub(super) fn is_intact(path: &Path, expected: &[u8]) -> std::io::Result<bool> {
        let mut file = File::open(path)?;
        if file.metadata()?.len() != expected.len() as u64 {
            return Ok(false);
        }
        let mut buffer = vec![0; 1 << 20];
        for chunk in expected.chunks(buffer.len()) {
            let read = &mut buffer[..chunk.len()];
            file.read_exact(read)?;
            if read != chunk {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Writes `bytes` to `path`, unless an earlier launch already did.
    pub(super) fn extract(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
        if is_intact(path, bytes).unwrap_or(false) {
            return Ok(());
        }
        // Written aside then renamed: another instance never sees half a file.
        let partial = path.with_extension(format!("{}.part", std::process::id()));
        let mut file = File::create(&partial)?;
        file.write_all(bytes)?;
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&partial, std::fs::Permissions::from_mode(0o755))?;
        }
        // Fails if another instance already put the file there and is running it:
        // the check below then decides.
        if let Err(e) = std::fs::rename(&partial, path) {
            crate::log_warn(&format!("Tools: {path:?}: {e}"));
            let _ = std::fs::remove_file(&partial);
        }
        if is_intact(path, bytes)? {
            crate::log_info(&format!("Tools: extracted {path:?}"));
            Ok(())
        } else {
            Err(std::io::Error::other("integrity check failed"))
        }
    }

    /// The MKVToolNix programs need Qt next to them.
    #[cfg(target_os = "macos")]
    fn extract_libraries(folder: &Path) -> std::io::Result<()> {
        static DONE: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
        let mut done = DONE.lock().unwrap_or_else(|e| e.into_inner());
        if !*done {
            std::fs::create_dir_all(folder.join("libs"))?;
            extract(&folder.join("libs/libQt6Core.6.dylib"), embedded::QT_CORE)?;
            *done = true;
        }
        Ok(())
    }

    /// Path of an embedded tool, extracted if needed. A second caller waits for the first.
    pub(super) fn tool(name: &str) -> Option<PathBuf> {
        static FFMPEG: OnceLock<Option<PathBuf>> = OnceLock::new();
        static FFPROBE: OnceLock<Option<PathBuf>> = OnceLock::new();
        static MKVPROPEDIT: OnceLock<Option<PathBuf>> = OnceLock::new();
        static MKVMERGE: OnceLock<Option<PathBuf>> = OnceLock::new();
        let (slot, bytes) = match name {
            "ffmpeg" => (&FFMPEG, embedded::FFMPEG),
            "ffprobe" => (&FFPROBE, embedded::FFPROBE),
            "mkvpropedit" => (&MKVPROPEDIT, embedded::MKVPROPEDIT),
            "mkvmerge" => (&MKVMERGE, embedded::MKVMERGE),
            _ => return None,
        };
        slot.get_or_init(|| {
            let folder = folder()?;
            let path = folder.join(format!("{name}{EXT}"));
            #[cfg(target_os = "macos")]
            let ready = if name.starts_with("mkv") {
                extract_libraries(folder)
            } else {
                Ok(())
            };
            #[cfg(not(target_os = "macos"))]
            let ready = std::io::Result::Ok(());
            ready
                .and_then(|()| extract(&path, bytes))
                .inspect_err(|e| crate::log_error(&format!("Tools: {path:?}: {e}")))
                .ok()?;
            Some(path)
        })
        .clone()
    }

    /// Removes the tools of the versions which are not running any more.
    pub(super) fn remove_other_versions(root: &Path) {
        for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(version) = name.strip_suffix(".lock") else {
                continue;
            };
            if version.is_empty() || version == crate::VERSION {
                continue;
            }
            let Ok(lock) = open_lock(&path) else {
                continue;
            };
            if lock.try_lock().is_ok() {
                let folder = root.join(version);
                let removed = !folder.exists() || std::fs::remove_dir_all(&folder).is_ok();
                drop(lock);
                if removed {
                    let _ = std::fs::remove_file(&path);
                }
            }
        }
    }

    pub(super) fn prepare() {
        for name in ["ffprobe", "ffmpeg", "mkvpropedit", "mkvmerge"] {
            tool(name);
        }
        if let Some(root) = folder().and_then(Path::parent) {
            remove_other_versions(root);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_damaged_tool_is_written_again() -> std::io::Result<()> {
            let dir = std::env::temp_dir().join(format!("oxytools_extract_{}", std::process::id()));
            std::fs::create_dir_all(&dir)?;
            let tool = dir.join("tool");
            let bytes = vec![7; (1 << 20) + 5];
            extract(&tool, &bytes)?;
            let first = std::fs::metadata(&tool)?.modified()?;
            extract(&tool, &bytes)?;
            assert_eq!(std::fs::metadata(&tool)?.modified()?, first);

            let mut damaged = bytes.clone();
            damaged[1 << 20] = 0;
            for content in [&damaged[..], &bytes[..10]] {
                std::fs::write(&tool, content)?;
                assert!(!is_intact(&tool, &bytes)?);
                extract(&tool, &bytes)?;
                assert!(is_intact(&tool, &bytes)?);
            }
            std::fs::write(dir.join("tool.1.part"), "half")?;
            remove_partial(&dir);
            assert_eq!(std::fs::read_dir(&dir)?.count(), 1);
            std::fs::remove_dir_all(&dir)
        }

        #[test]
        fn only_the_versions_not_running_are_removed() -> std::io::Result<()> {
            let root = std::env::temp_dir().join(format!("oxytools_old_{}", std::process::id()));
            for version in ["0.0.1", "0.0.2", crate::VERSION] {
                std::fs::create_dir_all(root.join(version))?;
                std::fs::write(root.join(version).join("ffmpeg"), "x")?;
                std::fs::write(root.join(format!("{version}.lock")), "")?;
            }
            let running = File::open(root.join("0.0.2.lock"))?;
            running.lock_shared()?;
            remove_other_versions(&root);
            assert!(!root.join("0.0.1").exists() && !root.join("0.0.1.lock").exists());
            assert!(root.join("0.0.2/ffmpeg").exists());
            assert!(root.join(crate::VERSION).join("ffmpeg").exists());
            drop(running);
            std::fs::remove_dir_all(&root)
        }
    }
}

/// Gets every tool ready, so that the first conversion does not wait for them.
pub fn prepare() {
    #[cfg(feature = "full")]
    extraction::prepare();
}

// ════════════════════════════════════════════════════════════════════════
//  HELPERS
// ════════════════════════════════════════════════════════════════════════
pub fn silent_cmd(program: PathBuf) -> Command {
    #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn get_tool(name: &str) -> PathBuf {
    #[cfg(feature = "full")]
    {
        if let Some(path) = extraction::tool(name) {
            return path;
        }
        crate::log_warn(&format!(
            "binaries: no bundled {name}, using the one of the system"
        ));
    }
    // Nothing bundled: search the system PATH first, and only fall back
    // to the Flatpak path if nothing was found.
    which::which(name).unwrap_or_else(|_| PathBuf::from(format!("/app/bin/{name}{EXT}")))
}

pub fn get_ffmpeg() -> PathBuf {
    get_tool("ffmpeg")
}
pub fn get_ffprobe() -> PathBuf {
    get_tool("ffprobe")
}
pub fn get_mkvpropedit() -> PathBuf {
    get_tool("mkvpropedit")
}
pub fn get_mkvmerge() -> PathBuf {
    get_tool("mkvmerge")
}
