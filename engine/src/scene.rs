//! What the overview shows: where every workspace and window is at any moment, what is under the pointer, and how it is
//! painted. Knows nothing about real windows, so it is also drawn off-screen (`--render-overview`, tests).
use crate::config::AnimCfg;
use crate::curves::ease;
use crate::fx::{self, Tex, Timer};
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Gdi::*;

type Res<T> = std::result::Result<T, String>;
fn err(e: windows::core::Error) -> String { e.to_string() }
/// x, y, width, height
pub type Rect = [f32; 4];
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn mix4(a: Rect, b: Rect, t: f32) -> Rect { std::array::from_fn(|i| mix(a[i], b[i], t)) }
fn step(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn has(r: Rect, p: [f32; 2]) -> bool { p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3] }
fn grow(r: Rect, by: f32) -> Rect { [r[0] - by, r[1] - by, r[2] + 2.0 * by, r[3] + 2.0 * by] }

/// Centre and width of every workspace, as fractions of the screen (a tile has the shape of the screen).
pub fn places(layout: &str, n: usize, sel: usize) -> Vec<[f32; 3]> {
    if layout == "grid" {
        let cols = grid_columns(n); let rows = n.div_ceil(cols);
        let (cw, ch) = (0.86 / cols as f32, 0.80 / rows as f32); let w = (cw - 0.02).min(ch - 0.055);
        return (0..n).map(|i| {
            let (r, c) = (i / cols, i % cols); let in_row = if r == rows - 1 { n - r * cols } else { cols };
            [0.5 + (c as f32 - (in_row - 1) as f32 / 2.0) * (w + 0.02), 0.52 + (r as f32 - (rows - 1) as f32 / 2.0) * (w + 0.055), w]
        }).collect();
    }
    // orbit: the selected one large in the middle, the next ones clockwise around it, so the previous one is on its left
    let k = n - 1;
    let ring: Vec<[f32; 3]> = match k {
        0 => vec![],
        1 => vec![[0.855, 0.45, 0.22]],
        2 => vec![[0.855, 0.45, 0.22], [0.145, 0.45, 0.22]],
        3 => vec![[0.855, 0.45, 0.22], [0.5, 0.845, 0.2], [0.145, 0.45, 0.22]],
        _ => {
            let b = k - 4; let w = (0.68 / b.max(1) as f32 - 0.02).min(0.2);
            let mut v = vec![[0.855, 0.33, 0.205], [0.855, 0.59, 0.205]];
            v.extend((0..b).map(|j| [0.84 - 0.68 * (j as f32 + 0.5) / b as f32, 0.845, w]));
            v.extend([[0.145, 0.59, 0.205], [0.145, 0.33, 0.205]]); v
        }
    };
    // nothing below the middle: use the height
    let down = if ring.iter().any(|r| r[1] > 0.8) { 0.0 } else { 0.06 };
    (0..n).map(|i| { let [x, y, w] = match (i + n - sel) % n { 0 => [0.5, 0.43, 0.46], d => ring[d - 1] }; [x, y + down, w] }).collect()
}
pub fn grid_columns(n: usize) -> usize { ((n as f32).sqrt().ceil() as usize).max(1) }

/// Moves to its target and can be sent elsewhere at any time without a jump (critically damped).
#[derive(Clone, Copy, Default)]
struct Spring { x: [f32; 3], v: [f32; 3], to: [f32; 3] }
impl Spring {
    fn at(x: [f32; 3]) -> Spring { Spring { x, v: [0.0; 3], to: x } }
    /// True while it moves.
    fn step(&mut self, dt: f32) -> bool {
        const W: f32 = 17.0; let k = (-W * dt).exp(); let mut moving = false;
        for i in 0..3 {
            let d = self.x[i] - self.to[i]; let c = self.v[i] + W * d;
            self.x[i] = self.to[i] + (d + c * dt) * k; self.v[i] = (self.v[i] - W * c * dt) * k;
            if (self.x[i] - self.to[i]).abs() > 0.0004 || self.v[i].abs() > 0.004 { moving = true; }
        }
        if !moving { self.x = self.to; self.v = [0.0; 3]; }
        moving
    }
}

pub struct Win {
    pub hwnd: isize,
    /// None: on every workspace
    pub desk: Option<usize>,
    /// as fractions of the screen
    pub at: Rect,
    pub small: bool,
    pub title: String,
    pub exe: String,
    pub icon: String,
    pub pic: Option<Tex>,
    /// how far the picture has faded in
    pub shown: f32,
    /// a dropped window glides from here (screen pixels) to its place; 0..1
    pub from: Option<(Rect, f32)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Opening, Open, Closing }

#[derive(Debug, PartialEq)]
pub enum Act { None, Pick(usize, Option<usize>), Move(usize, usize), Cancel, Navigated }

pub struct Scene {
    pub w: f32, pub h: f32, pub dpi: f32,
    pub layout: String,
    pub cfg: AnimCfg,
    /// zoom, cascade, float or fade
    pub kind: String,
    pub names: Vec<String>,
    pub wins: Vec<Win>,
    pub cur: usize,
    pub sel: usize,
    pub query: String,
    pub phase: Phase,
    /// how far it is open, along the curve and in time
    e: f32, raw: f32,
    /// the workspace that turns into the whole screen
    focus: usize,
    tiles: Vec<Spring>,
    /// closing starts from what was on screen: rectangle and opacity of every tile
    base: Vec<(Rect, f32)>, group0: f32, snap0: f32,
    /// the real desktop behind the focused tile, and the one that is on its way out
    pub snap: Option<Tex>, old: Option<(usize, Tex, f32)>,
    pub hover_tile: Option<usize>, pub hover_win: Option<usize>,
    /// window chosen with Tab or by typing
    pub foc: Option<usize>,
    press: Option<([f32; 2], Option<usize>)>,
    pub drag: Option<usize>, grab: [f32; 2], mouse: [f32; 2],
    wheel: i32,
}

impl Scene {
    pub fn new(w: f32, h: f32, dpi: f32, layout: &str, kind: &str, cfg: AnimCfg, names: Vec<String>, cur: usize) -> Scene {
        let tiles = places(layout, names.len(), cur).into_iter().map(Spring::at).collect();
        Scene { w, h, dpi, layout: layout.into(), kind: kind.into(), cfg, names, wins: vec![], cur, sel: cur, query: String::new(), phase: Phase::Opening, e: 0.0, raw: 0.0, focus: cur, tiles, base: vec![], group0: 1.0, snap0: 0.0,
            snap: None, old: None, hover_tile: None, hover_win: None, foc: None, press: None, drag: None, grab: [0.0; 2], mouse: [-1.0; 2], wheel: 0 }
    }
    fn grouped(&self) -> bool { matches!(self.kind.as_str(), "float" | "fade") }

