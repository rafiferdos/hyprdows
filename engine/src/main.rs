#![windows_subsystem = "windows"]
mod anim;
mod audio;
mod config;
mod conflicts;
mod curves;
mod fx;
mod input;
mod ipc;
mod osd;
mod vd;
mod worker;

use config::*;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use worker::{Cmd, PAUSED, TRAY_HWND};

// ---------- autostart ----------
pub fn set_autostart(on: bool) {
    if std::env::var_os("HYPRDOWS_RECORD").is_some() || !config::suffix().is_empty() { return; } // recording/dev runs must never touch the user's startup entry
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

// ---------- tray ----------
static TASKBAR_MSG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static LAST_TRAY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
const WM_TRAY: u32 = WM_APP + 1;
const WM_TRAYNUM: u32 = WM_APP + 2;

fn make_icon(n: usize) -> HICON {
    unsafe {
        let sdc = GetDC(None); let mdc = CreateCompatibleDC(Some(sdc));
        // a DIB section, so alpha can be set by hand: GDI leaves it unreliable and Windows then draws holes
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: 32, biHeight: -32, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(sdc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default(); let mask = CreateBitmap(32, 32, 1, 1, None);
        let old = SelectObject(mdc, bmp.into());
        let br = CreateSolidBrush(COLORREF(0x0096A310)); let coral = CreateSolidBrush(COLORREF(0x00457AFF)); // BGR
        let mut rc = RECT { left: 0, top: 0, right: 32, bottom: 32 }; FillRect(mdc, &rc, br);
        let bar = RECT { left: 4, top: 26, right: 28, bottom: 30 }; FillRect(mdc, &bar, coral);
        rc.bottom = 27;
        let font = CreateFontW(-27, 0, 0, 0, 700, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), FONT_QUALITY(4), 0, w!("Segoe UI"));
        let of = SelectObject(mdc, font.into()); SetBkMode(mdc, TRANSPARENT); SetTextColor(mdc, COLORREF(0xFFFFFF));
        let mut t: Vec<u16> = n.to_string().encode_utf16().collect();
        DrawTextW(mdc, &mut t, &mut rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        SelectObject(mdc, of); SelectObject(mdc, old);
        let _ = GdiFlush();
        if !bits.is_null() { for p in std::slice::from_raw_parts_mut(bits as *mut u32, 32 * 32) { *p |= 0xFF00_0000; } }
        let ii = ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: bmp };
        let icon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(bmp.into()); let _ = DeleteObject(mask.into()); let _ = DeleteObject(font.into()); let _ = DeleteObject(br.into()); let _ = DeleteObject(coral.into());
        let _ = DeleteDC(mdc); ReleaseDC(None, sdc);
        icon
    }
}

fn tray_data(h: HWND) -> NOTIFYICONDATAW {
    let mut d = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() };
    d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; d.uCallbackMessage = WM_TRAY; d
}

