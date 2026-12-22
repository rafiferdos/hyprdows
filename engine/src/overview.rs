//! The overview of all workspaces, on the animator's overlay window. Runs on the worker thread until it is closed; the
//! overlay's window procedure puts mouse and keyboard into a queue, hotkeys keep arriving on the worker's channel.
//! Windows are drawn from live captures (live.rs); scene.rs decides where everything is and paints it.
use crate::anim::Animator;
use crate::config::{AnimCfg, Config};
use crate::live::{self, Live};
use crate::scene::{Act, Painter, Phase, Scene, Win};
use crate::vd::Vd;
use crate::worker::{self, Cmd};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Debug, Clone, Copy)]
pub enum Ev { Mouse(f32, f32), Down(f32, f32), Up(f32, f32), Wheel(i32), Side(i32), Key(u32), Char(char), Lost, Close }
static OPEN: AtomicBool = AtomicBool::new(false);
static EVENTS: Mutex<VecDeque<Ev>> = Mutex::new(VecDeque::new());
pub fn post(e: Ev) { EVENTS.lock().unwrap().push_back(e); }
pub fn is_open() -> bool { OPEN.load(Ordering::SeqCst) }

/// Messages of the overlay window, while the overview is open.
pub fn on_message(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    // the overlay lives as long as the engine: Alt+F4 only closes the overview
    if m == WM_CLOSE { if is_open() { post(Ev::Close); } return Some(LRESULT(0)); }
    if !is_open() { return None; }
    // the self-test must not be steered by the hand on the mouse
    if (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&m) && std::env::var_os("HYPRDOWS_OVERVIEW_ONLY").is_some() { return Some(LRESULT(0)); }
    let at = || ((l.0 & 0xFFFF) as i16 as f32, (l.0 >> 16 & 0xFFFF) as i16 as f32);
    match m {
        WM_MOUSEMOVE => { let (x, y) = at(); post(Ev::Mouse(x, y)); }
        WM_LBUTTONDOWN => { let (x, y) = at(); unsafe { SetCapture(h); } post(Ev::Down(x, y)); }
        WM_LBUTTONUP => { let (x, y) = at(); unsafe { let _ = ReleaseCapture(); } post(Ev::Up(x, y)); }
        WM_MOUSEWHEEL => post(Ev::Wheel((w.0 >> 16) as u16 as i16 as i32)),
        WM_MOUSEHWHEEL => post(Ev::Side(-((w.0 >> 16) as u16 as i16 as i32))),
        WM_KEYDOWN => post(Ev::Key(w.0 as u32)),
        WM_CHAR => if let Some(c) = char::from_u32(w.0 as u32).filter(|c| !c.is_control()) { post(Ev::Char(c)) },
        WM_SYSKEYDOWN | WM_SYSKEYUP | WM_SYSCHAR => if m == WM_SYSKEYDOWN && w.0 == 0x73 { post(Ev::Close) }, // no window menu for Alt
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => post(Ev::Lost),
        _ => return None,
    }
    Some(LRESULT(0))
}

pub enum Snd { Open(f32), Step(i32), /** the carousel turns */ Ring(i32), Close(i32), Drop }

/// Alt+Tab: the windows, last used first. `base` = the one in use (-1: none is), `steps` = how often Tab was pressed so far.
pub struct Switch { pub wins: Vec<Win>, pub base: isize, pub steps: isize, /** see input::alt_held */ pub session: u64 }

pub struct Env<'a> { pub switch: Option<Switch>, pub vd: &'a Vd, pub cfg: &'a Config, pub rx: Option<&'a Receiver<Cmd>>, pub stuck: &'a HashSet<isize>, pub sound: &'a mut dyn FnMut(Snd) }

#[derive(Default, Debug, Clone, Copy)]
pub struct Report { pub open_gap: f32, pub close_gap: f32, pub ring_gap: f32, pub first_ms: f32, /** from letting go to the real desktop */ pub leave_ms: f32, pub gpu_ms: Option<f32>, pub windows: usize, pub pictures: usize, pub focused: bool, pub clean: bool, pub live_frames: u32 }

