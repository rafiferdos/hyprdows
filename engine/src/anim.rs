//! Hyprland-style desktop switch animator.
//! A topmost, capture-excluded overlay shows the old desktop, we switch desktops *instantly* underneath it and slide a
//! strip of [old, cached intermediates, new] through the overlay along one bezier curve, so 1->3 flies past 2. The new
//! desktop starts as its cached snapshot and is replaced by the live frame (Desktop Duplication) while it slides.
//!
//! The overlay window is created once, stays shown and is only *cloaked* between switches: showing a hidden window
//! flashed its old swap chain contents and its black background.
//! shortcut: primary monitor only, SDR only.
use crate::config::{easing, AnimCfg};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum AnimEvent { Tick { step: u32, total: u32, dir: i32 }, Land { dir: i32 } }

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub frames: u32, pub ms: f32, pub first_motion_ms: f32, pub worst_gap_ms: f32, pub interrupted: bool,
    /// ms from the switch until the shell had finished it, and how long the overlay stayed up after the slide
    pub settle_ms: Option<f32>, pub hold_ms: f32,
    /// the last live frame was taken after the shell had finished
    pub clean: bool,
}

pub struct Animator {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    out1: IDXGIOutput1,
    dup: Option<IDXGIOutputDuplication>,
    w: u32,
    h: u32,
    /// newest desktop frame
    last: ID3D11Texture2D,
    /// what the overlay currently shows
    frame: ID3D11Texture2D,
    /// copy of `frame` used as the start tile when a slide is retargeted mid-way
    hold: ID3D11Texture2D,
    have_last: bool,
    snaps: HashMap<u128, ID3D11Texture2D>,
    hwnd: HWND,
    swap: IDXGISwapChain1,
    up: bool,
    /// HYPRDOWS_RECORD=1: leave the overlay capturable (for screen recordings) and use cached snapshots only
    record: bool,
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }

fn texture(dev: &ID3D11Device, w: u32, h: u32) -> std::result::Result<ID3D11Texture2D, String> {
    let d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, ..Default::default() };
    let mut t = None;
    unsafe { dev.CreateTexture2D(&d, None, Some(&mut t)) }.map_err(|e| e.to_string())?;
    t.ok_or_else(|| "no texture".into())
}

