#![windows_subsystem = "windows"]
mod anim;
mod audio;
mod config;
mod ipc;
mod vd;
mod worker;

use config::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use worker::{Cmd, PAUSED, TRAY_HWND};

// ---------- autostart ----------
pub fn set_autostart(on: bool) {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"), Some(0), KEY_SET_VALUE, &mut k).is_err() { return; }
        if on {
            if let Ok(exe) = std::env::current_exe() {
                let v: Vec<u16> = format!("\"{}\"", exe.display()).encode_utf16().chain(std::iter::once(0)).collect();
                let _ = RegSetValueExW(k, w!("Hyprdows"), None, REG_SZ, Some(std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2)));
            }
        } else { let _ = RegDeleteValueW(k, w!("Hyprdows")); }
        let _ = RegCloseKey(k);
    }
}

// ---------- keyboard hook ----------
struct Binding { mods: u8, vk: u32, cmd: Cmd }
static BINDINGS: Mutex<Vec<Binding>> = Mutex::new(Vec::new());
static HELD: Mutex<Vec<u32>> = Mutex::new(Vec::new()); // swallowed keys still down
// modifier state tracked from the hook's own events (GetAsyncKeyState can lag when keys arrive back to back)
static TRACK: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static MASKED: AtomicBool = AtomicBool::new(false);
/// marks our own injected keys so the hook ignores them (other injected input, e.g. remappers, still works)
const MAGIC: usize = 0x4859_5052;

pub fn load_bindings(c: &Config) {
    let mut v = vec![];
    for s in &c.shortcuts {
        let Some((mods, vk)) = parse_keys(&s.keys) else { continue };
        let a = s.action.as_str();
        let n = a.split(':').nth(1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(1).saturating_sub(1);
        let cmd = match a.split(':').next().unwrap_or("") {
            "goto" if n < c.desktops as usize => Cmd::Goto(n), "move" if n < c.desktops as usize => Cmd::Move(n),
            "last" => Cmd::Last, "pin" => Cmd::Pin, "next" => Cmd::Next, "prev" => Cmd::Prev, _ => continue,
        };
        v.push(Binding { mods, vk, cmd });
    }
    *BINDINGS.lock().unwrap() = v;
}

fn down(vk: i32) -> bool { TRACK[vk as usize].load(Ordering::SeqCst) || unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 } }
fn any(a: i32, b: i32) -> bool { down(a) || down(b) }

/// Inject an unassigned key while Win is held so releasing Win does not open the Start menu.
fn mask_start() {
    if MASKED.swap(true, Ordering::SeqCst) { return; }
    let k = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: f, dwExtraInfo: MAGIC, ..Default::default() } } };
    unsafe { SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32); }
}

