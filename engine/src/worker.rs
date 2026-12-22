//! The worker thread owns every COM/D3D object. Hotkeys, tray and IPC only send it commands.
use crate::anim::{AnimEvent, Animator};
use crate::audio::{note, Audio, Part};
use crate::config::*;
use crate::vd::Vd;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::UI::WindowsAndMessaging::*;

/// `Goto` comes from a hotkey (pressing the current desktop bounces back), `Show` from the app (it never bounces).
#[derive(Debug, Clone, PartialEq)]
pub enum Cmd { Goto(usize), Show(usize), Move(usize), Last, Pin, Next, Prev, Reload, PlaySound(String), Preview, Warm, Quit, Rename(usize, String), DumpFrame(String), FocusApp, Scratch, ScratchSet, Place(isize), Overview, /** one step on (1) or back (-1), and which press of Alt it belongs to */ AltTab(i32, u64), /** another key while Alt is held */ AltKey(u32), /** this window is no longer in front */ Left(isize), /** play Alt+Tab for a moment, for the app */ TryCarousel }

impl Cmd {
    /// Commands that change the desktop: only these interrupt a running slide.
    pub fn is_switch(&self) -> bool { matches!(self, Cmd::Goto(_) | Cmd::Show(_) | Cmd::Move(_) | Cmd::Last | Cmd::Next | Cmd::Prev | Cmd::AltTab(..)) }
}

/// Collapse a backlog: of several "go to N" in a row only the last matters, and a warm-up is pointless before a switch.
pub fn coalesce(batch: Vec<Cmd>) -> Vec<Cmd> {
    let switching = batch.iter().any(Cmd::is_switch);
    let mut out: Vec<Cmd> = Vec::new();
    for c in batch {
        if switching && c == Cmd::Warm { continue; }
        match (out.last(), &c) {
            // `Show`, not `Goto`: 1 -> 2 -> 1 queued while on 1 must stay on 1, not bounce away
            (Some(Cmd::Goto(_) | Cmd::Show(_)), Cmd::Goto(n) | Cmd::Show(n)) => { let n = *n; *out.last_mut().unwrap() = Cmd::Show(n); }
            (Some(Cmd::AltTab(a, s)), Cmd::AltTab(b, t)) if s == t => { let both = Cmd::AltTab(a + b, *s); *out.last_mut().unwrap() = both; }
            _ => out.push(c),
        }
    }
    out
}

/// Switch commands sent but not started yet.
pub static SWITCHES: AtomicUsize = AtomicUsize::new(0);
/// lets the window watcher skip the work while there are no app rules
pub static HAS_RULES: AtomicBool = AtomicBool::new(false);
/// Windows by when they were last in front, newest first. The stacking order is not enough: a window that is always on top
/// would come second every time.
pub static RECENT: Mutex<Vec<isize>> = Mutex::new(Vec::new());
pub fn came_to_front(h: HWND) {
    let own = unsafe { GetAncestor(h, GA_ROOTOWNER) }; let mut r = RECENT.lock().unwrap();
    if let Some(&old) = r.first().filter(|&&o| o != h.0 as isize) { if DRAWS.load(Ordering::Relaxed) { send(Cmd::Left(old)); } }
    for k in [own.0 as isize, h.0 as isize] { r.retain(|&x| x != k); r.insert(0, k); } r.truncate(200);
}
/// pictures of windows are wanted
pub static DRAWS: AtomicBool = AtomicBool::new(false);
static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
static EVENTS: OnceLock<Mutex<Vec<Box<dyn Fn(&str) + Send>>>> = OnceLock::new();
pub static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
pub static PAUSED: AtomicBool = AtomicBool::new(false);
pub static STATUS: Mutex<String> = Mutex::new(String::new());
pub static LAST_ERROR: Mutex<String> = Mutex::new(String::new());

pub fn set_error_pub(e: &str) { set_error(e); }
fn set_error(e: &str) { *LAST_ERROR.lock().unwrap() = e.to_string(); }

pub fn init_tx(tx: Sender<Cmd>) { let _ = TX.set(Mutex::new(tx)); }
pub fn send(c: Cmd) { if c.is_switch() { SWITCHES.fetch_add(1, Ordering::SeqCst); } if let Some(t) = TX.get() { let _ = t.lock().unwrap().send(c); } }
pub fn on_event(f: Box<dyn Fn(&str) + Send>) { EVENTS.get_or_init(|| Mutex::new(vec![])).lock().unwrap().push(f); }
fn emit(s: &str) { if let Some(e) = EVENTS.get() { for f in e.lock().unwrap().iter() { f(s); } } }

pub struct Worker {
    pub vd: Vd,
    anim: Option<Animator>,
    audio: Option<Audio>,
    pub cfg: Config,
    prev: usize,
    last_idx: usize,
    pub last_fps: f32,
    /// landing sounds that are due later: pack, semitones, side
    deferred: Vec<(Instant, String, f32, f32)>,
    last_sig: String,
    last_names: Instant,
    tray_idx: usize,
    audio_err: String,
    cur_id: windows::core::GUID,
    pub last_stats: crate::anim::Stats,
    scratch: Option<isize>,
    /// windows that existed already or were handled: rules apply to new windows, once
    seen: std::collections::HashSet<isize>,
    retries: Vec<(Instant, isize)>,
    /// windows that never finished a switch: waited for once, then ignored
    /// shortcut: kept until restart, so a window that was only slow is no longer waited for either
    stuck: std::collections::HashSet<isize>,
    /// the command channel, also read by the overview while it is open
    rx: Option<Receiver<Cmd>>,
    pub last_overview: crate::overview::Report,
    /// window to activate as soon as the desktop has changed under a running transition
    land: Option<isize>,
    pub last_jump: Option<isize>,
    /// pictures being collected for the first opening of the overview
    prime: Option<crate::overview::Prime>,
    fresh: Option<crate::overview::Fresh>,
}

