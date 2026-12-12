//! Hyprland-style desktop switch animator.
//! Idea (validated by spike): a topmost, capture-excluded overlay shows the old desktop, we switch desktops
//! *instantly* underneath it, grab the new desktop via Desktop Duplication (~10 ms later) and slide a strip of
//! [old, (cached intermediates), new] through the overlay along one bezier curve, so 1->3 flies past 2.
//! Every monitor gets its own overlay, duplication and snapshots (on the D3D device of the GPU that drives it), and all of
//! them slide in lockstep. shortcut: intermediates use the last seen snapshot (or the target if never seen).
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
    /// ms the overlays were held after the slide, waiting for the finished desktop to be captured and drawn
    pub hold_ms: f32,
    pub monitors: usize,
}

/// One monitor: its overlay window, swap chain, duplication and cached desktop images.
struct Out {
    name: String,
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    out1: IDXGIOutput1,
    dup: Option<IDXGIOutputDuplication>,
    rect: RECT,
    w: u32,
    h: u32,
    last: ID3D11Texture2D,
    have_last: bool,
    snaps: HashMap<u128, ID3D11Texture2D>,
    hwnd: HWND,
    swap: IDXGISwapChain1,
}

pub struct Animator {
    outs: Vec<Out>,
    /// HYPRDOWS_RECORD=1: leave the overlays capturable (for screen recordings) and reuse cached desktop snapshots instead of live capture
    record: bool,
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }

fn tex_desc(w: u32, h: u32) -> D3D11_TEXTURE2D_DESC {
    D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, ..Default::default() }
}

/// Monitor rectangles as the window manager sees them right now, sorted (to detect plug/unplug/resolution changes).
pub fn monitor_layout() -> Vec<(i32, i32, i32, i32)> {
    unsafe extern "system" fn cb(_m: HMONITOR, _dc: HDC, r: *mut RECT, l: LPARAM) -> BOOL {
        let r = &*r; (*(l.0 as *mut Vec<(i32, i32, i32, i32)>)).push((r.left, r.top, r.right, r.bottom)); BOOL(1)
    }
    let mut v = vec![];
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize)); }
    v.sort();
    v
}

impl Out {
    fn new(adapter: &IDXGIAdapter1, dev: &ID3D11Device, ctx: &ID3D11DeviceContext, out: IDXGIOutput, record: bool) -> std::result::Result<Out, String> {
        unsafe {
            let e = |x: windows::core::Error| x.to_string();
            let od = out.GetDesc().map_err(e)?;
            let rect = od.DesktopCoordinates;
            let (w, h) = ((rect.right - rect.left) as u32, (rect.bottom - rect.top) as u32);
            let name = String::from_utf16_lossy(&od.DeviceName).trim_end_matches('\0').to_string();
            let out1 = out.cast::<IDXGIOutput1>().map_err(e)?;
            let mut last = None; dev.CreateTexture2D(&tex_desc(w, h), None, Some(&mut last)).map_err(e)?;

            let hi = GetModuleHandleW(None).map_err(e)?;
            let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("HyprdowsOverlay"), w!("Hyprdows overlay"), WS_POPUP,
                rect.left, rect.top, w as i32, h as i32, None, None, Some(hi.into()), None).map_err(e)?;
            if !record { let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE); }

            let factory: IDXGIFactory2 = adapter.GetParent().map_err(e)?;
            let desc = DXGI_SWAP_CHAIN_DESC1 { Width: w, Height: h, Format: DXGI_FORMAT_B8G8R8A8_UNORM, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT, BufferCount: 2, Scaling: DXGI_SCALING_NONE, SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD, AlphaMode: DXGI_ALPHA_MODE_IGNORE, ..Default::default() };
            let swap = match factory.CreateSwapChainForHwnd(dev, hwnd, &desc, None, None) { Ok(s) => s, Err(x) => { let _ = DestroyWindow(hwnd); return Err(x.to_string()); } };

