use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

static TOOLS_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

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
//  INTEGRITY — SHA-256 of the embedded/extracted binaries
// ════════════════════════════════════════════════════════════════════════
#[cfg(feature = "full")]
fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(data);
    let result = hasher.finalize();
    result.iter().map(|b| format!("{:02x}", b)).collect()
}

// ════════════════════════════════════════════════════════════════════════
//  EXTRACTION
// ════════════════════════════════════════════════════════════════════════
pub fn extraire_deps() -> Result<(), String> {
    #[cfg(feature = "full")]
    {
        let temp_dir = std::env::temp_dir().join("oxytools_tools");
        crate::log_info(&format!(
            "binaries::extraire_deps | temp folder={:?}",
            temp_dir
        ));
        if !temp_dir.exists() {
            std::fs::create_dir_all(&temp_dir).map_err(|e| e.to_string())?;
        }

        // Restricts folder access to the process owner only.
        // Prevents another user of the machine from reading, replacing
        // or pre-creating the binaries before us (multi-user / TOCTOU).
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&temp_dir, std::fs::Permissions::from_mode(0o700))
                .map_err(|e| e.to_string())?;
        }

        let f = |name: &str, bytes: &[u8]| -> Result<(), String> {
            let path = temp_dir.join(name);
            let expected = sha256_hex(bytes);

            // Re-extract if missing OR if the content on disk no longer matches
            // the embedded binary (corruption, interrupted extraction, or file
            // replaced between two launches).
            let deja_valide = path.exists()
                && std::fs::read(&path)
                    .map(|existing| sha256_hex(&existing) == expected)
                    .unwrap_or(false);

            if !deja_valide {
                std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                        .map_err(|e| e.to_string())?;
                }
                crate::log_info(&format!("binaries::extraire_deps | extracted {}", name));
            } else {
                crate::log_info(&format!(
                    "binaries::extraire_deps | already present and verified {}",
                    name
                ));
            }

            // Final check: what is on disk must match exactly what is embedded
            // in the binary, otherwise refuse to use this file.
            let on_disk = std::fs::read(&path).map_err(|e| e.to_string())?;
            if sha256_hex(&on_disk) != expected {
                return Err(format!(
                    "binaries::extraire_deps | integrity check failed for {}",
                    name
                ));
            }
            Ok(())
        };
        #[cfg(target_os = "macos")]
        {
            std::fs::create_dir_all(temp_dir.join("libs")).map_err(|e| e.to_string())?;
            f("libs/libQt6Core.6.dylib", embedded::QT_CORE)?;
        }
        f(&format!("ffmpeg{EXT}"), embedded::FFMPEG)?;
        f(&format!("ffprobe{EXT}"), embedded::FFPROBE)?;
        f(&format!("mkvpropedit{EXT}"), embedded::MKVPROPEDIT)?;
        f(&format!("mkvmerge{EXT}"), embedded::MKVMERGE)?;
        TOOLS_DIR.set(Some(temp_dir)).ok();
        return Ok(());
    }
    #[allow(unreachable_code)]
    {
        crate::log_info(
            "binaries::extraire_deps | system mode (not bundled), binaries from PATH or /app/bin/",
        );
        TOOLS_DIR.set(None).ok();
        Ok(())
    }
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
    match TOOLS_DIR.get() {
        Some(Some(dir)) => dir.join(format!("{name}{EXT}")),
        // Non-bundled mode: search the system PATH first, and only fall back
        // to the Flatpak path if nothing was found.
        _ => which::which(name).unwrap_or_else(|_| PathBuf::from(format!("/app/bin/{name}"))),
    }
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

pub fn cleanup() {
    if let Some(Some(dir)) = TOOLS_DIR.get() {
        let _ = std::fs::remove_dir_all(dir);
    }
}
