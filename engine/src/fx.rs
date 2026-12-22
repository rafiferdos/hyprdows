//! Runs the pixel shaders in fx.hlsl: one full-screen triangle per frame, drawn from the pictures of up to four desktops.
use crate::config::{easing, AnimCfg};
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Graphics::Direct3D::Fxc::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;

type Res<T> = std::result::Result<T, String>;
fn err(e: windows::core::Error) -> String { e.to_string() }

/// A picture of the whole screen that shaders can read.
#[derive(Clone)]
pub struct Tex { pub tex: ID3D11Texture2D, pub srv: ID3D11ShaderResourceView }
impl Tex { pub fn size(&self) -> (u32, u32) { let mut d = D3D11_TEXTURE2D_DESC::default(); unsafe { self.tex.GetDesc(&mut d); } (d.Width, d.Height) } }

pub fn texture(dev: &ID3D11Device, w: u32, h: u32, target: bool) -> Res<Tex> { make(dev, w, h, target, false) }
/// With smaller copies of itself, for drawing it much smaller than it is.
pub fn mipped(dev: &ID3D11Device, w: u32, h: u32) -> Res<Tex> { make(dev, w, h, true, true) }

/// The same picture at half the size (the smaller copies it already carries).
pub fn half(dev: &ID3D11Device, ctx: &ID3D11DeviceContext, t: &Tex) -> Res<Tex> {
    let (w, h) = t.size(); if w < 4 || h < 4 { return Ok(t.clone()); }
    let small = mipped(dev, w / 2, h / 2)?; let mut d = D3D11_TEXTURE2D_DESC::default();
    unsafe { small.tex.GetDesc(&mut d); for i in 0..d.MipLevels { ctx.CopySubresourceRegion(&small.tex, i, 0, 0, 0, &t.tex, i + 1, None); } }
    Ok(small)
}

fn make(dev: &ID3D11Device, w: u32, h: u32, target: bool, mips: bool) -> Res<Tex> {
    let bind = D3D11_BIND_SHADER_RESOURCE.0 | if target { D3D11_BIND_RENDER_TARGET.0 } else { 0 };
    let d = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: if mips { 0 } else { 1 }, ArraySize: 1, Format: DXGI_FORMAT_B8G8R8A8_UNORM, MiscFlags: if mips { D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32 } else { 0 },
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: bind as u32, ..Default::default() };
    let (mut t, mut s) = (None, None);
    unsafe {
        dev.CreateTexture2D(&d, None, Some(&mut t)).map_err(err)?;
        let tex = t.ok_or("no texture")?;
        dev.CreateShaderResourceView(&tex, None, Some(&mut s)).map_err(err)?;
        Ok(Tex { tex, srv: s.ok_or("no view")? })
    }
}

/// Matches the cbuffer in fx.hlsl.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Consts { res: [f32; 2], p: f32, raw: f32, dir: f32, vert: f32, vel: f32, quality: f32, ptr: [f32; 2], have: [f32; 2], ink: [f32; 4], bars: [f32; 4], bar4: [f32; 4] }

/// One moment of a transition.
pub struct Moment<'a> {
    pub style: &'a str,
    /// the desktops in travel order
    pub strip: &'a [Tex],
    /// position in the strip (0 = first; may leave the strip when the curve overshoots)
    pub pos: f32,
    /// time, 0..1
    pub raw: f32,
    pub dir: i32,
    /// screens travelled since the previous frame
    pub vel: f32,
    pub quality: u8,
    /// mouse pointer, 0..1
    pub ptr: [f32; 2],
    pub ink: [f32; 3],
    /// the desktop without windows, and where the windows are on each picture of the strip (only the glide styles need them)
    pub wall: Option<&'a Tex>,
    pub windows: &'a [Vec<[f32; 4]>],
    /// a part of the screen that does not take part (the taskbar): left, top, right, bottom
    pub still: Option<[i32; 4]>,
    pub cfg: &'a AnimCfg,
}