unsafe extern "system" fn tray_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TRAYNUM => {
            LAST_TRAY.store(w.0, Ordering::SeqCst);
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
            match id { 1 => worker::send(Cmd::FocusApp), 2 => { PAUSED.store(!paused, Ordering::SeqCst); } 3 => { worker::send(Cmd::Reload); } 4 => { let mut d = tray_data(h); let _ = Shell_NotifyIconW(NIM_DELETE, &mut d); std::process::exit(0); } _ => {} }
            LRESULT(0)
        }
        WM_TRAY if l.0 as u32 == WM_LBUTTONDBLCLK => { worker::send(Cmd::FocusApp); LRESULT(0) }
        // Explorer restarted: its tray is empty, add our icon again
        _ if m != 0 && m == TASKBAR_MSG.load(Ordering::SeqCst) => {
            config::log("taskbar recreated, re-adding tray icon");
            tray_proc(h, WM_TRAYNUM, WPARAM(LAST_TRAY.load(Ordering::SeqCst)), LPARAM(0))
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe extern "system" fn on_window(_: HWINEVENTHOOK, _: u32, h: HWND, id_object: i32, id_child: i32, _: u32, _: u32) {
    if id_object == 0 && id_child == 0 && worker::HAS_RULES.load(Ordering::Relaxed) && GetAncestor(h, GA_ROOT) == h { worker::send(Cmd::Place(h.0 as isize)); }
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

    // smoothness gates, with every desktop already seen once
    let hz = unsafe { let dc = GetDC(None); let hz = GetDeviceCaps(Some(dc), VREFRESH); ReleaseDC(None, dc); hz.max(30) };
    let frame_ms = 1000.0 / hz as f32;
    for n in [0, 1, 2, start] { w.go_exact(n).unwrap(); }
    let (mut first, mut gap, mut frames) = (0f32, 0f32, u32::MAX);
    let (_, seen) = on_screen(&mut w, 6, |w| for n in [a, start, a, start] { std::thread::sleep(std::time::Duration::from_millis(300)); w.go_exact(n).unwrap(); first = first.max(w.last_stats.first_motion_ms); gap = gap.max(w.last_stats.worst_gap_ms); frames = frames.min(w.last_stats.frames); });
    check("motion starts quickly", first > 0.0 && first < 60.0, format!("worst first motion {first:.0} ms"));
    check("no dropped frames", frames > 3 && gap < 2.5 * frame_ms && seen < 2.5 * frame_ms, format!("worst gap {gap:.1} ms, on screen {seen:.1} ms, at {hz} Hz, min {frames} frames"));

    // a second switch arriving mid-slide continues from the picture on screen
    worker::SWITCHES.store(1, Ordering::SeqCst);
    w.go_exact(a).unwrap();
    check("slide interrupted, overlay kept", w.last_stats.interrupted && w.overlay_up(), format!("{} frames", w.last_stats.frames));
    worker::SWITCHES.store(0, Ordering::SeqCst);
    w.go_exact(start).unwrap();
    check("retarget lands and overlay is removed", w.vd.current().unwrap() == start && !w.overlay_up() && !w.last_stats.interrupted, String::new());
    let mut c2 = w.cfg.clone(); c2.animation.mode = "native".into(); w.cfg = c2; w.go_pub(a).unwrap(); w.go_pub(start).unwrap();
    check("native mode switch", w.vd.current().unwrap() == start, String::new());
    let mut c3 = w.cfg.clone(); c3.animation.mode = "off".into(); w.cfg = c3; w.go_pub(a).unwrap(); w.go_pub(start).unwrap();
    check("instant mode switch", w.vd.current().unwrap() == start, String::new());
    // a slide shorter than Explorer's own switch must still reveal a finished desktop
    unsafe {
        let wins: Vec<HWND> = (0..8).map(|i| CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("hyprdows settle test"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 60 + i * 90, 60 + i * 60, 600, 400, None, None, None, None).unwrap()).collect();
        for (i, &h) in wins.iter().enumerate() { let _ = w.vd.move_window(h, if i < 4 { a } else { start }); }
        let _ = w.vd.toggle_pin(wins[7]);
        let mut c = w.cfg.clone(); c.animation.mode = "hyprdows".into(); c.animation.duration_ms = 1; w.cfg = c;
        let (mut early, mut settle, mut hold) = (0, 0f32, 0f32);
        for i in 0..20 {
            w.go_exact(if i % 2 == 0 { a } else { start }).unwrap();
            let s = w.last_stats;
            if !s.clean { early += 1; }
            settle = settle.max(s.settle_ms.unwrap_or(999.0)); hold = hold.max(s.hold_ms);
        }
        check("short slide ends on the finished desktop", early == 0, format!("{early}/20 ended early, shell settled in up to {settle:.0} ms, held up to {hold:.0} ms"));
        for h in wins { let _ = DestroyWindow(h); }
    }
    // app rules, scratchpad and popup on a window of our own
    unsafe {
        let pump = || { let mut m = MSG::default(); let t = std::time::Instant::now(); while t.elapsed().as_millis() < 400 { while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } std::thread::sleep(std::time::Duration::from_millis(10)); } };
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("hyprdows selftest"), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 100, 100, 400, 200, None, None, None, None).unwrap();
        pump();
        w.cfg.rules.insert("hyprdows-engine.exe".into(), a as u32 + 1);
        w.place(h, false);
        let ids = w.vd.ids().unwrap();
        check("app rule moves a new window", w.vd.window_desktop(h) == Some(ids[a]), String::new());
        w.cfg.rules.clear();
        let _ = SetForegroundWindow(h);
        w.vd.move_window(h, start).unwrap(); pump();
        w.scratch_set(h);
        w.vd.move_window(h, a).unwrap(); pump();
        w.toggle_scratch().unwrap(); pump();
        check("scratchpad comes to this desktop", w.vd.window_desktop(h) == Some(ids[start]), String::new());
        let _ = SetForegroundWindow(h); pump();
        if GetForegroundWindow() == h { w.toggle_scratch().unwrap(); pump(); check("scratchpad minimizes, not hidden", IsIconic(h).as_bool() && IsWindowVisible(h).as_bool(), String::new()); }
        else { println!("SKIP scratchpad minimize (test window could not take focus)"); }
        let _ = DestroyWindow(h);
        osd::create(); osd::show("2", "Desktop 2"); pump();
        let p = FindWindowW(w!("HyprdowsOsd"), None).unwrap_or_default();
        check("popup appears", !p.0.is_null() && IsWindowVisible(p).as_bool(), String::new());
    }
    println!("{}", if fails == 0 { "ALL PASS" } else { "FAILED" });
    let _ = writeln!(log, "{}", if fails == 0 { "ALL PASS" } else { "FAILED" });
    fails
}