            let mut o = Out { name, dev: dev.clone(), ctx: ctx.clone(), out1, dup: None, rect, w, h, last: last.ok_or("no tex")?, have_last: false, snaps: HashMap::new(), hwnd, swap };
            o.ensure_dup()?;
            Ok(o)
        }
    }

    fn ensure_dup(&mut self) -> std::result::Result<(), String> {
        if self.dup.is_none() { self.dup = Some(unsafe { self.out1.DuplicateOutput(&self.dev) }.map_err(|e| format!("{}: {e}", self.name))?); }
        Ok(())
    }

    fn warm(&mut self) {
        if self.ensure_dup().is_err() { return; }
        for _ in 0..8 { if !self.grab(0) { break; } }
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

    fn store(&mut self, id: u128) -> ID3D11Texture2D {
        let (dev, w, h) = (self.dev.clone(), self.w, self.h);
        let t = self.snaps.entry(id).or_insert_with(|| unsafe { let mut t = None; dev.CreateTexture2D(&tex_desc(w, h), None, Some(&mut t)).unwrap(); t.unwrap() }).clone();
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

    fn present(&self) { unsafe { let _ = self.swap.Present(0, DXGI_PRESENT(0)); } }

    fn show(&self) {
        unsafe { let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), self.rect.left, self.rect.top, self.w as i32, self.h as i32, SWP_NOACTIVATE | SWP_SHOWWINDOW); }
    }

    fn hide(&self) { unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); } }
}

impl Drop for Out { fn drop(&mut self) { unsafe { let _ = DestroyWindow(self.hwnd); } } }

impl Animator {
    pub fn new() -> std::result::Result<Animator, String> {
        unsafe {
            let e = |x: windows::core::Error| x.to_string();
            let record = std::env::var_os("HYPRDOWS_RECORD").is_some();
            let hi = GetModuleHandleW(None).map_err(e)?;
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: hi.into(), lpszClassName: w!("HyprdowsOverlay"), hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), ..Default::default() });

            // every output attached to the desktop, each with a device on the adapter that drives it (hybrid laptops: iGPU and dGPU)
            let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(e)?;
            let mut outs = vec![]; let mut skipped = vec![];
            let mut ai = 0;
            while let Ok(adapter) = factory.EnumAdapters1(ai) {
                ai += 1;
                let mut dev_ctx: Option<(ID3D11Device, ID3D11DeviceContext)> = None;
                let mut oi = 0;
                while let Ok(out) = adapter.EnumOutputs(oi) {
                    oi += 1;
                    if !out.GetDesc().map_or(false, |d| d.AttachedToDesktop.as_bool()) { continue; }
                    if dev_ctx.is_none() {
                        let mut dev = None; let mut ctx = None;
                        D3D11CreateDevice(&adapter, D3D_DRIVER_TYPE_UNKNOWN, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx)).map_err(e)?;
                        let (dev, ctx) = (dev.ok_or("no dev")?, ctx.ok_or("no ctx")?);
                        if let Ok(d1) = dev.cast::<IDXGIDevice1>() { let _ = d1.SetMaximumFrameLatency(1); }
                        dev_ctx = Some((dev, ctx));
                    }
                    let (dev, ctx) = dev_ctx.as_ref().unwrap();
                    match Out::new(&adapter, dev, ctx, out, record) {
                        Ok(o) => outs.push(o),
                        Err(x) => skipped.push(x),
                    }
                }
            }
            // a monitor we cannot animate would switch without the slide while the others slide: all or nothing
            if !skipped.is_empty() { return Err(format!("cannot animate every monitor: {}", skipped.join("; "))); }
            if outs.is_empty() { return Err("no output".into()); }
            outs.sort_by_key(|o| (o.rect.left != 0 || o.rect.top != 0, o.rect.left, o.rect.top)); // primary first
            let a = Animator { outs, record };
            crate::config::log(&format!("animator: {} monitor(s): {}", a.outs.len(),
                a.outs.iter().map(|o| format!("{} {}x{}@{},{}", o.name, o.w, o.h, o.rect.left, o.rect.top)).collect::<Vec<_>>().join(", ")));
            Ok(a)
        }
    }

    /// True while the monitors this animator was built for are still the ones attached (same rectangles).
    pub fn matches_layout(&self) -> bool {
        let mut mine: Vec<_> = self.outs.iter().map(|o| (o.rect.left, o.rect.top, o.rect.right, o.rect.bottom)).collect();
        mine.sort();
        mine == monitor_layout()
    }

    /// Pull every pending desktop frame into `last` on every monitor (cheap GPU copies). Call on Win key-down and before animating.
    pub fn warm(&mut self) { for o in &mut self.outs { o.warm(); } }

    /// Debug: write the primary monitor's cached latest desktop frame to a 32-bit BMP (used to inspect what the animator really captured).
    pub fn dump_last(&mut self, path: &str) -> std::result::Result<(), String> {
        self.warm();
        let o = &self.outs[0];
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default(); o.last.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut st = None; o.dev.CreateTexture2D(&d, None, Some(&mut st)).map_err(|e| e.to_string())?; let st = st.ok_or("no staging")?;
            o.ctx.CopyResource(&st, &o.last);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default(); o.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(|e| e.to_string())?;
            let (w, h) = (d.Width as usize, d.Height as usize);
            let mut out = Vec::with_capacity(54 + w * h * 4);
            out.extend(b"BM"); out.extend(((54 + w * h * 4) as u32).to_le_bytes()); out.extend([0u8; 4]); out.extend(54u32.to_le_bytes());
            out.extend(40u32.to_le_bytes()); out.extend((w as i32).to_le_bytes()); out.extend((-(h as i32)).to_le_bytes()); out.extend(1u16.to_le_bytes()); out.extend(32u16.to_le_bytes()); out.extend([0u8; 24]);
            for y in 0..h { out.extend(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w * 4)); }
            o.ctx.Unmap(&st, 0);
            std::fs::write(path, out).map_err(|e| e.to_string())
        }
    }

    fn pump() { unsafe { let mut m = MSG::default(); while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } } }

    /// Draw every monitor's strip at `pos`, present them all, and wait for DWM to compose them (paces the slide to the
    /// compositor instead of to one swap chain's vsync, so N monitors still run at full rate).
    fn frame(&self, strips: &[Vec<ID3D11Texture2D>], pos: f32, dir: i32, vertical: bool) -> std::result::Result<(), String> {
        for (o, s) in self.outs.iter().zip(strips) { o.draw(s, pos, dir, vertical)?; }
        for o in &self.outs { o.present(); }
        unsafe { let _ = DwmFlush(); }
        Ok(())
    }

    fn hide(&self) { for o in &self.outs { o.hide(); } }

    /// Wait (up to `budget`) until the shell has really finished the switch, then capture, on every monitor, a frame composed
    /// *after* that. SwitchDesktop returns before Explorer has cloaked the old windows and uncloaked the new ones, and Desktop
    /// Duplication may still hold a frame composed earlier (e.g. the one produced by showing the overlay itself), so "the first
    /// frame after switch()" can still contain the old desktop's windows. Re-presenting the overlays (they are excluded from
    /// capture) forces DWM to compose the real desktop underneath, which yields a fresh duplication frame on each monitor.
    /// Returns (ms until settled, per-monitor: fresh frame captured).
    fn capture_settled(&mut self, strips: &[Vec<ID3D11Texture2D>], pos: f32, dir: i32, vertical: bool, settled: &dyn Fn() -> bool, budget: Duration) -> (Option<f32>, Vec<bool>) {
        let t0 = Instant::now();
        let mut ok = settled();
        while !ok && t0.elapsed() < budget { for o in &mut self.outs { o.grab(1); } Self::pump(); ok = settled(); }
        let settle_ms = ok.then(|| t0.elapsed().as_secs_f32() * 1000.0);
        let mut fresh = vec![false; self.outs.len()];
        if self.record { return (settle_ms, fresh); } // the overlays are capturable in record mode: captured frames would show them
        for o in &mut self.outs { while o.grab(0) {} } // discard frames composed before the switch settled
        if self.frame(strips, pos, dir, vertical).is_err() { return (settle_ms, fresh); }
        let t1 = Instant::now();
        while t1.elapsed() < Duration::from_millis(50) && fresh.iter().any(|f| !f) {
            for (o, f) in self.outs.iter_mut().zip(fresh.iter_mut()) { if !*f && o.grab(2) { *f = true; } }
        }
        (settle_ms, fresh)
    }

    /// Run one switch. `switch` performs the instant desktop switch once the overlays are up.
    /// `settled` reports whether the shell has finished it (old windows cloaked, new ones shown); the overlays are only
    /// hidden once it has, and once a frame of the finished desktop has been drawn on every monitor, so old windows never flash.
    /// `mids` = ids of desktops strictly between from and to, in travel order.
    pub fn run(&mut self, from: u128, to: u128, mids: &[u128], cfg: &AnimCfg, switch: &mut dyn FnMut() -> bool,
               settled: &dyn Fn() -> bool, abort: &dyn Fn() -> bool, on: &mut dyn FnMut(AnimEvent), dir: i32) -> std::result::Result<Stats, String> {
        for o in &mut self.outs { o.ensure_dup()?; }
        self.warm();
        if let Some(o) = self.outs.iter().find(|o| !o.have_last) { return Err(format!("no desktop frame yet on {}", o.name)); }
        let vertical = cfg.style == "slidevert";
        let olds: Vec<Vec<ID3D11Texture2D>> = self.outs.iter_mut().map(|o| vec![o.store(from)]).collect();
        // 1. overlays show the old desktop, pixel-identical, before we touch anything
        for (o, s) in self.outs.iter().zip(&olds) { o.draw(s, 0.0, dir, vertical)?; }
        for o in &self.outs { o.show(); o.present(); }
        unsafe { let _ = DwmFlush(); }
        // 2. instant switch underneath
        if !switch() { self.hide(); return Err("switch failed".into()); }
        // 3. wait for the shell to finish the switch and capture the new desktop; in record mode the overlays are visible to capture, so use the cache
        let cached = self.record && self.outs.iter().all(|o| o.snaps.contains_key(&to));
        let (settle_ms, got) = if cached { (settled().then_some(0.0), vec![false; self.outs.len()]) }
            else { self.capture_settled(&olds, 0.0, dir, vertical, settled, Duration::from_millis(90)) };
        if !cached { for (o, g) in self.outs.iter_mut().zip(&got) { if !g { o.warm(); } } }
        // 4. strips + animate
        let mut strips = vec![];
        for (o, old) in self.outs.iter_mut().zip(olds) {
            let target = if cached { o.snaps[&to].clone() } else { o.store(to) };
            let mut strip = old;
            if cfg.pass_through { for m in mids { strip.push(o.snaps.get(m).cloned().unwrap_or_else(|| target.clone())); } }
            strip.push(target);
            strips.push(strip);
        }
        let k = (strips[0].len() - 1) as f32;
        let total_ms = cfg.duration_ms as f32 * (1.0 + cfg.distance_scale * (k - 1.0));
        let start = Instant::now(); let mut frames = 0u32; let mut next_tick = 1u32; let mut landed = false;
        loop {
            let t = (start.elapsed().as_secs_f32() * 1000.0 / total_ms).min(1.0);
            let p = easing(cfg.bezier, t); let pos = p * k;
            while (next_tick as f32) < k && pos >= next_tick as f32 { on(AnimEvent::Tick { step: next_tick, total: k as u32, dir }); next_tick += 1; }
            if !landed && pos >= k * 0.97 { landed = true; on(AnimEvent::Land { dir }); }
            // the shell was still switching when the targets were captured: keep refreshing them while we slide
            if settle_ms.is_none() && !cached { for o in &mut self.outs { if o.grab(0) && settled() { o.store(to); } } }
            self.frame(&strips, if abort() { k } else { pos }, dir, vertical)?;
            frames += 1;
            Self::pump();
            if t >= 1.0 || abort() { break; }
        }
        if !landed { on(AnimEvent::Land { dir }); }
        let ms = start.elapsed().as_secs_f32() * 1000.0;
        // 5. hold the last frame until the switch has really finished, refresh it with a frame of the finished desktop,
        //    make sure that frame is on screen everywhere, and only then reveal the real desktop: what is under each overlay matches it
        let hold = Instant::now();
        let (_, fresh) = self.capture_settled(&strips, k, dir, vertical, settled, Duration::from_millis(250));
        for (o, f) in self.outs.iter_mut().zip(fresh) { if f { o.store(to); } }
        self.frame(&strips, k, dir, vertical)?;
        self.hide();
        Ok(Stats { frames, ms, settle_ms, hold_ms: hold.elapsed().as_secs_f32() * 1000.0, monitors: self.outs.len() })
    }
}