/// Windows a glide can tell apart on one desktop; further ones at the back stay with the wallpaper.
pub const MAX_WINDOWS: usize = 16;
/// Matches cbuffer W in fx.hlsl: windows of the desktops Prev, A, B, Next.
#[repr(C)]
struct Places { at: [[[f32; 4]; MAX_WINDOWS]; 4], n: [f32; 4] }

pub struct Renderer { ctx: ID3D11DeviceContext, dev: ID3D11Device, vs: ID3D11VertexShader, ps: HashMap<String, ID3D11PixelShader>, cb: ID3D11Buffer, places: ID3D11Buffer, clip: ID3D11RasterizerState, smp: ID3D11SamplerState, w: u32, h: u32, timer: Timer,
    /// HYPRDOWS_FX_REPEAT=n draws every frame n times, to act as a weak GPU in tests
    repeat: u32 }

/// How long the GPU takes for a frame. The CPU cannot tell: it is told "done" while Windows is still dropping the frame.
/// One frame is measured at a time and read some frames later, so nothing waits for it.
pub struct Timer { freq: ID3D11Query, from: ID3D11Query, to: ID3D11Query, busy: bool, sum: f32, n: u32 }
impl Timer {
    pub fn new(dev: &ID3D11Device) -> Res<Timer> {
        let q = |k| { let mut q = None; unsafe { dev.CreateQuery(&D3D11_QUERY_DESC { Query: k, MiscFlags: 0 }, Some(&mut q)).map_err(err)?; } q.ok_or_else(|| "no query".to_string()) };
        Ok(Timer { freq: q(D3D11_QUERY_TIMESTAMP_DISJOINT)?, from: q(D3D11_QUERY_TIMESTAMP)?, to: q(D3D11_QUERY_TIMESTAMP)?, busy: false, sum: 0.0, n: 0 })
    }
    /// Collects the last measurement if it is ready. True: free to measure this frame.
    fn ready(&mut self, x: &ID3D11DeviceContext) -> bool {
        if !self.busy { return true; }
        let (mut d, mut a, mut b) = (D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(), 0u64, 0u64);
        // GetData also succeeds with "not yet" (S_FALSE), which leaves the values at 0
        unsafe {
            let _ = x.GetData(&self.freq, Some(&mut d as *mut _ as *mut _), size_of_val(&d) as u32, 0);
            let _ = x.GetData(&self.from, Some(&mut a as *mut _ as *mut _), 8, 0); let _ = x.GetData(&self.to, Some(&mut b as *mut _ as *mut _), 8, 0);
        }
        if d.Frequency == 0 || a == 0 || b == 0 { return false; }
        if !d.Disjoint.as_bool() && b > a { self.sum += (b - a) as f32 * 1000.0 / d.Frequency as f32; self.n += 1; }
        self.busy = false; true
    }
}

impl Timer {
    /// Start measuring, if the last measurement is through. If so, `end` has to follow.
    pub fn begin(&mut self, x: &ID3D11DeviceContext) -> bool { let free = self.ready(x); if free { unsafe { x.Begin(&self.freq); x.End(&self.from); } } free }
    pub fn end(&mut self, x: &ID3D11DeviceContext) { unsafe { x.End(&self.to); x.End(&self.freq); } self.busy = true; }
    /// Average since the last call, ms.
    pub fn take(&mut self, x: &ID3D11DeviceContext) -> Option<f32> { self.ready(x); let r = (self.n > 0).then(|| self.sum / self.n as f32); (self.sum, self.n) = (0.0, 0); r }
}

const HLSL: &str = include_str!("fx.hlsl");

fn compile(entry: &str, target: PCSTR) -> Res<Vec<u8>> { compile_from(HLSL, entry, target) }
pub fn compile_from(src: &str, entry: &str, target: PCSTR) -> Res<Vec<u8>> {
    let name = std::ffi::CString::new(entry).map_err(|e| e.to_string())?;
    let (mut code, mut msg) = (None, None);
    unsafe {
        let r = D3DCompile(src.as_ptr() as *const _, src.len(), None, None, None, PCSTR(name.as_ptr() as *const u8), target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut msg));
        let bytes = |b: &ID3DBlob| std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec();
        if let Err(e) = r { return Err(format!("shader {entry}: {}", msg.as_ref().map_or(e.to_string(), |m| String::from_utf8_lossy(&bytes(m)).into_owned()))); }
        Ok(bytes(&code.ok_or("no shader code")?))
    }
}

/// Coverage of the five curtain bars at time `raw`: 0..1 rising, 1..2 opening. The proportions are those of the page
/// transition it is modelled on: 0.40 s up, 0.50 s open, each bar 0.04 s after the one before.
fn bars(cfg: &AnimCfg, raw: f32) -> [f32; 5] {
    std::array::from_fn(|i| {
        let d = i as f32 * 0.032;
        let part = |from: f32, len: f32| { let t = (raw - from - d) / len; if t >= 1.0 { 1.0 } else { let c = crate::curves::ease(cfg, t.max(0.0)); if c.is_finite() { c.clamp(0.0, 1.0) } else { easing(cfg.bezier, t.max(0.0)) } } };
        if raw < 0.5 { part(0.0, 0.33) } else { 1.0 + part(0.52, 0.352) }
    })
}

impl Renderer {
    pub fn new(dev: &ID3D11Device, ctx: &ID3D11DeviceContext, w: u32, h: u32) -> Res<Renderer> {
        unsafe {
            let (mut vs, mut cb, mut smp) = (None, None, None);
            dev.CreateVertexShader(&compile("VS", s!("vs_4_0"))?, None, Some(&mut vs)).map_err(err)?;
            let d = D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Consts>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            dev.CreateBuffer(&d, None, Some(&mut cb)).map_err(err)?;
            let (mut places, mut clip) = (None, None);
            dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Places>() as u32, ..d }, None, Some(&mut places)).map_err(err)?;
            dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ScissorEnable: true.into(), DepthClipEnable: true.into(), ..Default::default() }, Some(&mut clip)).map_err(err)?;
            let s = D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxAnisotropy: 1, ..Default::default() };
            dev.CreateSamplerState(&s, Some(&mut smp)).map_err(err)?;
            Ok(Renderer { ctx: ctx.clone(), dev: dev.clone(), vs: vs.ok_or("no vs")?, ps: HashMap::new(), cb: cb.ok_or("no cb")?, places: places.ok_or("no cb")?, clip: clip.ok_or("no rasterizer")?, smp: smp.ok_or("no sampler")?, w, h, timer: Timer::new(dev)?, repeat: std::env::var("HYPRDOWS_FX_REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(1) })
        }
    }

    /// Compile a style's shader ahead of its first use (it takes a few tens of ms).
    pub fn prepare(&mut self, style: &str) -> Res<()> {
        if self.ps.contains_key(style) { return Ok(()); }
        let entry = match style { "slidevert" => "slide", "glidevert" => "glide", s => s };
        let mut ps = None;
        unsafe { self.dev.CreatePixelShader(&compile(entry, s!("ps_4_0"))?, None, Some(&mut ps)).map_err(err)?; }
        self.ps.insert(style.into(), ps.ok_or("no ps")?);
        Ok(())
    }

    /// Average GPU time per frame since the last call, ms.
    pub fn gpu_ms(&mut self) -> Option<f32> {
        self.timer.take(&self.ctx)
    }

    pub fn view(&self, t: &Tex) -> Res<ID3D11RenderTargetView> {
        let mut v = None; unsafe { self.dev.CreateRenderTargetView(&t.tex, None, Some(&mut v)).map_err(err)?; } v.ok_or_else(|| "no target view".into())
    }

    pub fn draw(&mut self, to: &ID3D11RenderTargetView, m: &Moment) -> Res<()> {
        self.prepare(m.style)?;
        // the pair of desktops around the position; an overshoot stays on the last pair
        let last = m.strip.len().saturating_sub(2);
        let i = (m.pos.max(0.0) as usize).min(last);
        let get = |n: isize| usize::try_from(n).ok().and_then(|n| m.strip.get(n));
        let (a, b) = (get(i as isize).ok_or("empty strip")?, get(i as isize + 1).or(get(i as isize)).unwrap());
        let (prev, next) = (get(i as isize - 1), get(i as isize + 2));
        // these two sweep in from the side the next desktop is on
        let dir = if matches!(m.style, "liquid" | "glass") { -m.dir } else { m.dir } as f32;
        let v = bars(m.cfg, m.raw);
        let c = Consts { res: [self.w as f32, self.h as f32], p: m.pos - i as f32, raw: m.raw, dir, vert: m.style.ends_with("vert") as u32 as f32, vel: m.vel.abs(), quality: m.quality as f32,
            ptr: m.ptr, have: [prev.is_some() as u32 as f32, next.is_some() as u32 as f32], ink: [m.ink[0], m.ink[1], m.ink[2], 1.0], bars: [v[0], v[1], v[2], v[3]], bar4: [v[4], 0.0, 0.0, 0.0] };
        let srv = |t: Option<&Tex>| t.map(|t| t.srv.clone());
        // the taskbar goes straight from one picture to the next while everything else moves
        if m.still.is_some() { self.prepare("fade")?; }
        unsafe {
            let x = &self.ctx;
            if m.style.starts_with("glide") {
                let mut pl = Places { at: [[[0.0; 4]; MAX_WINDOWS]; 4], n: [0.0; 4] };
                for k in 0..4 { if let Some(w) = usize::try_from(i as isize + k as isize - 1).ok().and_then(|n| m.windows.get(n)) { let n = w.len().min(MAX_WINDOWS); pl.at[k][..n].copy_from_slice(&w[..n]); pl.n[k] = n as f32; } }
                x.UpdateSubresource(&self.places, 0, None, &pl as *const _ as *const _, 0, 0);
            }
            x.UpdateSubresource(&self.cb, 0, None, &c as *const _ as *const _, 0, 0);
            x.OMSetRenderTargets(Some(&[Some(to.clone())]), None);
            x.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: self.w as f32, Height: self.h as f32, MaxDepth: 1.0, ..Default::default() }]));
            x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            x.VSSetShader(&self.vs, None);
            x.PSSetShader(&self.ps[m.style], None);
            x.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone()), Some(self.places.clone())]));
            x.PSSetSamplers(0, Some(&[Some(self.smp.clone())]));
            x.PSSetShaderResources(0, Some(&[srv(prev), srv(Some(a)), srv(Some(b)), srv(next), srv(m.wall)]));
            let timed = self.timer.begin(x);
            for _ in 0..self.repeat { x.Draw(3, 0); }
            if timed { self.timer.end(x); }
            if let Some([left, top, right, bottom]) = m.still {
                x.RSSetState(&self.clip); x.RSSetScissorRects(Some(&[windows::Win32::Foundation::RECT { left, top, right, bottom }]));
                x.PSSetShader(&self.ps["fade"], None); x.Draw(3, 0); x.RSSetState(None);
            }
            // unbind, so the pictures can be copied into again
            x.PSSetShaderResources(0, Some(&[None, None, None, None, None]));
            x.OMSetRenderTargets(None, None);
        }
        Ok(())
    }
}

// ---------- off-screen: test, timing and the clips in the app ----------

/// A device with a picture of `n` numbered desktops, for drawing without a screen.
pub struct Bench { pub dev: ID3D11Device, pub ctx: ID3D11DeviceContext, r: Renderer, out: Tex, pub view: ID3D11RenderTargetView, w: u32, h: u32 }

impl Bench {
    pub fn new(kind: D3D_DRIVER_TYPE, w: u32, h: u32) -> Res<Bench> {
        let (mut dev, mut ctx) = (None, None);
        unsafe { D3D11CreateDevice(None, kind, Default::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx)).map_err(err)?; }
        let (dev, ctx): (ID3D11Device, ID3D11DeviceContext) = (dev.ok_or("no device")?, ctx.ok_or("no context")?);
        let r = Renderer::new(&dev, &ctx, w, h)?; let out = texture(&dev, w, h, true)?; let view = r.view(&out)?;
        Ok(Bench { dev, ctx, r, out, view, w, h })
    }
    pub fn picture(&self, px: &[u32]) -> Res<Tex> {
        let t = texture(&self.dev, self.w, self.h, false)?;
        unsafe { self.ctx.UpdateSubresource(&t.tex, 0, None, px.as_ptr() as *const _, self.w * 4, 0); }
        Ok(t)
    }
    pub fn read(&self) -> Res<Vec<u32>> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default(); self.out.tex.GetDesc(&mut d);
            d.Usage = D3D11_USAGE_STAGING; d.BindFlags = 0; d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut st = None; self.dev.CreateTexture2D(&d, None, Some(&mut st)).map_err(err)?; let st = st.ok_or("no staging")?;
            self.ctx.CopyResource(&st, &self.out.tex);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m)).map_err(err)?;
            let mut v = Vec::with_capacity((self.w * self.h) as usize);
            for y in 0..self.h as usize { v.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize) as *const u32, self.w as usize)); }
            self.ctx.Unmap(&st, 0);
            Ok(v)
        }
    }
}

/// Test pictures with detail everywhere, so a shift by a fraction of a pixel is noticed.
fn noise(w: u32, h: u32, seed: u32) -> Vec<u32> {
    let mut s = seed; (0..w * h).map(|_| { s ^= s << 13; s ^= s >> 17; s ^= s << 5; s | 0xFF00_0000 }).collect()
}

/// `--selftest-fx`: every style must show exactly the old desktop at the start and exactly the new one at the end.
pub fn selftest(kind: D3D_DRIVER_TYPE, label: &str, w: u32, h: u32) -> Res<i32> {
    let mut b = Bench::new(kind, w, h)?; let mut fails = 0;
    let px: Vec<Vec<u32>> = [0x1234_5678, 0x9E37_79B9, 0x0BAD_F00D].iter().map(|&s| noise(w, h, s)).collect();
    let tex: Vec<Tex> = px.iter().map(|p| b.picture(p)).collect::<Res<_>>()?;
    let wall = b.picture(&noise(w, h, 0x5EED_1234))?; let windows = vec![vec![[200.0, 100.0, 1200.0, 800.0]], vec![[0.0, 0.0, w as f32, h as f32 - 48.0], [50.0, 60.0, 300.0, 400.0]], vec![[900.0, 300.0, 1800.0, 900.0]]];
    let still = Some([0, h as i32 - 48, w as i32, h as i32]);
    let worst = |a: &[u32], b: &[u32]| a.iter().zip(b).flat_map(|(a, b)| [0, 8, 16].map(|s| ((a >> s & 255) as i32 - (b >> s & 255) as i32).abs())).max().unwrap_or(0);
    for s in crate::curves::styles() {
        let cfg = AnimCfg { style: s.id.clone(), curve: s.curve.clone(), ..Default::default() };
        let n = if s.pass { 3 } else { 2 };
        let (mut bad, mut same, mut wrong_past) = (0, false, false);
        for (dir, quality) in [(1, 2), (-1, 2), (1, 1)] { for ptr in [[0.5, 0.5], [0.02, 0.97]] {
            let frame = |b: &mut Bench, pos: f32, raw: f32| -> Res<Vec<u32>> { let m = Moment { style: &s.id, strip: &tex[..n], pos, raw, dir, vel: 0.05, quality, ptr, ink: [0.1; 3], wall: Some(&wall), windows: &windows, still: if quality == 1 { still } else { None }, cfg: &cfg }; let v = b.view.clone(); b.r.draw(&v, &m)?; b.read() };
            bad = bad.max(worst(&frame(&mut b, 0.0, 0.0)?, &px[0])).max(worst(&frame(&mut b, n as f32 - 1.0, 1.0)?, &px[n - 1]));
            // same moment, with and without going past the end
            let past = frame(&mut b, n as f32 - 1.0, 0.8)? != frame(&mut b, n as f32 - 0.9, 0.8)?;
            if past != s.past { wrong_past = true; }
            let mid = frame(&mut b, (n - 1) as f32 * 0.5 - 0.1, 0.45)?; same |= px.iter().any(|p| worst(&mid, p) == 0);
        } }
        // cost of a frame in the middle, averaged over a batch
        let m = Moment { style: &s.id, strip: &tex[..n], pos: 0.5, raw: 0.4, dir: 1, vel: 0.05, quality: 2, ptr: [0.5; 2], ink: [0.1; 3], wall: Some(&wall), windows: &windows, still, cfg: &cfg };
        let count = if kind == D3D_DRIVER_TYPE_WARP { 6 } else { 60 };
        let v = b.view.clone(); b.r.draw(&v, &m)?; b.read()?;
        let t = std::time::Instant::now(); for _ in 0..count { b.r.draw(&v, &m)?; } b.read()?;
        let ms = t.elapsed().as_secs_f32() * 1000.0 / count as f32;
        let ok = bad == 0 && !same && !wrong_past; if !ok { fails += 1; }
        println!("{} {label} {:<10} ends differ by {bad}/255{}{}, {ms:.2} ms per frame", if ok { "PASS" } else { "FAIL" }, s.id, if same { ", middle shows no effect" } else { "" }, if wrong_past { ", overshoot is not as styles.json says" } else { "" });
    }
    Ok(fails)
}

