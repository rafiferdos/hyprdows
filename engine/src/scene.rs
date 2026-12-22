//! What the overview shows: where every workspace and window is at any moment, what is under the pointer, and how it is
//! painted. Knows nothing about real windows, so it is also drawn off-screen (`--render-overview`, tests).
use crate::carousel::{self, Glide, Pose, Spot};
use crate::config::{AnimCfg, CarouselCfg};
use crate::curves::ease;
use crate::fx::{self, Tex, Timer};
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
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
    /// how far it has left its workspace for the ring
    ring: Glide,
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
impl Win {
    #[allow(clippy::too_many_arguments)]
    pub fn new(hwnd: isize, desk: Option<usize>, at: Rect, small: bool, title: String, exe: String, icon: String, pic: Option<Tex>) -> Win { Win { ring: Glide::default(), hwnd, desk, at, small, title, exe, icon, shown: if pic.is_some() { 1.0 } else { 0.0 }, pic, from: None } }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase { Opening, Open, Closing }

#[derive(Debug, PartialEq)]
pub enum Act { None, Pick(usize, Option<usize>), Move(usize, usize), Cancel, Navigated, Dived }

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
    /// where the pointer was at first: it only counts once it has moved, or scrolling would go to whatever it rests on
    rest: Option<[f32; 2]>, awake: bool,
    /// inside a workspace: its windows form a ring
    pub inside: bool,
    /// the part of the screen that is in view: centre and width
    cam: Spring,
    /// which window of each workspace is in front
    turns: Vec<Glide>,
    /// zoom in the ring: 0 = all of it, 1 = the front window fills the view
    near: Glide,
    /// the view leans towards the pointer, -1..1
    lean: [Glide; 2],
    /// closing out of the ring always flies into the window
    deep: bool,
    /// a hand on the ring: pointer x and turn when it was grabbed, last x and speed
    spin: Option<(f32, f32, f32, f32)>,
    /// opened with Alt+Tab: the windows of all workspaces are on the ring, last used first, and there is nothing outside it
    pub switcher: bool,
    pub car: CarouselCfg, style: usize,
    /// how far the scenery and the captions were in when closing began
    dim0: f32, detail0: f32,
}

const NEAR: f32 = 0.4;

impl Scene {
    pub fn new(w: f32, h: f32, dpi: f32, layout: &str, kind: &str, cfg: AnimCfg, names: Vec<String>, cur: usize) -> Scene {
        let tiles = places(layout, names.len(), cur).into_iter().map(Spring::at).collect(); let turns = vec![Glide::default(); names.len()];
        Scene { w, h, dpi, layout: layout.into(), kind: kind.into(), cfg, names, wins: vec![], cur, sel: cur, query: String::new(), phase: Phase::Opening, e: 0.0, raw: 0.0, focus: cur, tiles, base: vec![], group0: 1.0, snap0: 0.0,
            snap: None, old: None, hover_tile: None, hover_win: None, foc: None, press: None, drag: None, grab: [0.0; 2], mouse: [-1.0; 2], wheel: 0, rest: None, awake: false, inside: false, cam: Spring::at([0.5, 0.5, 1.0]), turns, near: Glide::at(NEAR), lean: Default::default(), deep: false, spin: None, switcher: false, car: CarouselCfg::default(), style: 0, dim0: 1.0, detail0: 1.0 }
    }
    pub fn set_carousel(&mut self, c: &CarouselCfg) { self.car = c.clone(); self.style = carousel::index(&c.style); }
    /// Night scenery, however light the theme is.
    fn night(&self) -> bool { carousel::dark(self.style) }
    /// Start on the ring, with the window that was in use in front, and move on from there by `steps`.
    pub fn enter(&mut self, base: isize, steps: isize) {
        self.switcher = true; self.inside = true; self.cam = Spring::at(self.tiles[self.sel].to);
        let n = self.wins.len(); if n == 0 { return; } let to = base + steps;
        self.turns[self.sel] = Glide { x: base.max(0) as f32, v: 0.0, to: if carousel::closed(self.style, n) { to as f32 } else { to.rem_euclid(n as isize) as f32 } };
    }
    /// A window was closed while it was on show.
    pub fn gone(&mut self, hwnd: isize) {
        let Some(i) = self.wins.iter().position(|w| w.hwnd == hwnd) else { return };
        for d in 0..self.turns.len() {
            let v = self.ring(d); let Some(k) = v.iter().position(|&j| j == i) else { continue }; let n = v.len() as isize - 1; let t = &mut self.turns[d];
            let front = (t.to.round() as isize).rem_euclid(n + 1); let to = if n == 0 { 0 } else { (front - (k as isize != front && (k as isize) < front) as isize).rem_euclid(n) } as f32;
            *t = Glide { x: to + t.x - t.to, v: t.v, to };
        }
        self.wins.remove(i); (self.hover_win, self.foc, self.press, self.drag, self.spin) = (None, None, None, None, None);
    }
    /// Go to this window, wherever it is.
    fn pick(&self, i: usize) -> Act { Act::Pick(self.wins[i].desk.unwrap_or(self.sel), Some(i)) }
    pub fn pick_front(&self) -> Act { self.front().map_or(Act::Cancel, |i| self.pick(i)) }
    fn dim(&self) -> f32 { match self.phase { Phase::Opening => step(0.0, 0.6, self.e), Phase::Open => 1.0, Phase::Closing => self.dim0 * self.e.clamp(0.0, 1.0) } }
    fn detail(&self) -> f32 { let d = step(0.45, 0.95, self.e); if self.phase == Phase::Closing { d * self.detail0 } else { d } }

    fn grouped(&self) -> bool { !self.deep && matches!(self.kind.as_str(), "float" | "fade") }

    /// Set the time of opening or closing (0..1).
    pub fn time(&mut self, raw: f32) {
        self.raw = raw;
        self.e = match self.phase { Phase::Open => 1.0, Phase::Opening => if raw >= 1.0 { 1.0 } else { ease(&self.cfg, raw) }, Phase::Closing => if raw >= 1.0 { 0.0 } else { 1.0 - ease(&self.cfg, raw) } };
    }

    /// Turn around and grow `to` into the whole screen, from wherever everything is.
    pub fn close(&mut self, to: usize) {
        (self.dim0, self.detail0) = (self.dim(), self.detail());
        self.deep = self.switcher || self.wins.iter().any(|w| w.ring.x > 0.02);
        self.base = self.rects(); self.group0 = self.group();
        let shown = self.snap_alpha();
        self.snap0 = if to == self.focus { shown } else { 0.0 };
        if to != self.focus { if let Some(t) = self.snap.take() { self.old = Some((self.focus, t, shown)); } }
        self.focus = to; self.phase = Phase::Closing; self.time(0.0); self.drag = None; self.press = None; self.spin = None;
    }

    fn home(&self, i: usize) -> Rect { let [x, y, w] = self.tiles[i].x; [(x - w / 2.0) * self.w, (y - w / 2.0) * self.h, w * self.w, w * self.h] }
    /// `home` as the camera sees it.
    fn seen(&self, i: usize) -> Rect { let r = self.home(i); let [x, y, w] = self.cam.x; let k = 1.0 / w; [(r[0] - (x - w / 2.0) * self.w) * k, (r[1] - (y - w / 2.0) * self.h) * k, r[2] * k, r[3] * k] }
    /// How far the camera has gone into the workspace, 0..1.
    fn depth(&self) -> f32 { let w = self.tiles[self.sel].to[2]; ((1.0 - self.cam.x[2]) / (1.0 - w)).clamp(0.0, 1.0) }
    fn group(&self) -> f32 { if !self.grouped() { 1.0 } else { self.e.clamp(0.0, 1.0) * if self.phase == Phase::Closing { self.group0 } else { 1.0 } } }
    fn snap_alpha(&self) -> f32 {
        if self.grouped() || self.phase == Phase::Open { return 0.0; }
        let a = 1.0 - step(0.3, 0.75, self.e);
        if self.phase == Phase::Closing { a.max(self.snap0 * self.e) } else { a }
    }

    /// Where every tile is right now, and how opaque.
    fn rects(&self) -> Vec<(Rect, f32)> {
        let n = self.tiles.len(); let closing = self.phase == Phase::Closing;
        let at: Vec<(Rect, f32)> = if closing { self.base.clone() } else { (0..n).map(|i| (self.seen(i), 1.0)).collect() };
        if self.phase == Phase::Open { return at; }
        let f = at[self.focus].0; let k = self.w / f[2]; let c = [self.w / 2.0, self.h / 2.0];
        (0..n).map(|i| {
            let (t, a) = at[i];
            let shrink = |s: f32, dx: f32, dy: f32| [t[0] + t[2] * (1.0 - s) / 2.0 + dx, t[1] + t[3] * (1.0 - s) / 2.0 + dy, t[2] * s, t[3] * s];
            match if self.deep { "zoom" } else { self.kind.as_str() } {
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

    // ---- the ring ----
    fn ring(&self, desk: usize) -> Vec<usize> { if self.switcher { (0..self.wins.len()).collect() } else { self.on(desk).collect() } }
    /// The window in front.
    pub fn front(&self) -> Option<usize> { let v = self.ring(self.sel); let n = v.len() as isize; (n > 0).then(|| v[(self.turns[self.sel].to.round() as isize).rem_euclid(n) as usize]) }
    /// Its share of the way from its place in the workspace to the ring.
    fn lifted(&self, i: usize) -> f32 { self.wins[i].ring.x * if self.phase == Phase::Closing { self.e.clamp(0.0, 1.0) } else { 1.0 } }
    fn aspect(&self, i: usize) -> f32 {
        let w = &self.wins[i]; let a = if let Some(t) = &w.pic { let (x, y) = t.size(); x as f32 / y.max(1) as f32 } else if w.small { 1.6 } else { w.at[2] * self.w / (w.at[3] * self.h).max(1.0) };
        a.clamp(0.4, 3.0)
    }
    /// Window `i`, the `k`th of `n` on the ring of `desk`, somewhere between its workspace and its place there.
    fn pose(&self, i: usize, k: usize, n: usize, desk: usize, rects: &[(Rect, f32)]) -> Spot {
        let own = if self.switcher { self.wins[i].desk.unwrap_or(desk) } else { desk }; let flat = Pose::flat(self.window(i, own, rects[own].0)); let up = self.lifted(i);
        let turn = &self.turns[desk]; let v = carousel::View { w: self.w, h: self.h, near: self.near.x.clamp(-0.3, 1.3), lean: [self.lean[0].x, self.lean[1].x], depth: self.car.depth, speed: turn.v };
        let s = carousel::spot(self.style, k, n, turn.x, self.aspect(i), &v);
        // out of its place in a small arc towards the viewer
        let mut p = Pose::mix(flat, s.p, up); p.z -= (up * (1.0 - up)).max(0.0) * 0.5 * self.w * 0.35;
        Spot { p, alpha: mix(1.0, s.alpha, up.clamp(0.0, 1.0)), front: s.front * up.clamp(0.0, 1.0) }
    }
    /// The rows of the matrix from a point of the window's plane (its centre is 0, 0) to the screen; `floor`: mirrored there.
    fn project(&self, p: &Pose, floor: Option<f32>) -> [[f32; 4]; 3] {
        let f = 1.3 * self.w; let (ex, ey) = (self.w * (0.5 + 0.10 * self.lean[0].x), self.h * (0.5 + 0.08 * self.lean[1].x));
        let (sy, cy) = p.yaw.sin_cos(); let (sp, cp) = p.pitch.sin_cos();
        let (y0, y1) = match floor { Some(g) => (2.0 * g - p.y, -cp), None => (p.y, cp) };
        let d = [sy / f, sp / f, 1.0 + p.z / f]; // distance, 1 on the screen
        let x = [cy + ex * d[0], ex * d[1], p.x - ex + ex * d[2]]; let y = [ey * d[0], y1 + ey * d[1], y0 - ey + ey * d[2]];
        // rolled in its own plane first
        let (sr, cr) = p.roll.sin_cos(); let [x, y, d] = [x, y, d].map(|v| [v[0] * cr + v[1] * sr, v[1] * cr - v[0] * sr, v[2]]);
        [std::array::from_fn(|i| if i < 3 { x[i] * 2.0 / self.w - d[i] } else { 0.0 }), std::array::from_fn(|i| if i < 3 { d[i] - y[i] * 2.0 / self.h } else { 0.0 }), [d[0], d[1], d[2], 0.0]]
    }
    /// The same screen seen straight on.
    fn flat_view(s: &Scene) -> Scene { Scene::new(s.w, s.h, s.dpi, "grid", "zoom", AnimCfg::default(), vec![String::new()], 0) }
    /// The corners on the screen.
    fn corners(&self, p: &Pose) -> [[f32; 2]; 4] {
        let m = self.project(p, None);
        [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(a, b)| { let q = [a * p.w, b * p.h, 1.0]; let at = |r: [f32; 4]| r[0] * q[0] + r[1] * q[1] + r[2]; let w = at(m[2]).max(0.01); [(at(m[0]) / w + 1.0) / 2.0 * self.w, (1.0 - at(m[1]) / w) / 2.0 * self.h] })
    }
    /// Windows of a workspace that are on the ring or on their way, the furthest first.
    fn lifted_poses(&self, desk: usize, rects: &[(Rect, f32)]) -> Vec<(usize, Spot)> {
        if self.switcher && desk != self.sel { return vec![]; }
        let v = self.ring(desk); let n = v.len();
        // front to back, so of windows equally far away the one in front is drawn last
        let mut p: Vec<_> = v.iter().enumerate().rev().filter(|(_, &i)| self.lifted(i) > 0.0 && (self.switcher || self.wins[i].desk.is_some() || desk == self.sel)).map(|(k, &i)| (i, self.pose(i, k, n, desk, rects))).filter(|(_, s)| s.alpha > 0.003).collect();
        p.sort_by(|a, b| b.1.p.z.total_cmp(&a.1.p.z)); p
    }
    fn ring_at(&self, at: [f32; 2]) -> Option<usize> {
        self.lifted_poses(self.sel, &self.rects()).into_iter().rev().filter(|s| s.1.alpha > 0.3).find(|(_, s)| { let c = self.corners(&s.p); (0..4).all(|i| { let (a, b) = (c[i], c[(i + 1) % 4]); (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0]) >= 0.0 }) }).map(|x| x.0)
    }
    /// Go into the selected workspace, with this window in front.
    pub fn dive(&mut self, front: Option<usize>) -> Act {
        self.inside = true; self.near = Glide { to: NEAR, ..self.near }; self.wheel = 0; self.drag = None;
        let k = front.and_then(|f| self.ring(self.sel).iter().position(|&i| i == f)).unwrap_or(0); self.turns[self.sel] = Glide::at(k as f32); self.foc = None; Act::Dived
    }
    fn rise(&mut self) -> Act { self.inside = false; self.wheel = 0; self.spin = None; self.foc = None; Act::Dived }
    pub fn turn(&mut self, by: isize) -> Act {
        let n = self.ring(self.sel).len(); if n < 2 { return Act::None; }
        let t = &mut self.turns[self.sel]; let to = t.to.round() + by as f32;
        t.to = if carousel::closed(self.style, n) { to } else { to.rem_euclid(n as f32) }; Act::Navigated
    }
    /// The overview key once more: into the workspace, then from window to window.
    pub fn again(&mut self) -> Act { if self.inside { self.turn(1) } else { let f = self.foc; self.dive(f) } }
    /// Something other than pictures is on the move.
    pub fn travelling(&self) -> bool { self.cam.v != [0.0; 3] || self.near.v != 0.0 || self.turns[self.sel].v != 0.0 || self.wins.iter().any(|w| w.ring.v != 0.0) }

    fn order(&self) -> Vec<usize> { let top = if self.phase == Phase::Open { self.sel } else { self.focus }; (0..self.tiles.len()).filter(|&i| i != top).chain([top]).collect() }
    pub fn tile_at(&self, p: [f32; 2]) -> Option<usize> { let r = self.rects(); self.order().into_iter().rev().find(|&i| has(r[i].0, p)) }
    pub fn window_at(&self, p: [f32; 2]) -> Option<(usize, usize)> {
        if self.inside { return self.ring_at(p).map(|i| (i, self.sel)); }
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
        if !self.awake { let r = *self.rest.get_or_insert(p); if self.press.is_none() && (p[0] - r[0]).hypot(p[1] - r[1]) < 5.0 * self.dpi { return; } self.awake = true; }
        self.lean[0].to = (p[0] / self.w * 2.0 - 1.0).clamp(-1.0, 1.0); self.lean[1].to = (p[1] / self.h * 2.0 - 1.0).clamp(-1.0, 1.0);
        if self.inside {
            // take hold of the ring and turn it
            if let (Some((from, _)), None) = (self.press, self.spin) { if (p[0] - from[0]).abs() > 8.0 * self.dpi { self.spin = Some((p[0], self.turns[self.sel].x, p[0], 0.0)); } }
            if let Some((x0, t0, last, v)) = &mut self.spin {
                let by = -(p[0] - *x0) / (0.30 * self.w); *v = mix(*v, *last - p[0], 0.4); *last = p[0];
                let (sel, all) = (self.sel, self.switcher); let n = self.wins.iter().filter(|w| all || w.desk.is_none_or(|d| d == sel)).count(); let to = *t0 + by;
                self.turns[self.sel].to = if carousel::closed(self.style, n) { to } else { to.clamp(-0.3, (n as f32 - 0.7).max(0.0)) };
            }
            self.hover_tile = None; self.hover_win = if self.spin.is_some() { None } else { self.ring_at(p) };
            return;
        }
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
        if self.inside {
            self.press = None;
            if let Some((_, _, _, v)) = self.spin.take() {
                // let go: it rolls on a little and stops with a window in front
                let n = self.ring(self.sel).len(); let t = &mut self.turns[self.sel]; let to = (t.to + (v / (0.30 * self.w) * 7.0).clamp(-3.0, 3.0)).round();
                t.to = if carousel::closed(self.style, n) { to } else { to.clamp(0.0, (n as f32 - 1.0).max(0.0)) }; return Act::Navigated;
            }
            return match self.ring_at(p) { Some(i) => self.pick(i), None if self.switcher => Act::Cancel, None => self.rise() };
        }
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
    /// The wheel zooms: from the workspaces into one of them, closer to the window in front, into that window, and back out.
    /// One notch is 120; touchpads send many small steps.
    pub fn zoom(&mut self, delta: i32) -> Act {
        if self.inside {
            let to = self.near.to + delta as f32 / 120.0 * 0.3;
            if to > 1.2 { return match self.front() { Some(i) => self.pick(i), None => Act::None }; }
            if to < -0.1 { if self.switcher { return Act::None; } return self.rise(); }
            self.near.to = to; return Act::None;
        }
        self.wheel = (self.wheel + delta).max(0); if self.wheel < 120 { return Act::None; }
        // into the workspace under the pointer
        let win = self.hover_win.or(self.foc); if let Some(t) = self.hover_tile { if t != self.sel { self.select(t); } }
        self.dive(win)
    }
    /// Sideways: the previous or next one.
    pub fn scroll(&mut self, delta: i32) -> Act { self.wheel += delta; if self.wheel.abs() < 120 { return Act::None; } let d = if self.wheel > 0 { -1 } else { 1 }; self.wheel = 0; if self.inside { self.turn(d) } else { self.go(d) } }
    /// Another workspace while inside one: its windows come out as the others go back.
    fn hop(&mut self, by: isize) -> Act { let a = self.go(by); if a == Act::Navigated { self.near.to = NEAR; self.turns[self.sel] = Glide::default(); } a }
    pub fn key(&mut self, vk: u32, shift: bool) -> Act {
        let row = if self.layout == "grid" { grid_columns(self.tiles.len()) as isize } else { 1 };
        if self.inside { match vk {
            0x1B if self.switcher => return Act::Cancel,
            0x26 | 0x28 if self.switcher => return self.turn(if vk == 0x26 { -1 } else { 1 }),
            0x1B if self.query.is_empty() => return self.rise(),
            0x25 => return self.turn(-1), 0x27 => return self.turn(1), 0x26 => return self.hop(-1), 0x28 => return self.hop(1),
            0x09 => return self.turn(if shift { -1 } else { 1 }),
            0x0D => return self.front().map_or(Act::Pick(self.sel, None), |i| self.pick(i)),
            _ => {}
        } }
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
        if let Some((d, w)) = (0..n).map(|k| (self.sel + k) % n).find_map(|d| self.on(d).find(|&i| self.matches(i)).map(|w| (d, w))) { if d != self.sel { self.select(d); } self.foc = Some(w);
            if self.inside { let v = self.ring(d); let n = v.len() as f32; let k = v.iter().position(|&i| i == w).unwrap_or(0) as f32; let t = &mut self.turns[d]; t.to = if carousel::closed(self.style, v.len()) { k + ((t.to - k) / n).round() * n } else { k }; }
        }
    }

    /// Let time pass. True while something moves.
    pub fn advance(&mut self, dt: f32) -> bool {
        let mut busy = self.drag.is_some();
        if self.phase != Phase::Closing {
            self.cam.to = if self.inside { self.tiles[self.sel].to } else { [0.5, 0.5, 1.0] };
            busy |= self.cam.step(dt) | self.near.step(dt, 14.0);
            let (pace, bounce) = carousel::motion(self.style); let quick = self.car.speed;
            for t in &mut self.turns { busy |= if self.spin.is_some() { t.step(dt, 40.0) } else { t.spring(dt, pace * quick, bounce) }; }
            for w in &mut self.wins { w.ring.to = (self.inside && (self.switcher || w.desk.is_none_or(|d| d == self.sel))) as u32 as f32; busy |= w.ring.step(dt, 13.0 * quick); }
            let ring = self.wins.iter().any(|w| w.ring.x > 0.0); for l in &mut self.lean { if !ring { *l = Glide::at(l.to); } busy |= l.step(dt, 7.0); }
        }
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
struct Quad { res: [f32; 2], radius: f32, clip_radius: f32, rect: Rect, uv: [f32; 4], clip: Rect, tint: [f32; 4], border: [f32; 4], alpha: f32, bw: f32, soft: f32, kind: f32, m: [[f32; 4]; 3], blur: f32, layer: f32, _pad: [f32; 2] }

pub struct Look { pub light: bool, pub accent: [f32; 3] }

pub struct Painter {
    dev: ID3D11Device, ctx: ID3D11DeviceContext, vs: ID3D11VertexShader, ps: ID3D11PixelShader, vs_full: ID3D11VertexShader, ps_blur: ID3D11PixelShader, cb: ID3D11Buffer, smp: ID3D11SamplerState, blend: ID3D11BlendState, both: ID3D11RasterizerState, sharp: ID3D11SamplerState,
    depth: ID3D11DepthStencilView, cover: ID3D11DepthStencilState, test: ID3D11DepthStencilState,
    /// what `draw` has put together so far, back to front
    list: std::cell::RefCell<Vec<(Option<ID3D11ShaderResourceView>, Quad)>>,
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
            dev.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxAnisotropy: 4, ..Default::default() }, Some(&mut smp)).map_err(err)?;
            let mut b = D3D11_BLEND_DESC::default();
            b.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC { BlendEnable: true.into(), SrcBlend: D3D11_BLEND_SRC_ALPHA, DestBlend: D3D11_BLEND_INV_SRC_ALPHA, BlendOp: D3D11_BLEND_OP_ADD, SrcBlendAlpha: D3D11_BLEND_ONE, DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA, BlendOpAlpha: D3D11_BLEND_OP_ADD, RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8 };
            dev.CreateBlendState(&b, Some(&mut blend)).map_err(err)?;
            let mut both = None; // both sides: a mirror image is seen from the back
            dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: true.into(), ..Default::default() }, Some(&mut both)).map_err(err)?;
            let (mut dt, mut depth, mut cover, mut test, mut sharp) = (None, None, None, None, None);
            dev.CreateTexture2D(&D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_D32_FLOAT, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_DEPTH_STENCIL.0 as u32, ..Default::default() }, None, Some(&mut dt)).map_err(err)?;
            dev.CreateDepthStencilView(&dt.ok_or("depth")?, None, Some(&mut depth)).map_err(err)?;
            let ds = |write| D3D11_DEPTH_STENCIL_DESC { DepthEnable: true.into(), DepthWriteMask: if write { D3D11_DEPTH_WRITE_MASK_ALL } else { D3D11_DEPTH_WRITE_MASK_ZERO }, DepthFunc: D3D11_COMPARISON_LESS_EQUAL, ..Default::default() };
            dev.CreateDepthStencilState(&ds(true), Some(&mut cover)).map_err(err)?; dev.CreateDepthStencilState(&ds(false), Some(&mut test)).map_err(err)?;
            dev.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_ANISOTROPIC, AddressU: D3D11_TEXTURE_ADDRESS_CLAMP, AddressV: D3D11_TEXTURE_ADDRESS_CLAMP, AddressW: D3D11_TEXTURE_ADDRESS_CLAMP, MaxLOD: f32::MAX, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxAnisotropy: 4, ..Default::default() }, Some(&mut sharp)).map_err(err)?;
            Ok(Painter { sharp: sharp.ok_or("sampler")?, depth: depth.ok_or("depth")?, cover: cover.ok_or("depth")?, test: test.ok_or("depth")?, list: Default::default(), both: both.ok_or("rasterizer")?, dev: dev.clone(), ctx: ctx.clone(), vs: vs.ok_or("vs")?, ps: ps.ok_or("ps")?, vs_full: vf.ok_or("vs")?, ps_blur: pb.ok_or("ps")?, cb: cb.ok_or("cb")?, smp: smp.ok_or("sampler")?, blend: blend.ok_or("blend")?, w: w as f32, h: h as f32,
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

    fn blank(&self) -> Quad { let all = [0.0, 0.0, self.w, self.h]; Quad { res: [self.w, self.h], radius: 0.0, clip_radius: 0.0, rect: all, uv: [0.0, 0.0, 1.0, 1.0], clip: all, tint: [0.0; 4], border: [0.0; 4], alpha: 1.0, bw: 0.0, soft: 0.0, kind: 0.0, m: [[2.0 / self.w, 0.0, -1.0, 0.0], [0.0, -2.0 / self.h, 1.0, 0.0], [0.0, 0.0, 1.0, 0.0]], blur: 0.0, layer: 0.0, _pad: [0.0; 2] } }

    /// For something in space: its rectangle says nothing about where it is on the screen.
    fn put3(&self, t: Option<&Tex>, q: Quad) {
        if q.alpha <= 0.002 { return; }
        self.list.borrow_mut().push((t.map(|t| t.srv.clone()), q));
    }
    fn put(&self, t: Option<&Tex>, q: Quad) {
        if q.alpha <= 0.002 || q.rect[2] <= 0.0 || q.rect[0] > self.w + q.soft || q.rect[1] > self.h + q.soft || q.rect[0] + q.rect[2] < -q.soft || q.rect[1] + q.rect[3] < -q.soft { return; }
        self.list.borrow_mut().push((t.map(|t| t.srv.clone()), q));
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

    /// Under the ring: the window in front, and where it is.
    fn caption(&mut self, sc: &Scene, alpha: f32, ink: [f32; 3]) {
        let v = sc.ring(sc.sel); let n = v.len(); let y = sc.h * 0.885;
        let at = if sc.switcher { sc.front().and_then(|i| sc.wins[i].desk).unwrap_or(sc.sel) } else { sc.sel }; let place = if sc.names[at].is_empty() { format!("Workspace {}", at + 1) } else { format!("{}  {}", at + 1, sc.names[at]) };
        let Some(i) = sc.front() else { self.write("No windows here", sc.w / 2.0, sc.h * 0.47, 24.0 * sc.dpi, 600, ink, alpha * 0.8); self.write(&place, sc.w / 2.0, y, 13.5 * sc.dpi, 500, ink, alpha * 0.7); return };
        // the title changes hands halfway between two windows
        let t = sc.turns[sc.sel].x; let a = alpha * (1.0 - 1.6 * (t - t.round()).abs()).clamp(0.0, 1.0); let i = if n > 0 { v[(t.round() as isize).rem_euclid(n as isize) as usize] } else { i };
        let w = &sc.wins[i]; let name: String = if w.title.chars().count() > 60 { w.title.chars().take(59).chain(['\u{2026}']).collect() } else { w.title.clone() };
        let s = 26.0 * sc.dpi; let tw = self.label(&name, 19.0 * sc.dpi, 600).map_or(0.0, |l| l.1); let x = sc.w / 2.0;
        // windows reach down here in some of them
        if matches!(sc.style, 5 | 8 | 9) { let pw = (tw + s + 60.0 * sc.dpi).max(220.0 * sc.dpi); let c = if self.look.light && !sc.night() { [0.95, 0.95, 0.97] } else { [0.03, 0.03, 0.05] }; self.fill([x - pw / 2.0, y - 24.0 * sc.dpi, pw, 88.0 * sc.dpi], 22.0 * sc.dpi, c, 0.80 * alpha, None); }
        self.write(&name, x + (s + 10.0 * sc.dpi) / 2.0, y, 19.0 * sc.dpi, 600, ink, a);
        self.icon(&w.icon.clone(), [x - (tw + s + 10.0 * sc.dpi) / 2.0, y - s / 2.0, s, s], a, None);
        self.write(&place, x, y + 27.0 * sc.dpi, 12.5 * sc.dpi, 500, ink, alpha * 0.65);
        // one dot per window, a longer one for the window in front
        if n > 1 && n <= 24 {
            let (d, gap) = (6.0 * sc.dpi, 7.0 * sc.dpi); let near = |k: usize| { let o = k as f32 - t; let o = if carousel::closed(sc.style, n) { o - (o / n as f32).round() * n as f32 } else { o }; (1.0 - o.abs()).max(0.0) };
            let total = n as f32 * (d + gap) - gap + 14.0 * sc.dpi; let mut at = x - total / 2.0;
            for k in 0..n { let on = near(k); let w = d + 14.0 * sc.dpi * on; let c = std::array::from_fn(|j| mix(ink[j], self.look.accent[j], on)); self.fill([at, y + 48.0 * sc.dpi, w, d], d / 2.0, c, alpha * mix(0.35, 1.0, on), None); at += w + gap; }
        }
    }

    fn window(&self, sc: &Scene, i: usize, r: Rect, scale: f32, alpha: f32, clip: Option<(Rect, f32)>) {
        let w = &sc.wins[i]; let b = self.blank(); let (cr, cl) = clip.unwrap_or((b.clip, 0.0));
        let radius = (8.0 * sc.dpi * scale).max(3.0) * if w.at[2] > 0.99 && w.at[3] > 0.9 { 0.0 } else { 1.0 };
        let radius = if clip.is_none() { radius.max(6.0) } else { radius };
        self.shadow(r, radius, (46.0 * sc.dpi * scale).max(8.0), 0.5 * alpha, clip);
        let edge = if self.look.light { [0.0, 0.0, 0.0, 0.14] } else { [1.0, 1.0, 1.0, 0.16] };
        if w.shown < 1.0 { let c = if self.look.light { 0.93 } else { 0.17 }; self.put(None, Quad { rect: r, radius, tint: [c, c, c + 0.01, 1.0], border: edge, bw: 1.0, alpha, clip: cr, clip_radius: cl, ..b }); }
        if let Some(p) = &w.pic { self.put(Some(p), Quad { rect: r, radius, border: edge, bw: 1.0, alpha: alpha * w.shown, clip: cr, clip_radius: cl, ..b }); }
    }

    /// A window on the ring, with its mirror image on the floor.
    fn card(&mut self, sc: &Scene, i: usize, at: &Spot, alpha: f32) {
        let p = &at.p; let alpha = alpha * at.alpha; let w = &sc.wins[i]; let up = sc.lifted(i); let light = self.look.light && !sc.night(); let b = self.blank(); let m = sc.project(p, None);
        let far = (p.z / (1.1 * sc.w)).clamp(0.0, 1.0); let front = at.front; let hover = sc.hover_win == Some(i);
        let rect = [-p.w / 2.0, -p.h / 2.0, p.w, p.h]; let radius = mix(4.0, 14.0, up) * sc.dpi; let any = [-1e6, -1e6, 2e6, 2e6];
        let veil = if light { [0.90, 0.90, 0.93] } else { [0.03, 0.03, 0.05] }; let dim = if sc.matches(i) { 0.62 * far } else { 0.8 };
        let q = Quad { rect, radius, clip: any, m, ..b };
        if self.slow < 2 {
            self.put3(None, Quad { rect: [rect[0], rect[1] + 16.0 * sc.dpi, p.w, p.h], soft: 70.0 * sc.dpi, tint: [0.0, 0.0, 0.0, 1.0], alpha: 0.6 * alpha, kind: 2.0, ..q });
            // a glow in the accent colour behind the window in front
            if front > 0.0 { let a = self.look.accent; self.put3(None, Quad { soft: 120.0 * sc.dpi, tint: [a[0], a[1], a[2], 1.0], alpha: 0.34 * front * alpha, kind: 2.0, ..q }); }
        }
        let body = |pic: Option<&Tex>, kind: f32, m, alpha: f32, soft: f32| {
            let c = if light { 0.93 } else { 0.15 };
            if pic.is_none() || w.shown < 1.0 { self.put3(None, Quad { tint: [mix(c, veil[0], dim), mix(c, veil[1], dim), mix(c + 0.015, veil[2], dim), 1.0], alpha, kind, m, soft, ..q }); }
            if let Some(t) = pic { self.put3(Some(t), Quad { tint: [veil[0], veil[1], veil[2], dim], alpha: alpha * w.shown, kind, m, soft, blur: far * 2.6, ..q }); }
        };
        if self.slow < 2 && sc.car.reflections && carousel::mirrors(sc.style) && up > 0.3 && far < 0.45 && p.pitch.abs() < 0.12 { body(w.pic.as_ref(), 5.0, sc.project(p, Some(p.y + p.h / 2.0 + 5.0 * sc.dpi)), 0.30 * alpha * step(0.3, 1.0, up) * (1.0 - 0.7 * far), 0.42); }
        body(w.pic.as_ref(), 0.0, m, alpha, 0.0);
        let icon = |r: Rect, a: f32| if let Some(Some(t)) = self.icons.get(&w.icon) { self.put3(Some(t), Quad { rect: r, radius: 0.0, alpha: a, kind: 3.0, ..q }); };
        if w.pic.is_none() { let s = p.h * 0.34; icon([-s / 2.0, -s / 2.0, s, s], alpha * (1.0 - 0.6 * far)); }
        else {
            // always facing the viewer: turned with the window it would be a thin sliver
            let c = sc.corners(p); let at = [(c[2][0] + c[3][0]) / 2.0, (c[2][1] + c[3][1]) / 2.0]; let s = 42.0 * sc.dpi / (1.0 + p.z / (1.3 * sc.w));
            self.icon(&w.icon, [at[0] - s / 2.0, at[1] - s * 0.6, s, s], alpha * up * (1.0 - front) * (1.0 - 0.5 * far), None);
        }
        let (c, bw, a) = if hover { (self.look.accent, 3.0 * sc.dpi, 1.0) } else { (if light { [0.0; 3] } else { [1.0; 3] }, 1.0, 0.16) };
        self.put3(None, Quad { kind: 4.0, bw, border: [c[0], c[1], c[2], 1.0], alpha: a * alpha, ..q });
        if front > 0.0 && !hover { let c = self.look.accent; self.put3(None, Quad { kind: 4.0, bw: 2.5 * sc.dpi, border: [c[0], c[1], c[2], 1.0], alpha: front * alpha, ..q }); }
        // which workspace it is on
        if let Some(d) = w.desk.filter(|_| sc.switcher && sc.names.len() > 1) {
            let c = sc.corners(p)[0]; let s = mix(17.0, 26.0, front) * sc.dpi; let a = alpha * up * (1.0 - 0.6 * far); let here = d == sc.cur; let r = [c[0] - s * 0.5, c[1] - s * 0.5, s, s]; // on the corner, clear of the title
           
            self.fill(r, s / 2.0, if here { self.look.accent } else { [0.08, 0.08, 0.11] }, 0.92 * a, None); if !here { self.ring(r, s / 2.0, 1.0, [1.0; 3], 0.35 * a, None); }
            self.write(&(d + 1).to_string(), r[0] + s / 2.0, r[1] + s / 2.0, s * 0.56, 700, if here { [0.04; 3] } else { [1.0; 3] }, a);
        }
    }

    /// The ring: its scenery, and all windows on it from back to front.
    fn carousel(&mut self, sc: &Scene, desk: usize, rects: &[(Rect, f32)], depth: f32, alpha: f32) {
        let poses = sc.lifted_poses(desk, rects); let turn = sc.turns[desk].x; let n = poses.len().max(1) as f32; let light = self.look.light && !sc.night(); let c = self.look.accent;
        if sc.style > 0 && desk == sc.sel { self.put(None, Quad { kind: 8.0, soft: sc.style as f32, bw: turn, uv: [light as u32 as f32, sc.lean[0].x, sc.lean[1].x, sc.w / sc.h], border: [n, 0.0, 0.0, 0.0], tint: [c[0], c[1], c[2], 1.0], alpha: depth * sc.dim() * alpha, ..self.blank() }); }
        let ease = if sc.switcher && sc.phase == Phase::Closing { step(0.0, 0.3, sc.e) } else { 1.0 }; let alpha = alpha * ease;
        let name = carousel::presets()[sc.style].id.as_str(); let mut planet = name == "globe";
        if name == "constellation" {
            // lines between the stars
            let mut p: Vec<_> = poses.iter().map(|(i, s)| (*i, sc.corners(&s.p), s.p.z, sc.ring(desk).iter().position(|x| x == i).unwrap_or(0))).collect(); p.sort_by_key(|x| x.0); let all = p.len() as f32;
            // the way just come and the way ahead shine, the rest is faint
            let near = |k: usize| { let d = k as f32 + 0.5 - turn; let d = d - (d / all).round() * all; mix(0.12, 1.0, 1.0 - step(0.6, 2.6, d.abs())) };
           
            let still = Scene::flat_view(sc);
            for ab in p.windows(2) { let m = |c: &[[f32; 2]; 4]| [(c[0][0] + c[2][0]) / 2.0, (c[0][1] + c[2][1]) / 2.0]; let (a, b) = (m(&ab[0].1), m(&ab[1].1)); let l = (b[0] - a[0]).hypot(b[1] - a[1]); let t = 2.0 * sc.dpi;
                let line = Pose { roll: (b[1] - a[1]).atan2(b[0] - a[0]), w: l, h: t, ..Pose::flat([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, 0.0, 0.0]) };
                self.put3(None, Quad { rect: [-l / 2.0, -t / 2.0, l, t], clip: [-1e6, -1e6, 2e6, 2e6], m: still.project(&line, None), tint: [c[0], c[1], c[2], 1.0], alpha: 0.7 * near(ab[0].3) * alpha * depth * sc.lifted(ab[0].0).clamp(0.0, 1.0), ..self.blank() }); }
        }
        let z0 = carousel::PLANET.1 * sc.w * sc.car.depth;
        for (i, s) in &poses {
            if planet && s.p.z < z0 { self.planet(sc, z0, turn, depth * sc.dim() * alpha); planet = false; }
            self.card(sc, *i, s, alpha);
        }
        if planet { self.planet(sc, z0, turn, depth * sc.dim() * alpha); }
    }
    fn planet(&self, sc: &Scene, z: f32, turn: f32, alpha: f32) {
        let p = Pose { x: sc.w * 0.5, y: sc.h * 0.47, z, yaw: 0.0, pitch: 0.0, roll: 0.0, w: sc.w * carousel::PLANET.0 * 2.0, h: sc.w * carousel::PLANET.0 * 2.0 }; let c = self.look.accent;
        self.put3(None, Quad { kind: 9.0, rect: [-p.w / 2.0, -p.h / 2.0, p.w, p.h], clip: [-1e6, -1e6, 2e6, 2e6], bw: turn, tint: [c[0], c[1], c[2], 1.0], m: sc.project(&p, None), alpha, ..self.blank() });
    }

    /// Draw the whole overview.
    pub fn draw(&mut self, to: &ID3D11RenderTargetView, sc: &Scene) {
        unsafe {
            let x = &self.ctx;
            x.OMSetRenderTargets(Some(&[Some(to.clone())]), None); x.OMSetBlendState(&self.blend, None, u32::MAX);
            x.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: self.w, Height: self.h, MaxDepth: 1.0, ..Default::default() }]));
            x.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP); x.RSSetState(&self.both);
            x.VSSetShader(&self.vs, None); x.PSSetShader(&self.ps, None);
            x.VSSetConstantBuffers(0, Some(&[Some(self.cb.clone())])); x.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())])); x.PSSetSamplers(0, Some(&[Some(self.smp.clone())]));
        }
        let ctx = self.ctx.clone(); let timed = self.timer.begin(&ctx);
        self.all(sc);
        self.flush(to);
        if timed { self.timer.end(&ctx); }
        unsafe { self.ctx.PSSetShaderResources(0, Some(&[None])); self.ctx.OMSetRenderTargets(None, None); self.ctx.OMSetBlendState(None, None, u32::MAX); self.ctx.RSSetState(None); }
    }

    /// Draw the list. First the insides of everything opaque go into the depth buffer, without colour: the GPU then skips
    /// all that is hidden behind them, which is most of it when large windows overlap.
    fn flush(&self, to: &ID3D11RenderTargetView) {
        let mut list = self.list.take(); let n = list.len() as f32 + 1.0; let x = &self.ctx;
        for (i, (_, q)) in list.iter_mut().enumerate() { q.layer = 1.0 - i as f32 / n; }
        let send = |q: &Quad| unsafe { x.UpdateSubresource(&self.cb, 0, None, q as *const _ as *const _, 0, 0) };
        unsafe {
            x.ClearDepthStencilView(&self.depth, D3D11_CLEAR_DEPTH.0, 1.0, 0);
            x.OMSetRenderTargets(None, Some(&self.depth)); x.OMSetDepthStencilState(&self.cover, 0); x.PSSetShader(None, None);
            for (_, q) in list.iter().skip(1).filter(|(_, q)| q.kind == 0.0 && q.alpha >= 0.999) {
                // well inside the rounded corners, and inside what it is clipped to
                let shrink = |r: Rect, rad: f32| { let d = rad * 0.3 + 1.5; [r[0] + d, r[1] + d, r[0] + r[2] - d, r[1] + r[3] - d] };
                let (a, c) = (shrink(q.rect, q.radius), shrink(q.clip, q.clip_radius)); let r = [a[0].max(c[0]), a[1].max(c[1]), a[2].min(c[2]), a[3].min(c[3])];
                if (r[2] - r[0]) * (r[3] - r[1]) < 10_000.0 || r[2] <= r[0] { continue; }
                send(&Quad { rect: [r[0] + 1.0, r[1] + 1.0, r[2] - r[0] - 2.0, r[3] - r[1] - 2.0], layer: q.layer + 0.4 / n, ..*q }); x.Draw(4, 0);
            }
            x.OMSetRenderTargets(Some(&[Some(to.clone())]), Some(&self.depth)); x.OMSetDepthStencilState(&self.test, 0); x.PSSetShader(&self.ps, None);
            let mut sharp = false;
            for (t, q) in &list {
                // tilted pictures need the better filter
                let s = q.kind == 0.0 && t.is_some() && (q.m[2][0].abs() + q.m[2][1].abs()) * self.w > 0.05;
                if s != sharp { sharp = s; x.PSSetSamplers(0, Some(&[Some(if s { &self.sharp } else { &self.smp }.clone())])); }
                send(q); x.PSSetShaderResources(0, Some(&[t.clone()])); for _ in 0..self.repeat { x.Draw(4, 0); }
            }
            x.OMSetDepthStencilState(None, 0);
        }
    }

    fn all(&mut self, sc: &Scene) {
        let (light, accent) = (self.look.light, self.look.accent); let ink = if light { [0.08; 3] } else { [1.0; 3] }; let veil = if light { [0.95, 0.95, 0.97] } else { [0.03, 0.03, 0.05] };
        let blurred = self.blurred.clone(); let group = sc.group(); let e = sc.e.clamp(0.0, 1.0); let sa = sc.snap_alpha();
        let full = self.blank();
        if sc.grouped() && group < 1.0 { if let Some(t) = &sc.snap { self.put(Some(t), full); } if let Some((_, t, _)) = &sc.old { if sc.snap.is_none() { self.put(Some(t), full); } } }
        let rects = sc.rects(); let depth = if sc.phase == Phase::Closing { sc.depth() * e } else { sc.depth() }; let tint = [veil[0], veil[1], veil[2], if light { 0.55 } else { 0.5 }];
        if sc.phase == Phase::Open && depth >= 1.0 { /* the workspace fills the screen */ } else if sc.grouped() || sc.phase == Phase::Open { self.put(blurred.as_ref(), Quad { tint, alpha: if sc.grouped() { step(0.0, 0.6, group) } else { 1.0 }, ..full }); }
        else {
            // only around the large tile in front: at the start it hides nearly everything, and drawing twice costs time
            let m = 30.0 * sc.dpi; let f = rects[sc.focus].0; let (x0, y0) = ((f[0] + m).clamp(0.0, sc.w), (f[1] + m).clamp(0.0, sc.h)); let (x1, y1) = ((f[0] + f[2] - m).clamp(x0, sc.w), (f[1] + f[3] - m).clamp(y0, sc.h));
            for r in [[0.0, 0.0, sc.w, y0], [0.0, y1, sc.w, sc.h - y1], [0.0, y0, x0, y1 - y0], [x1, y0, sc.w - x1, y1 - y0]] { if r[2] > 0.0 && r[3] > 0.0 { self.put(blurred.as_ref(), Quad { rect: grow(r, 0.5), clip: r, uv: [(r[0] - 0.5) / sc.w, (r[1] - 0.5) / sc.h, (r[0] + r[2] + 0.5) / sc.w, (r[1] + r[3] + 0.5) / sc.h], tint, ..full }); } }
        }
        let detail = sc.detail(); let drop = sc.drag.and(sc.hover_tile);
        for i in sc.order() {
            let (r, a) = rects[i]; let a = a * group; if a <= 0.0 { continue; }
            let lead = !sc.grouped() && i == sc.focus && sc.phase != Phase::Open;
            let scale = r[2] / sc.w; let radius = (24.0 * sc.dpi * (sc.tiles[i].x[2] / 0.46).sqrt()) * r[2] / sc.home(i)[2].max(1.0) * if lead { e } else { 1.0 } * (1.0 - depth);
            let clip = Some((r, radius)); let sel = i == sc.sel;
            // the real desktop is still opaque: nothing under it can be seen
            if lead && sa >= 1.0 { self.shadow(r, radius, 70.0 * sc.dpi * scale.sqrt(), 0.55 * a * e, None); if let Some(t) = &sc.snap { self.put(Some(t), Quad { rect: r, radius, alpha: a, ..full }); continue; } }
            if r[2] < sc.w * 0.99 { self.shadow(r, radius, 70.0 * sc.dpi * scale.sqrt(), 0.55 * a * if lead { e } else { 1.0 }, None); }
            self.put(blurred.as_ref(), Quad { rect: r, radius, tint: [veil[0], veil[1], veil[2], if sel { mix(0.12, 0.42, depth) } else { 0.28 }], alpha: a, ..full });
            // the number, behind the windows
            if let Some((t, w, h)) = self.label(&(i + 1).to_string(), 220.0, 700) { let hh = r[3] * 0.62; let ww = hh * w / h; self.put(Some(&t), Quad { rect: [r[0] + (r[2] - ww) / 2.0, r[1] + (r[3] - hh) / 2.0, ww, hh], tint: [ink[0], ink[1], ink[2], 1.0], alpha: a * 0.22 * (1.0 - 0.7 * depth), kind: 1.0, ..full }); }
            let list: Vec<usize> = sc.on(i).filter(|&w| sc.drag != Some(w) && (sc.lifted(w) <= 0.0 || sc.wins[w].desk.is_none() && !sel)).collect();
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
            if !sc.switcher { self.carousel(sc, i, &rects, depth, a); }
            if drop == Some(i) { self.fill(r, radius, accent, 0.18 * a, None); } else if sc.drag.is_none() && sc.hover_tile == Some(i) && !sel { self.fill(r, radius, [1.0; 3], 0.07 * a, None); }
            // the real desktop dissolves into its tile, and out of it
            for (t, al) in sc.old.iter().filter(|o| o.0 == i).map(|o| (&o.1, o.2 * e)).chain(sc.snap.iter().filter(|_| lead).map(|t| (t, sa))) { self.put(Some(t), Quad { rect: r, radius, alpha: a * al, ..full }); }
            let (c, bw, al) = if drop == Some(i) || sel { (accent, 2.5 * sc.dpi, 1.0) } else { (ink, 1.0, if light { 0.16 } else { 0.2 }) };
            self.ring(r, radius, bw, c, a * al * if lead { detail } else { 1.0 } * (1.0 - depth), None);
            // its name, with a dot for the workspace you came from
            let name = if sc.names[i].is_empty() { format!("Workspace {}", i + 1) } else { format!("{}  {}", i + 1, sc.names[i]) };
            let y = r[1] + r[3] + 17.0 * sc.dpi;
            let w = self.write(&name, r[0] + r[2] / 2.0, y, 13.5 * sc.dpi, 600, ink, a * detail * if sel { 1.0 } else { 0.75 } * (1.0 - depth));
            if i == sc.cur { let d = 7.0 * sc.dpi; self.fill([r[0] + (r[2] - w) / 2.0 - d * 1.9, y - d / 2.0, d, d], d / 2.0, accent, a * detail * (1.0 - depth), None); }
        }
        if sc.switcher { self.carousel(sc, sc.sel, &rects, 1.0, 1.0); }
        if depth > 0.0 { self.caption(sc, depth * detail * group, if sc.night() { [1.0; 3] } else { ink }); }

        // title of the window under the pointer or chosen by keyboard
        if let Some(i) = sc.hover_win.or(sc.foc).filter(|_| sc.drag.is_none() && !sc.inside && depth < 0.5) {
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
        let (text, strong) = if sc.query.is_empty() { ("Type to find a window, scroll to zoom in".to_string(), false) } else { (sc.query.clone(), true) };
        let px = 15.0 * sc.dpi;
        if let Some((_, w, _)) = self.label(&text, px, 500) {
            let (pw, ph) = ((w + 36.0 * sc.dpi).max(220.0 * sc.dpi), 38.0 * sc.dpi); let (x, y) = ((sc.w - pw) / 2.0, sc.h * 0.085 - ph / 2.0); let a = detail * group * if strong { 1.0 } else { 1.0 - depth }; // in the ring it would cover windows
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
/// `--render-carousels <in> <out> W H FRAMES [id] [light]`: Alt+Tab with each carousel (or one), one window on and back again,
/// which makes a film that can be repeated, and two stills: at rest and on the way.
pub fn render(dir: &std::path::Path, out: &std::path::Path, w: u32, h: u32, frames: u32, carousels: Option<&str>, light: bool) -> Res<()> {
    #[derive(serde::Deserialize)] struct W { desk: usize, at: Rect, small: bool, title: String, exe: String, icon: String, pic: String, size: (u32, u32) }
    #[derive(serde::Deserialize)] struct D { names: Vec<String>, windows: Vec<W>, icon_size: u32 }
    let b = fx::Bench::new(D3D_DRIVER_TYPE_HARDWARE, w, h)?; let mut p = Painter::new(&b.dev, &b.ctx, w, h)?;
    let load = |n: &str| -> Res<Vec<u32>> { Ok(std::fs::read(dir.join(n)).map_err(|e| format!("{n}: {e}"))?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect()) };
    let d: D = serde_json::from_str(&std::fs::read_to_string(dir.join("overview.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let desktop = b.picture(&load("1.bgra")?)?; p.backdrop(&b.picture(&load("0.bgra")?)?)?;
    for x in &d.windows { if !p.icons.contains_key(&x.icon) { let t = p.upload(d.icon_size, d.icon_size, &load(&x.icon)?)?; p.icons.insert(x.icon.clone(), Some(t)); } }
    let wins = |p: &Painter| -> Res<Vec<Win>> { d.windows.iter().map(|x| Ok(Win::new(0, Some(x.desk), x.at, x.small, x.title.clone(), x.exe.clone(), x.icon.clone(), if x.size.0 == 0 { None } else { Some(p.upload(x.size.0, x.size.1, &load(&x.pic)?)?) }))).collect() };
    let scene = |p: &Painter, layout: &str, kind: &str| -> Res<Scene> { let mut s = Scene::new(w as f32, h as f32, w as f32 / 1920.0, layout, kind, AnimCfg { curve: "linear".into(), ..Default::default() }, d.names.clone(), 0); s.wins = wins(p)?; s.snap = Some(desktop.clone()); Ok(s) };
    let save = |n: &str, px: &[u32]| std::fs::write(out.join(format!("{n}.bgra")), px.iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect::<Vec<_>>()).map_err(|e| e.to_string());
    // films go to the disk picture by picture: a whole one in memory is over a gigabyte
    let reel = |n: &str| std::fs::File::create(out.join(format!("{n}.bgra"))).map_err(|e| e.to_string());
    let shoot = |f: &mut std::fs::File, px: &[u32]| std::io::Write::write_all(f, &px.iter().flat_map(|p| (p | 0xFF00_0000).to_le_bytes()).collect::<Vec<_>>()).map_err(|e| e.to_string());
    let cost = |p: &mut Painter, n: &str, s: &Scene| -> Res<()> { b.read()?; let t = std::time::Instant::now(); for _ in 0..60 { p.draw(&b.view, s); } b.read()?; println!("{n:<14}{:.2} ms per frame", t.elapsed().as_secs_f32() * 1000.0 / 60.0); Ok(()) };
    if let Some(only) = carousels {
        p.look.light = light;
        for c in carousel::presets().iter().filter(|c| only.is_empty() || c.id == only) {
            let mut s = scene(&p, "orbit", "zoom")?; s.set_carousel(&CarouselCfg { style: c.id.clone(), ..Default::default() }); s.enter(0, 0); s.phase = Phase::Open; s.time(1.0); for _ in 0..600 { s.advance(0.01); }
            p.draw(&b.view, &s); save(&format!("still-{}", c.id), &b.read()?)?; cost(&mut p, &c.id, &s)?;
            const SECS: f32 = 2.4; let mut film = if frames > 0 { Some(reel(&format!("car-{}", c.id))?) } else { None };
            for f in 0..frames.max(1) {
                if f == 0 { s.turn(1); } if f == frames / 2 && f > 0 { s.turn(-1); }
                let n = if frames == 0 { 1 } else { 4 }; for _ in 0..n { s.advance(if frames == 0 { 0.11 } else { SECS / frames as f32 / n as f32 }); }
                p.draw(&b.view, &s); let px = b.read()?; match &mut film { Some(f) => shoot(f, &px)?, None => save(&format!("turn-{}", c.id), &px)? }
            }
        }
        return Ok(());
    }
    for kind in ["zoom", "cascade", "float", "fade"] {
        if frames == 0 { break; } let mut s = scene(&p, "orbit", kind)?; let mut film = reel(&format!("ov-{kind}"))?;
        for f in 0..frames { s.time(f as f32 / (frames - 1).max(1) as f32); p.draw(&b.view, &s); shoot(&mut film, &b.read()?)?; }
    }
    for n in ["orbit", "grid", "search", "drag"] {
        let mut s = scene(&p, if n == "grid" || n == "drag" { "grid" } else { "orbit" }, "zoom")?; s.phase = Phase::Open; s.time(1.0); p.look.light = n == "drag";
        if n == "search" { for c in "mail".chars() { s.text(c); } while s.advance(0.01) {} }
        if n == "drag" { let r = s.home(0); let from = [r[0] + r[2] * 0.3, r[1] + r[3] * 0.4]; s.down(from); let q = s.home(2); s.mouse([q[0] + q[2] * 0.6, q[1] + q[3] * 0.6]); }
        p.draw(&b.view, &s); save(&format!("still-{n}"), &b.read()?)?; cost(&mut p, n, &s)?;
    }
    // into the first workspace, once around, and back out
    p.look.light = false; let mut s = scene(&p, "orbit", "zoom")?; s.phase = Phase::Open; s.time(1.0); let mut film = if frames > 0 { Some(reel("ov-ring")?) } else { None };
    for f in 0..frames {
        let t = f as f32 / frames as f32; let was = (f as f32 - 1.0) / frames as f32; let now = |x: f32| was < x && t >= x;
        if now(0.03) { s.dive(None); } if now(0.24) || now(0.36) || now(0.48) { s.turn(1); } if now(0.60) { s.zoom(240); } if now(0.76) { s.near.to = 0.0; } if now(0.88) { s.rise(); }
        for _ in 0..4 { s.advance(5.0 / frames as f32 / 4.0); }
        p.draw(&b.view, &s); if let Some(f) = &mut film { shoot(f, &b.read()?)?; }
    }
    s.dive(None); for _ in 0..400 { s.advance(0.01); }
    for (n, near, turn) in [("ring", NEAR, 0), ("ring-turning", NEAR, 0), ("ring-far", 0.0, 2), ("ring-near", 1.0, 0)] {
        s.near.to = near; s.turns[0] = Glide::at(turn as f32); for _ in 0..200 { s.advance(0.01); } if n == "ring-turning" { s.turn(1); for _ in 0..9 { s.advance(0.01); } }
        p.draw(&b.view, &s); save(&format!("still-{n}"), &b.read()?)?; cost(&mut p, n, &s)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scene(layout: &str, n: usize) -> Scene {
        let mut s = Scene::new(1920.0, 1080.0, 1.0, layout, "zoom", AnimCfg::default(), vec![String::new(); n], 0);
        for d in 0..n { s.wins.push(Win::new(d as isize + 1, Some(d), [0.25, 0.25, 0.5, 0.5], false, format!("Window {d}"), if d == 2 { "slack.exe".into() } else { "code.exe".into() }, String::new(), None)); }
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
    #[test] fn once_more_goes_into_the_workspace_and_then_from_window_to_window() {
        let mut s = scene("orbit", 3); for k in 0..5 { s.wins.push(Win::new(100 + k, Some(0), [0.1, 0.1, 0.4, 0.5], false, format!("Extra {k}"), "x.exe".into(), String::new(), None)); }
        let settle = |s: &mut Scene| { let mut n = 0; while s.advance(0.01) { n += 1; assert!(n < 400); } };
        assert_eq!(s.again(), Act::Dived); assert!(s.inside); settle(&mut s);
        assert!((s.rects()[0].0[2] - 1920.0).abs() < 1.0, "the workspace fills the view"); assert_eq!(s.front(), Some(0));
        // the front window is where a click in the middle lands, and is the largest
        assert_eq!(s.ring_at([960.0, 500.0]), Some(0));
        let p = s.lifted_poses(0, &s.rects()); assert_eq!(p.len(), 6); assert_eq!(p[5].0, 0); assert_eq!(p[5].1.p.z, 0.0);
        assert_eq!(s.again(), Act::Navigated); settle(&mut s); assert_eq!(s.front(), Some(3));
        for _ in 0..5 { s.again(); } settle(&mut s); assert_eq!(s.front(), Some(0), "all the way round");
        s.key(0x25, false); settle(&mut s); assert_eq!(s.front(), Some(7), "and backwards");
        s.key(0x28, false); settle(&mut s); assert_eq!((s.sel, s.front(), s.inside), (1, Some(1), true));
        assert_eq!(s.key(0x0D, false), Act::Pick(1, Some(1)));
        assert_eq!(s.key(0x1B, false), Act::Dived); assert!(!s.inside); settle(&mut s); assert_eq!(s.wins[1].ring.x, 0.0); assert_eq!(s.cam.x, [0.5, 0.5, 1.0]);
        assert_eq!(s.key(0x1B, false), Act::Cancel);
    }
    #[test] fn the_wheel_zooms_in_and_out() {
        let mut s = scene("orbit", 3); assert_eq!(s.zoom(-120), Act::None); assert!(!s.inside);
        s.mouse(centre(&s, 1)); assert_eq!(s.zoom(120), Act::Dived); assert_eq!((s.sel, s.inside), (0, true), "a pointer that only rests there does not count"); s.key(0x1B, false); while s.advance(0.01) {}
        s.mouse([5.0, 5.0]); s.mouse(centre(&s, 1)); assert_eq!(s.zoom(120), Act::Dived); assert_eq!((s.sel, s.inside), (1, true));
        assert_eq!(s.zoom(120), Act::None); assert_eq!(s.zoom(120), Act::None); assert_eq!(s.zoom(120), Act::Pick(1, Some(1)));
        for _ in 0..3 { s.zoom(-120); } assert!(s.inside); assert_eq!(s.zoom(-120), Act::Dived); assert!(!s.inside);
    }
    #[test] fn leaving_the_ring_ends_on_the_desktop() {
        let mut s = scene("grid", 4); s.kind = "fade".into(); s.dive(None); while s.advance(0.01) {} s.close(0); assert_eq!(s.group(), 1.0);
        s.time(1.0); let r = s.rects()[0].0; assert!(r.iter().zip([0.0, 0.0, 1920.0, 1080.0]).all(|(a, b)| (a - b).abs() < 0.1)); let p = s.lifted_poses(0, &s.rects()); assert!(p.is_empty(), "its window is back in its place");
    }
    #[test] fn a_flat_window_projects_onto_itself() {
        let mut s = scene("orbit", 2); s.lean = [Glide::at(0.7), Glide::at(-0.4)]; let c = s.corners(&Pose::flat([100.0, 200.0, 300.0, 400.0]));
        for (a, b) in c.iter().zip([[100.0, 200.0], [400.0, 200.0], [400.0, 600.0], [100.0, 600.0]]) { assert!((a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01, "{c:?}"); }
    }
    #[test] fn alt_tab_shows_all_workspaces_and_goes_to_any_window() {
        for style in carousel::presets() {
            let mut s = scene("orbit", 4); s.set_carousel(&CarouselCfg { style: style.id.clone(), ..Default::default() }); s.phase = Phase::Opening; s.time(0.0); s.enter(0, 1);
            assert!((s.rects()[0].0[2] - 1920.0).abs() < 0.5, "starts on the desktop"); let mut n = 0; while s.advance(0.01) { n += 1; assert!(n < 500, "{}", style.id); } s.phase = Phase::Open; s.time(1.0);
            assert_eq!(s.front(), Some(1)); assert_eq!(s.pick_front(), Act::Pick(1, Some(1)), "a window of another workspace"); assert_eq!(s.ring_at([960.0, 500.0]), Some(1), "{}", style.id);
            s.turn(-2); while s.advance(0.01) {} assert_eq!(s.front(), Some(3)); assert_eq!(s.zoom(-600), Act::None); assert_eq!(s.key(0x1B, false), Act::Cancel);
            // it ends exactly where that window is
            s.close(3); s.time(1.0); let r = s.rects(); assert!(r[3].0.iter().zip([0.0, 0.0, 1920.0, 1080.0]).all(|(a, b)| (a - b).abs() < 0.1)); assert!(s.lifted_poses(0, &r).is_empty());
        }
    }
    #[test] fn a_window_that_closes_leaves_the_ring() {
        let mut s = scene("orbit", 5); s.enter(0, 2); assert_eq!(s.front(), Some(2)); s.gone(1); assert_eq!((s.wins.len(), s.front().map(|i| s.wins[i].hwnd)), (4, Some(3)), "the one in front stays");
        s.gone(3); assert_eq!(s.front().map(|i| s.wins[i].hwnd), Some(4), "the next one takes its place"); for h in [2, 4, 5] { s.gone(h); } assert_eq!(s.pick_front(), Act::Cancel); s.gone(99);
    }
    #[test] fn springs_arrive_and_can_be_redirected() {
        let mut s = Spring::at([0.0; 3]); s.to = [1.0; 3]; for _ in 0..8 { s.step(0.01); } let before = s; s.to = [0.0; 3]; s.step(0.0001); assert!((s.x[0] - before.x[0]).abs() < 0.01);
        s.to = [1.0; 3]; let mut n = 0; while s.step(0.01) { n += 1; assert!(s.x[0] < 1.001 && n < 100); } assert_eq!(s.x, [1.0; 3]);
    }
}