unsafe extern "system" fn ll_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        if k.dwExtraInfo != MAGIC {
            let is_down = wp.0 as u32 == WM_KEYDOWN || wp.0 as u32 == WM_SYSKEYDOWN;
            let vk = k.vkCode;
            if vk < 256 { TRACK[vk as usize].store(is_down, Ordering::SeqCst); }
            if vk == 0x5B || vk == 0x5C {
                if is_down { if !WIN_DOWN.swap(true, Ordering::SeqCst) { MASKED.store(false, Ordering::SeqCst); if !PAUSED.load(Ordering::SeqCst) { worker::send(Cmd::Warm); } } } else { WIN_DOWN.store(false, Ordering::SeqCst); }
            } else if is_down {
                if HELD.lock().unwrap().contains(&vk) { return LRESULT(1); } // swallow auto-repeat
                if !PAUSED.load(Ordering::SeqCst) {
                    let mods = (if down(0x5B) || down(0x5C) { config::MOD_WIN } else { 0 }) | (if any(0xA0, 0xA1) || down(0x10) { config::MOD_SHIFT } else { 0 }) | (if any(0xA2, 0xA3) || down(0x11) { config::MOD_CTRL } else { 0 }) | (if any(0xA4, 0xA5) || down(0x12) { config::MOD_ALT } else { 0 });
                    let hit = BINDINGS.lock().unwrap().iter().find(|b| b.vk == vk && b.mods == mods).map(|b| b.cmd.clone());
                    if let Some(c) = hit { HELD.lock().unwrap().push(vk); mask_start(); worker::send(c); return LRESULT(1); }
                }
            } else {
                let mut h = HELD.lock().unwrap();
                if let Some(i) = h.iter().position(|&x| x == vk) { h.remove(i); return LRESULT(1); }
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

// ---------- tray ----------
const WM_TRAY: u32 = WM_APP + 1;
const WM_TRAYNUM: u32 = WM_APP + 2;

fn make_icon(n: usize) -> HICON {
    unsafe {
        let sdc = GetDC(None); let mdc = CreateCompatibleDC(Some(sdc));
        let bmp = CreateCompatibleBitmap(sdc, 32, 32); let mask = CreateBitmap(32, 32, 1, 1, None);
        let old = SelectObject(mdc, bmp.into());
        let br = CreateSolidBrush(COLORREF(0x00B06020));
        let mut rc = RECT { left: 0, top: 0, right: 32, bottom: 32 }; FillRect(mdc, &rc, br);
        let font = CreateFontW(-28, 0, 0, 0, 700, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), FONT_QUALITY(4), 0, w!("Segoe UI"));
        let of = SelectObject(mdc, font.into()); SetBkMode(mdc, TRANSPARENT); SetTextColor(mdc, COLORREF(0xFFFFFF));
        let mut t: Vec<u16> = n.to_string().encode_utf16().collect();
        DrawTextW(mdc, &mut t, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(mdc, of); SelectObject(mdc, old);
        let ii = ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: bmp };
        let icon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(bmp.into()); let _ = DeleteObject(mask.into()); let _ = DeleteObject(font.into()); let _ = DeleteObject(br.into());
        let _ = DeleteDC(mdc); ReleaseDC(None, sdc);
        icon
    }
}

fn tray_data(h: HWND) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() };
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; d.uCallbackMessage = WM_TRAY; d
}

fn open_app() {
    if let Ok(exe) = std::env::current_exe() {
        let app = exe.with_file_name("Hyprdows.exe");
        if app.exists() { let _ = std::process::Command::new(app).spawn(); }
    }
}

unsafe extern "system" fn tray_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TRAYNUM => {
            let mut d = tray_data(h); let old = d.hIcon; d.hIcon = make_icon(w.0);
            let tip: Vec<u16> = format!("Hyprdows - Desktop {}", w.0).encode_utf16().collect(); d.szTip[..tip.len()].copy_from_slice(&tip);
            if !Shell_NotifyIconW(NIM_MODIFY, &d).as_bool() { let _ = Shell_NotifyIconW(NIM_ADD, &d); }
            let _ = old; let _ = DestroyIcon(d.hIcon);
            LRESULT(0)
        }
        WM_TRAY if (l.0 as u32 == WM_RBUTTONUP) || (l.0 as u32 == WM_CONTEXTMENU) => {
            let menu = CreatePopupMenu().unwrap();
            let paused = PAUSED.load(Ordering::SeqCst);
            let _ = AppendMenuW(menu, MF_STRING, 1, w!("Open Hyprdows"));
            let _ = AppendMenuW(menu, if paused { MF_STRING | MF_CHECKED } else { MF_STRING }, 2, w!("Pause hotkeys"));
            let _ = AppendMenuW(menu, MF_STRING, 3, w!("Reload config"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, 4, w!("Exit"));
            let mut p = POINT::default(); let _ = GetCursorPos(&mut p); let _ = SetForegroundWindow(h);
            let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, Some(0), h, None).0;
            let _ = DestroyMenu(menu);
            match id { 1 => open_app(), 2 => { PAUSED.store(!paused, Ordering::SeqCst); } 3 => { let c = Config::load(); load_bindings(&c); worker::send(Cmd::Reload); } 4 => { let mut d = tray_data(h); let _ = Shell_NotifyIconW(NIM_DELETE, &mut d); std::process::exit(0); } _ => {} }
            LRESULT(0)
        }
        WM_TRAY if l.0 as u32 == WM_LBUTTONDBLCLK => { open_app(); LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// ---------- self test ----------
fn selftest() -> i32 {
    use std::io::Write;
    let mut log = std::fs::File::create(std::env::current_exe().unwrap().with_file_name("selftest.log")).unwrap();
    let mut fails = 0;
    let mut check = |name: &str, ok: bool, extra: String| { if !ok { fails += 1; } let l = format!("{} {name} {extra}", if ok { "PASS" } else { "FAIL" }); println!("{l}"); let _ = writeln!(log, "{l}"); };
    let mut cfg = Config::default(); cfg.sound.volume = 0.2;
    let mut w = match worker::Worker::new(cfg) { Ok(w) => w, Err(e) => { println!("FAIL init {e}"); return 1; } };
    check("interfaces", true, String::new());
    check("animator", w.has_animator(), String::new());
    check("audio", w.has_audio(), String::new());
    let start = w.vd.current().unwrap();
    w.vd.ensure_count(3).unwrap();
    let cnt = w.vd.count().unwrap(); check("3+ desktops", cnt >= 3, format!("count={cnt}"));
    let a = if start == 0 { 2 } else { 0 };
    let t = std::time::Instant::now();
    w.go_pub(a).unwrap();
    check("custom animated switch through intermediate", w.vd.current().unwrap() == a && t.elapsed().as_millis() > 150, format!("{}->{} in {:?}, fps~{:.0}", start, a, t.elapsed(), w.last_fps));
    check("animation frame rate", w.last_fps >= 30.0, format!("{:.0} fps", w.last_fps));
    w.go_pub(a).unwrap(); // same desktop -> back-and-forth
    check("back-and-forth", w.vd.current().unwrap() == start, String::new());
    let mut c2 = w.cfg.clone(); c2.animation.mode = "native".into(); w.cfg = c2; w.go_pub(a).unwrap(); w.go_pub(start).unwrap();
    check("native mode switch", w.vd.current().unwrap() == start, String::new());
    let mut c3 = w.cfg.clone(); c3.animation.mode = "off".into(); w.cfg = c3; w.go_pub(a).unwrap(); w.go_pub(start).unwrap();
    check("instant mode switch", w.vd.current().unwrap() == start, String::new());
    println!("{}", if fails == 0 { "ALL PASS" } else { "FAILED" });
    let _ = writeln!(log, "{}", if fails == 0 { "ALL PASS" } else { "FAILED" });
    fails
}

fn main() {
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    if std::env::args().any(|a| a == "--selftest") { std::process::exit(selftest()); }
    unsafe {
        let _m = CreateMutexW(None, true, w!("Local\\HyprdowsEngine")).ok();
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let cfg = Config::load();
        if !std::path::Path::new(&config::path()).exists() { cfg.save(); }
        set_autostart(cfg.autostart);
        load_bindings(&cfg);
        let (tx, rx) = mpsc::channel(); worker::init_tx(tx);
        let c2 = cfg.clone();
        std::thread::spawn(move || match worker::Worker::new(c2) { Ok(w) => w.run(rx), Err(e) => { eprintln!("engine init failed: {e}"); } });
        ipc::start();
        // tray window + hook live on this thread
        let hi = GetModuleHandleW(None).unwrap();
        let cls = w!("HyprdowsTray");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tray_proc), hInstance: hi.into(), lpszClassName: cls, ..Default::default() });
        let hw = CreateWindowExW(WINDOW_EX_STYLE(0), cls, w!("Hyprdows"), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(hi.into()), None).unwrap();
        TRAY_HWND.store(hw.0 as isize, Ordering::SeqCst);
        let mut d = tray_data(hw); d.hIcon = make_icon(1); let _ = Shell_NotifyIconW(NIM_ADD, &d);
        let _hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_proc), Some(hi.into()), 0).expect("keyboard hook");
        // config file watcher: reload bindings when the app saves
        std::thread::spawn(|| { let mut last = std::fs::metadata(config::path()).and_then(|m| m.modified()).ok();
            loop { std::thread::sleep(std::time::Duration::from_millis(500)); let m = std::fs::metadata(config::path()).and_then(|m| m.modified()).ok();
                if m != last { last = m; let c = Config::load(); load_bindings(&c); worker::send(Cmd::Reload); } } });
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
}