/// Runs `play` while another process watches the screen. Returns its report and the worst gap it saw between two frames.
fn on_screen(w: &mut worker::Worker, secs: u64, play: impl FnOnce(&mut worker::Worker)) -> (String, f32) {
    let child = std::process::Command::new(std::env::current_exe().unwrap()).args(["--watch", &secs.to_string()]).stdout(std::process::Stdio::piped()).spawn();
    std::thread::sleep(std::time::Duration::from_millis(700));
    w.mark(true); play(w); w.mark(false);
    let out = child.and_then(|c| c.wait_with_output()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let max = out.rsplit("max ").next().and_then(|v| v.split(',').next()).and_then(|v| v.trim().parse().ok()).unwrap_or(f32::MAX);
    (out, max)
}

/// `--bench N [idle_ms] [style]`: N switches back and forth with a pause before each, as in daily use, and what was seen of them.
fn bench(n: usize, idle: u64, style: String) -> i32 {
    let mut cfg = Config::default(); cfg.sound.pack = "off".into(); cfg.smart_focus = false; cfg.back_and_forth = false;
    if !style.is_empty() { let s = curves::style(&style); cfg.animation.style = style; cfg.animation.curve = s.curve.clone(); cfg.animation.duration_ms = s.ms; }
    let secs = 2 + n as u64 * 2 * (idle + 280 + cfg.animation.duration_ms as u64) / 1000;
    let mut w = match worker::Worker::new(cfg) { Ok(w) => w, Err(e) => { println!("{e}"); return 1; } };
    let start = w.vd.current().unwrap(); let other = if start == 0 { 1 } else { start - 1 };
    let (out, _) = on_screen(&mut w, secs, |w| for i in 0..n * 2 {
        std::thread::sleep(std::time::Duration::from_millis(idle));
        w.handle(Cmd::Warm);
        std::thread::sleep(std::time::Duration::from_millis(60)); // Win goes down a moment before the digit
        w.go_exact(if i % 2 == 0 { other } else { start }).unwrap();
    });
    println!("{out}");
    0
}

fn main() {
    std::panic::set_hook(Box::new(|i| config::log(&format!("PANIC: {i}"))));
    config::log("engine starting");
    unsafe { let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    if std::env::args().any(|a| a == "--selftest") { std::process::exit(selftest()); }
    if std::env::args().any(|a| a == "--selftest-fx") {
        use windows::Win32::Graphics::Direct3D::*;
        let run = |k, l| fx::selftest(k, l, 1920, 1080).unwrap_or_else(|e| { println!("FAIL {l} {e}"); 1 });
        std::process::exit(run(D3D_DRIVER_TYPE_HARDWARE, "gpu") + run(D3D_DRIVER_TYPE_WARP, "cpu"));
    }
    if let Some(i) = std::env::args().position(|a| a == "--render-clips") {
        let a = |k: usize| std::env::args().nth(i + k).unwrap_or_default(); let n = |k: usize, d: u32| a(k).parse().unwrap_or(d);
        std::process::exit(match fx::clips(a(1).as_ref(), a(2).as_ref(), n(3, 320), n(4, 180), n(5, 30)) { Ok(()) => 0, Err(e) => { println!("{e}"); 1 } });
    }
    if let Some(i) = std::env::args().position(|a| a == "--watch") {
        let secs = std::env::args().nth(i + 1).and_then(|v| v.parse().ok()).unwrap_or(10);
        std::process::exit(match anim::watch(secs) { Ok(()) => 0, Err(e) => { println!("{e}"); 1 } });
    }
    if let Some(i) = std::env::args().position(|a| a == "--bench") {
        let arg = |k: usize, d: u64| std::env::args().nth(i + k).and_then(|v| v.parse().ok()).unwrap_or(d);
        std::process::exit(bench(arg(1, 10) as usize, arg(2, 700), std::env::args().nth(i + 3).unwrap_or_default()));
    }
    if let Some(i) = std::env::args().position(|a| a == "--export-sounds") {
        let dir = std::env::args().nth(i + 1).unwrap_or_else(|| "sounds".into());
        std::process::exit(match audio::export_wavs(std::path::Path::new(&dir)) { Ok(()) => 0, Err(e) => { eprintln!("{e}"); 1 } });
    }
    unsafe {
        let _m = CreateMutexW(None, true, &HSTRING::from(format!("Local\\HyprdowsEngine{}", config::suffix()))).ok();
        if GetLastError() == ERROR_ALREADY_EXISTS { return; }
        let cfg = Config::load();
        if !std::path::Path::new(&config::path()).exists() { cfg.save(); }
        set_autostart(cfg.autostart);
        input::ENGINE_ON.store(cfg.engine_enabled, Ordering::SeqCst);
        input::load_bindings(&cfg);
        let (tx, rx) = mpsc::channel(); worker::init_tx(tx);
        let c2 = cfg.clone();
        std::thread::spawn(move || {
            // retry: at login the shell may not be ready yet; never leave the hook swallowing keys with no worker behind it
            let mut wait = 1;
            loop {
                match worker::Worker::new(c2.clone()) {
                    Ok(w) => { config::log("worker ready"); worker::set_error_pub(""); w.run(rx); return; }
                    Err(e) => { config::log(&format!("worker init failed: {e} (retry in {wait}s)")); worker::set_error_pub(&format!("engine init failed: {e}")); std::thread::sleep(std::time::Duration::from_secs(wait)); wait = (wait * 2).min(15); }
                }
            }
        });
        ipc::start();
        // tray window + hook live on this thread
        let hi = GetModuleHandleW(None).unwrap();
        let cls = w!("HyprdowsTray");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(tray_proc), hInstance: hi.into(), lpszClassName: cls, ..Default::default() });
        TASKBAR_MSG.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::SeqCst);
        let hw = CreateWindowExW(WINDOW_EX_STYLE(0), cls, w!("Hyprdows"), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(hi.into()), None).unwrap();
        TRAY_HWND.store(hw.0 as isize, Ordering::SeqCst);
        let mut d = tray_data(hw); d.hIcon = make_icon(1); let _ = Shell_NotifyIconW(NIM_ADD, &d);
        input::start();
        osd::create();
        // new and newly revealed windows, for the app rules (delivered to this thread's message loop)
        for ev in [EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED] { SetWinEventHook(ev, ev, None, Some(on_window), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS); }
        // config file watcher: reload bindings when the app saves
        std::thread::spawn(|| { let mut last = std::fs::metadata(config::path()).and_then(|m| m.modified()).ok();
            loop { std::thread::sleep(std::time::Duration::from_millis(500)); let m = std::fs::metadata(config::path()).and_then(|m| m.modified()).ok();
                if m != last { last = m; worker::send(Cmd::Reload); } } });
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
    }
}
