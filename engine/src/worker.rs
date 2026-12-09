//! The worker thread owns every COM/D3D object. Hotkeys, tray and IPC only send it commands.
use crate::anim::{AnimEvent, Animator};
use crate::audio::Audio;
use crate::config::*;
use crate::vd::Vd;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone)]
pub enum Cmd { Goto(usize), Move(usize), Last, Pin, Next, Prev, Reload, PlaySound(String), Preview, Warm, Quit, Rename(usize, String) }

static PENDING: AtomicUsize = AtomicUsize::new(0);
static TX: OnceLock<Mutex<Sender<Cmd>>> = OnceLock::new();
static EVENTS: OnceLock<Mutex<Vec<Box<dyn Fn(&str) + Send>>>> = OnceLock::new();
pub static TRAY_HWND: AtomicIsize = AtomicIsize::new(0);
pub static PAUSED: AtomicBool = AtomicBool::new(false);
pub static STATUS: Mutex<String> = Mutex::new(String::new());

pub fn init_tx(tx: Sender<Cmd>) { let _ = TX.set(Mutex::new(tx)); }
pub fn send(c: Cmd) { PENDING.fetch_add(1, Ordering::SeqCst); if let Some(t) = TX.get() { let _ = t.lock().unwrap().send(c); } }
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
}

fn is_app_window(h: HWND) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 { return false; }
        if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { return false; }
        let mut c = 0u32; let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut c as *mut u32 as *mut _, 4); if c != 0 { return false; }
        let mut buf = [0u16; 64]; let n = GetClassNameW(h, &mut buf); let cls = String::from_utf16_lossy(&buf[..n as usize]);
        !matches!(cls.as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "HyprdowsOverlay")
    }
}