fn accent() -> [f32; 3] {
    let (mut v, mut n) = (0xFFD4_7800u32, 4u32); // ABGR
    unsafe { let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)); }
    // a very dark accent would not show as an outline
    let c = [v & 255, v >> 8 & 255, v >> 16 & 255].map(|c| c as f32 / 255.0); let top = c.iter().cloned().fold(0.05, f32::max); let up = (0.75 / top).max(1.0); c.map(|c| (c * up).min(1.0))
}

/// The windows of all workspaces, front to back.
fn windows(vd: &Vd, ids: &[GUID], cur: usize, w: f32, h: f32, any_screen: bool) -> Vec<Win> {
    let only = std::env::var("HYPRDOWS_OVERVIEW_ONLY").ok(); // tests and screenshots: only windows whose title starts like this
    worker::all_windows().into_iter().filter_map(|win| {
        unsafe { if !IsWindowVisible(win).as_bool() || GetWindowTextLengthW(win) == 0 || GetWindowLongW(win, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0 { return None; } }
        if matches!(worker::class_name(win).as_str(), "Windows.UI.Core.CoreWindow" | "Progman" | "WorkerW" | "Shell_TrayWnd") { return None; }
        let title = worker::title(win); if only.as_ref().is_some_and(|o| !title.starts_with(o.as_str())) { return None; }
        let id = vd.window_desktop(win)?; let desk = ids.iter().position(|i| *i == id);
        if !vd.in_switchers(win) || desk == Some(cur) && worker::cloak_bits(win) != 0 { return None; }
        if desk.is_none() && !vd.is_pinned(win) { return None; }
        let small = unsafe { IsIconic(win).as_bool() };
        let r = worker::frame_rect(win)?;
        if !small && !any_screen && (r[2] <= 0.0 || r[3] <= 0.0 || r[0] >= w || r[1] >= h) { return None; } // on another monitor
        let path = worker::exe_path(win);
        let icon = vd.app_id(win).filter(|a| a.contains('!')).map_or_else(|| path.clone(), |a| format!("shell:AppsFolder\\{a}"));
        Some(Win::new(win.0 as isize, desk, [r[0] / w, r[1] / h, (r[2] - r[0]) / w, (r[3] - r[1]) / h], small, title, path.rsplit('\\').next().unwrap_or("").into(), icon, None))
    }).take(60).collect()
}

/// The same, last used first, and whether the first one is in use right now.
pub fn recent(vd: &Vd, ids: &[GUID], cur: usize, w: f32, h: f32, all: bool) -> (Vec<Win>, bool) {
    let mut v = windows(vd, ids, cur, w, h, true); if !all { v.retain(|x| x.desk.is_none_or(|d| d == cur)); }
    let used = worker::RECENT.lock().unwrap().clone(); let front = unsafe { GetForegroundWindow() }; let (front, owner) = (front.0 as isize, unsafe { GetAncestor(front, GA_ROOTOWNER) }.0 as isize);
    let is = v.iter().position(|x| x.hwnd == front).or_else(|| v.iter().position(|x| x.hwnd == owner)).map(|i| v[i].hwnd);
    v.sort_by_key(|x| if Some(x.hwnd) == is { 0 } else { used.iter().position(|&u| u == x.hwnd).map_or(1000, |p| p + 1) }); // stable: the others stay in stacking order
    (v, is.is_some())
}

/// App icons, loaded in the background: the first time takes a moment.
fn load_icons(keys: Vec<String>) -> Icons {
    let (tx, rx) = channel();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        for k in keys {
            let px = (|| -> Result<(u32, u32, Vec<u32>)> {
                let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(&k), None)?;
                let bmp = f.GetImage(SIZE { cx: 64, cy: 64 }, SIIGBF_ICONONLY)?;
                let mut b = BITMAP::default(); GetObjectW(bmp.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut _));
                let (w, h) = (b.bmWidth.max(1), b.bmHeight.max(1)); let mut v = vec![0u32; (w * h) as usize];
                let mut bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
                let dc = GetDC(None); GetDIBits(dc, bmp, 0, h as u32, Some(v.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS); ReleaseDC(None, dc); let _ = DeleteObject(bmp.into());
                Ok((w as u32, h as u32, v))
            })().ok();
            if tx.send((k, px)).is_err() { return; }
        }
    });
    rx
}

/// Collects pictures and icons ahead of the first opening, a little at a time, so that one is as smooth as the later ones.
pub struct Prime { from: Instant, starting: live::Starting, lives: Vec<Live>, icons: Icons }
impl Prime {
    pub fn begin(a: &mut Animator, vd: &Vd) -> Option<Prime> {
        let ids = vd.ids().ok()?; let here = vd.current_id().ok()?; let cur = ids.iter().position(|i| *i == here)?;
        let wins = windows(vd, &ids, cur, a.w as f32, a.h as f32, true);
        // the graphics driver prepares the shaders when they are used for the first time
        if let Some(mut p) = a.paint.take() {
            if !a.overlay_up() { let mut sc = Scene::new(a.w as f32, a.h as f32, 1.0, "orbit", "zoom", AnimCfg::default(), vec![String::new(); 2], 0); if let Some(w) = &a.wall.tex { let _ = p.backdrop(w); } sc.time(0.5); let v = a.view.clone(); p.draw(&v, &sc); }
            a.paint = Some(p);
        }
        let mut keys: Vec<String> = wins.iter().map(|w| w.icon.clone()).filter(|k| !k.is_empty()).collect(); keys.sort(); keys.dedup();
        Some(Prime { from: Instant::now(), starting: live::start(&a.dev, wins.iter().filter(|w| !w.small).map(|w| w.hwnd).collect()).ok()?, lives: vec![], icons: load_icons(keys) })
    }
    /// True when done.
    pub fn tick(&mut self, a: &mut Animator) -> bool {
        while let Some(l) = self.starting.next() { self.lives.push(l); }
        for l in &mut self.lives { if l.tex.is_none() && l.poll(&a.dev, &a.ctx, 0) { if let Some(t) = l.tex.as_ref().and_then(|t| crate::fx::half(&a.dev, &a.ctx, t).ok()) { a.pictures.insert(l.hwnd, t); } } }
        if let Some(p) = a.paint.as_mut() { take_icons(&self.icons, p); }
        if self.from.elapsed().as_millis() < 1500 { return false; }
        live::stop(std::mem::take(&mut self.lives)); true
    }
}

type Icons = Receiver<(String, Option<(u32, u32, Vec<u32>)>)>;
fn take_icons(icons: &Icons, paint: &mut Painter) -> bool {
    let mut any = false; while let Ok((k, px)) = icons.try_recv() { let t = px.and_then(|(w, h, v)| paint.upload(w, h, &v).ok()); paint.icons.insert(k, t); any = true; } any
}

/// Takes a new picture of a window that was just left, so that the next Alt+Tab does not show it as it was long ago.
pub struct Fresh { from: Instant, starting: live::Starting, live: Option<Live> }
impl Fresh {
    pub fn begin(a: &Animator, h: isize) -> Option<Fresh> { Some(Fresh { from: Instant::now(), starting: live::start(&a.dev, vec![h]).ok()?, live: None }) }
    /// True when done.
    pub fn tick(&mut self, a: &mut Animator) -> bool {
        if self.live.is_none() { self.live = self.starting.next(); }
        let got = self.live.as_mut().is_some_and(|l| l.poll(&a.dev, &a.ctx, 0));
        if got { if let Some((h, t)) = self.live.as_ref().and_then(|l| Some((l.hwnd, crate::fx::half(&a.dev, &a.ctx, l.tex.as_ref()?).ok()?))) { a.pictures.insert(h, t); a.pictures.retain(|&k, _| unsafe { IsWindow(Some(HWND(k as *mut _))).as_bool() }); } }
        if got || self.from.elapsed().as_millis() > 1000 { live::stop(self.live.take().into_iter().collect()); return true; } false
    }
}

/// Show the overview until something is chosen. Returns commands that came in meanwhile and still have to be carried out.
pub fn run(a: &mut Animator, env: &mut Env) -> std::result::Result<(Vec<Cmd>, Report), String> {
    let r = open(a, env);
    OPEN.store(false, Ordering::SeqCst);
    unsafe { let s = GetWindowLongW(a.hwnd, GWL_EXSTYLE); SetWindowLongW(a.hwnd, GWL_EXSTYLE, s | WS_EX_NOACTIVATE.0 as i32); }
    if r.is_err() { a.release(); }
    r
}

fn open(a: &mut Animator, env: &mut Env) -> std::result::Result<(Vec<Cmd>, Report), String> {
    let t0 = Instant::now(); let mut rep = Report::default(); let mut later = vec![];
    let ids = env.vd.ids()?; let here = env.vd.current_id()?; let cur = ids.iter().position(|i| *i == here).ok_or("current desktop not in list")?;
    let o = &env.cfg.overview; let before = unsafe { GetForegroundWindow() };
    if a.paint.is_none() { a.paint = Some(Painter::new(&a.dev, &a.ctx, a.w, a.h)?); }
    let picture = a.raise(here.to_u128())?; a.hide_from_capture(false);
    // the overview needs the keyboard
    EVENTS.lock().unwrap().clear(); OPEN.store(true, Ordering::SeqCst);
    unsafe { let s = GetWindowLongW(a.hwnd, GWL_EXSTYLE); SetWindowLongW(a.hwnd, GWL_EXSTYLE, s & !(WS_EX_NOACTIVATE.0 as i32)); }
    worker::activate(a.hwnd); rep.focused = unsafe { GetForegroundWindow() } == a.hwnd;

    let names = env.vd.desktops()?.iter().map(|d| env.vd.name(d)).collect();
    let dpi = unsafe { GetDpiForSystem() } as f32 / 96.0;
    let timing = AnimCfg { curve: o.curve.clone(), duration_ms: o.duration_ms, ..Default::default() };
    let mut sc = Scene::new(a.w as f32, a.h as f32, dpi, &o.layout, &o.animation, timing, names, cur);
    sc.snap = Some(picture.clone());
    sc.set_carousel(&env.cfg.carousel);
    let mut session = 0;
    match env.switch.take() {
        Some(s) => { session = s.session; sc.kind = "zoom".into(); sc.cfg.curve = "hyprland".into(); sc.wins = s.wins; sc.enter(s.base, s.steps); }
        None => sc.wins = windows(env.vd, &ids, cur, sc.w, sc.h, false),
    }
    rep.windows = sc.wins.len();

    a.wall.poll(&a.dev, &a.ctx);
    let mut paint = a.paint.take().ok_or("no painter")?;
    paint.look = crate::scene::Look { light: crate::anim::light_theme(), accent: accent() };
    let r = paint.backdrop(a.wall.tex.as_ref().unwrap_or(&picture));
    let (mut lives, mut order): (HashMap<isize, Live>, Vec<isize>) = (HashMap::new(), vec![]);
    let result = r.and_then(|_| {
        // nearest workspaces first
        let n = ids.len(); order.extend((0..n).map(|k| (cur + if k % 2 == 1 { k.div_ceil(2) } else { n - k / 2 }) % n).flat_map(|d| sc.on(d).collect::<Vec<_>>()).filter(|&i| !sc.wins[i].small).map(|i| sc.wins[i].hwnd));
        let mut seen = HashSet::new(); order.retain(|h| seen.insert(*h));
        for w in &mut sc.wins { if let Some(t) = a.pictures.get(&w.hwnd) { w.pic = Some(t.clone()); w.shown = 1.0; } }
        let mut keys: Vec<String> = sc.wins.iter().map(|w| w.icon.clone()).filter(|k| !k.is_empty() && !paint.icons.contains_key(k)).collect(); keys.sort(); keys.dedup();
        let icons = load_icons(keys);
        stage(a, env, &mut paint, &mut sc, &ids, &order, &icons, &mut lives, before, session, t0, &mut rep, &mut later)
    });
    rep.pictures = sc.wins.iter().filter(|w| w.pic.is_some()).count(); rep.gpu_ms = paint.timer.take(&a.ctx);
    a.paint = Some(paint); live::stop(lives.into_values().collect());
    // kept at half size: enough for a tile, and light on memory
    let old = std::mem::take(&mut a.pictures);
    a.pictures = sc.wins.iter().filter_map(|w| { let t = w.pic.as_ref()?; let t = if old.get(&w.hwnd).is_some_and(|o| o.tex == t.tex) { t.clone() } else { crate::fx::half(&a.dev, &a.ctx, t).ok()? }; Some((w.hwnd, t)) }).collect();
    for (h, t) in old { if unsafe { IsWindow(Some(HWND(h as *mut _))).as_bool() } { a.pictures.entry(h).or_insert(t); } }
    result?;
    if sc.switcher { crate::config::log(&format!("alt+tab {}: up after {:.0} ms, {} windows, {} with a picture, worst gap {:.1} ms opening, {:.1} ms closing, {:.1} ms turning, left in {:.0} ms, GPU {:.1} ms{}", env.cfg.carousel.style, rep.first_ms, rep.windows, rep.pictures, rep.open_gap, rep.close_gap, rep.ring_gap, rep.leave_ms, rep.gpu_ms.unwrap_or(0.0), if rep.focused { "" } else { ", no keyboard focus" })); }
    else { crate::config::log(&format!("overview {} {}: up after {:.0} ms, {} windows, {} with a picture, worst gap {:.1} ms opening, {:.1} ms closing, {:.1} ms in the ring, GPU {:.1} ms{}", o.layout, o.animation, rep.first_ms, rep.windows, rep.pictures, rep.open_gap, rep.close_gap, rep.ring_gap, rep.gpu_ms.unwrap_or(0.0), if rep.focused { "" } else { ", no keyboard focus" })); }
    Ok((later, rep))
}

