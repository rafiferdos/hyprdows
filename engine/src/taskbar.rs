//! Hyprland style keeps the apps of every workspace on the taskbar and in Alt+Tab. That is an option of Windows (Settings >
//! System > Multitasking), kept in the registry, but Explorer only notices a change made through Windows' own settings
//! component. So the change goes through that component, in a short-lived process of its own (`--taskbar`): it is
//! undocumented, and must not be able to take the engine down.
//! What the user had before is kept in taskbar-backup.json until it is put back; the file exists exactly while we changed it.
use crate::config;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use windows::core::*;
use windows::Foundation::Collections::IVector;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};

const KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");
/// registry value and setting id; 0 = windows of all desktops, 1 or missing = only the current desktop
const OPTIONS: [(PCWSTR, &str); 2] = [(w!("VirtualDesktopTaskbarFilter"), "SystemSettings_VirtualDesktops_TaskbarFilter"), (w!("VirtualDesktopAltTabFilter"), "SystemSettings_VirtualDesktops_AltTabFilter")];

fn read(name: PCWSTR) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(HKEY_CURRENT_USER, KEY, name, RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)).is_ok().then_some(v) }
}
fn write(name: PCWSTR, v: Option<u32>) {
    unsafe {
        match v {
            Some(v) => { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, KEY, name, REG_DWORD.0, Some(&v as *const _ as *const _), 4); }
            None => { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, name); }
        }
    }
}
fn backup() -> PathBuf { config::dir().join("taskbar-backup.json") }

/// Follow the chosen style. Only acts when the style changed, so a later change in Windows' Settings is respected.
pub fn follow(hyprland: bool) {
    if !config::suffix().is_empty() || std::env::var_os("HYPRDOWS_RECORD").is_some() { return; } // dev runs never touch the user's taskbar
    static WANTED: AtomicBool = AtomicBool::new(false);
    WANTED.store(hyprland, Ordering::SeqCst);
    // a change takes some seconds: whoever comes next waits, and goes by what is wanted then
    std::thread::spawn(|| {
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock();
        let on = WANTED.load(Ordering::SeqCst);
        if on == backup().exists() { return; }
        if on { all() } else { restore() }
    });
}

fn all() {
    let had: [Option<u32>; 2] = OPTIONS.map(|o| read(o.0));
    // without a note of the old values there would be no way back
    if let Err(e) = std::fs::create_dir_all(config::dir()).and_then(|_| std::fs::write(backup(), serde_json::to_string(&had).unwrap())) { config::log(&format!("taskbar left alone, cannot save its old settings: {e}")); return; }
    change([0, 0]);
    config::log(&format!("taskbar and Alt+Tab show every workspace (before: {had:?})"));
}

/// Put back what was there before Hyprland style. Also used by the uninstaller (`--restore-taskbar`).
pub fn restore() {
    let Some(had) = std::fs::read_to_string(backup()).ok().and_then(|s| serde_json::from_str::<[Option<u32>; 2]>(&s).ok()) else { return };
    change(had.map(|v| v.unwrap_or(1)));
    for (o, v) in OPTIONS.iter().zip(had) { write(o.0, v); }
    let _ = std::fs::remove_file(backup());
    config::log(&format!("taskbar and Alt+Tab settings put back ({had:?})"));
}

fn change(to: [u32; 2]) {
    use std::os::windows::process::CommandExt;
    let run = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(["--taskbar", &to[0].to_string(), &to[1].to_string()]).creation_flags(0x0800_0000).status());
    if !run.is_ok_and(|s| s.success()) {
        config::log("Windows' settings component did not take the change: it will show after the next sign-in");
        for (o, v) in OPTIONS.iter().zip(to) { write(o.0, Some(v)); }
    }
}

unsafe fn slot(obj: *mut c_void, n: usize) -> usize { *((*(obj as *const *const usize)).add(n)) }

/// `--taskbar A B`: choose option A for the taskbar and B for Alt+Tab.
pub fn child(to: [u32; 2]) -> Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let lib = LoadLibraryExW(w!("SettingsHandlers_nt.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let f = GetProcAddress(lib, s!("GetSetting")).ok_or(Error::from_thread())?;
        let get_setting: extern "system" fn(*mut c_void, *mut *mut c_void, *mut c_void) -> HRESULT = std::mem::transmute(f);
        for ((_, id), to) in OPTIONS.iter().zip(to) {
            let id = HSTRING::from(*id); let mut p = std::ptr::null_mut();
            get_setting(std::mem::transmute_copy(&id), &mut p, std::ptr::null_mut()).ok()?;
            if p.is_null() { return Err(windows::Win32::Foundation::E_POINTER.into()); }
            let item = IUnknown::from_raw(p); let mut p = std::ptr::null_mut();
            item.query(&GUID::from_u128(0x40C037CC_D8BF_489E_8697_D66BAA3221BF), &mut p).ok()?; let item = IUnknown::from_raw(p); // ISettingItem
            let get: extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT = std::mem::transmute(slot(item.as_raw(), 13));
            let set: extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> HRESULT = std::mem::transmute(slot(item.as_raw(), 14));
            // the values are texts in the language of Windows: 0 = on all desktops, 1 = only on the desktop in use
            let mut p = std::ptr::null_mut(); let name = HSTRING::from("PossibleValues");
            get(item.as_raw(), std::mem::transmute_copy(&name), &mut p).ok()?;
            if p.is_null() { return Err(windows::Win32::Foundation::E_POINTER.into()); }
            let list: IVector<IInspectable> = IInspectable::from_raw(p).cast()?;
            if list.Size()? != 2 { return Err(windows::Win32::Foundation::E_UNEXPECTED.into()); }
            let name = HSTRING::from("Value");
            set(item.as_raw(), std::mem::transmute_copy(&name), list.GetAt(to.min(1))?.as_raw()).ok()?;
            std::mem::forget((item, list)); // the component still works on them in the background, and crashes if they are gone
        }
        // it is applied in the background: did it do what we think it does?
        let ok = (0..60).any(|_| { std::thread::sleep(std::time::Duration::from_millis(50)); OPTIONS.iter().zip(to).all(|(o, v)| read(o.0).unwrap_or(1) == v) });
        if !ok { return Err(windows::Win32::Foundation::E_UNEXPECTED.into()); }
        std::thread::sleep(std::time::Duration::from_millis(300)); // Explorer is told after the value is written
        // no orderly exit: unloading the component while its threads still run crashed one time in eight
        let _ = TerminateProcess(GetCurrentProcess(), 0);
        Ok(())
    }
}
