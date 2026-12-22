//! Hyprland-style desktop switch animator.
//! A topmost overlay shows the old desktop, we switch desktops *instantly* underneath it, take one picture of the finished
//! new desktop (Desktop Duplication) and play the transition between the two; 1->3 can pass a cached picture of 2.
//!
//! What keeps it smooth, measured on an integrated GPU at 100 Hz (`--bench`):
//! - The overlay window is created once and only *cloaked* between switches: showing a hidden window flashed its old contents.
//! - Its swap chain uses the copy model. A flip-model one lost 1-3 refreshes on every switch, because Windows changes how it
//!   displays a full-screen flip window during its first ~5 frames.
//! - It is hidden from capture only until the new desktop has been captured: while it is hidden, Windows composes the
//!   desktop a second time without it, which costs refreshes on a busy desktop.
//! - A late frame at the start delays the motion instead of skipping a part of it.
//! shortcut: primary monitor only, SDR only.
use crate::config::AnimCfg;
use crate::curves::{style, Motion};
use crate::fx::{self, Moment, Renderer, Tex};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum AnimEvent { Start { ms: f32, dir: i32 }, Tick { step: u32, total: u32, dir: i32 }, Land { dir: i32 } }

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub frames: u32, pub ms: f32, pub first_motion_ms: f32, pub worst_gap_ms: f32, pub interrupted: bool,
    /// ms from the switch until the shell had finished it, and how long the overlay stayed up after the slide
    pub settle_ms: Option<f32>, pub hold_ms: f32,
    /// the shell had finished, and the finished desktop was composed, before the overlay was removed
    pub clean: bool,
    /// ms from the switch to the live picture of the new desktop (None: a remembered picture was used)
    pub live_ms: Option<f32>,
    /// what drawing one frame costs the GPU
    pub gpu_ms: Option<f32>,
}

pub struct Animator {
    pub dev: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    out1: IDXGIOutput1,
    dup: Option<IDXGIOutputDuplication>,
    pub w: u32,
    pub h: u32,
    fx: Renderer,
    /// newest desktop frame
    last: Tex,
    /// what the overlay currently shows
    pub frame: Tex,
    pub view: ID3D11RenderTargetView,
    /// copy of `frame` used as the start picture when a transition is retargeted mid-way
    hold: Tex,
    have_last: bool,
    pub snaps: HashMap<u128, Tex>,
    pub hwnd: HWND,
    swap: IDXGISwapChain1,
    up: bool,
    /// HYPRDOWS_RECORD=1: leave the overlay capturable (for screen recordings) and use cached snapshots only
    record: bool,
    /// 2 = full effects, 1 = reduced, 0 = plain slide; steps down after two slow switches in a row
    pub quality: u8,
    slow: u8,
    lowered: Instant,
    /// `--bench`: number of the current frame, stamped into the corner for `--watch`
    pub mark: Option<u32>,
    /// Hyprland style: the taskbar stands still while the desktops move
    pub still: bool,
    pub wall: crate::live::Wall,
    pub paint: Option<crate::scene::Painter>,
    /// last picture of every window, for the overview to open with
    pub pictures: HashMap<isize, Tex>,
    /// where the windows of each desktop are, for the glide styles; set before `run`
    pub windows: HashMap<u128, Vec<[f32; 4]>>,
    /// the same for the picture on screen, after a glide was interrupted
    shown: Vec<[f32; 4]>,
}

/// Watches the shell finish a switch. Times are ms since the switch.
pub struct Settle<'a> { at: i64, freq: i64, pub period: f32, done: Option<f32>, settled: &'a dyn Fn() -> bool }
impl Settle<'_> {
    fn since(&self, t: i64) -> f32 { (t - self.at) as f32 * 1000.0 / self.freq as f32 }
    pub fn check(&mut self) -> Option<f32> { if self.done.is_none() && (self.settled)() { self.done = Some(self.since(qpc())); } self.done }
    /// the finished desktop has reached the screen, under the overlay
    pub fn composed(&mut self) -> bool { let now = self.since(qpc()); self.check().is_some_and(|d| now > d + 2.0 * self.period) }
}

/// The visible taskbar of the main monitor.
fn taskbar(w: u32, h: u32) -> Option<[i32; 4]> {
    let mut r = RECT::default();
    unsafe { let b = FindWindowW(w!("Shell_TrayWnd"), None).ok()?; if !IsWindowVisible(b).as_bool() { return None; } GetWindowRect(b, &mut r).ok()?; }
    let v = [r.left.max(0), r.top.max(0), r.right.min(w as i32), r.bottom.min(h as i32)];
    (v[2] - v[0] > 8 && v[3] - v[1] > 8).then_some(v) // hidden automatically: only a thin edge is left
}

const MARK: u32 = 0xFFB5_005A;

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { crate::overview::on_message(h, m, w, l).unwrap_or_else(|| DefWindowProcW(h, m, w, l)) }

fn qpc() -> i64 { let mut t = 0i64; unsafe { let _ = QueryPerformanceCounter(&mut t); } t }

/// Drawn by the CPU. Without a working display driver the main adapter is the "Microsoft Basic Render Driver", which then
/// does not carry the software flag (DXGI overview, "Enumerating adapters").
fn software(vendor: u32, device: u32, flags: u32) -> bool { flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || (vendor, device) == (0x1414, 0x8c) }

/// (quality, slow switches in a row) after one more switch: two slow ones in a row cost one level.
fn step_down(quality: u8, slow: u8, too_slow: bool) -> (u8, u8) {
    if !too_slow { (quality, 0) } else if slow + 1 >= 2 && quality > 0 { (quality - 1, 0) } else { (quality, (slow + 1).min(2)) }
}

#[cfg(test)]
mod tests {
    use super::{software, step_down};
    #[test] fn the_basic_driver_is_not_a_gpu() { assert!(software(0x1414, 0x8c, 0)); assert!(software(1, 1, 2)); assert!(!software(0x1002, 0x164e, 0)); }
    #[test] fn weak_gpus_step_down_and_one_hiccup_does_not() {
        let run = |slow: &[bool]| slow.iter().fold((2, 0), |(q, s), &x| step_down(q, s, x)).0;
        assert_eq!(run(&[true, false, true, false]), 2); assert_eq!(run(&[true; 2]), 1); assert_eq!(run(&[true; 4]), 0); assert_eq!(run(&[true; 300]), 0);
    }
}

pub fn refresh_ms() -> f32 { unsafe { let dc = GetDC(None); let hz = GetDeviceCaps(Some(dc), VREFRESH); ReleaseDC(None, dc); 1000.0 / hz.clamp(30, 1000) as f32 } }

pub fn light_theme() -> bool {
    let (mut v, mut n) = (1u32, 4u32);
    unsafe { let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut n)); }
    v != 0
}

impl Animator {
    pub fn new() -> std::result::Result<Animator, String> {
        unsafe {
            let e = |x: windows::core::Error| x.to_string();
            let mut dev = None; let mut ctx = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx)).map_err(e)?;
            let (dev, ctx): (ID3D11Device, ID3D11DeviceContext) = (dev.ok_or("no dev")?, ctx.ok_or("no ctx")?);
            let dxgi = dev.cast::<IDXGIDevice>().map_err(e)?;
            let _ = dxgi.SetGPUThreadPriority(7); // smoother under GPU load; fails harmlessly without the privilege
            let adapter = dxgi.GetAdapter().map_err(e)?;
            // no GPU driver: leave the animation to Windows
            if adapter.cast::<IDXGIAdapter1>().and_then(|a| a.GetDesc1()).is_ok_and(|d| software(d.VendorId, d.DeviceId, d.Flags)) { return Err("no GPU driver".into()); }
            // primary output = the one whose desktop rect starts at 0,0
            let mut out = None; let mut i = 0;
            while let Ok(o) = adapter.EnumOutputs(i) { let d = o.GetDesc().map_err(e)?; if d.DesktopCoordinates.left == 0 && d.DesktopCoordinates.top == 0 { out = Some(o); break; } if out.is_none() { out = Some(o); } i += 1; }
            let out = out.ok_or("no output")?;
            let od = out.GetDesc().map_err(e)?;
            let (w, h) = ((od.DesktopCoordinates.right - od.DesktopCoordinates.left) as u32, (od.DesktopCoordinates.bottom - od.DesktopCoordinates.top) as u32);
            let out1 = out.cast::<IDXGIOutput1>().map_err(e)?;
            let (last, frame, hold) = (fx::texture(&dev, w, h, false)?, fx::texture(&dev, w, h, true)?, fx::texture(&dev, w, h, false)?);
            let fx = Renderer::new(&dev, &ctx, w, h)?; let view = fx.view(&frame)?;

            let hi = GetModuleHandleW(None).map_err(e)?;
            let cls = w!("HyprdowsOverlay");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi.into(), lpszClassName: cls, hbrBackground: HBRUSH::default(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls, w!("Hyprdows overlay"), WS_POPUP, od.DesktopCoordinates.left, od.DesktopCoordinates.top, w as i32, h as i32, None, None, Some(hi.into()), None).map_err(e)?;
            let record = std::env::var_os("HYPRDOWS_RECORD").is_some();
            if !record { let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE); }
            // no fade/zoom from DWM, and do not let the shell treat a permanent full-screen window as a fullscreen app
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as *const _, 4);
            let _ = SetPropW(hwnd, w!("NonRudeHWND"), Some(HANDLE(1 as *mut _)));

            let factory: IDXGIFactory2 = adapter.GetParent().map_err(e)?;
            let desc = DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 1, Scaling: DXGI_SCALING_STRETCH, SwapEffect: DXGI_SWAP_EFFECT_DISCARD, ..Default::default() };
            let swap = factory.CreateSwapChainForHwnd(&dev, hwnd, &desc, None, None).map_err(e)?;
            if let Ok(d1) = dev.cast::<IDXGIDevice1>() { let _ = d1.SetMaximumFrameLatency(1); }

            let mut a = Animator { dev, ctx, out1, dup: None, w, h, fx, last, frame, view, hold, have_last: false, snaps: HashMap::new(), hwnd, swap, up: false, record, quality: 2, slow: 0, lowered: Instant::now(), mark: None, still: false, wall: Default::default(), paint: None, pictures: HashMap::new(), windows: HashMap::new(), shown: vec![] };
            a.cloak(true);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            a.ensure_dup()?;
            Ok(a)
        }
    }

    fn cloak(&self, on: bool) {
        let v = BOOL(on as i32);
        unsafe { let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_CLOAK, &v as *const _ as *const _, 4); }
    }

    pub fn hide_from_capture(&self, on: bool) {
        if !self.record { unsafe { let _ = SetWindowDisplayAffinity(self.hwnd, if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }); } }
    }

    /// Compile a style's shader now rather than during the next switch.
    pub fn prepare(&mut self, id: &str) {
        (self.quality, self.slow) = (2, 0); // called when the settings change: a new style gets a fair try
        if let Err(e) = self.fx.prepare(&style(id).id).and_then(|_| if self.still { self.fx.prepare("fade") } else { Ok(()) }) { crate::config::log(&e); }
        if id.starts_with("glide") { self.wall.refresh(&self.dev); }
    }

    /// True after a resolution or DPI change, or a lost GPU device: the worker then builds a new animator.
    pub fn outdated(&self) -> bool {
        unsafe { GetSystemMetrics(SM_CXSCREEN) as u32 != self.w || GetSystemMetrics(SM_CYSCREEN) as u32 != self.h || self.dev.GetDeviceRemovedReason().is_err() }
    }

    pub fn overlay_up(&self) -> bool { self.up }

    /// Remove the overlay (after its last frame has reached the screen).
    pub fn release(&mut self) {
        if self.up { unsafe { let _ = DwmFlush(); } self.cloak(true); self.hide_from_capture(true); self.up = false; Self::pump(); }
    }

    fn ensure_dup(&mut self) -> std::result::Result<(), String> {
        if self.dup.is_none() {
            self.have_last = false; // a fresh duplication has to deliver a frame before `last` can be trusted again
            self.dup = Some(unsafe { self.out1.DuplicateOutput(&self.dev) }.map_err(|e| e.to_string())?);
        }
        Ok(())
    }

    /// Pull every pending desktop frame into `last` (cheap GPU copy). Call on Win key-down and before animating.
    pub fn warm(&mut self) {
        if self.ensure_dup().is_err() { return; }
        for _ in 0..8 {
            if self.grab(0).is_none() { break; }
        }
    }

    /// Remember what desktop `id` looks like right now.
    pub fn snapshot(&mut self, id: u128) {
        if self.have_last && !self.up { let _ = self.store(id); }
    }

    pub fn forget(&mut self, id: u128) { self.snaps.remove(&id); }

    /// Acquire one frame (timeout ms). Returns its present time (QPC) if a new desktop image was copied into `last`.
    fn grab(&mut self, timeout: u32) -> Option<i64> {
        let dup = self.dup.clone()?;
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default(); let mut res: Option<IDXGIResource> = None;
            match dup.AcquireNextFrame(timeout, &mut info, &mut res) {
                Ok(()) => {
                    let mut got = None;
                    if info.LastPresentTime != 0 {
                        if let Some(t) = res.as_ref().and_then(|r| r.cast::<ID3D11Texture2D>().ok()) {
                            let mut d = D3D11_TEXTURE2D_DESC::default(); t.GetDesc(&mut d);
                            // HDR/FP16 desktops: leave have_last false so the worker falls back to Windows' native animation
                            if d.Format == DXGI_FORMAT_B8G8R8A8_UNORM && d.Width == self.w && d.Height == self.h { self.ctx.CopyResource(&self.last.tex, &t); self.have_last = true; got = Some(info.LastPresentTime); }
                        }
                    }
                    let _ = dup.ReleaseFrame();
                    got
                }
                Err(e) => { if e.code() == DXGI_ERROR_ACCESS_LOST { self.dup = None; } None }
            }
        }
    }

    /// Debug: write the cached latest desktop frame to a 32-bit BMP (used to inspect what the animator really captured).
    pub fn dump_last(&mut self, path: &str) -> std::result::Result<(), String> {
        self.warm();
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default(); self.last.tex.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut st = None; self.dev.CreateTexture2D(&d, None, Some(&mut st)).map_err(|e| e.to_string())?; let st = st.ok_or("no staging")?;
            self.ctx.CopyResource(&st, &self.last.tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(|e| e.to_string())?;
            let (w, h) = (d.Width as usize, d.Height as usize);
            let mut out = Vec::with_capacity(54 + w * h * 4);
            out.extend(b"BM"); out.extend(((54 + w * h * 4) as u32).to_le_bytes()); out.extend([0u8; 4]); out.extend(54u32.to_le_bytes());
            out.extend(40u32.to_le_bytes()); out.extend((w as i32).to_le_bytes()); out.extend((-(h as i32)).to_le_bytes()); out.extend(1u16.to_le_bytes()); out.extend(32u16.to_le_bytes()); out.extend([0u8; 24]);
            for y in 0..h { out.extend(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w * 4)); }
            self.ctx.Unmap(&st, 0);
            std::fs::write(path, out).map_err(|e| e.to_string())
        }
    }

    pub fn store(&mut self, id: u128) -> std::result::Result<Tex, String> {
        let t = match self.snaps.get(&id) { Some(t) => t.clone(), None => { let t = fx::texture(&self.dev, self.w, self.h, false)?; self.snaps.insert(id, t.clone()); t } };
        unsafe { self.ctx.CopyResource(&t.tex, &self.last.tex); }
        Ok(t)
    }

    /// What is put on screen next. Drawing into it directly saves a copy, but `frame` does not know the picture then.
    pub fn screen(&self) -> std::result::Result<ID3D11RenderTargetView, String> {
        let bb: ID3D11Texture2D = unsafe { self.swap.GetBuffer(0) }.map_err(|e| e.to_string())?; let mut v = None;
        unsafe { self.dev.CreateRenderTargetView(&bb, None, Some(&mut v)).map_err(|e| e.to_string())?; } v.ok_or_else(|| "no target view".into())
    }

    /// Put `frame` on screen.
    pub fn present(&self) -> std::result::Result<(), String> {
        unsafe { let bb: ID3D11Texture2D = self.swap.GetBuffer(0).map_err(|e| e.to_string())?; self.ctx.CopyResource(&bb, &self.frame.tex); }
        self.show()
    }
    pub fn show(&self) -> std::result::Result<(), String> {
        unsafe {
            let bb: ID3D11Texture2D = self.swap.GetBuffer(0).map_err(|e| e.to_string())?;
            if let Some(n) = self.mark { let px = [MARK | (n & 255) << 8; 64]; self.ctx.UpdateSubresource(&bb, 0, Some(&D3D11_BOX { left: 0, top: 0, front: 0, right: 8, bottom: 8, back: 1 }), px.as_ptr() as *const _, 32, 0); }
            self.swap.Present(0, DXGI_PRESENT(0)).ok().map_err(|e| e.to_string())
        }
    }

    pub fn pump() { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } } }

    /// Wait for the next refresh.
    pub fn tick() { unsafe { if DCompositionWaitForCompositorClock(None, 100) != 0 { let _ = DwmFlush(); } } }

    /// Put the overlay up, showing the desktop exactly as it is.
    pub fn raise(&mut self, from: u128) -> std::result::Result<Tex, String> {
        self.ensure_dup()?;
        self.warm();
        if !self.have_last { return Err("no desktop frame yet".into()); }
        let a = self.store(from)?;
        // overlay shows the old desktop, pixel-identical, before we touch anything
        unsafe { self.ctx.CopyResource(&self.frame.tex, &a.tex); }
        self.present()?;
        unsafe { let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
        self.cloak(false);
        unsafe { let _ = DwmFlush(); }
        self.up = true;
        Ok(a)
    }

    /// Change the desktop under the overlay and, with `capture`, take a picture of the finished new one.
    pub fn swap<'a>(&mut self, to: u128, capture: bool, st: &mut Stats, switch: &mut dyn FnMut() -> bool, settled: &'a dyn Fn() -> bool) -> std::result::Result<Settle<'a>, String> {
        let known = self.snaps.contains_key(&to);
        let mut s = self.begin_swap(capture, switch, settled)?;
        if capture {
            let limit = Duration::from_millis(if known { 45 } else { 90 });
            let t0 = Instant::now(); let mut any = false;
            while t0.elapsed() < limit {
                let done = s.check();
                let Some(at) = self.grab(2) else { continue };
                if at <= s.at { continue; }
                any = true;
                // one refresh of margin: a frame presented right after may have been composed before
                if done.is_some_and(|d| s.since(at) > d + s.period) { st.live_ms = Some(t0.elapsed().as_secs_f32() * 1000.0); break; }
            }
            if st.live_ms.is_some() || (any && !known) { self.store(to)?; }
        }
        self.hide_from_capture(false);
        Ok(s)
    }

    fn begin_swap<'a>(&mut self, capture: bool, switch: &mut dyn FnMut() -> bool, settled: &'a dyn Fn() -> bool) -> std::result::Result<Settle<'a>, String> {
        if capture { self.warm(); } // drain, so only frames presented after the switch count
        let mut freq = 0i64; unsafe { let _ = QueryPerformanceFrequency(&mut freq); }
        let s = Settle { at: qpc(), freq, period: refresh_ms(), done: None, settled };
        if switch() { Ok(s) } else { Err("switch failed".into()) }
    }
    /// Like `swap`, without waiting for the picture: ask `late` for it once per frame, so that what is on screen keeps moving.
    pub fn swap_moving<'a>(&mut self, switch: &mut dyn FnMut() -> bool, settled: &'a dyn Fn() -> bool) -> std::result::Result<Settle<'a>, String> { self.hide_from_capture(true); self.begin_swap(true, switch, settled) }
    /// The finished new desktop, once, as soon as it has been seen.
    pub fn late(&mut self, to: u128, s: &mut Settle) -> Option<Tex> {
        for _ in 0..3 {
            let done = s.check(); let at = self.grab(0)?;
            if at > s.at && done.is_some_and(|d| s.since(at) > d + s.period) { let t = self.store(to).ok()?; self.hide_from_capture(false); return Some(t); }
        }
        None
    }

    /// Run one switch. `switch` performs the instant desktop switch once the overlay is up.
    /// `mids` = ids of desktops strictly between from and to, in travel order.
    /// `settled` turns true once the shell has finished the switch.
    /// If `interrupt` turns true the transition stops where it is and the overlay stays up: the next `run` continues from
    /// that picture, and `release` removes it if no further switch happens.
    pub fn run(&mut self, from: u128, to: u128, mids: &[u128], cfg: &AnimCfg, dir: i32, switch: &mut dyn FnMut() -> bool,
               settled: &dyn Fn() -> bool, interrupt: &dyn Fn() -> bool, on: &mut dyn FnMut(AnimEvent)) -> std::result::Result<Stats, String> {
        // on screens with a dynamic refresh rate, ask for the higher one while things move
        struct Boost; impl Drop for Boost { fn drop(&mut self) { unsafe { let _ = DCompositionBoostCompositorClock(false); } } }
        unsafe { let _ = DCompositionBoostCompositorClock(true); } let _boost = Boost;
        let r = self.play(from, to, mids, cfg, dir, switch, settled, interrupt, on);
        if r.is_err() { self.release(); }
        r
    }

    #[allow(clippy::too_many_arguments)]
    fn play(&mut self, from: u128, to: u128, mids: &[u128], cfg: &AnimCfg, dir: i32, switch: &mut dyn FnMut() -> bool,
            settled: &dyn Fn() -> bool, interrupt: &dyn Fn() -> bool, on: &mut dyn FnMut(AnimEvent)) -> std::result::Result<Stats, String> {
        let entry = Instant::now();
        if self.quality < 2 && self.lowered.elapsed() > Duration::from_secs(600) { self.quality = 2; self.slow = 0; } // whatever was busy may be gone
        self.wall.poll(&self.dev, &self.ctx);
        let st_ = style(match cfg.style.as_str() {
            _ if self.quality == 0 => "slide",
            // no picture of the wallpaper yet
            "glide" if self.wall.tex.is_none() => "slide", "glidevert" if self.wall.tex.is_none() => "slidevert",
            s => s,
        });
        self.fx.prepare(&st_.id)?;
        let resumed = self.up;
        let first = if resumed {
            unsafe { self.ctx.CopyResource(&self.hold.tex, &self.frame.tex); }
            self.hold.clone()
        } else {
            self.raise(from)?
        };
        let mut st = Stats::default();
        let known = self.snaps.contains_key(&to);
        // A picture on its way somewhere must not stop for a new one, if there is a remembered picture to go on with
        let capture = !self.record && !(resumed && known);
        if capture && resumed { self.hide_from_capture(true); }
        let mut shell = self.swap(to, capture, &mut st, switch, settled)?;
        let period = shell.period;
        // nothing on the new desktop moved in time and it was never seen: there is no picture to go to
        let Some(target) = self.snaps.get(&to).cloned() else { self.release(); return Err("no picture of the new desktop".into()) };
        let (mut strip, mut ids) = (vec![first], vec![from]);
        // only desktops we have really seen: a stand-in picture reads as a wrong desktop
        if cfg.pass_through && st_.pass { for m in mids { if let Some(t) = self.snaps.get(m) { strip.push(t.clone()); ids.push(*m); } } }
        strip.push(target); ids.push(to);
        let glide = st_.id.starts_with("glide");
        let mut windows: Vec<Vec<[f32; 4]>> = if glide { ids.iter().map(|i| self.windows.get(i).cloned().unwrap_or_default()).collect() } else { vec![] };
        if glide && resumed { windows[0] = std::mem::take(&mut self.shown); }
        let still = if glide || self.still && st_.id != "curtain" { taskbar(self.w, self.h) } else { None };
        let k = (strip.len() - 1) as f32;
        let motion = Motion::new(cfg, k);
        let total_ms = cfg.duration_ms as f32 * (1.0 + cfg.distance_scale * (k - 1.0));
        let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); }
        let ptr = [(p.x as f32 / self.w as f32).clamp(0.0, 1.0), (p.y as f32 / self.h as f32).clamp(0.0, 1.0)];
        let ink = fx::ink(light_theme());
        // the curtain has the next desktop in view only after its second half has begun
        let land_at = if st_.id == "curtain" { 0.8 } else { motion.arrive() * 0.97 };
        let (mut next_tick, mut landed) = (1u32, false);
        on(AnimEvent::Start { ms: total_ms, dir });
        let start = Instant::now();
        let (mut clock, mut last_present, mut last_pos) = (0.0f32, start, 0.0f32);
        loop {
            shell.check();
            if st.frames > 1 && interrupt() {
                st.interrupted = true;
                // the next glide starts with the windows where they are now
                let (sx, sy) = if st_.id == "glidevert" { (0.0, self.h as f32) } else { (self.w as f32, 0.0) };
                self.shown = windows.iter().enumerate().flat_map(|(i, v)| { let d = (i as f32 - last_pos) * dir as f32; v.iter().map(move |r| [r[0] + d * sx, r[1] + d * sy, r[2] + d * sx, r[3] + d * sy]) }).filter(|r| r[2] > 0.0 && r[0] < self.w as f32 && r[3] > 0.0 && r[1] < self.h as f32).collect();
                break;
            }
            let raw = (clock / total_ms).min(1.0);
            let pos = motion.pos(cfg, raw);
            while (next_tick as f32) < k && pos >= next_tick as f32 { on(AnimEvent::Tick { step: next_tick, total: k as u32, dir }); next_tick += 1; }
            if !landed && raw >= land_at { landed = true; on(AnimEvent::Land { dir }); }
            let view = self.view.clone();
            self.fx.draw(&view, &Moment { style: &st_.id, strip: &strip, pos, raw, dir, vel: pos - last_pos, quality: self.quality, ptr, ink, wall: self.wall.tex.as_ref(), windows: &windows, still, cfg })?;
            last_pos = pos;
            if let Some(n) = self.mark.as_mut() { *n += 1; }
            self.present()?;
            Self::tick();
            let now = Instant::now(); let gap = (now - last_present).as_secs_f32() * 1000.0;
            st.frames += 1;
            if st.frames == 2 { st.first_motion_ms = (now - entry).as_secs_f32() * 1000.0; }
            if st.frames > 1 { st.worst_gap_ms = st.worst_gap_ms.max(gap); }
            last_present = now;
            // the first refreshes are the ones Windows is late with
            clock += if (now - start).as_millis() < 100 { gap.min(period * 1.25) } else { gap };
            Self::pump();
            if raw >= 1.0 { break; }
        }
        st.ms = start.elapsed().as_secs_f32() * 1000.0;
        if !st.interrupted {
            if !landed { on(AnimEvent::Land { dir }); }
            // Explorer can still be switching when the slide ends (short slide, busy machine): removing the overlay
            // then would flash the old windows. Hold the last picture until the finished desktop has been composed.
            let hold = Instant::now();
            loop {
                let ready = shell.composed();
                if ready || hold.elapsed() > Duration::from_millis(250) { st.clean = ready; break; }
                if interrupt() { st.interrupted = true; break; }
                Self::tick(); Self::pump();
            }
            st.hold_ms = hold.elapsed().as_secs_f32() * 1000.0;
        }
        st.settle_ms = shell.check();
        st.gpu_ms = self.fx.gpu_ms();
        self.rate(&st, period);
        // the picture may still show the old windows
        if !known && st.live_ms.is_none() && !self.record { self.snaps.remove(&to); }
        if !st.interrupted { self.release(); }
        Ok(st)
    }

    /// Step the effects down on a GPU that cannot keep up.
    fn rate(&mut self, st: &Stats, period: f32) {
        if st.interrupted || st.frames < 8 { return; }
        let before = self.quality;
        // Windows needs the rest of the refresh to put the frame on screen: at 100 Hz, frames of 4 ms and more got lost
        let slow = st.gpu_ms.is_some_and(|m| m > period * 0.38) || st.ms / st.frames as f32 > period * 1.5;
        (self.quality, self.slow) = step_down(self.quality, self.slow, slow);
        if self.quality < before { self.lowered = Instant::now(); crate::config::log(&format!("animation quality lowered to {} (GPU {:.1} ms, frame {:.0} ms)", self.quality, st.gpu_ms.unwrap_or(0.0), st.ms / st.frames as f32)); }
    }
}

impl Drop for Animator { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

/// `--watch SECONDS`: run next to `--bench`. Reads the frame numbers Windows really put on screen, seen from another
/// process, and prints the gaps and losses of every animation. The animator's own numbers only say when it was ready for
/// the next frame.
pub fn watch(secs: u64) -> std::result::Result<(), String> {
    let mut a = Animator::new()?;
    let d = D3D11_TEXTURE2D_DESC { Width: 1, Height: 1, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, ..Default::default() };
    let mut st = None; unsafe { a.dev.CreateTexture2D(&d, None, Some(&mut st)) }.map_err(|e| e.to_string())?; let st = st.ok_or("no staging")?;
    let (end, mut seen) = (Instant::now() + Duration::from_secs(secs), Vec::<(i64, u32)>::new());
    while Instant::now() < end {
        if a.ensure_dup().is_err() { continue; }
        let Some(t) = a.grab(50) else { continue };
        let px = unsafe {
            a.ctx.CopySubresourceRegion(&st, 0, 0, 0, 0, &a.last.tex, 0, Some(&D3D11_BOX { left: 4, top: 4, front: 0, right: 5, bottom: 5, back: 1 }));
            let mut m = D3D11_MAPPED_SUBRESOURCE::default(); a.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(|e| e.to_string())?;
            let v = *(m.pData as *const u32); a.ctx.Unmap(&st, 0); v
        };
        let n = px >> 8 & 255;
        if px & 0xFFFF_00FF == MARK && seen.last().is_none_or(|l| l.1 != n) { seen.push((t, n)); }
    }
    let mut freq = 0i64; unsafe { let _ = QueryPerformanceFrequency(&mut freq); }
    let ms = |a: i64, b: i64| (b - a) as f32 * 1000.0 / freq as f32;
    let mut all = vec![];
    for run in seen.chunk_by(|a, b| ms(a.0, b.0) < 200.0) {
        let gaps: Vec<f32> = run.windows(2).map(|w| ms(w[0].0, w[1].0)).collect(); if gaps.is_empty() { continue; }
        let lost: u32 = run.windows(2).map(|w| (w[1].1.wrapping_sub(w[0].1) & 255).saturating_sub(1)).sum();
        // the first frame is still the unmoved desktop: a gap after it is a later start, not a stutter
        let worst = gaps.iter().skip(1).cloned().fold(0.0, f32::max); all.push(worst);
        let at = gaps.iter().enumerate().skip(1).filter(|(_, g)| **g > 21.0).map(|(i, g)| format!("{g:.0} ms at {:.0}", ms(run[0].0, run[i].0))).collect::<Vec<_>>().join(", ");
        println!("{} frames on screen, {lost} lost, worst gap {worst:.1} ms, first gaps {:?}{}", run.len(), gaps.iter().take(10).map(|g| g.round() as i32).collect::<Vec<_>>(), if at.is_empty() { String::new() } else { format!(", {at}") });
    }
    all.sort_by(f32::total_cmp);
    if !all.is_empty() { println!("on screen: {} animations, median worst gap {:.1} ms, max {:.1}, over 21 ms: {}", all.len(), all[all.len() / 2], all[all.len() - 1], all.iter().filter(|g| **g > 21.0).count()); }
    Ok(())
}
