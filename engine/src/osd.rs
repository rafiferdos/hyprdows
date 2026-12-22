//! Small popup with the desktop number and name (and scratchpad notices). Lives on the main thread; any thread may `show`.
//! Excluded from capture so it never ends up in the animator's desktop snapshots.
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU8, Ordering};
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static ENABLED: AtomicBool = AtomicBool::new(true);
static HWND_OSD: AtomicIsize = AtomicIsize::new(0);
static TEXT: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
static ALPHA: AtomicU8 = AtomicU8::new(0);
const WM_SHOW: u32 = WM_APP + 20;
const HOLD: usize = 1;
const FADE: usize = 2;
const FULL: u8 = 240;

/// `big` is the headline (the desktop number), `small` the line under it.
pub fn show(big: &str, small: &str) {
    if !ENABLED.load(Ordering::Relaxed) { return; }
    let h = HWND_OSD.load(Ordering::SeqCst);
    if h == 0 { return; }
    *TEXT.lock().unwrap() = (big.to_string(), small.to_string());
    unsafe { let _ = PostMessageW(Some(HWND(h as *mut _)), WM_SHOW, WPARAM(0), LPARAM(0)); }
}

fn set_alpha(h: HWND, a: u8) {
    ALPHA.store(a, Ordering::Relaxed);
    unsafe { let _ = SetLayeredWindowAttributes(h, COLORREF(0), a, LWA_ALPHA); }
}

unsafe fn paint(h: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(h, &mut ps);
    let mut rc = RECT::default(); let _ = GetClientRect(h, &mut rc);
    let bg = CreateSolidBrush(COLORREF(0x00242020)); FillRect(dc, &rc, bg); let _ = DeleteObject(bg.into());
    SetBkMode(dc, TRANSPARENT); SetTextColor(dc, COLORREF(0x00FFFFFF));
    let (big, small) = TEXT.lock().unwrap().clone();
    let split = rc.bottom * 2 / 3;
    for (text, size, weight, top, bottom) in [(big, split * 7 / 10, 600, rc.top, split + 4), (small, (rc.bottom - split) / 2, 400, split - 6, rc.bottom - 6)] {
        let font = CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), CLEARTYPE_QUALITY, 0, w!("Segoe UI Variable Display"));
        let old = SelectObject(dc, font.into());
        let mut t: Vec<u16> = text.encode_utf16().collect();
        let mut r = RECT { left: rc.left + 12, top, right: rc.right - 12, bottom };
        if !t.is_empty() { DrawTextW(dc, &mut t, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX); }
        SelectObject(dc, old); let _ = DeleteObject(font.into());
    }
    let _ = EndPaint(h, &ps);
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_SHOW => {
            let scale = GetDpiForWindow(h) as f32 / 96.0;
            let (width, height) = ((220.0 * scale) as i32, (150.0 * scale) as i32);
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            set_alpha(h, FULL);
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), (sw - width) / 2, sh * 2 / 3 - height / 2, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = InvalidateRect(Some(h), None, false);
            let _ = KillTimer(Some(h), FADE);
            SetTimer(Some(h), HOLD, 650, None);
            LRESULT(0)
        }
        WM_TIMER if w.0 == HOLD => { let _ = KillTimer(Some(h), HOLD); SetTimer(Some(h), FADE, 16, None); LRESULT(0) }
        WM_TIMER if w.0 == FADE => {
            let a = ALPHA.load(Ordering::Relaxed);
            if a <= 24 { let _ = KillTimer(Some(h), FADE); let _ = ShowWindow(h, SW_HIDE); } else { set_alpha(h, a - 24); }
            LRESULT(0)
        }
        WM_PAINT => { paint(h); LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    }
}

/// Call once on a thread with a message loop.
pub unsafe fn create() {
    let Ok(hi) = GetModuleHandleW(None) else { return };
    let cls = w!("HyprdowsOsd");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi.into(), lpszClassName: cls, ..Default::default() });
    let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
    let Ok(h) = CreateWindowExW(ex, cls, w!("Hyprdows popup"), WS_POPUP, 0, 0, 10, 10, None, None, Some(hi.into()), None) else { return };
    let round = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4);
    if std::env::var_os("HYPRDOWS_RECORD").is_none() { let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE); }
    HWND_OSD.store(h.0 as isize, Ordering::SeqCst);
}
