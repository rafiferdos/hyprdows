//! Keyboard hook on a dedicated thread (Microsoft: a low-level hook that is too slow is silently removed on Windows 7+,
//! so the callback only reads state, hands work to the worker through a channel and returns).
//!
//! Robustness rules learned the hard way:
//! * `GetAsyncKeyState` is the source of truth for modifiers. Event-tracked state is only a short burst fallback
//!   (an injected Win+1 can arrive in one batch before async state updates) and expires after BURST_MS, so a missed
//!   key-up can never leave a modifier "stuck".
//! * Swallowed keys never reach the system's key state, so auto-repeat protection is time based and expires too.
//! * A Raw Input watchdog notices when the hook has stopped seeing keys and reinstalls it.
use crate::config::{self, Config, MOD_ALT, MOD_CTRL, MOD_SHIFT, MOD_WIN};
use crate::worker::{self, Cmd};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Input::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const BURST_MS: u64 = 150;
pub const HELD_MS: u64 = 1200;
const MAGIC: usize = 0x4859_5052; // marks our own injected keys

// ---------- pure logic (unit-tested) ----------
const GROUPS: [(u8, &[u32]); 4] = [(MOD_WIN, &[0x5B, 0x5C]), (MOD_SHIFT, &[0xA0, 0xA1, 0x10]), (MOD_CTRL, &[0xA2, 0xA3, 0x11]), (MOD_ALT, &[0xA4, 0xA5, 0x12])];

/// Returns (modifier mask, mask of modifiers that were only known from the burst fallback).
pub fn resolve_mods(async_down: &dyn Fn(u32) -> bool, tracked_ts: &dyn Fn(u32) -> u64, now: u64) -> (u8, u8) {
    let (mut mods, mut burst) = (0u8, 0u8);
    for (bit, vks) in GROUPS {
        let a = vks.iter().any(|&v| async_down(v));
        let t = vks.iter().any(|&v| { let ts = tracked_ts(v); ts > 0 && now.saturating_sub(ts) <= BURST_MS });
        if a || t { mods |= bit; }
        if !a && t { burst |= bit; }
    }
    (mods, burst)
}

#[derive(Default)]
pub struct Held(Vec<(u32, u64)>);
impl Held {
    /// A swallowed key went down again: true if it is auto-repeat of a press we already handled.
    pub fn is_repeat(&mut self, vk: u32, now: u64) -> bool {
        self.0.retain(|e| now.saturating_sub(e.1) <= HELD_MS);
        if let Some(e) = self.0.iter_mut().find(|e| e.0 == vk) { e.1 = now; true } else { false }
    }
    pub fn add(&mut self, vk: u32, now: u64) { self.0.push((vk, now)); }
    /// Key-up: true if we swallowed the matching key-down (so the key-up is swallowed too).
    pub fn release(&mut self, vk: u32) -> bool { if let Some(i) = self.0.iter().position(|e| e.0 == vk) { self.0.remove(i); true } else { false } }
}

// ---------- shared state ----------
struct Binding { mods: u8, vk: u32, cmd: Cmd }
static BINDINGS: Mutex<Vec<Binding>> = Mutex::new(Vec::new());
static HELD: Mutex<Held> = Mutex::new(Held(Vec::new()));
static TRACK: [AtomicU64; 256] = [const { AtomicU64::new(0) }; 256];
static WIN_DOWN: AtomicBool = AtomicBool::new(false);
static MASKED: AtomicBool = AtomicBool::new(false);
pub static ENGINE_ON: AtomicBool = AtomicBool::new(true);
static HOOK: AtomicIsize = AtomicIsize::new(0);
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
static HOOK_LAST_EVENT: AtomicU64 = AtomicU64::new(0);
static RAW_LAST_DOWN: AtomicU64 = AtomicU64::new(0);
static LAST_REINSTALL: AtomicU64 = AtomicU64::new(0);
pub static REINSTALLS: AtomicU32 = AtomicU32::new(0);

pub static WHEEL: AtomicBool = AtomicBool::new(true);
static MOUSE_HOOK: AtomicIsize = AtomicIsize::new(0);
static WHEEL_TRAVEL: AtomicI32 = AtomicI32::new(0);
const WM_WHEEL_ON: u32 = WM_APP + 13;
const WM_WHEEL_OFF: u32 = WM_APP + 14;
const WM_REINSTALL: u32 = WM_APP + 10;
const WM_UNHOOK: u32 = WM_APP + 11;
const WM_SILENT_UNHOOK: u32 = WM_APP + 12;

/// Alt+Tab belongs to Hyprdows. `ALT_SINCE` is when it started, 0 = not in use: the hook sets it at the first Tab, and ends it
/// when Alt goes up. All of it is lock-free, like everything the hook touches.
pub static ALT_TAB: AtomicBool = AtomicBool::new(false);
pub static SKIP_FULLSCREEN: AtomicBool = AtomicBool::new(true);
static ALT_SINCE: AtomicU64 = AtomicU64::new(0);
static ALT_DOWN: AtomicBool = AtomicBool::new(false);
static TAB_LAST: AtomicU64 = AtomicU64::new(0);
/// the self-test holds a key that is not there
static ALT_FAKE: AtomicBool = AtomicBool::new(false);
/// Tab held down goes on by itself, at a pace that can be followed
const TAB_REPEAT_MS: u64 = 170;

/// Alt is still down since this Alt+Tab (`session` = when it started). If its key-up was lost, the state of the keyboard decides.
pub fn alt_held(session: u64) -> bool { session != 0 && ALT_SINCE.load(Ordering::SeqCst) == session && (ALT_FAKE.load(Ordering::SeqCst) || async_down(0x12) || held_for(session) <= BURST_MS) }
/// Done with this one. A newer one, begun meanwhile, goes on.
pub fn alt_done(session: u64) { let _ = ALT_SINCE.compare_exchange(session, 0, Ordering::SeqCst, Ordering::SeqCst); }
pub fn held_for(session: u64) -> u64 { now_ms().saturating_sub(session) }
/// Hold and release Alt without a keyboard, for the self-test and for showing a carousel from the app. Returns the session.
pub fn fake_down() -> u64 { let s = now_ms().max(ALT_SINCE.load(Ordering::SeqCst) + 1); ALT_FAKE.store(true, Ordering::SeqCst); ALT_SINCE.store(s, Ordering::SeqCst); s }
pub fn fake_up() { ALT_FAKE.store(false, Ordering::SeqCst); ALT_SINCE.store(0, Ordering::SeqCst); }

fn now_ms() -> u64 { unsafe { GetTickCount64() } }
fn async_down(vk: u32) -> bool { unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 } }
fn active() -> bool { ENGINE_ON.load(Ordering::Relaxed) && !worker::PAUSED.load(Ordering::Relaxed) }
pub fn installed() -> bool { HOOK.load(Ordering::SeqCst) != 0 }

pub fn load_bindings(c: &Config) {
    let mut v = vec![];
    for s in c.active_shortcuts() {
        let Some((mods, vk)) = config::parse_keys(&s.keys) else { continue };
        let a = s.action.as_str();
        let n = a.split(':').nth(1).and_then(|x| x.parse::<usize>().ok()).unwrap_or(1).saturating_sub(1);
        let cmd = match a.split(':').next().unwrap_or("") {
            "goto" => Cmd::Goto(n), "move" => Cmd::Move(n), "overview" => Cmd::Overview,
            "last" => Cmd::Last, "pin" => Cmd::Pin, "scratch" => Cmd::Scratch, "scratch_set" => Cmd::ScratchSet, "next" => Cmd::Next, "prev" => Cmd::Prev, _ => continue,
        };
        v.push(Binding { mods, vk, cmd });
    }
    *BINDINGS.lock().unwrap() = v;
}

/// Inject an unassigned key while Win is held so releasing Win does not open the Start menu.
fn mask_start() {
    if !MASKED.swap(true, Ordering::SeqCst) { mask(); }
}
/// Press a key that means nothing.
pub fn mask() {
    let k = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: f, dwExtraInfo: MAGIC, ..Default::default() } } };
    unsafe { SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32); }
}

/// Press Win+Tab for the user: Windows' own overview, when ours is not possible.
pub fn task_view() {
    let k = |vk, f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), dwFlags: f, dwExtraInfo: MAGIC, ..Default::default() } } };
    let up = KEYEVENTF_KEYUP; let none = KEYBD_EVENT_FLAGS(0);
    unsafe { SendInput(&[k(0x5B, none), k(0x09, none), k(0x09, up), k(0x5B, up)], std::mem::size_of::<INPUT>() as i32); }
}

fn is_modifier(vk: u32) -> bool { matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) }

unsafe extern "system" fn ll_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        let now = now_ms();
        HOOK_LAST_EVENT.store(now, Ordering::Relaxed); // heartbeat for the watchdog, includes our own injected keys
        if k.dwExtraInfo != MAGIC {
            let is_down = wp.0 as u32 == WM_KEYDOWN || wp.0 as u32 == WM_SYSKEYDOWN;
            let vk = k.vkCode;
            if vk < 256 { TRACK[vk as usize].store(if is_down { now } else { 0 }, Ordering::Relaxed); }
            if matches!(vk, 0xA4 | 0xA5 | 0x12) {
                // left Alt goes down: Alt+Tab may follow, so look at the screen now
                if is_down { if !ALT_DOWN.swap(true, Ordering::Relaxed) && vk != 0xA5 && ALT_TAB.load(Ordering::Relaxed) && active() { worker::send(Cmd::Warm); } }
                else { ALT_DOWN.store(false, Ordering::Relaxed); ALT_SINCE.store(0, Ordering::SeqCst); }
            }
            if vk == 0x5B || vk == 0x5C {
                if is_down { if !WIN_DOWN.swap(true, Ordering::Relaxed) { MASKED.store(false, Ordering::Relaxed); if active() { worker::send(Cmd::Warm); if WHEEL.load(Ordering::Relaxed) { post(WM_WHEEL_ON); } } } } else { WIN_DOWN.store(false, Ordering::Relaxed); post(WM_WHEEL_OFF); }
            } else if is_down {
                if active() && !is_modifier(vk) {
                    if let Ok(mut held) = HELD.try_lock() {
                        let repeat = held.is_repeat(vk, now);
                        let (mods, burst) = resolve_mods(&async_down, &|v| TRACK[(v & 255) as usize].load(Ordering::Relaxed), now);
                        let since = ALT_SINCE.load(Ordering::SeqCst);
                        if vk == 0x09 && ALT_TAB.load(Ordering::Relaxed) && mods & !MOD_SHIFT == MOD_ALT && (since != 0 || crate::overview::is_open() || !(SKIP_FULLSCREEN.load(Ordering::Relaxed) && worker::is_fullscreen())) {
                            if repeat && now.saturating_sub(TAB_LAST.load(Ordering::Relaxed)) < TAB_REPEAT_MS { return LRESULT(1); }
                            TAB_LAST.store(now, Ordering::Relaxed); if !repeat { held.add(vk, now); } drop(held);
                            // the program in front must not take the lone Alt for a call to its menu
                            // (and a bare Alt+Shift would change the keyboard language)
                            if since == 0 { ALT_SINCE.store(now, Ordering::SeqCst); } if since == 0 || mods & MOD_SHIFT != 0 { mask(); }
                            worker::send(Cmd::AltTab(if mods & MOD_SHIFT != 0 { -1 } else { 1 }, if since == 0 { now } else { since })); return LRESULT(1);
                        }
                        if repeat { return LRESULT(1); } // auto-repeat of a press we already handled
                        // Esc, Enter and the arrows steer it: with Alt down Windows would take them for something else
                        if since != 0 && matches!(vk, 0x0D | 0x1B | 0x25..=0x28) && mods & MOD_ALT != 0 { held.add(vk, now); drop(held); worker::send(Cmd::AltKey(vk)); return LRESULT(1); }
                        let hit = BINDINGS.try_lock().ok().and_then(|b| b.iter().find(|b| b.vk == vk && b.mods == mods).map(|b| b.cmd.clone()));
                        if mods & MOD_WIN != 0 && vk != 0xE8 { config::log(&format!("hook: vk={vk:#04x} mods={mods:#x}{} -> {}", if burst != 0 { format!(" (burst {burst:#x})") } else { String::new() }, hit.as_ref().map_or("no binding".to_string(), |c| format!("{c:?}")))); }
                        if let Some(c) = hit { held.add(vk, now); drop(held); mask_start(); worker::send(c); return LRESULT(1); }
                    }
                }
            } else if let Ok(mut held) = HELD.try_lock() {
                if held.release(vk) { return LRESULT(1); }
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

// ---------- Win + wheel ----------
// A mouse hook sees every mouse move, so it only exists while Win is held.
fn post(msg: u32) {
    let t = HOOK_THREAD.load(Ordering::SeqCst);
    if t != 0 { unsafe { let _ = PostThreadMessageW(t, msg, WPARAM(0), LPARAM(0)); } }
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && wp.0 as u32 == WM_MOUSEWHEEL {
        if !(async_down(0x5B) || async_down(0x5C)) { post(WM_WHEEL_OFF); } // missed the key-up
        else if active() && !crate::overview::is_open() && !(async_down(0x10) || async_down(0x11) || async_down(0x12)) {
            let m = &*(lp.0 as *const MSLLHOOKSTRUCT);
            let delta = (m.mouseData >> 16) as u16 as i16 as i32;
            let travel = WHEEL_TRAVEL.load(Ordering::Relaxed) + delta; // touchpads send many small steps
            if travel.abs() >= 120 { WHEEL_TRAVEL.store(0, Ordering::Relaxed); mask_start(); worker::send(if travel > 0 { Cmd::Prev } else { Cmd::Next }); }
            else { WHEEL_TRAVEL.store(travel, Ordering::Relaxed); }
            return LRESULT(1);
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

unsafe fn wheel_hook(on: bool) {
    let h = MOUSE_HOOK.load(Ordering::SeqCst);
    if on && h == 0 {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        WHEEL_TRAVEL.store(0, Ordering::Relaxed);
        if let Ok(h) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), Some(hi.into()), 0) { MOUSE_HOOK.store(h.0 as isize, Ordering::SeqCst); }
    } else if !on && h != 0 {
        let _ = UnhookWindowsHookEx(HHOOK(h as *mut _));
        MOUSE_HOOK.store(0, Ordering::SeqCst);
    }
}

// ---------- hook thread ----------
unsafe fn install() {
    let hi = GetModuleHandleW(None).unwrap();
    match SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_proc), Some(hi.into()), 0) {
        Ok(h) => { HOOK.store(h.0 as isize, Ordering::SeqCst); HOOK_LAST_EVENT.store(now_ms(), Ordering::Relaxed); config::log("hook installed"); }
        Err(e) => { HOOK.store(0, Ordering::SeqCst); config::log(&format!("hook install FAILED: {e}")); }
    }
}
unsafe fn uninstall() {
    let h = HOOK.swap(0, Ordering::SeqCst);
    if h != 0 { let _ = UnhookWindowsHookEx(HHOOK(h as *mut _)); }
}

pub fn request_reinstall(why: &str) {
    let t = HOOK_THREAD.load(Ordering::SeqCst);
    if t == 0 { return; }
    REINSTALLS.fetch_add(1, Ordering::Relaxed);
    LAST_REINSTALL.store(now_ms(), Ordering::Relaxed);
    config::log(&format!("hook reinstall requested: {why}"));
    unsafe { let _ = PostThreadMessageW(t, WM_REINSTALL, WPARAM(0), LPARAM(0)); }
}

pub fn start() {
    std::thread::Builder::new().name("hook".into()).spawn(|| unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        HOOK_THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        install();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            match msg.message {
                WM_REINSTALL => { uninstall(); install(); }
                WM_WHEEL_ON => wheel_hook(true),
                WM_WHEEL_OFF => wheel_hook(false),
                WM_UNHOOK => { uninstall(); config::log("hook removed (debug)"); }
                WM_SILENT_UNHOOK => { // what Windows does on a hook timeout: the hook vanishes but we are not told
                    let h = HOOK.load(Ordering::SeqCst); if h != 0 { let _ = UnhookWindowsHookEx(HHOOK(h as *mut _)); } config::log("hook silently removed (debug)"); }
                _ => { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
            }
        }
    }).expect("hook thread");
    std::thread::Builder::new().name("hook-watchdog".into()).spawn(|| unsafe { watchdog() }).expect("watchdog thread");
}

// ---------- watchdog: Raw Input is delivered independent of LL hook removal ----------
unsafe extern "system" fn wd_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_INPUT => {
            let mut size = 0u32; let hdr = std::mem::size_of::<RAWINPUTHEADER>() as u32;
            GetRawInputData(HRAWINPUT(l.0 as *mut _), RID_INPUT, None, &mut size, hdr);
            if size > 0 {
                let mut buf = vec![0u8; size as usize];
                if GetRawInputData(HRAWINPUT(l.0 as *mut _), RID_INPUT, Some(buf.as_mut_ptr() as *mut _), &mut size, hdr) != u32::MAX {
                    let ri = &*(buf.as_ptr() as *const RAWINPUT);
                    if ri.header.dwType == RIM_TYPEKEYBOARD.0 && ri.data.keyboard.Flags & 1 == 0 { RAW_LAST_DOWN.store(now_ms(), Ordering::Relaxed); }
                }
            }
            DefWindowProcW(h, m, w, l)
        }
        WM_TIMER => {
            let (raw, hook, now) = (RAW_LAST_DOWN.load(Ordering::Relaxed), HOOK_LAST_EVENT.load(Ordering::Relaxed), now_ms());
            // a key reached the system more than 400 ms ago, yet the hook saw nothing since: it has been removed
            if raw > 0 && raw > hook && now - raw >= 400 && now - LAST_REINSTALL.load(Ordering::Relaxed) > 3000 { request_reinstall("raw input saw keys the hook missed"); }
            else if !installed() && now - LAST_REINSTALL.load(Ordering::Relaxed) > 3000 { request_reinstall("hook not installed"); }
            LRESULT(0)
        }
        WM_WTSSESSION_CHANGE if w.0 as u32 == WTS_SESSION_UNLOCK => { request_reinstall("session unlocked"); LRESULT(0) }
        WM_POWERBROADCAST if w.0 as u32 == 0x12 /* PBT_APMRESUMEAUTOMATIC */ => { request_reinstall("resume from sleep"); LRESULT(1) }
        _ => DefWindowProcW(h, m, w, l),
    }
}

unsafe fn watchdog() {
    let hi = GetModuleHandleW(None).unwrap();
    let cls = w!("HyprdowsInput");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wd_proc), hInstance: hi.into(), lpszClassName: cls, ..Default::default() });
    let Ok(hw) = CreateWindowExW(WINDOW_EX_STYLE(0), cls, w!("Hyprdows input"), WS_OVERLAPPED, 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(hi.into()), None) else { config::log("watchdog window failed"); return };
    let dev = RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: hw };
    if RegisterRawInputDevices(&[dev], std::mem::size_of::<RAWINPUTDEVICE>() as u32).is_err() { config::log("raw input registration failed (watchdog limited)"); }
    let _ = WTSRegisterSessionNotification(hw, NOTIFY_FOR_THIS_SESSION);
    SetTimer(Some(hw), 1, 250, None);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
}

// ---------- debug hooks used by the verification suite ----------
pub fn debug(what: &str) -> String {
    let now = now_ms();
    match what {
        "stale_shift" => { TRACK[0xA0].store(now.saturating_sub(60_000), Ordering::Relaxed); "faked a lost Shift key-up (tracked 60 s ago)".into() }
        "stale_ctrl" => { TRACK[0xA2].store(now.saturating_sub(60_000), Ordering::Relaxed); "faked a lost Ctrl key-up".into() }
        "stale_held" => { HELD.lock().unwrap().add(0x32, now.saturating_sub(60_000)); HELD.lock().unwrap().add(0x31, now.saturating_sub(60_000)); "faked lost key-ups for 1 and 2".into() }
        "silent_unhook" => { let t = HOOK_THREAD.load(Ordering::SeqCst); unsafe { let _ = PostThreadMessageW(t, WM_SILENT_UNHOOK, WPARAM(0), LPARAM(0)); } "silent unhook requested".into() }
        "unhook" => { let t = HOOK_THREAD.load(Ordering::SeqCst); unsafe { let _ = PostThreadMessageW(t, WM_UNHOOK, WPARAM(0), LPARAM(0)); } "unhook requested".into() }
        _ => format!("installed={} reinstalls={} last_event_ago_ms={} raw_last_ago_ms={}", installed(), REINSTALLS.load(Ordering::Relaxed), now.saturating_sub(HOOK_LAST_EVENT.load(Ordering::Relaxed)), now.saturating_sub(RAW_LAST_DOWN.load(Ordering::Relaxed))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WIN: u32 = 0x5B; const LSHIFT: u32 = 0xA0;

    fn mods(down: &[u32], tracked: &[(u32, u64)], now: u64) -> (u8, u8) {
        resolve_mods(&|v| down.contains(&v), &|v| tracked.iter().find(|t| t.0 == v).map_or(0, |t| t.1), now)
    }

    #[test] fn plain_win_digit() { assert_eq!(mods(&[WIN], &[], 1000), (MOD_WIN, 0)); }
    #[test] fn real_shift_is_seen() { assert_eq!(mods(&[WIN, LSHIFT], &[], 1000).0, MOD_WIN | MOD_SHIFT); }
    #[test] fn lost_key_up_does_not_stick_shift() {
        // Shift tracked as down 60 s ago (its key-up never arrived), async says up: must not count
        assert_eq!(mods(&[WIN], &[(LSHIFT, 1000)], 61_000), (MOD_WIN, 0));
    }
    #[test] fn burst_fallback_covers_batched_injection() {
        // Win went down 5 ms ago and async state has not caught up yet
        assert_eq!(mods(&[], &[(WIN, 995)], 1000), (MOD_WIN, MOD_WIN));
    }
    #[test] fn burst_expires() { assert_eq!(mods(&[], &[(WIN, 500)], 1000).0, 0); }
    #[test] fn right_side_modifiers_count() { assert_eq!(mods(&[0x5C, 0xA3], &[], 1).0, MOD_WIN | MOD_CTRL); }

    #[test] fn auto_repeat_is_swallowed_then_expires() {
        let mut h = Held::default();
        assert!(!h.is_repeat(0x32, 0)); h.add(0x32, 0);
        assert!(h.is_repeat(0x32, 500));      // repeat while held
        assert!(h.is_repeat(0x32, 1400));     // repeats keep it alive
        assert!(!h.is_repeat(0x32, 1400 + HELD_MS + 1)); // key-up lost: entry expires, next press works
    }
    #[test] fn lost_key_up_does_not_block_digit_forever() {
        let mut h = Held::default(); h.add(0x32, 0);
        assert!(!h.is_repeat(0x32, 60_000));
    }
    #[test] fn key_up_releases_and_is_swallowed_once() {
        let mut h = Held::default(); h.add(0x31, 0);
        assert!(h.release(0x31)); assert!(!h.release(0x31));
        assert!(!h.is_repeat(0x31, 10));
    }
}