/// `--render-clips <in> <out>`: draws every style over the pictures 1.bgra, 2.bgra, 3.bgra (raw pixels; the glide
/// styles take s0 = the wallpaper alone, s1, s2, s3, and windows.json says where the windows are) into one raw film
/// strip per style, at a constant speed: the app plays them along the chosen curve. tools/make_clips.py makes the pictures and turns the strips into the app's thumbnails.
/// `only`: one style, or empty for all.
pub fn clips(dir: &std::path::Path, out: &std::path::Path, w: u32, h: u32, frames: u32, only: &str) -> Res<()> {
    let mut b = Bench::new(D3D_DRIVER_TYPE_HARDWARE, w, h)?;
    let windows: Vec<Vec<[f32; 4]>> = std::fs::read_to_string(dir.join("windows.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).ok_or("windows.json is missing")?;
    let load = |names: &[&str]| names.iter().map(|i| { let f = std::fs::read(dir.join(format!("{i}.bgra"))).map_err(|e| e.to_string())?; if f.len() != (w * h * 4) as usize { return Err("wrong picture size".into()); } b.picture(&f.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect::<Vec<_>>()) }).collect::<Res<Vec<Tex>>>();
    let (each, shared) = (load(&["1", "2", "3"])?, load(&["s0", "s1", "s2", "s3"])?); let wall = &shared[0];
    for s in crate::curves::styles().iter().filter(|s| only.is_empty() || s.id == only) {
        let cfg = AnimCfg { style: s.id.clone(), curve: s.curve.clone(), ..Default::default() };
        let n = if s.pass { 3 } else { 2 }; let mut film = std::fs::File::create(out.join(format!("{}.bgra", s.id))).map_err(|e| e.to_string())?; let tex = if s.id.starts_with("glide") { &shared[1..] } else { &each[..] };
        for f in 0..frames {
            // some frames beyond both ends, for the curves that go there (same numbers in app/Controls/Clip.cs)
            let (k, f) = ((n - 1) as f32, f as f32); let (first, last) = if s.past { let k = (frames - 1) as f32 / 63.0; (5.0 * k, 51.0 * k) } else { (0.0, (frames - 1) as f32) };
            let at = (f - first) / (last - first);
            let pos = if at < 0.0 { at } else if at > 1.0 { k + at - 1.0 } else { at * k }; let raw = (pos / k).clamp(0.0, 1.0);
            let m = Moment { style: &s.id, strip: &tex[..n], pos, raw, dir: 1, vel: 0.1 * (raw * 3.1416).sin(), quality: 2, ptr: [0.62, 0.42], ink: ink(true), wall: Some(wall), windows: &windows, still: if s.id.starts_with("glide") { Some([0, h as i32 * 167 / 180, w as i32, h as i32]) } else { None }, cfg: &cfg };
            let v = b.view.clone(); b.r.draw(&v, &m)?; std::io::Write::write_all(&mut film, &b.read()?.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Curtain colour: near-black bars over a light Windows, off-white over a dark one.
pub fn ink(light: bool) -> [f32; 3] { if light { [0.078, 0.075, 0.071] } else { [0.929, 0.922, 0.902] } }
