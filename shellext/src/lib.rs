#![cfg(windows)]
#![allow(non_snake_case)]

#[allow(dead_code)]
#[path = "../../src/lang.rs"]
mod lang;

use std::ffi::{OsString, c_void};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_INVALIDARG, E_NOTIMPL, E_POINTER, HMODULE,
    S_FALSE, S_OK,
};
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx, IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows::Win32::UI::Shell::{
    ECF_DEFAULT, ECF_HASSUBCOMMANDS, ECS_ENABLED, IEnumExplorerCommand, IEnumExplorerCommand_Impl,
    IExplorerCommand, IExplorerCommand_Impl, IShellItemArray, SHStrDupW, SIGDN_FILESYSPATH,
};
use windows_core::{
    BOOL, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, PWSTR, Ref, Result, implement,
};

const CLSID_OXYTOOLS: GUID = GUID::from_u128(0x7CEA5172A87747219FB3843F46E59E14);
const MAX_ARGS_LEN: usize = 30_000;

type Label = fn(&lang::Lang) -> &'static str;

const ITEMS: [(&str, Label); 6] = [
    ("--scrap", |l| l.shell_scrap),
    ("--tag-vu", |l| l.shell_tag_vu),
    ("--tag-nfo", |l| l.shell_tag_nfo),
    ("--tag-poster", |l| l.shell_tag_poster),
    ("--tag-full", |l| l.shell_tag_full),
    ("--tag-reset", |l| l.shell_tag_reset),
];

fn module_dir() -> Option<PathBuf> {
    let mut module = HMODULE::default();
    let mut buffer = vec![0u16; 32_768];
    let len = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            PCWSTR(module_dir as *const () as *const u16),
            &mut module,
        )
        .ok()?;
        GetModuleFileNameW(Some(module), &mut buffer) as usize
    };
    if len == 0 {
        return None;
    }
    PathBuf::from(OsString::from_wide(&buffer[..len]))
        .parent()
        .map(PathBuf::from)
}

fn exe_path() -> Option<PathBuf> {
    module_dir().map(|d| d.join("Oxytools.exe"))
}

fn read_settings(dir: &std::path::Path) -> Option<toml::Table> {
    std::fs::read_to_string(dir.join("settings.toml"))
        .ok()?
        .parse()
        .ok()
}

fn app_value(table: &toml::Table, key: &str) -> Option<String> {
    table.get("app")?.get(key)?.as_str().map(str::to_string)
}

fn current_lang() -> &'static lang::Lang {
    let beside = module_dir().and_then(|d| read_settings(&d.join("oxytools_config")));
    let user = || {
        let base = std::env::var_os("LOCALAPPDATA")?;
        read_settings(&PathBuf::from(base).join("Oxytools"))
    };
    let id = beside.or_else(user).and_then(|bootstrap| {
        app_value(&bootstrap, "config_dir")
            .and_then(|custom| read_settings(std::path::Path::new(&custom)))
            .and_then(|t| app_value(&t, "lang"))
            .or_else(|| app_value(&bootstrap, "lang"))
    });
    id.map_or_else(lang::english, |id| lang::get(&id).0)
}

fn dup(text: &str) -> Result<PWSTR> {
    unsafe { SHStrDupW(&HSTRING::from(text)) }
}

fn selected_paths(items: &IShellItemArray) -> Result<Vec<OsString>> {
    let count = unsafe { items.GetCount()? };
    let mut paths = Vec::with_capacity(count as usize);
    for i in 0..count {
        unsafe {
            let item = items.GetItemAt(i)?;
            let Ok(name) = item.GetDisplayName(SIGDN_FILESYSPATH) else {
                continue;
            };
            paths.push(OsString::from_wide(name.as_wide()));
            CoTaskMemFree(Some(name.0 as *const c_void));
        }
    }
    Ok(paths)
}

fn launch(arg: &str, paths: &[OsString]) {
    let Some(exe) = exe_path() else { return };
    let mut start = 0;
    while start < paths.len() {
        let mut len = 0;
        let mut end = start;
        while end < paths.len() {
            let next = paths[end].encode_wide().count() + 3;
            if end > start && len + next > MAX_ARGS_LEN {
                break;
            }
            len += next;
            end += 1;
        }
        let _ = std::process::Command::new(&exe)
            .arg(arg)
            .args(&paths[start..end])
            .spawn();
        start = end;
    }
}

#[implement(IExplorerCommand)]
struct Command {
    item: Option<usize>,
}

impl IExplorerCommand_Impl for Command_Impl {
    fn GetTitle(&self, _items: Ref<IShellItemArray>) -> Result<PWSTR> {
        match self.item {
            Some(i) => dup(ITEMS[i].1(current_lang())),
            None => dup("Oxytools"),
        }
    }

    fn GetIcon(&self, _items: Ref<IShellItemArray>) -> Result<PWSTR> {
        match (self.item, exe_path()) {
            (None, Some(exe)) => dup(&format!("{},0", exe.display())),
            _ => Err(E_NOTIMPL.into()),
        }
    }

    fn GetToolTip(&self, _items: Ref<IShellItemArray>) -> Result<PWSTR> {
        Err(E_NOTIMPL.into())
    }

    fn GetCanonicalName(&self) -> Result<GUID> {
        Ok(GUID::zeroed())
    }

    fn GetState(&self, _items: Ref<IShellItemArray>, _ok_to_be_slow: BOOL) -> Result<u32> {
        Ok(ECS_ENABLED.0 as u32)
    }

    fn Invoke(&self, items: Ref<IShellItemArray>, _context: Ref<IBindCtx>) -> Result<()> {
        if let Some(i) = self.item {
            launch(ITEMS[i].0, &selected_paths(items.ok()?)?);
        }
        Ok(())
    }

    fn GetFlags(&self) -> Result<u32> {
        Ok(match self.item {
            Some(_) => ECF_DEFAULT.0 as u32,
            None => ECF_HASSUBCOMMANDS.0 as u32,
        })
    }

    fn EnumSubCommands(&self) -> Result<IEnumExplorerCommand> {
        match self.item {
            Some(_) => Err(E_NOTIMPL.into()),
            None => Ok(SubCommands {
                next: AtomicUsize::new(0),
            }
            .into()),
        }
    }
}

#[implement(IEnumExplorerCommand)]
struct SubCommands {
    next: AtomicUsize,
}

impl IEnumExplorerCommand_Impl for SubCommands_Impl {
    fn Next(
        &self,
        count: u32,
        commands: *mut Option<IExplorerCommand>,
        fetched: *mut u32,
    ) -> HRESULT {
        if commands.is_null() {
            return E_POINTER;
        }
        let mut done = 0;
        while done < count {
            let i = self.next.load(Ordering::SeqCst);
            if i >= ITEMS.len() {
                break;
            }
            self.next.store(i + 1, Ordering::SeqCst);
            unsafe {
                commands
                    .add(done as usize)
                    .write(Some(Command { item: Some(i) }.into()))
            };
            done += 1;
        }
        if !fetched.is_null() {
            unsafe { fetched.write(done) };
        }
        if done == count { S_OK } else { S_FALSE }
    }

    fn Skip(&self, count: u32) -> Result<()> {
        self.next.fetch_add(count as usize, Ordering::SeqCst);
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        self.next.store(0, Ordering::SeqCst);
        Ok(())
    }

    fn Clone(&self) -> Result<IEnumExplorerCommand> {
        Ok(SubCommands {
            next: AtomicUsize::new(self.next.load(Ordering::SeqCst)),
        }
        .into())
    }
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let command: IExplorerCommand = Command { item: None }.into();
        unsafe { command.query(iid, object).ok() }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn DllGetClassObject(
    clsid: *const GUID,
    iid: *const GUID,
    object: *mut *mut c_void,
) -> HRESULT {
    if clsid.is_null() || iid.is_null() || object.is_null() {
        return E_INVALIDARG;
    }
    unsafe {
        object.write(std::ptr::null_mut());
        if *clsid != CLSID_OXYTOOLS {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IClassFactory = Factory.into();
        factory.query(iid, object)
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}