#[allow(clippy::too_many_arguments)]
fn stage(a: &mut Animator, env: &mut Env, paint: &mut Painter, sc: &mut Scene, ids: &[GUID], order: &[isize], icons: &Icons, lives: &mut HashMap<isize, Live>, before: HWND, session: u64, t0: Instant, rep: &mut Report, later: &mut Vec<Cmd>) -> std::result::Result<(), String> {
    let o = env.cfg.overview.clone(); let period = crate::anim::refresh_ms(); let view = a.screen()?; let now_live = |w: &Live| w.tex.clone();
    let mut last = Instant::now(); let mut clock = 0.0f32; let mut started = Instant::now(); let mut total = if sc.switcher { 230.0 / env.cfg.carousel.speed } else { o.duration_ms as f32 }; let open_ms = total;
    let (mut frames, mut dirty, mut check, mut every) = (0u32, true, Instant::now(), 33u128);
    // capturing costs Windows time as well: while opening, only windows without a remembered picture are captured
    let start = |v: Vec<isize>| live::start(&a.dev, v).map_err(|e| e.to_string());
    let missing: Vec<isize> = order.iter().copied().filter(|h| !a.pictures.contains_key(h)).collect();
    // Alt+Tab is over in a moment and keeps turning: there only the window in front is live, once it rests there
    let (mut rested, mut asked) = (Instant::now(), HashSet::<isize>::new());
    let mut starting = vec![start(missing.clone())?];
    let mut travelled = false; let mut stepped = Instant::now();
    let mut shell: Option<crate::anim::Settle> = None; let mut target = None; let mut waiting = None; let (born, mut left) = (Instant::now(), Instant::now()); let settled: Mutex<(Vec<HWND>, Vec<HWND>)> = Mutex::new((vec![], vec![]));
    let done = || { let s = settled.lock().unwrap(); s.0.iter().all(|&h| worker::hidden(h)) && s.1.iter().all(|&h| worker::shown(h)) };
    (env.sound)(if sc.switcher { Snd::Ring(1) } else { Snd::Open(total) });
    loop {
        Animator::pump();
        let mut act = Act::None; let mut quiet = false; // quiet: something else took the focus, leave it there
        let events: Vec<Ev> = std::mem::take(&mut *EVENTS.lock().unwrap()).into();
        if sc.phase != Phase::Closing {
            for e in events {
                if !matches!(act, Act::None | Act::Navigated | Act::Dived) { break; }
                dirty = true;
                act = match e {
                    Ev::Mouse(x, y) => { sc.mouse([x, y]); Act::None } Ev::Down(x, y) => { sc.mouse([x, y]); sc.down([x, y]); Act::None } Ev::Up(x, y) => sc.up([x, y]),
                    Ev::Wheel(d) => sc.zoom(d), Ev::Side(d) => sc.scroll(d), Ev::Key(k) => sc.key(k, unsafe { GetKeyState(0x10) } < 0), Ev::Char(c) => sc.text(c),
                    Ev::Lost if rep.focused => { quiet = true; crate::config::log("closed: another window took the focus"); Act::Cancel } Ev::Lost => Act::None, Ev::Close => Act::Cancel,
                };
                match act { Act::Navigated => (env.sound)(if sc.inside { Snd::Ring(1) } else { Snd::Step(1) }), Act::Dived => (env.sound)(Snd::Drop), _ => {} }
                if let Act::Move(w, d) = act {
                    act = Act::None;
                    match env.vd.move_window(HWND(sc.wins[w].hwnd as *mut _), d) {
                        // the pictures of both desktops are out of date now
                        Ok(()) => { if let Some(o) = sc.wins[w].desk { a.forget(ids[o].to_u128()); } a.forget(ids[d].to_u128()); sc.wins[w].desk = Some(d); (env.sound)(Snd::Drop); }
                        Err(e) => crate::config::log(&format!("overview: could not move a window: {e}")),
                    }
                }
            }
            // hotkeys work here too
            while let Some(c) = env.rx.and_then(|r| r.try_recv().ok()) {
                if c.is_switch() { worker::SWITCHES.fetch_sub(1, Ordering::SeqCst); }
                match c {
                    // a new Alt+Tab, not another Tab of this one: finish here, then do that
                    Cmd::AltTab(d, s) if sc.switcher && s != session => { worker::SWITCHES.fetch_add(1, Ordering::SeqCst); later.push(Cmd::AltTab(d, s)); break; }
                    Cmd::AltTab(d, _) => { act = if sc.inside { sc.turn(d as isize) } else { sc.again() }; dirty = true; (env.sound)(Snd::Ring(d.signum())); }
                    Cmd::AltKey(k) => { act = sc.key(k, false); dirty = true; if act == Act::Navigated { (env.sound)(Snd::Ring(if matches!(k, 0x25 | 0x26) { -1 } else { 1 })); } }
                    Cmd::Overview if sc.switcher => {}
                    Cmd::Overview => { act = sc.again(); dirty = true; (env.sound)(if act == Act::Dived { Snd::Drop } else { Snd::Ring(1) }); } Cmd::Goto(n) | Cmd::Show(n) => act = Act::Pick(n, None),
                    Cmd::Next | Cmd::Prev => { let d = if c == Cmd::Next { -120 } else { 120 }; if sc.scroll(d) == Act::Navigated { (env.sound)(Snd::Step(1)); dirty = true; } }
                    Cmd::Warm | Cmd::Move(_) | Cmd::Last | Cmd::Pin | Cmd::Left(_) => {}
                    c => { let quit = matches!(c, Cmd::Quit | Cmd::Preview | Cmd::FocusApp | Cmd::Scratch); later.push(c); if quit { act = Act::Cancel; } }
                }
            }
            // Alt was let go: this one
            if sc.switcher && matches!(act, Act::None | Act::Navigated) && !crate::input::alt_held(session) { act = sc.pick_front(); }
            // switched by other means (touchpad, Ctrl+Win+arrow), or the screen changed: get out of the way
            if check.elapsed().as_millis() > 200 { check = Instant::now();
                let gone: Vec<isize> = sc.wins.iter().map(|w| w.hwnd).filter(|&h| unsafe { !IsWindow(Some(HWND(h as *mut _))).as_bool() }).collect();
                if !gone.is_empty() && matches!(act, Act::None | Act::Navigated) { dirty = true; for h in gone { sc.gone(h); if let Some(l) = lives.remove(&h) { live::stop(vec![l]); } } }
                if a.outdated() || env.vd.current_id().is_ok_and(|c| c != ids[sc.cur]) { crate::config::log("overview closed: the desktop or the screen changed"); a.release(); return Ok(()); } }
        }
        let pick = match act { Act::Cancel => Some((sc.cur, None)), Act::Pick(d, w) => Some((d, w)), _ => None };
        if let Some((d, _)) = pick.filter(|p| p.0 >= ids.len()) { if env.cfg.create_on_demand && d < 9 { worker::send(Cmd::Show(d)); } }
        if let Some((d, w)) = pick {
            if sc.switcher { crate::input::alt_done(session); }
            left = Instant::now();
            let d = if d < ids.len() { d } else { sc.cur }; let stay = d == sc.cur;
            // the window to type in afterwards. The one from before may have been dragged to another workspace: stay here then
            let win = w.map(|w| sc.wins[w].hwnd).or_else(|| if quiet { None } else if stay && env.vd.on_current(before) { Some(before.0 as isize) } else { sc.on(d).find(|&i| env.cfg.smart_focus && !sc.wins[i].small).map(|i| sc.wins[i].hwnd) });
            if !stay { *settled.lock().unwrap() = worker::switch_watch(env.vd, ids[sc.cur], ids[d], env.stuck); }
            sc.close(d); starting.clear(); live::stop(lives.drain().map(|l| l.1).collect());
            let vd = env.vd;
            let s = a.swap_moving(&mut || {
                if !stay && vd.switch_instant(d).is_err() { return false; }
                if quiet { return true; }
                match win.filter(|&h| unsafe { IsWindow(Some(HWND(h as *mut _))).as_bool() }) {
                    Some(h) => worker::bring(h),
                    None => if let Ok(p) = unsafe { FindWindowW(w!("Progman"), None) } { worker::activate(p); }
                }
                true
            }, &done)?;
            shell = Some(s); waiting = Some(ids[d].to_u128());
            // no picture of the target yet: its tile, as large as the screen, stands in for it
            if let Some(t) = a.snaps.get(&ids[d].to_u128()).cloned() { target = Some(t.clone()); sc.snap = Some(t); } else if !stay { sc.snap = None; }
            // hardly open yet: gone as quickly
            total = open_ms * 0.85 * if sc.switcher { (born.elapsed().as_millis() as f32 / 450.0).clamp(0.4, 1.0) } else { 1.0 }; clock = 0.0; started = Instant::now(); last = Instant::now(); frames = 0; stepped = last;
            (env.sound)(Snd::Close(if d > sc.cur { 1 } else if d < sc.cur { -1 } else { 0 }));
        }

        // the finished desktop comes in while the way out is already moving
        if let (Some(to), Some(s)) = (waiting, shell.as_mut()) { if let Some(t) = a.late(to, s) { waiting = None; target = Some(t.clone()); sc.snap = Some(t); } }
        let moving = sc.phase != Phase::Open;
        if moving { sc.time((clock / total).min(1.0)); }
        // the whole frame counts, with the wait for the refresh in it
        let now = Instant::now(); let dt = (now - stepped).as_secs_f32(); stepped = now;
        // a late frame delays the ring instead of making it jump
        let busy = sc.advance(dt.min(if sc.inside { period * 0.0015 } else { 0.04 })); dirty |= busy; let travel = sc.phase == Phase::Open && sc.travelling();
        if moving || travel { rested = now; }
        else if sc.switcher && o.live && rested.elapsed().as_millis() > 220 {
            if let Some(h) = sc.front().filter(|&i| !sc.wins[i].small).map(|i| sc.wins[i].hwnd).filter(|h| !asked.contains(h)) {
                // the one before is no longer looked at
                asked.clear(); asked.insert(h); starting.truncate(1); live::stop(lives.drain().map(|l| l.1).collect()); starting.push(live::start(&a.dev, vec![h]).map_err(|e| e.to_string())?);
            }
        }
        // pictures: few at a time while things move
        for s in &starting { while let Some(l) = s.next() { lives.insert(l.hwnd, l); } }
        let mut budget = if frames < 4 || travel && sc.wins.iter().all(|w| w.small || w.pic.is_some()) { 0 } else if moving || travel { 1 } else { 6 };
        for i in 0..sc.wins.len() {
            if budget == 0 { break; }
            if moving && sc.wins[i].pic.is_some() { continue; }
            if !o.live && lives.get(&sc.wins[i].hwnd).is_some_and(|l| l.tex.is_some()) { continue; }
            let Some(l) = lives.get_mut(&sc.wins[i].hwnd) else { continue };
            if l.poll(&a.dev, &a.ctx, if travel { every * 3 } else { every }) { budget -= 1; dirty = true; rep.live_frames += 1; sc.wins[i].pic = now_live(l); }
        }
        dirty |= take_icons(icons, paint);

        if !(dirty || moving) {
            travelled = false; last = now; unsafe { MsgWaitForMultipleObjects(None, false, 8, QS_ALLINPUT); } continue;
        }
        dirty = false; let last_one;
        match (&target, clock >= total && sc.phase == Phase::Closing) {
            // exactly the real desktop, before the overlay goes
            (Some(t), true) => { unsafe { a.ctx.CopyResource(&a.frame.tex, &t.tex); } last_one = true; }
            _ => { paint.draw(&view, sc); last_one = false; }
        }
        if moving || travel { if let Some(n) = a.mark.as_mut() { *n += 1; } }
        if last_one { a.present()? } else { a.show()? } Animator::tick();
        let gap = (Instant::now() - last).as_secs_f32() * 1000.0; last = Instant::now(); frames += 1;
        if rep.first_ms == 0.0 { rep.first_ms = t0.elapsed().as_secs_f32() * 1000.0; }
        if travel && travelled { rep.ring_gap = rep.ring_gap.max(gap); }
        travelled = travel;
        if moving {
            if frames > 2 { let g = if sc.phase == Phase::Closing { &mut rep.close_gap } else { &mut rep.open_gap }; *g = g.max(gap); }
            if clock >= total {
                if sc.phase == Phase::Opening { sc.phase = Phase::Open; sc.time(1.0); if !sc.switcher { starting.push(live::start(&a.dev, order.iter().copied().filter(|h| !missing.contains(h)).collect()).map_err(|e| e.to_string())?); } sc.snap = Some(sc.snap.take().ok_or("no picture")?); dirty = true;
                    // a GPU that needs half of every refresh for this alone gets fewer live pictures, and no shadows if it goes on
                    let ms = paint.timer.take(&a.ctx).unwrap_or(0.0);
                    if paint.slow_since.elapsed().as_secs() > 600 { paint.slow = 0; } // whatever was busy may be gone
                    paint.slow = if ms > period * 0.5 { (paint.slow + 1).min(2) } else if paint.slow >= 2 { 2 } else { 0 };
                    if paint.slow > 0 { if ms > period * 0.5 { paint.slow_since = Instant::now(); } every = 150; crate::config::log(&format!("overview: {ms:.1} ms per frame is much for this GPU, fewer live pictures{}", if paint.slow >= 2 { ", no shadows" } else { "" })); }
                } else { break; }
            }
            clock += if started.elapsed().as_millis() < 100 { gap.min(period * 1.25) } else { gap };
            if sc.phase == Phase::Closing && worker::SWITCHES.load(Ordering::SeqCst) > 0 && frames > 1 { let v = a.view.clone(); paint.draw(&v, sc); a.hide_from_capture(false); return Ok(()); } // the next switch goes on from this picture
        }
    }
    if waiting.is_some() { a.hide_from_capture(false); }
    // keep the last picture up until the real desktop is finished under it
    if let Some(mut s) = shell { let hold = Instant::now(); loop { rep.clean = s.composed(); if rep.clean || hold.elapsed() > Duration::from_millis(250) || worker::SWITCHES.load(Ordering::SeqCst) > 0 { break; } Animator::tick(); Animator::pump(); } }
    if worker::SWITCHES.load(Ordering::SeqCst) == 0 { a.release(); }
    rep.leave_ms = left.elapsed().as_secs_f32() * 1000.0;
    Ok(())
}