    /// Set the time of opening or closing (0..1).
    pub fn time(&mut self, raw: f32) {
        self.raw = raw;
        self.e = match self.phase { Phase::Open => 1.0, Phase::Opening => if raw >= 1.0 { 1.0 } else { ease(&self.cfg, raw) }, Phase::Closing => if raw >= 1.0 { 0.0 } else { 1.0 - ease(&self.cfg, raw) } };
    }

    /// Turn around and grow `to` into the whole screen, from wherever everything is.
    pub fn close(&mut self, to: usize) {
        self.base = self.rects(); self.group0 = self.group();
        let shown = self.snap_alpha();
        self.snap0 = if to == self.focus { shown } else { 0.0 };
        if to != self.focus { if let Some(t) = self.snap.take() { self.old = Some((self.focus, t, shown)); } }
        self.focus = to; self.phase = Phase::Closing; self.time(0.0); self.drag = None; self.press = None;
    }

    fn home(&self, i: usize) -> Rect { let [x, y, w] = self.tiles[i].x; [(x - w / 2.0) * self.w, (y - w / 2.0) * self.h, w * self.w, w * self.h] }
    fn group(&self) -> f32 { if !self.grouped() { 1.0 } else { self.e.clamp(0.0, 1.0) * if self.phase == Phase::Closing { self.group0 } else { 1.0 } } }
    fn snap_alpha(&self) -> f32 {
        if self.grouped() || self.phase == Phase::Open { return 0.0; }
        let a = 1.0 - step(0.3, 0.75, self.e);
        if self.phase == Phase::Closing { a.max(self.snap0 * self.e) } else { a }
    }

    /// Where every tile is right now, and how opaque.
    fn rects(&self) -> Vec<(Rect, f32)> {
        let n = self.tiles.len(); let closing = self.phase == Phase::Closing;
        let at: Vec<(Rect, f32)> = if closing { self.base.clone() } else { (0..n).map(|i| (self.home(i), 1.0)).collect() };
        if self.phase == Phase::Open { return at; }
        let f = at[self.focus].0; let k = self.w / f[2]; let c = [self.w / 2.0, self.h / 2.0];
        (0..n).map(|i| {
            let (t, a) = at[i];
            let shrink = |s: f32, dx: f32, dy: f32| [t[0] + t[2] * (1.0 - s) / 2.0 + dx, t[1] + t[3] * (1.0 - s) / 2.0 + dy, t[2] * s, t[3] * s];
            match self.kind.as_str() {
                // the camera moves back from the current workspace
                "zoom" => (mix4([(t[0] - f[0]) * k, (t[1] - f[1]) * k, t[2] * k, t[3] * k], t, self.e), mix(1.0, a, self.e.clamp(0.0, 1.0))),
                "cascade" if i == self.focus => (mix4([0.0, 0.0, self.w, self.h], t, self.e), mix(1.0, a, self.e.clamp(0.0, 1.0))),
                "cascade" => {
                    let e = if closing { self.e } else {
                        let late = 0.07 * ((i + n - self.focus) % n).min(6) as f32; let t = ((self.raw - late) / (1.0 - 0.07 * (n - 1).min(6) as f32)).clamp(0.0, 1.0);
                        if t >= 1.0 { 1.0 } else { ease(&self.cfg, t) }
                    };
                    let d = [t[0] + t[2] / 2.0 - c[0], t[1] + t[3] / 2.0 - c[1]]; let l = d[0].hypot(d[1]).max(1.0);
                    (mix4(shrink(0.82, d[0] / l * self.h * 0.16, d[1] / l * self.h * 0.16), t, e), a * e.clamp(0.0, 1.0))
                }
                "float" => { let s = 0.94; (mix4([c[0] + (t[0] - c[0]) * s, c[1] + (t[1] - c[1]) * s + self.h * 0.06, t[2] * s, t[3] * s], t, self.e), a) }
                _ => (t, a),
            }
        }).collect()
    }

    /// Windows of a workspace, front to back.
    pub fn on(&self, desk: usize) -> impl Iterator<Item = usize> + '_ { self.wins.iter().enumerate().filter(move |(_, w)| w.desk.is_none_or(|d| d == desk)).map(|(i, _)| i) }
    fn matches(&self, i: usize) -> bool { let q = self.query.to_lowercase(); q.is_empty() || self.wins[i].title.to_lowercase().contains(&q) || self.wins[i].exe.to_lowercase().trim_end_matches(".exe").contains(&q) }

    fn chip(&self, tile: Rect) -> f32 { (tile[3] * 0.11).clamp(14.0 * self.dpi, 34.0 * self.dpi) }
    /// Where a window is drawn inside its tile. Minimized ones are a row of icons at the bottom.
    fn window(&self, i: usize, desk: usize, tile: Rect) -> Rect {
        let w = &self.wins[i];
        if w.small {
            let all: Vec<usize> = self.on(desk).filter(|&j| self.wins[j].small).collect(); let c = self.chip(tile); let gap = c * 0.35;
            let k = all.iter().position(|&j| j == i).unwrap_or(0) as f32; let total = all.len() as f32 * (c + gap) - gap;
            return [tile[0] + (tile[2] - total) / 2.0 + k * (c + gap), tile[1] + tile[3] - c * 1.5, c, c];
        }
        let r = [tile[0] + w.at[0] * tile[2], tile[1] + w.at[1] * tile[3], w.at[2] * tile[2], w.at[3] * tile[3]];
        match w.from { Some((f, t)) => mix4(f, r, 1.0 - (1.0 - t).powi(3)), None => r }
    }

    fn order(&self) -> Vec<usize> { let top = if self.phase == Phase::Open { self.sel } else { self.focus }; (0..self.tiles.len()).filter(|&i| i != top).chain([top]).collect() }
    pub fn tile_at(&self, p: [f32; 2]) -> Option<usize> { let r = self.rects(); self.order().into_iter().rev().find(|&i| has(r[i].0, p)) }
    pub fn window_at(&self, p: [f32; 2]) -> Option<(usize, usize)> {
        let t = self.tile_at(p)?; let r = self.rects()[t].0;
        let hit = |small: bool| self.on(t).find(|&i| self.wins[i].small == small && has(self.window(i, t, r), p));
        hit(true).or_else(|| hit(false)).map(|i| (i, t))
    }

    pub fn select(&mut self, i: usize) {
        self.sel = i; self.foc = None;
        for (s, p) in self.tiles.iter_mut().zip(places(&self.layout, self.names.len(), i)) { s.to = p; }
    }
    fn go(&mut self, by: isize) -> Act {
        let n = self.tiles.len() as isize; let to = self.sel as isize + by;
        let to = if self.layout == "grid" { if to < 0 || to >= n { return Act::None; } to } else { to.rem_euclid(n) };
        if to as usize == self.sel { return Act::None; }
        self.select(to as usize); Act::Navigated
    }

    // ---- input ----
    pub fn mouse(&mut self, p: [f32; 2]) {
        self.mouse = p;
        if let (Some((from, Some(w))), None) = (self.press, self.drag) {
            if (p[0] - from[0]).hypot(p[1] - from[1]) > 6.0 * self.dpi {
                if let Some(t) = self.tile_at(from) { let r = self.window(w, t, self.rects()[t].0); self.grab = [(from[0] - r[0]) / r[2], (from[1] - r[1]) / r[3]]; self.drag = Some(w); }
            }
        }
        self.hover_tile = self.tile_at(p); self.hover_win = if self.drag.is_some() { None } else { self.window_at(p).map(|h| h.0) };
    }
    pub fn down(&mut self, p: [f32; 2]) { self.press = Some((p, self.window_at(p).map(|h| h.0))); }
    pub fn up(&mut self, p: [f32; 2]) -> Act {
        self.mouse(p);
        let Some((from, _)) = self.press.take() else { return Act::None };
        if let Some(w) = self.drag {
            let here = self.dragged(w); self.drag = None; let t = self.tile_at(p);
            self.wins[w].from = Some((here, 0.0)); self.hover_win = None;
            return match t { Some(t) if self.wins[w].desk.is_some_and(|d| d != t) => Act::Move(w, t), _ => Act::None };
        }
        match (self.tile_at(from), self.tile_at(p)) {
            (Some(a), Some(b)) if a == b => Act::Pick(b, self.window_at(p).map(|h| h.0)),
            (None, None) => Act::Cancel,
            _ => Act::None,
        }
    }
    /// One notch is 120; touchpads send many small steps.
    pub fn scroll(&mut self, delta: i32) -> Act { self.wheel += delta; if self.wheel.abs() < 120 { return Act::None; } let d = if self.wheel > 0 { -1 } else { 1 }; self.wheel = 0; self.go(d) }
    pub fn key(&mut self, vk: u32, shift: bool) -> Act {
        let row = if self.layout == "grid" { grid_columns(self.tiles.len()) as isize } else { 1 };
        match vk {
            0x1B if !self.query.is_empty() => { self.query.clear(); self.foc = None; Act::None }
            0x1B => Act::Cancel,
            0x25 => self.go(-1), 0x27 => self.go(1), 0x26 => self.go(-row), 0x28 => self.go(row),
            0x0D => Act::Pick(self.sel, self.foc),
            0x08 => { self.query.pop(); self.search(); Act::None }
            0x09 => {
                let v: Vec<usize> = self.on(self.sel).filter(|&i| self.matches(i)).collect(); if v.is_empty() { return Act::None; }
                let k = self.foc.and_then(|f| v.iter().position(|&i| i == f)); let n = v.len();
                self.foc = Some(v[match k { None => 0, Some(k) if shift => (k + n - 1) % n, Some(k) => (k + 1) % n }]); Act::None
            }
            _ => Act::None,
        }
    }
    pub fn text(&mut self, c: char) -> Act {
        if self.query.is_empty() { if let Some(d @ 1..=9) = c.to_digit(10) { return Act::Pick(d as usize - 1, None); } if c == ' ' { return Act::None; } }
        if c.is_control() || self.query.chars().count() >= 40 { return Act::None; }
        self.query.push(c); self.search(); Act::None
    }
    /// Go to the first workspace with a window that matches, nearest first.
    fn search(&mut self) {
        self.foc = None; if self.query.is_empty() { return; }
        let n = self.tiles.len();
        if let Some((d, w)) = (0..n).map(|k| (self.sel + k) % n).find_map(|d| self.on(d).find(|&i| self.matches(i)).map(|w| (d, w))) { if d != self.sel { self.select(d); } self.foc = Some(w); }
    }

    /// Let time pass. True while something moves.
    pub fn advance(&mut self, dt: f32) -> bool {
        let mut busy = self.drag.is_some();
        for s in &mut self.tiles { busy |= s.step(dt); }
        for w in &mut self.wins {
            if w.pic.is_some() && w.shown < 1.0 { w.shown = (w.shown + dt / 0.14).min(1.0); busy = true; }
            if let Some((_, t)) = &mut w.from { *t += dt / 0.26; busy = true; if *t >= 1.0 { w.from = None; } }
        }
        busy
    }

    fn dragged(&self, w: usize) -> Rect {
        let t = self.wins[w].desk.unwrap_or(self.sel); let r = self.window(w, t, self.rects()[t].0);
        // a large window shrinks a little in the hand, so the workspaces under it can be seen
        let s = (0.24 * self.w / r[2]).min(1.0); let (rw, rh) = (r[2] * s, r[3] * s);
        [self.mouse[0] - self.grab[0] * rw, self.mouse[1] - self.grab[1] * rh, rw, rh]
    }
}

// ---------- painting ----------

/// Matches the cbuffer in overview.hlsl.
#[repr(C)]
#[derive(Clone, Copy)]
struct Quad { res: [f32; 2], radius: f32, clip_radius: f32, rect: Rect, uv: [f32; 4], clip: Rect, tint: [f32; 4], border: [f32; 4], alpha: f32, bw: f32, soft: f32, kind: f32 }

pub struct Look { pub light: bool, pub accent: [f32; 3] }

pub struct Painter {
    dev: ID3D11Device, ctx: ID3D11DeviceContext, vs: ID3D11VertexShader, ps: ID3D11PixelShader, vs_full: ID3D11VertexShader, ps_blur: ID3D11PixelShader, cb: ID3D11Buffer, smp: ID3D11SamplerState, blend: ID3D11BlendState,
    w: f32, h: f32,
    texts: HashMap<(String, i32, i32), (Tex, f32, f32)>,
    pub icons: HashMap<String, Option<Tex>>,
    blurred: Option<Tex>,
    pub timer: Timer,
    pub look: Look,
    /// openings in a row that were too much for the GPU; from the second on without shadows
    pub slow: u32,
    pub slow_since: std::time::Instant,
    /// HYPRDOWS_FX_REPEAT, see fx.rs
    repeat: u32,
}

const HLSL: &str = include_str!("overview.hlsl");

/// White text on nothing, as opacity.
fn letters(text: &str, px: i32, weight: i32) -> (i32, i32, Vec<u32>) {
    unsafe {
        let dc = CreateCompatibleDC(None);
        let font = CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, FONT_CHARSET(1), FONT_OUTPUT_PRECISION(0), FONT_CLIP_PRECISION(0), ANTIALIASED_QUALITY, 0, if px > 40 { w!("Segoe UI Variable Display") } else { w!("Segoe UI Variable Text") });
        let of = SelectObject(dc, font.into());
        let mut t: Vec<u16> = text.encode_utf16().collect(); let mut r = windows::Win32::Foundation::RECT::default();
        DrawTextW(dc, &mut t, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        let (w, h) = ((r.right + 2).max(1), r.bottom.max(1));
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut(); let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap_or_default();
        let ob = SelectObject(dc, bmp.into()); SetBkMode(dc, TRANSPARENT); SetTextColor(dc, windows::Win32::Foundation::COLORREF(0xFFFFFF));
        r = windows::Win32::Foundation::RECT { left: 1, top: 0, right: w, bottom: h };
        DrawTextW(dc, &mut t, &mut r, DT_SINGLELINE | DT_NOPREFIX); let _ = GdiFlush();
        let px = if bits.is_null() { vec![0; (w * h) as usize] } else { std::slice::from_raw_parts(bits as *const u32, (w * h) as usize).iter().map(|p| (p & 0xFF) << 24 | 0xFF_FFFF).collect() };
        SelectObject(dc, ob); SelectObject(dc, of); let _ = DeleteObject(bmp.into()); let _ = DeleteObject(font.into()); let _ = DeleteDC(dc);
        (w, h, px)
    }
}

impl Painter {
    pub fn new(dev: &ID3D11Device, ctx: &ID3D11DeviceContext, w: u32, h: u32) -> Res<Painter> {
        unsafe {
            let (mut vs, mut ps, mut vf, mut pb, mut cb, mut smp, mut blend) = (None, None, None, None, None, None, None);
            let c = |e: &str, t: PCSTR| fx::compile_from(HLSL, e, t);
            dev.CreateVertexShader(&c("VS", s!("vs_4_0"))?, None, Some(&mut vs)).map_err(err)?;
            dev.CreatePixelShader(&c("PS", s!("ps_4_0"))?, None, Some(&mut ps)).map_err(err)?;
            dev.CreateVertexShader(&c("VSFull", s!("vs_4_0"))?, None, Some(&mut vf)).map_err(err)?;
            dev.CreatePixelShader(&c("Blur", s!("ps_4_0"))?, None, Some(&mut pb)).map_err(err)?;
            dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: std::mem::size_of::<Quad>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, Some(&mut cb)).map_err(err)?;
            dev.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxAnisotropy: 1, ..Default::default() }, Some(&mut smp)).map_err(err)?;
            let mut b = D3D11_BLEND_DESC::default();
            b.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC { BlendEnable: true.into(), SrcBlend: D3D11_BLEND_SRC_ALPHA, DestBlend: D3D11_BLEND_INV_SRC_ALPHA, BlendOp: D3D11_BLEND_OP_ADD, SrcBlendAlpha: D3D11_BLEND_ONE, DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA, BlendOpAlpha: D3D11_BLEND_OP_ADD, RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8 };
            dev.CreateBlendState(&b, Some(&mut blend)).map_err(err)?;
            Ok(Painter { dev: dev.clone(), ctx: ctx.clone(), vs: vs.ok_or("vs")?, ps: ps.ok_or("ps")?, vs_full: vf.ok_or("vs")?, ps_blur: pb.ok_or("ps")?, cb: cb.ok_or("cb")?, smp: smp.ok_or("sampler")?, blend: blend.ok_or("blend")?, w: w as f32, h: h as f32,
                texts: HashMap::new(), icons: HashMap::new(), blurred: None, timer: Timer::new(dev)?, look: Look { light: false, accent: [0.3, 0.6, 1.0] }, slow: 0, slow_since: std::time::Instant::now(), repeat: std::env::var("HYPRDOWS_FX_REPEAT").ok().and_then(|v| v.parse().ok()).unwrap_or(1) })
        }
    }

    /// A picture that is drawn smaller than it is.
    pub fn upload(&self, w: u32, h: u32, px: &[u32]) -> Res<Tex> {
        let t = fx::mipped(&self.dev, w, h)?;
        unsafe { self.ctx.UpdateSubresource(&t.tex, 0, None, px.as_ptr() as *const _, w * 4, 0); self.ctx.GenerateMips(&t.srv); }
        Ok(t)
    }

    fn label(&mut self, text: &str, px: f32, weight: i32) -> Option<(Tex, f32, f32)> {
        let key = (text.to_string(), px.round() as i32, weight);
        if !self.texts.contains_key(&key) {
            if self.texts.len() > 200 { self.texts.clear(); }
            let (w, h, v) = letters(text, key.1, weight); let t = self.upload(w as u32, h as u32, &v).ok()?;
            self.texts.insert(key.clone(), (t, w as f32, h as f32));
        }
        self.texts.get(&key).cloned()
    }

    fn view(&self, t: &Tex) -> Res<ID3D11RenderTargetView> { let mut v = None; unsafe { self.dev.CreateRenderTargetView(&t.tex, None, Some(&mut v)).map_err(err)?; } v.ok_or_else(|| "no view".into()) }

    /// Prepare the blurred wallpaper that lies behind everything.
    pub fn backdrop(&mut self, wall: &Tex) -> Res<()> {
        let (w, h) = (480u32, (480.0 * self.h / self.w) as u32);
        let (a, b, small) = (fx::texture(&self.dev, w, h, true)?, fx::texture(&self.dev, w, h, true)?, fx::mipped(&self.dev, wall.size().0, wall.size().1)?);
        unsafe {
            let x = &self.ctx;
            x.CopySubresourceRegion(&small.tex, 0, 0, 0, 0, &wall.tex, 0, None); x.GenerateMips(&small.srv);
            x.OMSetBlendState(None, None, u32::MAX); x.VSSetShader(&self.vs_full, None); x.PSSetShader(&self.ps_blur, None); x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            x.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())])); x.PSSetSamplers(0, Some(&[Some(self.smp.clone())]));
            x.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w as f32, Height: h as f32, MaxDepth: 1.0, ..Default::default() }]));
            let lod = (wall.size().0 as f32 / w as f32).log2().max(0.0);
            for (from, to, step, lod) in [(&small, &a, [1.0 / w as f32, 0.0], lod), (&a, &b, [0.0, 1.0 / h as f32], 0.0)] {
                let q = Quad { res: [w as f32, h as f32], rect: [step[0], step[1], 0.0, 0.0], uv: [lod, 0.0, 0.0, 0.0], ..self.blank() };
                x.UpdateSubresource(&self.cb, 0, None, &q as *const _ as *const _, 0, 0);
                x.OMSetRenderTargets(Some(&[Some(self.view(to)?)]), None); x.PSSetShaderResources(0, Some(&[Some(from.srv.clone())])); x.Draw(3, 0);
                x.PSSetShaderResources(0, Some(&[None])); x.OMSetRenderTargets(None, None);
            }
        }
        self.blurred = Some(b); Ok(())
    }

    fn blank(&self) -> Quad { let all = [0.0, 0.0, self.w, self.h]; Quad { res: [self.w, self.h], radius: 0.0, clip_radius: 0.0, rect: all, uv: [0.0, 0.0, 1.0, 1.0], clip: all, tint: [0.0; 4], border: [0.0; 4], alpha: 1.0, bw: 0.0, soft: 0.0, kind: 0.0 } }

    fn put(&self, t: Option<&Tex>, q: Quad) {
        if q.alpha <= 0.002 || q.rect[2] <= 0.0 || q.rect[0] > self.w + q.soft || q.rect[1] > self.h + q.soft || q.rect[0] + q.rect[2] < -q.soft || q.rect[1] + q.rect[3] < -q.soft { return; }
        unsafe {
            self.ctx.UpdateSubresource(&self.cb, 0, None, &q as *const _ as *const _, 0, 0);
            self.ctx.PSSetShaderResources(0, Some(&[t.map(|t| t.srv.clone())]));
            for _ in 0..self.repeat { self.ctx.Draw(4, 0); }
        }
    }
    fn fill(&self, rect: Rect, radius: f32, c: [f32; 3], alpha: f32, clip: Option<(Rect, f32)>) { let b = self.blank(); let (cr, r) = clip.unwrap_or((b.clip, 0.0)); self.put(None, Quad { rect, radius, tint: [c[0], c[1], c[2], 1.0], alpha, clip: cr, clip_radius: r, ..b }); }
    fn ring(&self, rect: Rect, radius: f32, bw: f32, c: [f32; 3], alpha: f32, clip: Option<(Rect, f32)>) { let b = self.blank(); let (cr, r) = clip.unwrap_or((b.clip, 0.0)); self.put(None, Quad { rect, radius, bw, border: [c[0], c[1], c[2], 1.0], alpha, clip: cr, clip_radius: r, kind: 4.0, ..b }); }
    fn shadow(&self, r: Rect, radius: f32, soft: f32, alpha: f32, clip: Option<(Rect, f32)>) { if self.slow >= 2 { return; } let b = self.blank(); let (cr, cl) = clip.unwrap_or((b.clip, 0.0)); self.put(None, Quad { rect: [r[0], r[1] + soft * 0.25, r[2], r[3]], radius, soft, tint: [0.0, 0.0, 0.0, 1.0], alpha, clip: cr, clip_radius: cl, kind: 2.0, ..b }); }
    /// Text centred on x, with its middle at y. Returns its width.
    fn write(&mut self, s: &str, x: f32, y: f32, px: f32, weight: i32, c: [f32; 3], alpha: f32) -> f32 {
        let Some((t, w, h)) = self.label(s, px, weight) else { return 0.0 };
        self.put(Some(&t), Quad { rect: [(x - w / 2.0).round(), (y - h / 2.0).round(), w, h], tint: [c[0], c[1], c[2], 1.0], alpha, kind: 1.0, ..self.blank() }); w
    }
    fn icon(&self, key: &str, rect: Rect, alpha: f32, clip: Option<(Rect, f32)>) { if let Some(Some(t)) = self.icons.get(key) { let b = self.blank(); let (cr, r) = clip.unwrap_or((b.clip, 0.0)); self.put(Some(t), Quad { rect, alpha, clip: cr, clip_radius: r, kind: 3.0, ..b }); } }

    fn window(&self, sc: &Scene, i: usize, r: Rect, scale: f32, alpha: f32, clip: Option<(Rect, f32)>) {
        let w = &sc.wins[i]; let b = self.blank(); let (cr, cl) = clip.unwrap_or((b.clip, 0.0));
        let radius = (8.0 * sc.dpi * scale).max(3.0) * if w.at[2] > 0.99 && w.at[3] > 0.9 { 0.0 } else { 1.0 };
        let radius = if clip.is_none() { radius.max(6.0) } else { radius };
        self.shadow(r, radius, (46.0 * sc.dpi * scale).max(8.0), 0.5 * alpha, clip);
        let edge = if self.look.light { [0.0, 0.0, 0.0, 0.14] } else { [1.0, 1.0, 1.0, 0.16] };
        if w.shown < 1.0 { let c = if self.look.light { 0.93 } else { 0.17 }; self.put(None, Quad { rect: r, radius, tint: [c, c, c + 0.01, 1.0], border: edge, bw: 1.0, alpha, clip: cr, clip_radius: cl, ..b }); }
        if let Some(p) = &w.pic { self.put(Some(p), Quad { rect: r, radius, border: edge, bw: 1.0, alpha: alpha * w.shown, clip: cr, clip_radius: cl, ..b }); }
    }

    /// Draw the whole overview.
    pub fn draw(&mut self, to: &ID3D11RenderTargetView, sc: &Scene) {
        unsafe {
            let x = &self.ctx;
            x.OMSetRenderTargets(Some(&[Some(to.clone())]), None); x.OMSetBlendState(&self.blend, None, u32::MAX);
            x.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: self.w, Height: self.h, MaxDepth: 1.0, ..Default::default() }]));
            x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            x.VSSetShader(&self.vs, None); x.PSSetShader(&self.ps, None);
            x.VSSetConstantBuffers(0, Some(&[Some(self.cb.clone())])); x.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())])); x.PSSetSamplers(0, Some(&[Some(self.smp.clone())]));
        }
        let ctx = self.ctx.clone(); let timed = self.timer.begin(&ctx);
        self.all(sc);
        if timed { self.timer.end(&ctx); }
        unsafe { self.ctx.PSSetShaderResources(0, Some(&[None])); self.ctx.OMSetRenderTargets(None, None); self.ctx.OMSetBlendState(None, None, u32::MAX); }
    }

    fn all(&mut self, sc: &Scene) {
        let (light, accent) = (self.look.light, self.look.accent); let ink = if light { [0.08; 3] } else { [1.0; 3] }; let veil = if light { [0.95, 0.95, 0.97] } else { [0.03, 0.03, 0.05] };
        let blurred = self.blurred.clone(); let group = sc.group(); let e = sc.e.clamp(0.0, 1.0); let sa = sc.snap_alpha();
        let full = self.blank();
        if sc.grouped() && group < 1.0 { if let Some(t) = &sc.snap { self.put(Some(t), full); } if let Some((_, t, _)) = &sc.old { if sc.snap.is_none() { self.put(Some(t), full); } } }
        let rects = sc.rects(); let tint = [veil[0], veil[1], veil[2], if light { 0.55 } else { 0.5 }];
        if sc.grouped() || sc.phase == Phase::Open { self.put(blurred.as_ref(), Quad { tint, alpha: if sc.grouped() { step(0.0, 0.6, group) } else { 1.0 }, ..full }); }
        else {
            // only around the large tile in front: at the start it hides nearly everything, and drawing twice costs time
            let m = 30.0 * sc.dpi; let f = rects[sc.focus].0; let (x0, y0) = ((f[0] + m).clamp(0.0, sc.w), (f[1] + m).clamp(0.0, sc.h)); let (x1, y1) = ((f[0] + f[2] - m).clamp(x0, sc.w), (f[1] + f[3] - m).clamp(y0, sc.h));
            for r in [[0.0, 0.0, sc.w, y0], [0.0, y1, sc.w, sc.h - y1], [0.0, y0, x0, y1 - y0], [x1, y0, sc.w - x1, y1 - y0]] { if r[2] > 0.0 && r[3] > 0.0 { self.put(blurred.as_ref(), Quad { rect: grow(r, 0.5), clip: r, uv: [(r[0] - 0.5) / sc.w, (r[1] - 0.5) / sc.h, (r[0] + r[2] + 0.5) / sc.w, (r[1] + r[3] + 0.5) / sc.h], tint, ..full }); } }
        }
 let detail = step(0.45, 0.95, e); let drop = sc.drag.and(sc.hover_tile);
        for i in sc.order() {
            let (r, a) = rects[i]; let a = a * group; if a <= 0.0 { continue; }
            let lead = !sc.grouped() && i == sc.focus && sc.phase != Phase::Open;
            let scale = r[2] / sc.w; let radius = (24.0 * sc.dpi * (sc.tiles[i].x[2] / 0.46).sqrt()) * r[2] / sc.home(i)[2].max(1.0) * if lead { e } else { 1.0 };
            let clip = Some((r, radius)); let sel = i == sc.sel;
            // the real desktop is still opaque: nothing under it can be seen
            if lead && sa >= 1.0 { self.shadow(r, radius, 70.0 * sc.dpi * scale.sqrt(), 0.55 * a * e, None); if let Some(t) = &sc.snap { self.put(Some(t), Quad { rect: r, radius, alpha: a, ..full }); continue; } }
            self.shadow(r, radius, 70.0 * sc.dpi * scale.sqrt(), 0.55 * a * if lead { e } else { 1.0 }, None);
            self.put(blurred.as_ref(), Quad { rect: r, radius, tint: [veil[0], veil[1], veil[2], if sel { 0.12 } else { 0.28 }], alpha: a, ..full });
            // the number, behind the windows
            if let Some((t, w, h)) = self.label(&(i + 1).to_string(), 220.0, 700) { let hh = r[3] * 0.62; let ww = hh * w / h; self.put(Some(&t), Quad { rect: [r[0] + (r[2] - ww) / 2.0, r[1] + (r[3] - hh) / 2.0, ww, hh], tint: [ink[0], ink[1], ink[2], 1.0], alpha: a * 0.22, kind: 1.0, ..full }); }
            let list: Vec<usize> = sc.on(i).filter(|&w| sc.drag != Some(w)).collect();
            for &w in list.iter().rev().filter(|&&w| !sc.wins[w].small) {
                let wr = sc.window(w, i, r); let dim = if sc.matches(w) { 1.0 } else { 0.22 };
                self.window(sc, w, wr, scale, a * dim, clip);
                let s = (wr[3] * 0.24).min(wr[2] * 0.5).clamp(12.0 * sc.dpi, 40.0 * sc.dpi);
                let no_picture = sc.wins[w].shown <= 0.0; let y = if no_picture { wr[1] + (wr[3] - s) / 2.0 } else { wr[1] + wr[3] - s - 5.0 * sc.dpi };
                self.icon(&sc.wins[w].icon, [wr[0] + (wr[2] - s) / 2.0, y, s, s], a * detail * dim, clip);
                if sc.foc == Some(w) && sel || sc.hover_win == Some(w) { self.ring(grow(wr, 1.0), (8.0 * sc.dpi * scale).max(3.0) + 1.0, 3.0 * sc.dpi, accent, a * detail, clip); }
            }
            let small: Vec<usize> = list.iter().copied().filter(|&w| sc.wins[w].small).collect();
            if let (Some(&f), Some(&l)) = (small.first(), small.last()) {
                let (x0, x1) = (sc.window(f, i, r), sc.window(l, i, r)); let p = x0[2] * 0.25; let bar = grow([x0[0], x0[1], x1[0] + x1[2] - x0[0], x0[3]], p);
                self.fill(bar, bar[3] / 2.0, if light { [1.0; 3] } else { [0.07, 0.07, 0.09] }, 0.72 * a * detail, clip);
                for &w in &small { let q = sc.window(w, i, r); self.icon(&sc.wins[w].icon, q, a * detail * if sc.matches(w) { 1.0 } else { 0.25 }, clip); if sc.foc == Some(w) && sel || sc.hover_win == Some(w) { self.ring(grow(q, p * 0.6), q[2] * 0.3, 2.0 * sc.dpi, accent, a * detail, clip); } }
            }
            if drop == Some(i) { self.fill(r, radius, accent, 0.18 * a, None); } else if sc.drag.is_none() && sc.hover_tile == Some(i) && !sel { self.fill(r, radius, [1.0; 3], 0.07 * a, None); }
            // the real desktop dissolves into its tile, and out of it
            for (t, al) in sc.old.iter().filter(|o| o.0 == i).map(|o| (&o.1, o.2 * e)).chain(sc.snap.iter().filter(|_| lead).map(|t| (t, sa))) { self.put(Some(t), Quad { rect: r, radius, alpha: a * al, ..full }); }
            let (c, bw, al) = if drop == Some(i) || sel { (accent, 2.5 * sc.dpi, 1.0) } else { (ink, 1.0, if light { 0.16 } else { 0.2 }) };
            self.ring(r, radius, bw, c, a * al * if lead { detail } else { 1.0 }, None);
            // its name, with a dot for the workspace you came from
            let name = if sc.names[i].is_empty() { format!("Workspace {}", i + 1) } else { format!("{}  {}", i + 1, sc.names[i]) };
            let y = r[1] + r[3] + 17.0 * sc.dpi;
            let w = self.write(&name, r[0] + r[2] / 2.0, y, 13.5 * sc.dpi, 600, ink, a * detail * if sel { 1.0 } else { 0.75 });
            if i == sc.cur { let d = 7.0 * sc.dpi; self.fill([r[0] + (r[2] - w) / 2.0 - d * 1.9, y - d / 2.0, d, d], d / 2.0, accent, a * detail, None); }
        }

        // title of the window under the pointer or chosen by keyboard
        if let Some(i) = sc.hover_win.or(sc.foc).filter(|_| sc.drag.is_none()) {
            let t = sc.wins[i].desk.filter(|_| sc.hover_win.is_none()).or(sc.hover_tile).unwrap_or(sc.sel); let q = sc.window(i, t, rects[t].0);
            let name: String = if sc.wins[i].title.chars().count() > 48 { sc.wins[i].title.chars().take(47).chain(['\u{2026}']).collect() } else { sc.wins[i].title.clone() };
            if let Some((_, w, _)) = self.label(&name, 12.5 * sc.dpi, 500) {
                let (pw, ph) = (w + 24.0 * sc.dpi, 28.0 * sc.dpi); let x = (q[0] + q[2] / 2.0 - pw / 2.0).clamp(8.0, (sc.w - pw - 8.0).max(8.0)); let y = (q[1] - ph / 2.0).max(8.0);
                self.shadow([x, y, pw, ph], ph / 2.0, 18.0 * sc.dpi, 0.5 * detail * group, None);
                self.fill([x, y, pw, ph], ph / 2.0, if light { [1.0; 3] } else { [0.12, 0.12, 0.14] }, 0.96 * detail * group, None);
                self.write(&name, x + pw / 2.0, y + ph / 2.0, 12.5 * sc.dpi, 500, ink, detail * group);
            }
        }
        // what was typed, or the hint that typing works
        let (text, strong) = if sc.query.is_empty() { ("Type to find a window".to_string(), false) } else { (sc.query.clone(), true) };
        let px = 15.0 * sc.dpi;
        if let Some((_, w, _)) = self.label(&text, px, 500) {
            let (pw, ph) = ((w + 36.0 * sc.dpi).max(220.0 * sc.dpi), 38.0 * sc.dpi); let (x, y) = ((sc.w - pw) / 2.0, sc.h * 0.085 - ph / 2.0); let a = detail * group;
            self.fill([x, y, pw, ph], ph / 2.0, if light { [1.0; 3] } else { [0.08, 0.08, 0.1] }, if strong { 0.92 } else { 0.4 } * a, None);
            let none = strong && !(0..sc.wins.len()).any(|i| sc.matches(i));
            if strong { self.ring([x, y, pw, ph], ph / 2.0, 2.0 * sc.dpi, if none { [0.9, 0.3, 0.3] } else { accent }, a, None); }
            self.write(&text, sc.w / 2.0, y + ph / 2.0, px, 500, ink, a * if strong { 1.0 } else { 0.6 });
        }
        if let Some(w) = sc.drag { let r = sc.dragged(w); self.window(sc, w, r, r[2] / sc.w / sc.wins[w].at[2].max(0.05), 0.94, None); let s = 34.0 * sc.dpi; self.icon(&sc.wins[w].icon, [r[0] + (r[2] - s) / 2.0, r[1] + r[3] - s * 1.2, s, s], 1.0, None); }
    }
}

// ---------- off-screen ----------

/// `--render-overview <in> <out> W H FRAMES`: the overview over made-up windows. `<in>` holds overview.json and raw pictures
/// (tools/make_clips.py writes them). Writes one film strip per opening animation at a constant speed, and stills of the
/// open overview: both layouts, and a search and a drag in the light theme.
pub fn render(dir: &std::path::Path, out: &std::path::Path, w: u32, h: u32, frames: u32) -> Res<()> {
    #[derive(serde::Deserialize)] struct W { desk: usize, at: Rect, small: bool, title: String, exe: String, icon: String, pic: String, size: (u32, u32) }
    #[derive(serde::Deserialize)] struct D { names: Vec<String>, windows: Vec<W>, icon_size: u32 }
    let b = fx::Bench::new(D3D_DRIVER_TYPE_HARDWARE, w, h)?; let mut p = Painter::new(&b.dev, &b.ctx, w, h)?;
    let load = |n: &str| -> Res<Vec<u32>> { Ok(std::fs::read(dir.join(n)).map_err(|e| format!("{n}: {e}"))?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()) };
    let d: D = serde_json::from_str(&std::fs::read_to_string(dir.join("overview.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let desktop = b.picture(&load("1.bgra")?)?; p.backdrop(&b.picture(&load("0.bgra")?)?)?;
    for x in &d.windows { if !p.icons.contains_key(&x.icon) { let t = p.upload(d.icon_size, d.icon_size, &load(&x.icon)?)?; p.icons.insert(x.icon.clone(), Some(t)); } }
    let wins = |p: &Painter| -> Res<Vec<Win>> { d.windows.iter().map(|x| Ok(Win { hwnd: 0, desk: Some(x.desk), at: x.at, small: x.small, title: x.title.clone(), exe: x.exe.clone(), icon: x.icon.clone(), pic: if x.small { None } else { Some(p.upload(x.size.0, x.size.1, &load(&x.pic)?)?) }, shown: 1.0, from: None })).collect() };
    let scene = |p: &Painter, layout: &str, kind: &str| -> Res<Scene> { let mut s = Scene::new(w as f32, h as f32, w as f32 / 1920.0, layout, kind, AnimCfg { curve: "linear".into(), ..Default::default() }, d.names.clone(), 0); s.wins = wins(p)?; s.snap = Some(desktop.clone()); Ok(s) };
    let save = |n: &str, px: &[u32]| std::fs::write(out.join(format!("{n}.bgra")), px.iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect::<Vec<_>>()).map_err(|e| e.to_string());
    for kind in ["zoom", "cascade", "float", "fade"] {
        let mut s = scene(&p, "orbit", kind)?; let mut film = vec![];
        for f in 0..frames { s.time(f as f32 / (frames - 1).max(1) as f32); p.draw(&b.view, &s); film.extend(b.read()?); }
        if frames > 0 { save(&format!("ov-{kind}"), &film)?; }
    }
    for n in ["orbit", "grid", "search", "drag"] {
        let mut s = scene(&p, if n == "grid" || n == "drag" { "grid" } else { "orbit" }, "zoom")?; s.phase = Phase::Open; s.time(1.0); p.look.light = n == "drag";
        if n == "search" { for c in "mail".chars() { s.text(c); } while s.advance(0.01) {} }
        if n == "drag" { let r = s.home(0); let from = [r[0] + r[2] * 0.3, r[1] + r[3] * 0.4]; s.down(from); let q = s.home(2); s.mouse([q[0] + q[2] * 0.6, q[1] + q[3] * 0.6]); }
        p.draw(&b.view, &s); save(&format!("still-{n}"), &b.read()?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scene(layout: &str, n: usize) -> Scene {
        let mut s = Scene::new(1920.0, 1080.0, 1.0, layout, "zoom", AnimCfg::default(), vec![String::new(); n], 0);
        for d in 0..n { s.wins.push(Win { hwnd: d as isize + 1, desk: Some(d), at: [0.25, 0.25, 0.5, 0.5], small: false, title: format!("Window {d}"), exe: if d == 2 { "slack.exe".into() } else { "code.exe".into() }, icon: String::new(), pic: None, shown: 0.0, from: None }); }
        s.phase = Phase::Open; s.time(1.0); s
    }
    fn centre(s: &Scene, i: usize) -> [f32; 2] { let r = s.home(i); [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0] }

    #[test] fn tiles_never_overlap_or_leave_the_screen() {
        for layout in ["orbit", "grid"] { for n in 1..=12 { for sel in 0..n {
            let p = places(layout, n, sel); assert_eq!(p.len(), n);
            for (i, a) in p.iter().enumerate() {
                assert!(a[0] - a[2] / 2.0 > 0.0 && a[0] + a[2] / 2.0 < 1.0 && a[1] - a[2] / 2.0 > 0.1 && a[1] + a[2] / 2.0 < 0.97, "{layout} {n}/{sel}: {i} at {a:?}");
                // room for the name under each tile as well
                for b in &p[..i] { let r = (a[2] + b[2]) / 2.0; assert!((a[0] - b[0]).abs() >= r + 0.009 || (a[1] - b[1]).abs() >= r + 0.03, "{layout} {n}/{sel}: {a:?} {b:?}"); }
            }
        } } }
    }
    #[test] fn it_opens_from_and_closes_to_the_whole_screen() {
        for kind in ["zoom", "cascade"] { for to in 0..5 {
            let mut s = scene("orbit", 5); s.kind = kind.into(); s.phase = Phase::Opening; s.time(0.0);
            assert_eq!(s.rects()[0], ([0.0, 0.0, 1920.0, 1080.0], 1.0)); assert_eq!(s.snap_alpha(), 1.0);
            s.time(0.4); let before = s.rects(); s.close(to); let after = s.rects();
            for (a, b) in before.iter().zip(&after) { for k in 0..4 { assert!((a.0[k] - b.0[k]).abs() < 0.5, "{kind} jumps when it turns around"); } assert!((a.1 - b.1).abs() < 0.01); }
            s.time(1.0); let r = s.rects()[to]; assert!(r.0.iter().zip([0.0, 0.0, 1920.0, 1080.0]).all(|(a, b)| (a - b).abs() < 0.1) && r.1 > 0.99, "{kind} {to}: {r:?}"); assert_eq!(s.snap_alpha(), 1.0);
        } }
    }
    #[test] fn click_drag_and_background() {
        let mut s = scene("orbit", 4); let (a, b) = (centre(&s, 0), centre(&s, 1));
        s.down(b); assert_eq!(s.up(b), Act::Pick(1, Some(1)));
        let edge = { let r = s.home(1); [r[0] + 6.0, r[1] + 6.0] }; s.down(edge); assert_eq!(s.up(edge), Act::Pick(1, None));
        s.down([4.0, 4.0]); assert_eq!(s.up([4.0, 4.0]), Act::Cancel);
        s.down(a); s.mouse([a[0] + 50.0, a[1]]); assert_eq!(s.drag, Some(0)); assert_eq!(s.up(b), Act::Move(0, 1)); assert_eq!(s.drag, None);
        s.wins[0].from = None; s.down(a); s.mouse([a[0] + 50.0, a[1]]); assert_eq!(s.up([a[0] + 20.0, a[1]]), Act::None, "dropped where it was");
    }
    #[test] fn keyboard() {
        let mut s = scene("orbit", 4);
        assert_eq!(s.key(0x25, false), Act::Navigated); assert_eq!(s.sel, 3); s.key(0x27, false); assert_eq!(s.sel, 0);
        assert_eq!(s.text('3'), Act::Pick(2, None));
        for c in "slack".chars() { s.text(c); } assert_eq!((s.sel, s.foc), (2, Some(2))); assert_eq!(s.text('2'), Act::None); s.key(0x08, false);
        assert_eq!(s.key(0x0D, false), Act::Pick(2, Some(2)));
        assert_eq!(s.key(0x1B, false), Act::None); assert_eq!(s.key(0x1B, false), Act::Cancel);
        let mut g = scene("grid", 4); assert_eq!(g.key(0x28, false), Act::Navigated); assert_eq!(g.sel, 2); assert_eq!(g.key(0x28, false), Act::None);
        assert_eq!(g.scroll(-60), Act::None); assert_eq!(g.scroll(-60), Act::Navigated);
    }
    #[test] fn springs_arrive_and_can_be_redirected() {
        let mut s = Spring::at([0.0; 3]); s.to = [1.0; 3]; for _ in 0..8 { s.step(0.01); } let before = s; s.to = [0.0; 3]; s.step(0.0001); assert!((s.x[0] - before.x[0]).abs() < 0.01);
        s.to = [1.0; 3]; let mut n = 0; while s.step(0.01) { n += 1; assert!(s.x[0] < 1.001 && n < 100); } assert_eq!(s.x, [1.0; 3]);
    }
}