fn is_app_window(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 { return false; }
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { return false; }
        let mut c = 0u32; let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut u32 as *mut _, 4); if c != 0 { return false; }
        !matches!(class_name(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "HyprdowsOverlay")
    }
}

pub fn class_name(h: HWND) -> String {
    let mut buf = [0u16; 64]; let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}

pub fn all_windows() -> Vec<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> windows::core::BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); windows::core::BOOL(1) }
    let mut v: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v
}

fn app_windows_zorder() -> Vec<HWND> { all_windows().into_iter().filter(|&h| is_app_window(h)).collect() }

pub fn cloak_bits(h: HWND) -> u32 {
    let mut c = 0u32;
    unsafe { let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut u32 as *mut _, 4); }
    c
}

/// Windows a switch has to hide (on `from`) and reveal (on `to`). Taken before the switch.
pub fn switch_watch(vd: &Vd, from: windows::core::GUID, to: windows::core::GUID, stuck: &std::collections::HashSet<isize>) -> (Vec<HWND>, Vec<HWND>) {
    let (mut hide, mut show) = (vec![], vec![]);
    for h in all_windows() {
        unsafe { if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { continue; } }
        // a suspended Store app's CoreWindow stays cloaked for good; its frame window is the one that switches
        if class_name(h) == "Windows.UI.Core.CoreWindow" || stuck.contains(&(h.0 as isize)) { continue; }
        match vd.window_desktop(h) {
            Some(d) if d == from && !vd.is_pinned(h) => hide.push(h),
            Some(d) if d == to => show.push(h),
            _ => {}
        }
    }
    (hide, show)
}

/// Explorer finishes a switch after `SwitchDesktop` returns: done once no old window is on screen and no new one is
/// still cloaked by the shell (only the shell bit, apps may cloak their own windows for good).
pub fn hidden(h: HWND) -> bool { unsafe { !IsWindow(Some(h)).as_bool() || !IsWindowVisible(h).as_bool() || cloak_bits(h) != 0 } }
pub fn shown(h: HWND) -> bool { unsafe { !IsWindow(Some(h)).as_bool() || cloak_bits(h) & DWM_CLOAKED_SHELL == 0 } }

fn exe_name(h: HWND) -> String { exe_path(h).rsplit('\\').next().unwrap_or("").to_string() }

pub fn exe_path(h: HWND) -> String {
    unsafe {
        let mut pid = 0u32; GetWindowThreadProcessId(h, Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut buf = [0u16; 512]; let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(p);
        if !ok { return String::new(); }
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

pub fn title(h: HWND) -> String {
    let mut buf = [0u16; 128]; let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The visible part of a window (without its invisible resize border): left, top, right, bottom.
pub fn frame_rect(h: HWND) -> Option<[f32; 4]> {
    let mut r = RECT::default();
    unsafe { DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).ok()?; }
    Some([r.left as f32, r.top as f32, r.right as f32, r.bottom as f32])
}

/// Where the windows of every desktop are, front to back. Windows shown on all desktops are left out: they do not travel.
fn window_places(vd: &Vd) -> std::collections::HashMap<u128, Vec<[f32; 4]>> {
    let mut m = std::collections::HashMap::<u128, Vec<_>>::new(); let ids = vd.ids().unwrap_or_default();
    for h in all_windows() {
        unsafe { if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { continue; } }
        if class_name(h) == "Windows.UI.Core.CoreWindow" { continue; }
        let Some(d) = vd.window_desktop(h).filter(|d| ids.contains(d)) else { continue };
        if let Some(r) = frame_rect(h).filter(|r| r[2] > r[0] && r[3] > r[1]) { m.entry(d.to_u128()).or_default().push(r); }
    }
    m
}

pub fn is_fullscreen() -> bool {
    unsafe {
        let h = GetForegroundWindow(); if h.0.is_null() { return false; }
        if matches!(class_name(h).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") { return false; }
        // a maximized window is as large when the taskbar hides itself
        if IsZoomed(h).as_bool() && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 { return false; }
        let mut r = RECT::default(); let _ = GetWindowRect(h, &mut r);
        r.left <= 0 && r.top <= 0 && r.right >= GetSystemMetrics(SM_CXSCREEN) && r.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}

pub fn activate(h: HWND) {
    unsafe {
        let fg = GetForegroundWindow(); let ft = GetWindowThreadProcessId(fg, None); let me = GetCurrentThreadId();
        let attach = ft != 0 && ft != me;
        // only the program that had the last input may bring a window to the front
        if attach { crate::input::mask(); }
        if attach { let _ = windows::Win32::System::Threading::AttachThreadInput(me, ft, true); }
        let _ = SetForegroundWindow(h);
        if attach { let _ = windows::Win32::System::Threading::AttachThreadInput(me, ft, false); }
    }
}

/// Put a window in front, with its dialog if it has one open.
pub fn bring(h: isize) {
    let h = HWND(h as *mut _);
    unsafe {
        if !IsWindow(Some(h)).as_bool() { return; }
        if IsIconic(h).as_bool() { let _ = ShowWindowAsync(h, SW_RESTORE); }
        let top = windows::Win32::UI::WindowsAndMessaging::GetLastActivePopup(h); let top = if !top.0.is_null() && IsWindowVisible(top).as_bool() { top } else { h };
        activate(top);
        // Windows may refuse, for one because the window in front runs as administrator and does not share its input with us
        for way in 1..=2 {
            let t = Instant::now(); while GetForegroundWindow() != top && t.elapsed() < Duration::from_millis(25) { std::thread::sleep(Duration::from_millis(1)); }
            let front = GetForegroundWindow(); if front == top || GetAncestor(front, GA_ROOTOWNER) == GetAncestor(top, GA_ROOTOWNER) { break; }
            // the program that had the last input may do it
            crate::input::mask(); if way == 1 { let _ = SetForegroundWindow(top); } else { SwitchToThisWindow(top, true); }
            crate::config::log(&format!("{} did not come to the front ({} is there), trying again ({way})", exe_name(top), exe_name(front)));
        }
        came_to_front(top);
    }
}

impl Worker {
    pub fn new(cfg: Config) -> Result<Worker, String> {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL); }
        let vd = Vd::new()?;
        let anim = match Animator::new() { Ok(a) => Some(a), Err(e) => { crate::config::log(&format!("animator unavailable: {e}")); None } };
        let audio = match Audio::new() { Ok(a) => Some(a), Err(e) => { crate::config::log(&format!("audio unavailable: {e}")); None } };
        let cur = vd.current().unwrap_or(0);
        Ok(Worker { vd, anim, audio, cfg, prev: cur, last_idx: cur, last_fps: 0.0, deferred: vec![], last_sig: String::new(), last_names: Instant::now(), tray_idx: usize::MAX, audio_err: String::new(), cur_id: windows::core::GUID::zeroed(), last_stats: Default::default(), scratch: None, seen: Default::default(), retries: vec![], stuck: Default::default(), rx: None, last_overview: Default::default(), land: None, last_jump: None, prime: None, fresh: None }).map(|mut w: Worker| { w.apply_settings(); w })
    }

    /// the self-test sends commands the way the hook does
    pub fn listen(&mut self, rx: Receiver<Cmd>) { self.rx = Some(rx); }
    /// handle what has come in, as `run` does
    pub fn drain(&mut self) { let v: Vec<Cmd> = self.rx.as_ref().map(|r| r.try_iter().collect()).unwrap_or_default(); for c in coalesce(v) { if c.is_switch() { SWITCHES.fetch_sub(1, Ordering::SeqCst); } self.handle(c); } }
    pub fn has_animator(&self) -> bool { self.anim.is_some() }
    pub fn has_audio(&self) -> bool { self.audio.is_some() }

    pub fn run(mut self, rx: Receiver<Cmd>) {
        self.rx = Some(rx);
        self.sync();
        loop {
            let wait = self.deferred.iter().map(|d| d.0).chain(self.retries.iter().map(|r| r.0)).map(|t| t.saturating_duration_since(Instant::now())).min().map_or(150, |d| d.as_millis().min(150) as u64).max(1);
            let got = self.rx.as_ref().map_or(Err(std::sync::mpsc::RecvTimeoutError::Disconnected), |rx| rx.recv_timeout(Duration::from_millis(wait)));
            match got {
                Ok(c) => {
                    let mut batch = vec![c];
                    if let Some(rx) = &self.rx { batch.extend(rx.try_iter()); }
                    let queued = batch.iter().filter(|c| c.is_switch()).count();
                    let batch = coalesce(batch);
                    SWITCHES.fetch_sub(queued - batch.iter().filter(|c| c.is_switch()).count(), Ordering::SeqCst);
                    if batch.contains(&Cmd::Quit) { break; }
                    for c in batch {
                        if c.is_switch() { SWITCHES.fetch_sub(1, Ordering::SeqCst); }
                        self.handle(c);
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => self.sync(),
                Err(_) => break,
            }
            self.flush_deferred();
            self.flush_retries();
            self.prime_tick();
        }
    }

    /// Landing sounds that come a moment later, without blocking the worker.
    fn flush_deferred(&mut self) {
        let now = Instant::now(); let s = self.cfg.sound.clone();
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.deferred).into_iter().partition(|d| d.0 <= now);
        self.deferred = rest;
        for (_, pack, st, x) in due { self.play(&pack, Part::Land, s.volume, s.pitch + st, x, x); }
    }

    fn play(&mut self, pack: &str, part: Part, vol: f32, pitch: f32, from: f32, to: f32) {
        let Some(a) = self.audio.as_mut() else { self.audio_err = "audio engine unavailable".into(); return };
        match a.play(pack, part, vol, pitch, from, to) {
            Ok(()) => self.audio_err.clear(),
            Err(e) => { self.audio_err = e.clone(); crate::config::log(&format!("sound play failed ({pack}): {e}")); }
        }
    }

    pub fn handle(&mut self, c: Cmd) {
        let quiet = matches!(c, Cmd::Warm | Cmd::Place(_) | Cmd::Left(_));
        if !quiet { crate::config::log(&format!("cmd {c:?}")); }
        let mut r = self.exec(c.clone());
        if let Err(e) = &r {
            // COM calls start failing when Explorer restarts: reacquire the shell interfaces once and retry
            if e.contains("hr=") || e.contains("failed") {
                match Vd::new() {
                    Ok(v) => { self.vd = v; crate::config::log("shell interfaces reacquired, retrying"); r = self.exec(c.clone()); }
                    Err(e2) => crate::config::log(&format!("reacquire failed: {e2}")),
                }
            }
        }
        match r {
            Ok(()) => { if !quiet { set_error(""); } }
            Err(e) => { crate::config::log(&format!("command {c:?} failed: {e}")); set_error(&format!("{c:?}: {e}")); }
        }
        // an interrupted slide leaves the overlay up for the next switch; if none is coming, take it down
        if SWITCHES.load(Ordering::SeqCst) == 0 { if let Some(a) = self.anim.as_mut() { a.release(); } }
        self.sync();
    }

    fn exec(&mut self, c: Cmd) -> Result<(), String> {
        let active = self.cfg.engine_enabled && !PAUSED.load(Ordering::SeqCst);
        if !active && !matches!(c, Cmd::Reload | Cmd::PlaySound(_) | Cmd::Preview | Cmd::Warm | Cmd::Rename(..) | Cmd::FocusApp) { return Ok(()); }
        // (a paused or disabled engine neither moves new windows nor touches the scratchpad)
        match c {
            // Win went down: grab the screen now, and remember it (Win+Tab and Ctrl+Win+arrows start here too)
            Cmd::Warm => { if let Ok(id) = self.vd.current_id() { if let Some(a) = self.anim.as_mut() { a.warm(); a.snapshot(id.to_u128()); if self.cfg.draws_windows() || self.cfg.animation.style.starts_with("glide") { a.wall.refresh(&a.dev); } } } }
            Cmd::Overview => self.overview()?,
            Cmd::AltTab(steps, session) => self.switcher(steps, session)?,
            Cmd::AltKey(_) => {}
            Cmd::TryCarousel => {
                let session = crate::input::fake_down();
                std::thread::spawn(move || {
                    for ms in [900, 800, 800] { std::thread::sleep(Duration::from_millis(ms)); if !crate::overview::is_open() { break; } send(Cmd::AltTab(1, session)); }
                    std::thread::sleep(Duration::from_millis(1100)); if crate::overview::is_open() { send(Cmd::AltKey(0x1B)); std::thread::sleep(Duration::from_millis(300)); } crate::input::fake_up();
                });
                self.switcher(1, session)?;
            }
            Cmd::Left(h) => { if self.cfg.draws_windows() && !is_fullscreen() && unsafe { !IsIconic(HWND(h as *mut _)).as_bool() } { self.fresh = self.anim.as_ref().and_then(|a| crate::overview::Fresh::begin(a, h)); } }
            Cmd::Goto(n) => self.go(n)?,
            Cmd::Show(n) => self.go_inner(n, false)?,
            Cmd::FocusApp => self.focus_app(),
            Cmd::Place(h) => self.place(HWND(h as *mut _), true),
            Cmd::ScratchSet => self.scratch_set(unsafe { GetForegroundWindow() }),
            Cmd::Scratch => self.toggle_scratch()?,
            Cmd::Last => { let p = self.prev; self.go(p)? }
            Cmd::Next => { let c = self.vd.current()?; let n = (c + 1).min(self.cfg.desktops as usize - 1); if n != c { self.go(n)? } }
            Cmd::Prev => { let c = self.vd.current()?; if c > 0 { self.go(c - 1)? } }
            Cmd::Move(n) => self.move_active(n)?,
            Cmd::Pin => { let h = unsafe { GetForegroundWindow() }; if is_app_window(h) { self.vd.toggle_pin(h)?; } }
            Cmd::Reload => {
                self.cfg = Config::load();
                self.apply_settings();
                crate::taskbar::follow(self.cfg.hyprland());
                crate::input::load_bindings(&self.cfg);
                crate::set_autostart(self.cfg.autostart);
            }
            Cmd::PlaySound(p) => {
                let s = self.cfg.sound.clone();
                let gap = if Audio::travels(&p) { self.play(&p, Part::Go(500.0), s.volume, s.pitch, -0.9, 0.9); 420 }
                    else { let st = if p == "notes" { note(1) } else { 0.0 }; self.play(&p, Part::Tick, s.volume, s.pitch + st, -0.6, -0.6); 160 };
                self.deferred.push((Instant::now() + Duration::from_millis(gap), p.clone(), if p == "notes" { note(2) } else { 0.0 }, 0.6));
                crate::config::log(&format!("sound preview '{p}' vol={:.2} err='{}'", s.volume, self.audio_err));
            }
            Cmd::Preview => { let cur = self.vd.current()?; let n = self.vd.count()?; let t = if cur + 1 < n { cur + 1 } else { cur.saturating_sub(1) }; if t != cur { self.go_inner(t, false)?; std::thread::sleep(Duration::from_millis(300)); self.go_inner(cur, false)?; } }
            Cmd::Rename(i, n) => { self.vd.set_name(i, &n)?; self.last_sig.clear(); }
            Cmd::DumpFrame(p) => { if let Some(a) = self.anim.as_mut() { a.dump_last(&p)?; crate::config::log(&format!("dumped cached frame to {p}")); } }
            Cmd::Quit => {}
        }
        Ok(())
    }

    fn go(&mut self, n: usize) -> Result<(), String> { self.go_inner(n, true) }

    fn go_inner(&mut self, n: usize, bounce: bool) -> Result<(), String> {
        self.vd.wait_native();
        let cur = self.vd.current()?;
        let mut target = n;
        if n == cur {
            let count = self.vd.count()?;
            if bounce && self.cfg.back_and_forth && self.prev != cur && self.prev < count { target = self.prev } else { return Ok(()) }
        }
        if self.cfg.create_on_demand { self.vd.ensure_count(target + 1)?; } else if target >= self.vd.count()? { return Ok(()); }
        self.switch_to(cur, target)?;
        self.sync();
        if SWITCHES.load(Ordering::SeqCst) > 0 { return Ok(()); } // already on the way elsewhere
        if self.cfg.smart_focus { self.focus_top(); }
        self.launch_if_empty(target);
        Ok(())
    }

    /// The sound of one moment of a switch. It comes from where the slide is: from the side it starts on to the side it ends on.
    fn snd(audio: &mut Option<Audio>, s: &SoundCfg, ev: &AnimEvent, from: usize, to: usize) {
        let Some(a) = audio.as_mut() else { return };
        if s.pack == "off" { return; }
        let own = s.pack == "notes"; // every desktop has its own note there
        let (part, vol, pitch, x0, x1) = match *ev {
            AnimEvent::Start { ms, dir } => (Part::Go(ms), s.volume, 0.0, -0.9 * dir as f32, 0.9 * dir as f32),
            AnimEvent::Tick { step, total, dir } => {
                if !s.ticks { return; }
                let (d, p) = (dir as f32, step as f32 / total.max(1) as f32); let x = d * (1.4 * p - 0.7);
                let passed = (from as f32 + (to as f32 - from as f32) * p).round() as usize;
                (Part::Tick, s.volume, if own { note(passed) } else { d * (1.0 + 0.7 * (step as f32 - 1.0)) }, x, x)
            }
            AnimEvent::Land { dir } => { let d = dir as f32; (Part::Land, s.volume, if own { note(to) } else { d * 0.5 }, d * 0.6, d * 0.6) }
        };
        let (x0, x1) = if s.pan { (x0, x1) } else { (0.0, 0.0) };
        if let Err(e) = a.play(&s.pack, part, vol, s.pitch + pitch, x0, x1) { crate::config::log(&format!("sound play failed: {e}")); }
    }

    fn switch_to(&mut self, from: usize, to: usize) -> Result<(), String> {
        let dir = if to > from { 1 } else { -1 };
        let mode = self.cfg.animation.mode.clone();
        // a slide already on screen is continued even if the foreground looks fullscreen (that is our own overlay)
        let sliding = self.anim.as_ref().is_some_and(|a| a.overlay_up());
        let use_custom = mode == "hyprdows" && (sliding || !(self.cfg.skip_anim_fullscreen && is_fullscreen()));
        let sound = self.cfg.sound.clone();
        if use_custom {
            if self.anim.as_ref().map_or(true, |a| a.outdated()) { self.anim = None; self.anim = Animator::new().map_err(|e| crate::config::log(&format!("animator unavailable: {e}"))).ok(); self.apply_settings(); }
        }
        if let Some(mut anim) = if use_custom { self.anim.take() } else { None } {
            let ids = self.vd.ids()?;
            let mids: Vec<u128> = (if dir > 0 { (from + 1..to).collect::<Vec<_>>() } else { (to + 1..from).rev().collect() }).iter().map(|&i| ids[i].to_u128()).collect();
            let mut audio = self.audio.take();
            let vd = &self.vd; let land = self.land;
            if self.cfg.animation.style.starts_with("glide") { anim.windows = window_places(vd); }
            let (hide, show) = switch_watch(vd, ids[from], ids[to], &self.stuck);
            let r = anim.run(ids[from].to_u128(), ids[to].to_u128(), &mids, &self.cfg.animation, dir,
                &mut || { let ok = vd.switch_instant(to).is_ok(); if let (true, Some(h)) = (ok, land) { bring(h); } ok }, &|| hide.iter().all(|&h| hidden(h)) && show.iter().all(|&h| shown(h)), &|| SWITCHES.load(Ordering::SeqCst) > 0,
                &mut |e| Self::snd(&mut audio, &sound, &e, from, to));
            self.anim = Some(anim); self.audio = audio;
            match r {
                Ok(st) => {
                    if st.settle_ms.is_none() && !st.interrupted {
                        self.stuck.extend(hide.iter().filter(|&&h| !hidden(h)).chain(show.iter().filter(|&&h| !shown(h))).map(|h| h.0 as isize));
                    }
                    self.last_fps = st.frames as f32 * 1000.0 / st.ms.max(1.0);
                    self.last_stats = st;
                    crate::config::log(&format!("{} {}->{}: first motion {:.0} ms, {} frames, worst gap {:.1} ms, shell settled {}, live picture {}, GPU {:.1} ms, held {:.0} ms{}{}", self.cfg.animation.style, from + 1, to + 1, st.first_motion_ms, st.frames, st.worst_gap_ms,
                        st.settle_ms.map_or("not seen".into(), |m| format!("{m:.0} ms")), st.live_ms.map_or("no".into(), |m| format!("after {m:.0} ms")), st.gpu_ms.unwrap_or(0.0), st.hold_ms, if st.clean { "" } else { ", end picture may be early" }, if st.interrupted { ", retargeted" } else { "" }));
                    return Ok(());
                }
                Err(e) => crate::config::log(&format!("custom animation failed ({e}), using native")),
            }
        }
        if let Some(a) = self.anim.as_mut() { a.release(); }
        // no wait after a native switch: it would block the next key press for the whole animation
        if mode == "off" { self.vd.switch_instant(to)?; } else { self.vd.switch_native(to)?; }
        if mode != "off" && Audio::travels(&sound.pack) {
            Self::snd(&mut self.audio, &sound, &AnimEvent::Start { ms: 350.0, dir }, from, to);
            self.deferred.push((Instant::now() + Duration::from_millis(280), sound.pack.clone(), 0.0, if sound.pan { dir as f32 * 0.6 } else { 0.0 }));
            return Ok(());
        }
        if sound.pack == "swoosh" { Self::snd(&mut self.audio, &sound, &AnimEvent::Start { ms: 180.0, dir }, from, to); } // it has no landing
        Self::snd(&mut self.audio, &sound, &AnimEvent::Land { dir }, from, to);
        Ok(())
    }

    /// Push config values to the places that read them without the worker.
    pub fn apply_settings(&mut self) {
        crate::input::ENGINE_ON.store(self.cfg.engine_enabled, Ordering::SeqCst);
        crate::input::WHEEL.store(self.cfg.wheel, Ordering::SeqCst);
        // without a way to draw it (HDR, no graphics driver) Windows' own Alt+Tab stays
        crate::input::ALT_TAB.store(self.cfg.engine_enabled && self.cfg.carousel.alt_tab && self.anim.is_some(), Ordering::SeqCst);
        crate::input::SKIP_FULLSCREEN.store(self.cfg.skip_anim_fullscreen, Ordering::SeqCst);
        let has = !self.cfg.rules.is_empty();
        // rules are about windows opened from now on, never about the ones already there
        if has && !HAS_RULES.load(Ordering::SeqCst) { self.seen.extend(all_windows().into_iter().map(|h| h.0 as isize)); }
        HAS_RULES.store(has, Ordering::SeqCst);
        DRAWS.store(self.cfg.engine_enabled && self.cfg.draws_windows(), Ordering::SeqCst);
        if let Some(a) = self.anim.as_mut() {
            a.still = self.cfg.hyprland(); a.prepare(&self.cfg.animation.style);
            if self.cfg.draws_windows() {
                a.wall.refresh(&a.dev);
                let first = a.paint.is_none();
                if first { a.paint = crate::scene::Painter::new(&a.dev, &a.ctx, a.w, a.h).map_err(|e| crate::config::log(&format!("overview unavailable: {e}"))).ok(); }
                if first && a.paint.is_some() { self.prime = crate::overview::Prime::begin(a, &self.vd); }
            }
        }
    }

    pub fn prime_tick(&mut self) {
        if let (Some(p), Some(a)) = (self.prime.as_mut(), self.anim.as_mut()) { a.wall.poll(&a.dev, &a.ctx); if p.tick(a) { self.prime = None; } }
        if let (Some(f), Some(a)) = (self.fresh.as_mut(), self.anim.as_mut()) { if f.tick(a) { self.fresh = None; } }
    }

    /// Alt+Tab. A quick tap goes straight to the last window; if Alt stays down the carousel opens.
    pub fn switcher(&mut self, mut steps: i32, session: u64) -> Result<(), String> {
        const TAP_MS: u64 = 150; // since the key went down: most taps are shorter, and a carousel that only flashes up is in the way
        let t0 = Instant::now(); (self.prime, self.fresh) = (None, None); self.vd.wait_native();
        let ids = self.vd.ids()?; let here = self.vd.current_id()?; let cur = ids.iter().position(|i| *i == here).ok_or("current desktop not in list")?;
        let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32) };
        let (wins, in_use) = crate::overview::recent(&self.vd, &ids, cur, w, h, self.cfg.carousel.all_workspaces);
        let listed = t0.elapsed(); let (mut later, mut cancel) = (vec![], false);
        loop {
            while let Some(c) = self.rx.as_ref().and_then(|r| r.try_recv().ok()) {
                match c { Cmd::AltTab(d, s) if s == session => { SWITCHES.fetch_sub(1, Ordering::SeqCst); steps += d; } Cmd::AltKey(0x1B) => cancel = true, Cmd::AltKey(_) | Cmd::Warm | Cmd::Left(_) => {} c => later.push(c) }
            }
            if cancel || !later.is_empty() || !crate::input::alt_held(session) || crate::input::held_for(session) >= TAP_MS { break; }
            std::thread::sleep(Duration::from_millis(2));
        }
        if wins.is_empty() || cancel { crate::input::alt_done(session); self.handle_later(later); return Ok(()); }
        // the window in use is the first one; if there is none, going on starts at the first
        let base = if in_use || steps < 0 { 0 } else { -1 }; let target = &wins[(base + steps as isize).rem_euclid(wins.len() as isize) as usize]; let (hwnd, desk) = (target.hwnd, target.desk);
        if crate::input::alt_held(session) {
            if self.anim.as_ref().is_some_and(|a| a.overlay_up()) { if let Some(a) = self.anim.as_mut() { a.release(); } }
            if let Err(e) = self.show(Some(crate::overview::Switch { wins, base, steps: steps as isize, session })) { crate::config::log(&format!("carousel failed ({e}), going to the window directly")); self.jump(hwnd, desk, cur)?; }
        } else {
            self.jump(hwnd, desk, cur)?;
            crate::config::log(&format!("alt+tab: {} windows listed in {:.0} ms, at {} after {:.0} ms", wins.len(), listed.as_secs_f32() * 1000.0, exe_name(HWND(hwnd as *mut _)), t0.elapsed().as_secs_f32() * 1000.0));
        }
        crate::input::alt_done(session);
        self.handle_later(later);
        Ok(())
    }

    /// Commands that came in during another one. They still count as waiting, which hurries the one before them.
    fn handle_later(&mut self, v: Vec<Cmd>) { for c in v { if c.is_switch() { SWITCHES.fetch_sub(1, Ordering::SeqCst); } self.handle(c); } }

    /// Go to a window without showing anything but the usual change of the desktop.
    fn jump(&mut self, h: isize, desk: Option<usize>, cur: usize) -> Result<(), String> {
        self.last_jump = Some(h);
        // (on the way to another desktop it is activated as soon as that is there)
        if let Some(d) = desk.filter(|&d| d != cur) { self.land = Some(h); let r = self.go_inner(d, false); self.land = None; r?; if SWITCHES.load(Ordering::SeqCst) > 0 { return Ok(()); } }
        bring(h);
        Ok(())
    }

    pub fn overview(&mut self) -> Result<(), String> { self.show(None).or_else(|e| { crate::config::log(&format!("overview failed ({e}), opening Task View")); crate::input::task_view(); Ok(()) }) }

    /// The overview, or the carousel of Alt+Tab.
    fn show(&mut self, switch: Option<crate::overview::Switch>) -> Result<(), String> {
        self.prime = None;
        self.vd.wait_native();
        if self.anim.as_ref().is_none_or(|a| a.outdated()) { self.anim = Animator::new().map_err(|e| crate::config::log(&format!("animator unavailable: {e}"))).ok(); self.apply_settings(); }
        let mut anim = self.anim.take().ok_or("no animator")?;
        let from = self.vd.current_id()?;
        let (mut audio, sound, desks) = (self.audio.take(), self.cfg.sound.clone(), self.vd.count().unwrap_or(1));
        let own = &crate::carousel::presets()[crate::carousel::index(&self.cfg.carousel.style)]; let own = Some(own).filter(|p| self.cfg.carousel.own_sound && !p.sound.is_empty() && sound.pack != "off");
        let mut env = crate::overview::Env { switch, vd: &self.vd, cfg: &self.cfg, rx: self.rx.as_ref(), stuck: &self.stuck, sound: &mut |s| {
            use crate::overview::Snd::*;
            if let (Ring(d), Some(p)) = (&s, own) {
                let ev = if Audio::travels(&p.sound) { AnimEvent::Land { dir: *d } } else { AnimEvent::Tick { step: 1, total: 2, dir: *d } };
                Self::snd(&mut audio, &SoundCfg { pack: p.sound.clone(), pitch: sound.pitch + p.pitch, ticks: true, ..sound.clone() }, &ev, 0, desks.saturating_sub(1)); return;
            }
            let ev = match s { Open(ms) if Audio::travels(&sound.pack) => AnimEvent::Start { ms, dir: 1 }, Open(_) | Drop => AnimEvent::Tick { step: 1, total: 2, dir: 1 }, Step(d) | Ring(d) => AnimEvent::Tick { step: 1, total: 2, dir: d }, Close(d) => AnimEvent::Land { dir: d } };
            Self::snd(&mut audio, &sound, &ev, 0, desks.saturating_sub(1));
        } };
        let r = crate::overview::run(&mut anim, &mut env);
        self.anim = Some(anim); self.audio = audio;
        match r {
            Ok((later, rep)) => {
                self.last_overview = rep; self.sync();
                if SWITCHES.load(Ordering::SeqCst) == 0 && self.vd.current_id()? != from { self.launch_if_empty(self.vd.current()?); }
                self.handle_later(later);
            }
            Err(e) => return Err(e),
        }
        Ok(())
    }

    /// Send a new window to the desktop its program has a rule for, without following it.
    pub fn place(&mut self, h: HWND, may_retry: bool) {
        let key = h.0 as isize;
        if self.seen.contains(&key) || self.cfg.rules.is_empty() || !self.cfg.engine_enabled || PAUSED.load(Ordering::SeqCst) { return; }
        if !is_app_window(h) {
            // some programs show the window before it has a title
            if may_retry && unsafe { IsWindow(Some(h)).as_bool() } { self.retries.push((Instant::now() + Duration::from_millis(600), key)); }
            return;
        }
        if unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| !o.0.is_null()) { return; } // dialogs stay with their owner
        let exe = exe_name(h);
        let Some(to) = rule_for(&self.cfg.rules, &exe) else { return };
        if self.cfg.create_on_demand && self.vd.ensure_count(to + 1).is_err() { return; }
        if self.vd.current().is_ok_and(|c| c != to) {
            match self.vd.move_window(h, to) {
                Ok(()) => { crate::config::log(&format!("rule: {exe} -> desktop {}", to + 1)); if let (Ok(ids), Some(a)) = (self.vd.ids(), self.anim.as_mut()) { if let Some(id) = ids.get(to) { a.forget(id.to_u128()); } } }
                Err(e) => { crate::config::log(&format!("rule for {exe} failed: {e}")); return; }
            }
        }
        self.seen.insert(key);
        if self.seen.len() > 2000 { self.seen.retain(|&k| unsafe { IsWindow(Some(HWND(k as *mut _))).as_bool() }); }
    }

    fn flush_retries(&mut self) {
        let now = Instant::now();
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.retries).into_iter().partition(|r| r.0 <= now);
        self.retries = rest;
        for (_, h) in due { self.place(HWND(h as *mut _), false); }
    }

    pub fn scratch_set(&mut self, h: HWND) {
        if !is_app_window(h) { return; }
        if self.scratch == Some(h.0 as isize) { self.scratch = None; crate::osd::show("\u{2715}", "Scratchpad cleared"); return; }
        self.scratch = Some(h.0 as isize);
        crate::osd::show("\u{2713}", &format!("Scratchpad: {}", title(h)));
    }

    /// Show the scratchpad window here, or minimize it if it is already in front. Never hidden, so it can't get lost.
    pub fn toggle_scratch(&mut self) -> Result<(), String> {
        let Some(h) = self.scratch.map(|k| HWND(k as *mut _)).filter(|h| unsafe { IsWindow(Some(*h)).as_bool() }) else {
            self.scratch = None;
            crate::osd::show("?", "No scratchpad window yet");
            return Ok(());
        };
        let here = self.vd.on_current(h);
        if here && unsafe { !IsIconic(h).as_bool() && GetForegroundWindow() == h } {
            unsafe { let _ = ShowWindow(h, SW_MINIMIZE); }
            return Ok(());
        }
        if !here { let cur = self.vd.current()?; self.vd.move_window(h, cur)?; }
        unsafe { if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } }
        activate(h);
        Ok(())
    }

    /// Bring the running settings window to this desktop, or start it.
    fn focus_app(&self) {
        let Ok(h) = (unsafe { FindWindowW(windows::core::w!("WinUIDesktopWin32WindowClass"), windows::core::w!("Hyprdows")) }) else {
            if let Ok(exe) = std::env::current_exe() { let app = exe.with_file_name("Hyprdows.exe"); if app.exists() { let _ = std::process::Command::new(app).spawn(); } }
            return;
        };
        if let Ok(cur) = self.vd.current() { if !self.vd.on_current(h) { let _ = self.vd.move_window(h, cur); } }
        unsafe { if IsIconic(h).as_bool() { let _ = ShowWindow(h, SW_RESTORE); } }
        activate(h);
    }

    fn move_active(&mut self, n: usize) -> Result<(), String> {
        let h = unsafe { GetForegroundWindow() };
        if !is_app_window(h) || n == self.vd.current()? { return Ok(()); }
        if self.cfg.create_on_demand { self.vd.ensure_count(n + 1)?; }
        self.vd.move_window(h, n)?;
        if let (Ok(ids), Some(a)) = (self.vd.ids(), self.anim.as_mut()) { if let Some(id) = ids.get(n) { a.forget(id.to_u128()); } }
        if self.cfg.follow_on_move { self.go_inner(n, false)?; activate(h); }
        Ok(())
    }

    fn focus_top(&self) {
        let fg = unsafe { GetForegroundWindow() };
        if is_app_window(fg) && self.vd.on_current(fg) { return; }
        if let Some(h) = app_windows_zorder().into_iter().find(|&h| self.vd.on_current(h)) { activate(h); }
    }

    fn launch_if_empty(&self, idx: usize) {
        let Some(cmd) = self.cfg.launch.get(&(idx + 1).to_string()).filter(|c| !c.trim().is_empty()) else { return };
        if app_windows_zorder().into_iter().any(|h| self.vd.on_current(h) && !self.vd.is_pinned(h)) { return; }
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd").args(["/C", "start", "", cmd]).creation_flags(0x0800_0000).spawn();
    }

    /// Track desktop changes from any source (Win+Tab, Ctrl+Win+Arrow, touchpad) for the tray, back-and-forth and the app,
    /// and re-publish the status whenever anything the app displays changes.
    pub fn sync(&mut self) {
        let Ok(id) = self.vd.current_id() else { return };
        let err = LAST_ERROR.lock().unwrap().clone();
        let sig = format!("{err}|{}|{}|{}|{}|{}", crate::input::REINSTALLS.load(Ordering::Relaxed), crate::input::installed(), PAUSED.load(Ordering::SeqCst), self.cfg.engine_enabled, self.audio_err);
        // idle fast path: enumerating desktops several times a second cost measurable CPU
        if id == self.cur_id && sig == self.last_sig && self.last_names.elapsed() < Duration::from_secs(5) { return; }
        let Ok(ids) = self.vd.ids() else { return };
        let Some(idx) = ids.iter().position(|g| *g == id) else { return };
        if id != self.cur_id && idx != self.last_idx { self.prev = self.last_idx; self.last_idx = idx; }
        self.cur_id = id; self.last_sig = sig;
        self.publish(idx, ids.len(), &err);
    }

    fn publish(&mut self, idx: usize, count: usize, err: &str) {
        self.last_names = Instant::now();
        let names: Vec<String> = self.vd.desktops().map(|ds| ds.iter().map(|d| self.vd.name(d)).collect()).unwrap_or_default();
        let s = serde_json::json!({"event":"desktop_changed","idx":idx,"count":count,"names":names,"fps":self.last_fps,"paused":PAUSED.load(Ordering::SeqCst),"version":env!("CARGO_PKG_VERSION"),
            "animator":self.anim.is_some(),"audio":self.audio.is_some() && self.audio_err.is_empty(),"audio_error":self.audio_err,
            "engine_enabled":self.cfg.engine_enabled,"hook_installed":crate::input::installed(),"hook_reinstalls":crate::input::REINSTALLS.load(Ordering::Relaxed),"last_error":err}).to_string();
        *STATUS.lock().unwrap() = s.clone();
        emit(&s);
        let t = TRAY_HWND.load(Ordering::SeqCst);
        if t != 0 && idx != self.tray_idx {
            if self.cfg.popup && self.tray_idx != usize::MAX { let name = names.get(idx).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| format!("Desktop {}", idx + 1)); crate::osd::show(&(idx + 1).to_string(), &name); }
            self.tray_idx = idx; unsafe { let _ = PostMessageW(Some(HWND(t as *mut _)), WM_APP + 2, WPARAM(idx + 1), LPARAM(0)); } }
    }

    /// number the frames for `--watch`
    pub fn mark(&mut self, on: bool) { if let Some(a) = self.anim.as_mut() { a.mark = on.then_some(0); } }
    /// as after a change of the resolution
    pub fn new_animator(&mut self) { self.anim = None; }
    pub fn overlay(&self) -> Option<(HWND, bool)> { self.anim.as_ref().map(|a| (a.hwnd, a.still)) }
    pub fn overlay_up(&self) -> bool { self.anim.as_ref().is_some_and(|a| a.overlay_up()) }
    pub fn go_pub(&mut self, n: usize) -> Result<(), String> { self.go_inner(n, true) }
    pub fn go_exact(&mut self, n: usize) -> Result<(), String> { self.go_inner(n, false) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Cmd::*;
    #[test] fn backlog_collapses_to_the_last_desktop() {
        assert_eq!(coalesce(vec![Warm, Goto(1), Warm, Goto(2), Goto(0)]), vec![Show(0)]);
        assert_eq!(coalesce(vec![Goto(3)]), vec![Goto(3)]);             // a single press keeps its back-and-forth meaning
        assert_eq!(coalesce(vec![Goto(1), Move(2), Goto(0)]), vec![Goto(1), Move(2), Goto(0)]); // moves are never dropped
        assert_eq!(coalesce(vec![Warm]), vec![Warm]);
        // Tab twice under one Alt is two windows on; two quick Alt+Tabs are there and back
        assert_eq!(coalesce(vec![Warm, AltTab(1, 7), AltTab(1, 7), AltTab(-1, 7)]), vec![AltTab(1, 7)]);
        assert_eq!(coalesce(vec![AltTab(1, 7), AltTab(1, 9)]), vec![AltTab(1, 7), AltTab(1, 9)]);
    }
}