fn app_windows_zorder() -> Vec<HWND> {
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> windows::core::BOOL { (*(l.0 as *mut Vec<HWND>)).push(h); windows::core::BOOL(1) }
    let mut v: Vec<HWND> = vec![];
    unsafe { let _ = EnumWindows(Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v.into_iter().filter(|&h| is_app_window(h)).collect()
}

fn is_fullscreen() -> bool {
    unsafe {
        let h = GetForegroundWindow(); if h.0.is_null() { return false; }
        let mut buf = [0u16; 64]; let n = GetClassNameW(h, &mut buf); let cls = String::from_utf16_lossy(&buf[..n as usize]);
        if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") { return false; }
        let mut r = RECT::default(); let _ = GetWindowRect(h, &mut r);
        r.left <= 0 && r.top <= 0 && r.right >= GetSystemMetrics(SM_CXSCREEN) && r.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}

fn activate(h: HWND) {
    unsafe {
        let fg = GetForegroundWindow(); let ft = GetWindowThreadProcessId(fg, None); let me = GetCurrentThreadId();
        let attach = ft != 0 && ft != me;
        if attach { let _ = windows::Win32::System::Threading::AttachThreadInput(me, ft, true); }
        let _ = SetForegroundWindow(h);
        if attach { let _ = windows::Win32::System::Threading::AttachThreadInput(me, ft, false); }
    }
}

impl Worker {
    pub fn new(cfg: Config) -> Result<Worker, String> {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        let vd = Vd::new()?;
        let anim = match Animator::new() { Ok(a) => Some(a), Err(e) => { crate::config::log(&format!("animator unavailable: {e}")); None } };
        let audio = match Audio::new() { Ok(a) => Some(a), Err(e) => { crate::config::log(&format!("audio unavailable: {e}")); None } };
        let cur = vd.current().unwrap_or(0);
        Ok(Worker { vd, anim, audio, cfg, prev: cur, last_idx: cur, last_fps: 0.0 })
    }

    pub fn has_animator(&self) -> bool { self.anim.is_some() }
    pub fn has_audio(&self) -> bool { self.audio.is_some() }

    pub fn run(mut self, rx: Receiver<Cmd>) {
        self.sync();
        loop {
            match rx.recv_timeout(Duration::from_millis(150)) {
                Ok(c) => { PENDING.fetch_sub(1, Ordering::SeqCst); if matches!(c, Cmd::Quit) { break; } self.handle(c); }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => self.sync(),
                Err(_) => break,
            }
        }
    }

    pub fn handle(&mut self, c: Cmd) {
        if PAUSED.load(Ordering::SeqCst) && !matches!(c, Cmd::Reload | Cmd::PlaySound(_) | Cmd::Preview | Cmd::Warm) { return; }
        if !self.cfg.engine_enabled && !matches!(c, Cmd::Reload | Cmd::PlaySound(_)) { return; }
        let c_dbg = format!("{:?}", c);
        crate::config::log(&format!("cmd {c_dbg}"));
        let r: Result<(), String> = (|| {
            match c {
                Cmd::Warm => { if let Some(a) = self.anim.as_mut() { a.warm(); } }
                Cmd::Goto(n) => self.go(n)?,
                Cmd::Last => { let p = self.prev; self.go(p)? }
                Cmd::Next => { let c = self.vd.current()?; let n = (c + 1).min(self.cfg.desktops as usize - 1); if n != c { self.go(n)? } }
                Cmd::Prev => { let c = self.vd.current()?; if c > 0 { self.go(c - 1)? } }
                Cmd::Move(n) => self.move_active(n)?,
                Cmd::Pin => { let h = unsafe { GetForegroundWindow() }; if is_app_window(h) { self.vd.toggle_pin(h)?; } }
                Cmd::Reload => { self.cfg = Config::load(); crate::set_autostart(self.cfg.autostart); }
                Cmd::PlaySound(p) => { let s = self.cfg.sound.clone(); if let Some(a) = self.audio.as_mut() { a.play(&p, false, s.volume * 0.6, s.pitch, -0.2); std::thread::sleep(Duration::from_millis(140)); a.play(&p, true, s.volume, s.pitch, 0.2); } }
                Cmd::Preview => { let cur = self.vd.current()?; let n = self.vd.count()?; let t = if cur + 1 < n { cur + 1 } else { cur.saturating_sub(1) }; if t != cur { self.go_inner(t, false)?; std::thread::sleep(Duration::from_millis(300)); self.go_inner(cur, false)?; } }
                Cmd::Rename(i, n) => { self.vd.set_name(i, &n)?; }
                Cmd::Quit => {}
            }
            Ok(())
        })();
        if let Err(e) = r { crate::config::log(&format!("command {:?} failed: {e}", c_dbg)); }
        self.sync();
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
        if self.cfg.smart_focus { self.focus_top(); }
        self.launch_if_empty(target);
        Ok(())
    }

    fn snd(audio: &mut Option<Audio>, s: &SoundCfg, land: bool, dir: i32, step: u32, total: u32) {
        if s.pack == "off" || (!land && !s.ticks) { return; }
        let Some(a) = audio.as_mut() else { return };
        let d = dir as f32;
        let (pitch, pan, vol) = if land { (s.pitch + d * 0.5, d * 0.4, s.volume) }
            else { (s.pitch + d * (1.0 + 0.7 * (step as f32 - 1.0)), d * (-0.4 + 0.8 * step as f32 / total.max(1) as f32), s.volume * 0.6) };
        a.play(&s.pack, land, vol, pitch, if s.pan { pan } else { 0.0 });
    }

    fn switch_to(&mut self, from: usize, to: usize) -> Result<(), String> {
        let dir = if to > from { 1 } else { -1 };
        let mode = self.cfg.animation.mode.clone();
        let use_custom = mode == "hyprdows" && self.anim.is_some() && !(self.cfg.skip_anim_fullscreen && is_fullscreen());
        let sound = self.cfg.sound.clone();
        if use_custom {
            let ids = self.vd.ids()?;
            let mids: Vec<u128> = (if dir > 0 { (from + 1..to).collect::<Vec<_>>() } else { (to + 1..from).rev().collect() }).iter().map(|&i| ids[i].to_u128()).collect();
            let mut anim = self.anim.take().unwrap(); let mut audio = self.audio.take();
            let vd = &self.vd;
            let r = anim.run(ids[from].to_u128(), ids[to].to_u128(), &mids, &self.cfg.animation,
                &mut || vd.switch_instant(to).is_ok(), &|| PENDING.load(Ordering::SeqCst) > 0,
                &mut |e| match e { AnimEvent::Tick { step, total, dir } => Self::snd(&mut audio, &sound, false, dir, step, total), AnimEvent::Land { dir } => Self::snd(&mut audio, &sound, true, dir, 0, 1) }, dir);
            self.anim = Some(anim); self.audio = audio;
            match r {
                Ok(st) => { self.last_fps = st.frames as f32 * 1000.0 / st.ms.max(1.0); return Ok(()); }
                Err(e) => { crate::config::log(&format!("custom animation failed ({e}), using native")); }
            }
        }
        if mode == "off" { self.vd.switch_instant(to)?; } else { self.vd.switch_native(to)?; self.vd.wait_native(); }
        Self::snd(&mut self.audio, &sound, true, dir, 0, 1);
        Ok(())
    }

    fn move_active(&mut self, n: usize) -> Result<(), String> {
        let h = unsafe { GetForegroundWindow() };
        if !is_app_window(h) || n == self.vd.current()? { return Ok(()); }
        if self.cfg.create_on_demand { self.vd.ensure_count(n + 1)?; }
        self.vd.move_window(h, n)?;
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

    /// Track desktop changes from any source (Win+Tab, Ctrl+Win+Arrow, touchpad) for the tray, back-and-forth and the app.
    pub fn sync(&mut self) {
        let Ok(idx) = self.vd.current() else { return };
        let count = self.vd.count().unwrap_or(0);
        if idx != self.last_idx { self.prev = self.last_idx; self.last_idx = idx; self.publish(idx, count); }
        else if STATUS.lock().unwrap().is_empty() { self.publish(idx, count); }
    }

    fn publish(&self, idx: usize, count: usize) {
        let names: Vec<String> = self.vd.desktops().map(|ds| ds.iter().map(|d| self.vd.name(d)).collect()).unwrap_or_default();
        let s = serde_json::json!({"event":"desktop_changed","idx":idx,"count":count,"names":names,"fps":self.last_fps,"paused":PAUSED.load(Ordering::SeqCst),"version":"2.0.0",
            "animator":self.anim.is_some(),"audio":self.audio.is_some()}).to_string();
        *STATUS.lock().unwrap() = s.clone();
        emit(&s);
        let t = TRAY_HWND.load(Ordering::SeqCst);
        if t != 0 { unsafe { let _ = PostMessageW(Some(HWND(t as *mut _)), WM_APP + 2, WPARAM(idx + 1), LPARAM(0)); } }
    }

    pub fn animator_mut(&mut self) -> Option<&mut Animator> { self.anim.as_mut() }
    pub fn audio_mut(&mut self) -> Option<&mut Audio> { self.audio.as_mut() }
    pub fn go_pub(&mut self, n: usize) -> Result<(), String> { self.go_inner(n, true) }
}
