//! Hyprland-style desktop switch animator.
//! Idea (validated by spike): a topmost, capture-excluded overlay shows the old desktop, we switch desktops
//! *instantly* underneath it, grab the new desktop via Desktop Duplication (~10 ms later) and slide a strip of
//! [old, (cached intermediates), new] through the overlay along one bezier curve, so 1->3 flies past 2.
//! shortcut: primary monitor only; intermediates use the last seen snapshot (or the target if never seen).
use crate::config::{easing, AnimCfg};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub enum AnimEvent { Tick { step: u32, total: u32, dir: i32 }, Land { dir: i32 } }

pub struct Stats {
    pub frames: u32,
    pub ms: f32,
    /// ms from switch() returning until the shell had cloaked the old windows and shown the new ones (None: not within the wait)
    pub settle_ms: Option<f32>,
    /// ms the overlay was held after the slide, waiting for the finished desktop to be captured and drawn
    pub hold_ms: f32,
}

pub struct Animator {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    out1: IDXGIOutput1,
    dup: Option<IDXGIOutputDuplication>,
    w: u32,
    h: u32,
    last: ID3D11Texture2D,
    have_last: bool,
    snaps: HashMap<u128, ID3D11Texture2D>,
    hwnd: HWND,
    swap: IDXGISwapChain1,
    /// HYPRDOWS_RECORD=1: leave the overlay capturable (for screen recordings) and reuse cached desktop snapshots instead of live capture
    record: bool,
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }

fn tex_desc(w: u32, h: u32) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, ..Default::default() }
}

impl Animator {
    pub fn new() -> std::result::Result<Animator, String> {
        unsafe {
            let e = |x: windows::core::Error| x.to_string();
            let mut dev = None; let mut ctx = None;
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx)).map_err(e)?;
            let (dev, ctx): (ID3D11Device, ID3D11DeviceContext) = (dev.ok_or("no dev")?, ctx.ok_or("no ctx")?);
            let adapter = dev.cast::<IDXGIDevice>().map_err(e)?.GetAdapter().map_err(e)?;
            // primary output = the one whose desktop rect starts at 0,0
            let mut out = None; let mut i = 0;
            while let Ok(o) = adapter.EnumOutputs(i) { let d = o.GetDesc().map_err(e)?; if d.DesktopCoordinates.left == 0 && d.DesktopCoordinates.top == 0 { out = Some(o); break; } if out.is_none() { out = Some(o); } i += 1; }
            let out = out.ok_or("no output")?;
            let od = out.GetDesc().map_err(e)?;
            let (w, h) = ((od.DesktopCoordinates.right - od.DesktopCoordinates.left) as u32, (od.DesktopCoordinates.bottom - od.DesktopCoordinates.top) as u32);
            let out1 = out.cast::<IDXGIOutput1>().map_err(e)?;
            let mut last = None; dev.CreateTexture2D(&tex_desc(w, h), None, Some(&mut last)).map_err(e)?;