fn qpc() -> i64 { let mut t = 0i64; unsafe { let _ = QueryPerformanceCounter(&mut t); } t }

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
            // primary output = the one whose desktop rect starts at 0,0
            let mut out = None; let mut i = 0;
            while let Ok(o) = adapter.EnumOutputs(i) { let d = o.GetDesc().map_err(e)?; if d.DesktopCoordinates.left == 0 && d.DesktopCoordinates.top == 0 { out = Some(o); break; } if out.is_none() { out = Some(o); } i += 1; }
            let out = out.ok_or("no output")?;
            let od = out.GetDesc().map_err(e)?;
            let (w, h) = ((od.DesktopCoordinates.right - od.DesktopCoordinates.left) as u32, (od.DesktopCoordinates.bottom - od.DesktopCoordinates.top) as u32);
            let out1 = out.cast::<IDXGIOutput1>().map_err(e)?;
            let (last, frame, hold) = (texture(&dev, w, h)?, texture(&dev, w, h)?, texture(&dev, w, h)?);

            let hi = GetModuleHandleW(None).map_err(e)?;
            let cls = w!("HyprdowsOverlay");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi.into(), lpszClassName: cls, hbrBackground: HBRUSH::default(), ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls, w!("Hyprdows overlay"), WS_POPUP, od.DesktopCoordinates.left, od.DesktopCoordinates.top, w as i32, h as i32, None, None, Some(hi.into()), None).map_err(e)?;
            let record = std::env::var_os("HYPRDOWS_RECORD").is_some();
            if !record { let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE); }
            // no fade/zoom from DWM, and do not let the shell treat a permanent full-screen window as a fullscreen app
            let on = BOOL(1);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as *const _, 4);
            let _ = SetPropW(hwnd, w!("NonRudeHWND"), Some(HANDLE(1 as *mut _)));

            let factory: IDXGIFactory2 = adapter.GetParent().map_err(e)?;
            let desc = DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_NONE, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() };
            let swap = factory.CreateSwapChainForHwnd(&dev, hwnd, &desc, None, None).map_err(e)?;
            if let Ok(d1) = dev.cast::<IDXGIDevice1>() { let _ = d1.SetMaximumFrameLatency(1); }

            let mut a = Animator { dev, ctx, out1, dup: None, w, h, last, frame, hold, have_last: false, snaps: HashMap::new(), hwnd, swap, up: false, record };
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

    /// True after a resolution or DPI change, or a lost GPU device: the worker then builds a new animator.
    pub fn outdated(&self) -> bool {
        unsafe { GetSystemMetrics(SM_CXSCREEN) as u32 != self.w || GetSystemMetrics(SM_CYSCREEN) as u32 != self.h || self.dev.GetDeviceRemovedReason().is_err() }
    }

    pub fn overlay_up(&self) -> bool { self.up }

    /// Remove the overlay (after its last frame has reached the screen).
    pub fn release(&mut self) {
        if self.up { unsafe { let _ = DwmFlush(); } self.cloak(true); self.up = false; Self::pump(); }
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
                            if d.Format == DXGI_FORMAT_B8G8R8A8_UNORM && d.Width == self.w && d.Height == self.h { self.ctx.CopyResource(&self.last, &t); self.have_last = true; got = Some(info.LastPresentTime); }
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
            let mut d = D3D11_TEXTURE2D_DESC::default(); self.last.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut st = None; self.dev.CreateTexture2D(&d, None, Some(&mut st)).map_err(|e| e.to_string())?; let st = st.ok_or("no staging")?;
            self.ctx.CopyResource(&st, &self.last);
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

    fn store(&mut self, id: u128) -> std::result::Result<ID3D11Texture2D, String> {
        let t = match self.snaps.get(&id) { Some(t) => t.clone(), None => { let t = texture(&self.dev, self.w, self.h)?; self.snaps.insert(id, t.clone()); t } };
        unsafe { self.ctx.CopyResource(&t, &self.last); }
        Ok(t)
    }

    /// Draw the strip at position `pos` into `frame`, then present it.
    fn show(&self, strip: &[ID3D11Texture2D], pos: f32, dir: i32, vertical: bool, sync: u32) -> std::result::Result<(), String> {
        unsafe {
            let (w, h) = (self.w as i32, self.h as i32);
            let span = if vertical { h } else { w };
            for (j, tex) in strip.iter().enumerate() {
                let off = (dir as f32 * (j as f32 - pos) * span as f32).round() as i32;
                if off >= span || off + span <= 0 { continue; }
                let dst = off.max(0); let src = dst - off; let len = span.min(off + span) - dst;
                let (dx, dy, b) = if vertical {
                    (0, dst as u32, D3D11_BOX { left: 0, top: src as u32, front: 0, right: w as u32, bottom: (src + len) as u32, back: 1 })
                } else {
                    (dst as u32, 0, D3D11_BOX { left: src as u32, top: 0, front: 0, right: (src + len) as u32, bottom: h as u32, back: 1 })
                };
                self.ctx.CopySubresourceRegion(&self.frame, 0, dx, dy, 0, tex, 0, Some(&b));
            }
            let bb: ID3D11Texture2D = self.swap.GetBuffer(0).map_err(|e| e.to_string())?;
            self.ctx.CopyResource(&bb, &self.frame);
            self.swap.Present(sync, DXGI_PRESENT(0)).ok().map_err(|e| e.to_string())
        }
    }

    fn pump() { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } } }

    /// Run one switch. `switch` performs the instant desktop switch once the overlay is up.
    /// `mids` = ids of desktops strictly between from and to, in travel order.
    /// `settled` turns true once the shell has finished the switch.
    /// If `interrupt` turns true the slide stops where it is and the overlay stays up: the next `run` continues from that
    /// picture, and `release` removes it if no further switch happens.
    pub fn run(&mut self, from: u128, to: u128, mids: &[u128], cfg: &AnimCfg, dir: i32, switch: &mut dyn FnMut() -> bool,
               settled: &dyn Fn() -> bool, interrupt: &dyn Fn() -> bool, on: &mut dyn FnMut(AnimEvent)) -> std::result::Result<Stats, String> {
        let entry = Instant::now();
        self.ensure_dup()?;
        let vertical = cfg.style == "slidevert";
        let first = if self.up {
            unsafe { self.ctx.CopyResource(&self.hold, &self.frame); }
            self.hold.clone()
        } else {
            self.warm();
            if !self.have_last { return Err("no desktop frame yet".into()); }
            let a = self.store(from)?;
            // overlay shows the old desktop, pixel-identical, before we touch anything
            self.show(std::slice::from_ref(&a), 0.0, dir, vertical, 0)?;
            unsafe { let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            self.cloak(false);
            unsafe { let _ = DwmFlush(); }
            self.up = true;
            a
        };
        self.warm(); // drain, so only frames presented after the switch count as the new desktop
        let switched_at = qpc();
        if !switch() { self.release(); return Err("switch failed".into()); }
        let mut freq = 0i64; unsafe { let _ = QueryPerformanceFrequency(&mut freq); }
        let mut fresh_at = 0i64; // present time of the newest live frame in `target`
        let mut clean_after = None::<i64>; // frames presented after this show the finished desktop
        let target = match self.snaps.get(&to) {
            Some(t) => t.clone(), // start moving now; the live frame replaces it below
            None => {
                let t0 = Instant::now();
                while t0.elapsed() < Duration::from_millis(90) { if let Some(at) = self.grab(4).filter(|&at| at > switched_at) { fresh_at = at; break; } }
                self.store(to)?
            }
        };
        let mut strip = vec![first];
        // only desktops we have really seen: a stand-in picture reads as a wrong desktop
        if cfg.pass_through { strip.extend(mids.iter().filter_map(|m| self.snaps.get(m).cloned())); }
        strip.push(target.clone());
        let k = (strip.len() - 1) as f32;
        let total_ms = cfg.duration_ms as f32 * (1.0 + cfg.distance_scale * (k - 1.0));
        let mut st = Stats::default();
        let (mut next_tick, mut landed) = (1u32, false);
        let start = Instant::now();
        let mut last_present = start;
        loop {
            if !self.record { if let Some(at) = self.grab(0).filter(|&at| at > switched_at) { unsafe { self.ctx.CopyResource(&target, &self.last); } fresh_at = at; } }
            // one refresh of margin: a frame presented right after may have been composed before
            if clean_after.is_none() && settled() { let now = qpc(); clean_after = Some(now + freq / 60); st.settle_ms = Some((now - switched_at) as f32 * 1000.0 / freq as f32); }
            if st.frames > 1 && interrupt() { st.interrupted = true; break; }
            let t = (start.elapsed().as_secs_f32() * 1000.0 / total_ms).min(1.0);
            let pos = easing(cfg.bezier, t) * k;
            while (next_tick as f32) < k && pos >= next_tick as f32 { on(AnimEvent::Tick { step: next_tick, total: k as u32, dir }); next_tick += 1; }
            if !landed && pos >= k * 0.97 { landed = true; on(AnimEvent::Land { dir }); }
            if let Err(e) = self.show(&strip, pos, dir, vertical, 1) { self.release(); return Err(e); }
            let now = Instant::now();
            st.frames += 1;
            if st.frames == 2 { st.first_motion_ms = (now - entry).as_secs_f32() * 1000.0; }
            if st.frames > 1 { st.worst_gap_ms = st.worst_gap_ms.max((now - last_present).as_secs_f32() * 1000.0); }
            last_present = now;
            Self::pump();
            if t >= 1.0 { break; }
        }
        st.ms = start.elapsed().as_secs_f32() * 1000.0;
        if !st.interrupted {
            if !landed { on(AnimEvent::Land { dir }); }
            // Explorer can still be switching when the slide ends (short slide, busy machine): removing the overlay
            // then would flash the old windows. Hold the last picture until a frame of the finished desktop is in it.
            let hold = Instant::now();
            let mut capture_until = None::<Instant>;
            while !clean_after.is_some_and(|t| self.record || fresh_at > t) {
                if interrupt() { st.interrupted = true; break; }
                if clean_after.is_none() && settled() { let now = qpc(); clean_after = Some(now + freq / 60); st.settle_ms = Some((now - switched_at) as f32 * 1000.0 / freq as f32); }
                if clean_after.is_some() { capture_until.get_or_insert_with(|| Instant::now() + Duration::from_millis(50)); }
                if capture_until.is_some_and(|d| Instant::now() > d) || hold.elapsed() > Duration::from_millis(250) { break; }
                // presenting makes DWM compose again, so duplication hands out a frame of what is underneath now
                if let Err(e) = self.show(&strip, k, dir, vertical, 1) { self.release(); return Err(e); }
                if !self.record { if let Some(at) = self.grab(2).filter(|&at| at > switched_at) { unsafe { self.ctx.CopyResource(&target, &self.last); } fresh_at = at; } }
                Self::pump();
            }
            st.hold_ms = hold.elapsed().as_secs_f32() * 1000.0;
        }
        // `target` is the cached picture of `to`: do not keep one that may still show the old windows
        st.clean = clean_after.is_some_and(|t| self.record || fresh_at > t);
        if !st.clean && !self.record { self.snaps.remove(&to); }
        if !st.interrupted {
            self.show(&strip, k, dir, vertical, 1)?;
            self.release();
        }
        Ok(st)
    }
}

impl Drop for Animator { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }
