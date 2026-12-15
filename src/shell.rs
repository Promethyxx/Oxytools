use crate::app_state::{ModuleType, OxytoolsApp};
use crate::modules;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShellAction {
    Scrap,
    TagVu,
    TagNfo,
    TagPoster,
    TagFull,
    TagReset,
}

impl ShellAction {
    pub fn arg(self) -> &'static str {
        match self {
            ShellAction::Scrap => "--scrap",
            ShellAction::TagVu => "--tag-vu",
            ShellAction::TagNfo => "--tag-nfo",
            ShellAction::TagPoster => "--tag-poster",
            ShellAction::TagFull => "--tag-full",
            ShellAction::TagReset => "--tag-reset",
        }
    }

    fn from_arg(s: &str) -> Option<Self> {
        match s {
            "--scrap" => Some(ShellAction::Scrap),
            "--tag-vu" => Some(ShellAction::TagVu),
            "--tag-nfo" => Some(ShellAction::TagNfo),
            "--tag-poster" => Some(ShellAction::TagPoster),
            "--tag-full" => Some(ShellAction::TagFull),
            "--tag-reset" => Some(ShellAction::TagReset),
            _ => None,
        }
    }

    fn queue_name(self) -> &'static str {
        match self {
            ShellAction::Scrap => "scrap",
            ShellAction::TagVu => "tag_vu",
            ShellAction::TagNfo => "tag_nfo",
            ShellAction::TagPoster => "tag_poster",
            ShellAction::TagFull => "tag_full",
            ShellAction::TagReset => "tag_reset",
        }
    }
}

pub enum Launch {
    Normal,
    Exit,
    Scrap(Vec<PathBuf>),
    Tag(ShellAction, Vec<PathBuf>),
}

pub fn launch_from_args() -> Launch {
    let mut args = std::env::args_os().skip(1);
    let Some(first) = args.next() else {
        return Launch::Normal;
    };
    let Some(action) = first.to_str().and_then(ShellAction::from_arg) else {
        return Launch::Normal;
    };
    let paths: Vec<PathBuf> = args.map(PathBuf::from).collect();
    if paths.is_empty() {
        return Launch::Normal;
    }
    match gather(action, &paths) {
        Some(files) if !files.is_empty() => {
            if action == ShellAction::Scrap {
                Launch::Scrap(files)
            } else {
                Launch::Tag(action, files)
            }
        }
        _ => Launch::Exit,
    }
}

fn spool_dir() -> PathBuf {
    std::env::temp_dir().join("oxytools_shell")
}

pub(crate) fn gather(action: ShellAction, paths: &[PathBuf]) -> Option<Vec<PathBuf>> {
    match try_gather(action, paths) {
        Ok(result) => result,
        Err(_) => Some(expand(paths.to_vec())),
    }
}

fn try_gather(action: ShellAction, paths: &[PathBuf]) -> std::io::Result<Option<Vec<PathBuf>>> {
    let dir = spool_dir();
    std::fs::create_dir_all(&dir)?;
    let queue = dir.join(format!("{}.queue", action.queue_name()));
    let lock = dir.join(format!("{}.lock", action.queue_name()));
    let mut chunk = String::new();
    for p in paths {
        chunk.push_str(&p.to_string_lossy());
        chunk.push('\n');
    }
    let mut f = OpenOptions::new().create(true).append(true).open(&queue)?;
    f.write_all(chunk.as_bytes())?;
    drop(f);
    if !acquire(&lock) {
        return Ok(None);
    }
    let mut all: Vec<PathBuf> = Vec::new();
    loop {
        wait_quiet(&queue);
        all.extend(take(&queue, &dir));
        let _ = std::fs::remove_file(&lock);
        if !queue.exists() || !acquire(&lock) {
            break;
        }
    }
    Ok(Some(expand(all)))
}

fn acquire(lock: &Path) -> bool {
    for _ in 0..2 {
        if OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(lock)
            .is_ok()
        {
            return true;
        }
        let stale = std::fs::metadata(lock)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|d| d > Duration::from_secs(120));
        if !stale {
            return false;
        }
        let _ = std::fs::remove_file(lock);
    }
    false
}

fn queue_len(queue: &Path) -> u64 {
    std::fs::metadata(queue).map(|m| m.len()).unwrap_or(0)
}

fn wait_quiet(queue: &Path) {
    let start = Instant::now();
    let mut last = queue_len(queue);
    let mut stable_since = Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(100));
        let now = queue_len(queue);
        if now != last {
            last = now;
            stable_since = Instant::now();
        } else if stable_since.elapsed() >= Duration::from_millis(1000) {
            break;
        }
    }
}

fn take(queue: &Path, dir: &Path) -> Vec<PathBuf> {
    let taken = dir.join(format!("{}.taken", std::process::id()));
    if std::fs::rename(queue, &taken).is_err() {
        return Vec::new();
    }
    let text = std::fs::read_to_string(&taken).unwrap_or_default();
    let _ = std::fs::remove_file(&taken);
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(PathBuf::from)
        .collect()
}

fn is_mkv(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mkv"))
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let is_extras = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case("Extras"));
                if !is_extras {
                    walk(&p, out);
                }
            } else if is_mkv(&p) {
                out.push(p);
            }
        }
    }
}

fn expand(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            walk(&p, &mut out);
        } else if is_mkv(&p) && p.exists() {
            out.push(p);
        }
    }
    out.sort();
    out.dedup();
    out
}

impl OxytoolsApp {
    pub(crate) fn open_scrap(&mut self, files: Vec<PathBuf>) {
        self.module_actif = ModuleType::Scrapper;
        self.current_stem = files
            .first()
            .and_then(|p| p.file_stem())
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        *self.status.lock().unwrap_or_else(|e| e.into_inner()) = self
            .lang
            .files_loaded
            .replace("{}", &files.len().to_string());
        self.current_files = files;
    }
}

pub fn run_tag(action: ShellAction, files: &[PathBuf], lang_id: &str) {
    for path in files {
        let nfo = path.with_extension("nfo");
        let result: Result<(), String> = match action {
            ShellAction::TagVu => modules::tag::marquer_vu(path, &nfo, lang_id),
            ShellAction::TagNfo => modules::tag::appliquer_tags(path, &nfo),
            ShellAction::TagPoster => modules::tag::ajouter_images_mkv(path),
            ShellAction::TagReset => modules::tag::supprimer_tous_tags(path),
            _ => {
                let r_nfo = modules::tag::appliquer_tags(path, &nfo);
                let r_poster = modules::tag::ajouter_images_mkv(path);
                r_nfo.and(r_poster)
            }
        };
        if let Err(e) = result {
            crate::log_error(&format!("{:?}: {}", path, e));
        }
    }
}

#[cfg(windows)]
const ROOTS: [&str; 2] = [
    r"Software\Classes\SystemFileAssociations\.mkv\shell\Oxytools",
    r"Software\Classes\Directory\shell\Oxytools",
];

#[cfg(windows)]
const APP_KEY: &str = r"Software\Oxytools";

#[cfg(windows)]
const MODERN_VALUE: &str = "ModernMenu";

#[cfg(windows)]
const PACKAGE_NAME: &str = "Promethyxx.Oxytools";

#[cfg(windows)]
fn current_exe() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(PathBuf::from(
        exe.to_string_lossy().trim_start_matches(r"\\?\"),
    ))
}

#[cfg(windows)]
fn launch_path(exe: &Path) -> PathBuf {
    if exe
        .to_string_lossy()
        .to_ascii_lowercase()
        .contains(r"\windowsapps\")
        && let Some(base) = std::env::var_os("LOCALAPPDATA")
    {
        return PathBuf::from(base)
            .join("Microsoft")
            .join("WindowsApps")
            .join("Oxytools.exe");
    }
    exe.to_path_buf()
}

#[cfg(windows)]
fn modern_package() -> Option<(PathBuf, PathBuf)> {
    let exe = current_exe().ok()?;
    if !exe.file_name()?.eq_ignore_ascii_case("Oxytools.exe") {
        return None;
    }
    let dir = exe.parent()?.to_path_buf();
    let msix = dir.join("oxytools_shell.msix");
    (msix.is_file() && dir.join("oxytools_shell.dll").is_file()).then_some((msix, dir))
}

#[cfg(windows)]
fn powershell(script: &str) -> Result<(), String> {
    let output = modules::binaries::silent_cmd(PathBuf::from("powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("$ErrorActionPreference = 'Stop'; {}", script))
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
    }
}

#[cfg(windows)]
fn quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "''"))
}

#[cfg(windows)]
fn classic_installed() -> bool {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(ROOTS[0])
        .is_ok()
}

#[cfg(windows)]
fn modern_installed() -> bool {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(APP_KEY)
        .and_then(|k| k.get_value::<String, _>(MODERN_VALUE))
        .is_ok()
}

#[cfg(windows)]
pub fn is_installed() -> bool {
    classic_installed() || modern_installed()
}

#[cfg(windows)]
pub fn refresh(lang: &crate::lang::Lang) -> Result<(), String> {
    if classic_installed() {
        install_classic(lang)
    } else {
        Ok(())
    }
}

#[cfg(windows)]
pub fn install(lang: &crate::lang::Lang) -> Result<(), String> {
    let Some((msix, dir)) = modern_package() else {
        return install_classic(lang);
    };
    let script = format!(
        "Add-AppxPackage -Path {} -ExternalLocation {} -ForceUpdateFromAnyVersion",
        quote(&msix),
        quote(&dir)
    );
    if let Err(e) = powershell(&script) {
        install_classic(lang)?;
        return Err(e);
    }
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(APP_KEY)
        .map_err(|e| e.to_string())?;
    key.set_value(MODERN_VALUE, &dir.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())?;
    uninstall_classic()
}

#[cfg(windows)]
pub fn uninstall() -> Result<(), String> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    if modern_installed() {
        powershell(&format!(
            "Get-AppxPackage -Name {} | Remove-AppxPackage",
            PACKAGE_NAME
        ))?;
        RegKey::predef(HKEY_CURRENT_USER)
            .delete_subkey_all(APP_KEY)
            .map_err(|e| e.to_string())?;
    }
    uninstall_classic()
}

#[cfg(windows)]
fn install_classic(lang: &crate::lang::Lang) -> Result<(), String> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let real_exe = current_exe()?;
    let exe = real_exe.to_string_lossy().into_owned();
    let launcher = launch_path(&real_exe).to_string_lossy().into_owned();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let items = [
        ("1scrap", lang.shell_scrap, ShellAction::Scrap),
        ("2tag_vu", lang.shell_tag_vu, ShellAction::TagVu),
        ("3tag_nfo", lang.shell_tag_nfo, ShellAction::TagNfo),
        ("4tag_poster", lang.shell_tag_poster, ShellAction::TagPoster),
        ("5tag_full", lang.shell_tag_full, ShellAction::TagFull),
        ("6tag_reset", lang.shell_tag_reset, ShellAction::TagReset),
    ];
    for root in ROOTS {
        let _ = hkcu.delete_subkey_all(root);
        let (key, _) = hkcu.create_subkey(root).map_err(|e| e.to_string())?;
        key.set_value("MUIVerb", &"Oxytools")
            .map_err(|e| e.to_string())?;
        key.set_value("Icon", &format!("\"{}\",0", exe))
            .map_err(|e| e.to_string())?;
        key.set_value("SubCommands", &"")
            .map_err(|e| e.to_string())?;
        key.set_value("MultiSelectModel", &"Player")
            .map_err(|e| e.to_string())?;
        for (id, label, action) in &items {
            let (sub, _) = hkcu
                .create_subkey(format!(r"{}\shell\{}", root, id))
                .map_err(|e| e.to_string())?;
            sub.set_value("MUIVerb", label).map_err(|e| e.to_string())?;
            sub.set_value("MultiSelectModel", &"Player")
                .map_err(|e| e.to_string())?;
            let (cmd, _) = hkcu
                .create_subkey(format!(r"{}\shell\{}\command", root, id))
                .map_err(|e| e.to_string())?;
            cmd.set_value("", &format!("\"{}\" {} \"%1\"", launcher, action.arg()))
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(windows)]
fn uninstall_classic() -> Result<(), String> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for root in ROOTS {
        match hkcu.delete_subkey_all(root) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}