            let hi = GetModuleHandleW(None).map_err(e)?;
            let cls = w!("HyprdowsOverlay");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi.into(), lpszClassName: cls, hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, cls, w!("Hyprdows overlay"), WS_POPUP, od.DesktopCoordinates.left, od.DesktopCoordinates.top, w as i32, h as i32, None, None, Some(hi.into()), None).map_err(e)?;
            let record = std::env::var_os("HYPRDOWS_RECORD").is_some();
            if !record { let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE); }

            let factory: IDXGIFactory2 = adapter.GetParent().map_err(e)?;
            let desc = DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_NONE, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() };
            let swap = factory.CreateSwapChainForHwnd(&dev, hwnd, &desc, None, None).map_err(e)?;
            if let Ok(d1) = dev.cast::<IDXGIDevice1>() { let _ = d1.SetMaximumFrameLatency(1); }

            let mut a = Animator { dev, ctx, out1, dup: None, w, h, last: last.ok_or("no tex")?, have_last: false, snaps: HashMap::new(), hwnd, swap, record };
            a.ensure_dup()?;
            Ok(a)
        }
    }

    fn ensure_dup(&mut self) -> std::result::Result<(), String> {
        if self.dup.is_none() { self.dup = Some(unsafe { self.out1.DuplicateOutput(&self.dev) }.map_err(|e| e.to_string())?); }
        Ok(())
    }

    /// Pull every pending desktop frame into `last` (cheap GPU copy). Call on Win key-down and before animating.
    pub fn warm(&mut self) {
        if self.ensure_dup().is_err() { return; }
        for _ in 0..8 {
            if !self.grab(0) { break; }
        }
    }

    /// Acquire one frame (timeout ms). Returns true if a new desktop image was copied into `last`.
    fn grab(&mut self, timeout: u32) -> bool {
        let Some(dup) = self.dup.clone() else { return false };
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default(); let mut res: Option<IDXGIResource> = None;
            match dup.AcquireNextFrame(timeout, &mut info, &mut res) {
                Ok(()) => {
                    let fresh = info.LastPresentTime != 0;
                    if fresh { if let Some(t) = res.as_ref().and_then(|r| r.cast::<ID3D11Texture2D>().ok()) {
                        let mut d = D3D11_TEXTURE2D_DESC::default(); t.GetDesc(&mut d);
                        // HDR/FP16 desktops: leave have_last false so the worker falls back to Windows' native animation
                        if d.Format == DXGI_FORMAT_B8G8R8A8_UNORM && d.Width == self.w && d.Height == self.h { self.ctx.CopyResource(&self.last, &t); self.have_last = true; }
                    } }
                    let _ = dup.ReleaseFrame();
                    fresh
                }
                Err(e) => { if e.code() == DXGI_ERROR_ACCESS_LOST { self.dup = None; } false }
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

    fn store(&mut self, id: u128) -> ID3D11Texture2D {
        let t = self.snaps.entry(id).or_insert_with(|| unsafe { let mut t = None; self.dev.CreateTexture2D(&tex_desc(self.w, self.h), None, Some(&mut t)).unwrap(); t.unwrap() }).clone();
        unsafe { self.ctx.CopyResource(&t, &self.last); }
        t
    }

    fn draw(&self, strip: &[ID3D11Texture2D], pos: f32, dir: i32, vertical: bool) -> std::result::Result<(), String> {
        unsafe {
            let bb: ID3D11Texture2D = self.swap.GetBuffer(0).map_err(|e| e.to_string())?;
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
                self.ctx.CopySubresourceRegion(&bb, 0, dx, dy, 0, tex, 0, Some(&b));
            }
            Ok(())
        }
    }

    fn pump() { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } } }

    fn hide(&self) { unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); } }

    /// Wait (up to `budget`) until the shell has really finished the switch, then capture a frame composed *after* that.
    /// SwitchDesktop returns before Explorer has cloaked the old windows and uncloaked the new ones, and Desktop Duplication
    /// may still hold a frame composed earlier (e.g. the one produced by showing the overlay itself), so "the first frame after
    /// switch()" can still contain the old desktop's windows. Re-presenting the overlay (it is excluded from capture) forces DWM
    /// to compose the real desktop underneath, which yields a fresh duplication frame. Returns (settled, fresh frame captured).
    fn capture_settled(&mut self, strip: &[ID3D11Texture2D], pos: f32, dir: i32, vertical: bool, settled: &dyn Fn() -> bool, budget: Duration) -> (Option<f32>, bool) {
        let t0 = Instant::now();
        let mut ok = settled();
        while !ok && t0.elapsed() < budget { self.grab(2); Self::pump(); ok = settled(); }
        let settle_ms = ok.then(|| t0.elapsed().as_secs_f32() * 1000.0);
        if self.record { return (settle_ms, false); } // the overlay is capturable in record mode: captured frames would show the overlay
        while self.grab(0) {} // discard frames composed before the switch settled
        if self.draw(strip, pos, dir, vertical).is_err() { return (settle_ms, false); }
        unsafe { let _ = self.swap.Present(0, DXGI_PRESENT(0)); let _ = DwmFlush(); }
        let t1 = Instant::now();
        while t1.elapsed() < Duration::from_millis(50) { if self.grab(5) { return (settle_ms, true); } }
        (settle_ms, false)
    }

    /// Run one switch. `switch` performs the instant desktop switch once the overlay is up.
    /// `settled` reports whether the shell has finished it (old windows cloaked, new ones shown); the overlay is only
    /// hidden once it has, and once a frame of the finished desktop has been drawn, so the old windows never flash.
    /// `mids` = ids of desktops strictly between from and to, in travel order.
    pub fn run(&mut self, from: u128, to: u128, mids: &[u128], cfg: &AnimCfg, switch: &mut dyn FnMut() -> bool,
               settled: &dyn Fn() -> bool, abort: &dyn Fn() -> bool, on: &mut dyn FnMut(AnimEvent), dir: i32) -> std::result::Result<Stats, String> {
        self.ensure_dup()?;
        self.warm();
        if !self.have_last { return Err("no desktop frame yet".into()); }
        let a = self.store(from);
        let vertical = cfg.style == "slidevert";
        unsafe {
            // 1. overlay shows the old desktop, pixel-identical, before we touch anything
            self.draw(std::slice::from_ref(&a), 0.0, dir, vertical)?;
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, self.w as i32, self.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            let _ = self.swap.Present(0, DXGI_PRESENT(0));
            let _ = DwmFlush();
        }
        // 2. instant switch underneath
        if !switch() { self.hide(); return Err("switch failed".into()); }
        // 3. wait for the shell to finish the switch and capture the new desktop; in record mode the overlay is visible to capture, so use the cache
        let cached = self.record && self.snaps.contains_key(&to);
        let (settle_ms, got) = if cached { (settled().then_some(0.0), false) }
            else { self.capture_settled(std::slice::from_ref(&a), 0.0, dir, vertical, settled, Duration::from_millis(90)) };
        if !got && !cached { self.warm(); }
        let target = if cached { self.snaps[&to].clone() } else { self.store(to) };
        // 4. strip + animate
        let mut strip = vec![a];
        if cfg.pass_through { for m in mids { strip.push(self.snaps.get(m).cloned().unwrap_or_else(|| target.clone())); } }
        strip.push(target);
        let k = (strip.len() - 1) as f32;
        let total_ms = cfg.duration_ms as f32 * (1.0 + cfg.distance_scale * (k - 1.0));
        let start = Instant::now(); let mut frames = 0u32; let mut next_tick = 1u32; let mut landed = false;
        loop {
            let t = (start.elapsed().as_secs_f32() * 1000.0 / total_ms).min(1.0);
            let p = easing(cfg.bezier, t); let pos = p * k;
            while (next_tick as f32) < k && pos >= next_tick as f32 { on(AnimEvent::Tick { step: next_tick, total: k as u32, dir }); next_tick += 1; }
            if !landed && pos >= k * 0.97 { landed = true; on(AnimEvent::Land { dir }); }
            // the shell was still switching when the target was captured: keep refreshing it while we slide
            if settle_ms.is_none() && !cached && self.grab(0) && settled() { self.store(to); }
            self.draw(&strip, if abort() { k } else { pos }, dir, vertical)?;
            let _ = unsafe { self.swap.Present(1, DXGI_PRESENT(0)) }; frames += 1;
            Self::pump();
            if t >= 1.0 || abort() { break; }
        }
        if !landed { on(AnimEvent::Land { dir }); }
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        // 5. hold the last frame until the switch has really finished, refresh it with a frame of the finished desktop,
        //    make sure that frame is on screen, and only then reveal the real desktop: what is under the overlay now matches it
        let hold = Instant::now();
        let (_, fresh) = self.capture_settled(&strip, k, dir, vertical, settled, Duration::from_millis(250));
        if fresh { self.store(to); }
        self.draw(&strip, k, dir, vertical)?;
        unsafe { let _ = self.swap.Present(1, DXGI_PRESENT(0)); let _ = DwmFlush(); }
        self.hide();
        Ok(Stats { frames, ms, settle_ms, hold_ms: hold.elapsed().as_secs_f32() * 1000.0 })
    }
}

impl Drop for Animator { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }
