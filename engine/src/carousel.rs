//! The carousels: where the windows of the ring stand, for each preset (presets/carousels.json, shared with the app).
//! Pure geometry. A window is `d` places away from the one in front; `turn` moves continuously from window to window.
use serde::Deserialize;
use std::f32::consts::PI;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Preset { pub id: String, /** sound pack, empty = the user's own */ pub sound: String, pub pitch: f32 }
pub fn presets() -> &'static [Preset] { static C: OnceLock<Vec<Preset>> = OnceLock::new(); C.get_or_init(|| serde_json::from_str(include_str!("../presets/carousels.json")).unwrap()) }
/// Its number is also what overview.hlsl knows its scenery by. An unknown name is the ring.
pub fn index(id: &str) -> usize { presets().iter().position(|p| p.id == id).unwrap_or(0) }

fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn step(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// 0..1, the same for the same window every time
fn chance(k: usize) -> f32 { ((k as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.0) }

/// One number that moves to its target and can be sent elsewhere at any time without a jump. `z` = 1: no overshoot.
#[derive(Clone, Copy, Default)]
pub struct Glide { pub x: f32, pub v: f32, pub to: f32 }
impl Glide {
    pub fn at(x: f32) -> Glide { Glide { x, v: 0.0, to: x } }
    pub fn step(&mut self, dt: f32, w: f32) -> bool { self.spring(dt, w, 1.0) }
    pub fn spring(&mut self, dt: f32, w: f32, z: f32) -> bool {
        let d = self.x - self.to; let k = (-z * w * dt).exp();
        if z >= 1.0 { let c = self.v + w * d; self.x = self.to + (d + c * dt) * k; self.v = (self.v - w * c * dt) * k; }
        else {
            let wd = w * (1.0 - z * z).sqrt(); let (s, c) = (wd * dt).sin_cos(); let b = (self.v + z * w * d) / wd;
            self.x = self.to + k * (d * c + b * s); self.v = k * (self.v * c - (z * w * b + wd * d) * s);
        }
        if (self.x - self.to).abs() < 0.0005 && self.v.abs() < 0.005 { (self.x, self.v) = (self.to, 0.0); return false; } true
    }
}

/// A window in space. The screen is the plane z = 0, where one unit is one pixel; further away is larger z.
/// yaw > 0: the right edge is further away; pitch > 0: the bottom edge; roll > 0: turned clockwise.
#[derive(Clone, Copy, Debug)]
pub struct Pose { pub x: f32, pub y: f32, pub z: f32, pub yaw: f32, pub pitch: f32, pub roll: f32, pub w: f32, pub h: f32 }
impl Pose {
    pub fn flat(r: [f32; 4]) -> Pose { Pose { x: r[0] + r[2] / 2.0, y: r[1] + r[3] / 2.0, z: 0.0, yaw: 0.0, pitch: 0.0, roll: 0.0, w: r[2], h: r[3] } }
    pub fn mix(a: Pose, b: Pose, t: f32) -> Pose { Pose { x: mix(a.x, b.x, t), y: mix(a.y, b.y, t), z: mix(a.z, b.z, t), yaw: mix(a.yaw, b.yaw, t), pitch: mix(a.pitch, b.pitch, t), roll: mix(a.roll, b.roll, t), w: mix(a.w, b.w, t), h: mix(a.h, b.h, t) } }
}

/// How quickly and how springy it turns.
pub fn motion(style: usize) -> (f32, f32) {
    match style { 1 => (14.0, 0.85), 2 => (10.0, 1.0), 3 => (13.0, 0.62), 4 => (10.0, 1.0), 5 => (10.0, 0.9), 6 => (8.5, 1.0), 7 => (9.0, 0.95), 8 => (7.5, 1.0), 9 => (10.5, 0.6), 10 => (12.0, 1.0), 11 => (9.5, 1.0), 12 => (10.5, 0.8), _ => (11.0, 1.0) }
}
/// Windows have a mirror image on the floor.
pub fn mirrors(style: usize) -> bool { matches!(style, 0 | 1 | 10 | 11 | 12) }
/// Night scenery, whatever the theme is.
pub fn dark(style: usize) -> bool { matches!(style, 2 | 3 | 5 | 6 | 7 | 8 | 11) }
/// From the last window on to the first. Three or fewer on the ring go back the way they came instead.
pub fn closed(style: usize, n: usize) -> bool { n > 3 || style != 0 }
/// Where the black hole is, from the middle of the screen. The same numbers are in overview.hlsl.
const HOLE: (f32, f32) = (-0.31, -0.20);
/// Radius of the planet and how far away its middle is, as fractions of the screen width.
pub const PLANET: (f32, f32) = (0.235, 0.40);

/// Angle on a circle of a window `d` places away from the front one, of `n`. Few windows sit side by side; from four on the
/// circle is closed and the last one is next to the first. With many, the front ones keep their distance and the back is crowded.
pub fn angle(d: f32, n: usize) -> f32 {
    if n <= 3 { return (d * 0.95).clamp(-2.2, 2.2); }
    let n = n as f32; let d = d - (d / n).round() * n; let t = (2.0 * d / n).abs().min(1.0);
    let p = (0.75f32.ln() / (1.0 - 2.0 / n).ln()).max(1.0); // the neighbours are at least 45 degrees away
    d.signum() * PI * (1.0 - (1.0 - t).powf(p))
}

/// Everything the place of a window depends on besides its number.
pub struct View { pub w: f32, pub h: f32, /** 0 = all of it in view, 1 = close to the front window */ pub near: f32, /** the view leans to the pointer, -1..1 */ pub lean: [f32; 2], pub depth: f32, pub speed: f32 }
pub struct Spot { pub p: Pose, pub alpha: f32, /** 1 = this is the window in front */ pub front: f32 }

/// Where window `k` of `n` is while the carousel is at `turn`.
pub fn spot(style: usize, k: usize, n: usize, turn: f32, aspect: f32, v: &View) -> Spot {
    let (w, h, near, dep) = (v.w, v.h, v.near, v.depth); let nf = n as f32; let mut d = k as f32 - turn;
    let hh = (w * mix(0.46, 0.80, near) / aspect).min(h * mix(0.50, 0.80, near)); let sp = mix(0.93, 1.18, near);
    // the place where a window leaves at one end and comes back at the other: behind the viewer for the queues, else opposite
    let lo = match style { 2 | 7 | 11 | 12 => -0.6, 4 => -0.5, _ => if n % 2 == 0 { 0.5 - nf / 2.0 } else { -nf / 2.0 } };
    let mut alpha = 1.0;
    if style != 0 { d = lo + (d - lo).rem_euclid(nf); if style != 4 { alpha = step(0.0, if lo == -0.6 { 0.25 } else { 0.4 }, (d - lo).min(lo + nf - d)); } }
    let q = d.abs(); let f = (1.0 - q).clamp(0.0, 1.0); let c = d.clamp(-1.0, 1.0); let ahead = d.max(0.0); let gone = (-d).max(0.0);
    let (mut x, mut y, mut yaw, mut pitch, mut roll, mut s) = (0.0, 0.0, 0.0, 0.0, 0.0, 1.0f32); let mut z: f32; // x, z in widths, y in heights
    match style {
        1 => { x = (c * 0.34 + (d - c) * 0.10) * sp; z = q.min(1.0) * 0.20 + (q - 1.0).max(0.0) * 0.05; yaw = -c * 1.08; s = 0.95; }
        2 => { x = 0.13 * ahead + 0.05 * (ahead * 0.8).sin() - 0.35 * gone; y = -0.13 * ahead; z = 0.46 * ahead - 0.85 * gone; yaw = -0.12 * ahead.min(1.0); s = 0.95; }
        3 => {
            let r = d * 0.17f32.min(1.5 / nf); let r1 = 1.25; roll = r; x = r.sin() * r1 * h / w * 1.25; y = (1.0 - r.cos()) * r1 + 0.09 - 0.14 * step(0.0, 1.0, f);
            z = 0.012 * q - 0.05 * f; s = mix(0.62, 0.86, f);
        }
        4 => {
            let b = step(0.0, 0.5, if d < 0.0 { gone } else { d - (nf - 1.0) }); let side = if chance(k) > 0.5 { 1.0 } else { -1.0 };
            let pile = ahead.min(7.0); x = 0.012 * pile + side * 1.05 * b; y = -0.034 * pile + 0.03 - 0.10 * b; z = 0.06 * pile; roll = (chance(k + 9) - 0.5) * 0.09 * ahead.min(1.0) + side * 0.5 * b;
            alpha = 1.0 - step(5.0, 6.5, ahead); s = 0.94;
        }
        5 => { let a = d * 0.95; x = a.sin() * 0.36 * sp; y = d * 0.185; z = (1.0 - a.cos()) * 0.34; yaw = a.sin() * 0.85; s = mix(0.58, 0.90, f); alpha *= 1.0 - step(4.0, 5.0, q); }
        6 => {
            let lon = angle(d, n); let lat = 0.62 * (k as f32 * 2.4).sin() * step(0.0, 1.0, q); let r = PLANET.1;
            x = lat.cos() * lon.sin() * r * sp; y = -lat.sin() * r * w / h * 0.7; z = (1.0 - lat.cos() * lon.cos()) * r; yaw = lon.sin() * 0.75; pitch = -lat * 0.6; s = mix(0.42, 0.74, f);
        }
        7 => {
            // round and round into the hole, smaller and smaller: `r` and the way there are as seen on the screen
            z = 0.42 * ahead - 0.85 * gone; let r = 0.36 * step(0.0, 1.0, ahead) * (-0.34 * (ahead - 1.0).max(0.0)).exp(); let a = 0.95 - 1.25 * ahead; let m = step(0.7, 3.4, ahead); let far = 1.0 + z.max(0.0) * dep / 1.3;
            x = (HOLE.0 * m + a.cos() * r) * far; y = (HOLE.1 * m + a.sin() * r * 1.1) * far; roll = -(0.45 * ahead).min(1.1) + 0.9 * gone; yaw = 0.3 * x * (1.0 - f); s = 0.80 * mix(1.0, 0.42, step(1.0, 5.0, ahead));
        }
        8 => {
            // the windows have fixed places, the camera goes from one to the next
            let star = |j: usize| { let a = j as f32 * 2.39996; let r = 0.55 + 0.6 * chance(j); (a.cos() * r * 0.88, a.sin() * r * 1.12, chance(j + 5)) };
            let t = turn.rem_euclid(nf); let i = t.floor(); let u = t - i; let (a, b) = (star(i as usize % n), star((i as usize + 1) % n)); let me = star(k);
            x = me.0 - mix(a.0, b.0, u); y = me.1 - mix(a.1, b.1, u); let far = x.hypot(y);
            z = far * 0.95 + me.2 * 0.45 * (far * 2.0).min(1.0) + 0.30 * (PI * u).sin() * (n > 1) as u32 as f32; yaw = x * 0.35; pitch = y * 0.25; s = 0.88; alpha = 1.0;
        }
        9 => { let a = angle(d, n); y = a.sin() * 0.66 * sp; z = (1.0 - a.cos()) * 0.42; pitch = a.sin() * 0.95; s = mix(0.62, 0.92, f); }
        10 => { let a = d * 0.57 * sp; x = a.sin() * 0.80; z = (a.cos() - 1.0).max(-1.0) * 0.44; yaw = -a.clamp(-1.25, 1.25); s = 0.72; alpha *= 1.0 - step(1.9, 2.5, q); }
        11 => { let side = if k % 2 == 0 { -1.0 } else { 1.0 }; let m = step(0.0, 1.0, ahead); x = side * 0.42 * m; z = 0.36 * ahead - 0.85 * gone; yaw = -side * 1.2 * m; s = 0.88; }
        12 => { x = 0.12 * ahead; z = 0.21 * ahead; yaw = 0.42 * ahead.min(1.0); s = 0.86; let p = (gone / 0.55).min(1.0).powi(2) * 1.52; pitch = p; let hs = hh * s / 2.0; y = hs * (1.0 - p.cos()) / h; z -= hs * p.sin() / w; }
        _ => { let a = angle(d, n); z = (1.0 - a.cos()) * 0.55; x = a.sin() * mix(0.47, 0.62, near); y = -z * mix(0.27, 0.07, near) * w / h; yaw = a.sin() * 0.85 + (v.speed * 0.05).clamp(-0.4, 0.4); }
    }
    if style != 12 || d > 0.0 { z *= if z > 0.0 { dep } else { 1.0 }; }
    let hh = hh * s;
    Spot { p: Pose { x: w * (0.5 + x), y: h * (0.47 + y), z: z * w, yaw: yaw + v.lean[0] * 0.07, pitch: pitch + v.lean[1] * 0.05, roll, w: hh * aspect, h: hh }, alpha, front: (1.0 - q / 0.6).clamp(0.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    const V: View = View { w: 1920.0, h: 1080.0, near: 0.4, lean: [0.0; 2], depth: 1.0, speed: 0.0 };
    fn path(style: usize, k: usize, n: usize, t: f32) -> [f32; 6] { let s = spot(style, k, n, t, 1.7, &V); let p = s.p; [p.x / V.w, p.y / V.h, p.z / V.w, p.yaw, p.pitch, p.roll].map(|v| v * s.alpha) }

    #[test] fn there_are_thirteen_and_their_sounds_exist() {
        assert_eq!(presets().len(), 13); assert_eq!(index("domino"), 12); assert_eq!(index("nonsense"), 0);
        for p in presets() { assert!(p.sound.is_empty() || crate::audio::PACKS.contains(&p.sound.as_str()), "{}", p.id); assert_ne!(p.sound, "swoosh", "has neither tick nor landing"); }
        for (i, a) in presets().iter().enumerate() { for b in &presets()[..i] { assert!(a.sound != b.sound || (a.pitch - b.pitch).abs() >= 4.0, "{} sounds like {}", a.id, b.id); } }
    }
    #[test] fn no_two_look_or_move_alike() {
        for a in 0..13 { for b in 0..a {
            // the windows around the front one, at rest and during a turn
            let mut sum = 0.0; let mut m = 0.0; for t in [0.0, 0.25, 0.5, 0.75] { for k in [0, 1, 2, 6] { let (p, q) = (path(a, k, 7, t), path(b, k, 7, t)); sum += p.iter().zip(q).map(|(x, y)| (x - y).abs()).sum::<f32>(); m += 1.0; } }
            assert!(sum / m > 0.30, "{} and {} are only {:.2} apart", presets()[a].id, presets()[b].id, sum / m);
        } }
    }
    #[test] fn the_front_window_is_in_front_for_any_number_of_windows() {
        for style in 0..13 { for n in [1usize, 2, 3, 4, 5, 8, 16, 30, 60] { for t in 0..n.min(9) {
            let v: Vec<Spot> = (0..n).map(|k| spot(style, k, n, t as f32, 1.7, &V)).collect(); let me = &v[t]; let id = &presets()[style].id;
            assert!(me.alpha > 0.99 && me.front == 1.0 && (me.p.x - 960.0).abs() < 2.0 && (me.p.y - 507.0).abs() < 90.0 && me.p.z.abs() < 100.0 && me.p.yaw.abs() < 0.01 && me.p.pitch.abs() < 0.01, "{id} {t}/{n}: {:?} {}", me.p, me.alpha);
            // nothing that can be seen stands between it and the viewer
            for (k, o) in v.iter().enumerate().filter(|(k, o)| *k != t && o.alpha > 0.05) { assert!(o.p.z > me.p.z || (o.p.x - me.p.x).abs() > (me.p.w + o.p.w * o.p.yaw.cos()) * 0.5, "{id} {t}/{n}: {k} is in the way, {:?}", o.p); assert!(o.p.x.is_finite() && o.p.z.is_finite()); }
            if n > 1 && n < 6 { assert_eq!(v.iter().filter(|o| o.alpha > 0.5).count(), n, "{id} {t}/{n}: every window can be seen"); }
        } } }
    }
    #[test] fn nothing_jumps_where_it_can_be_seen() {
        for style in 0..13 { for n in [2usize, 3, 4, 7, 12] { if !closed(style, n) { continue; }
            for k in 0..n { let mut last = spot(style, k, n, 0.0, 1.7, &V); for i in 1..=n * 500 {
                let s = spot(style, k, n, i as f32 / 500.0, 1.7, &V); let (a, b) = (&last.p, &s.p); let move_ = (a.x - b.x).hypot(a.y - b.y).max((a.z - b.z).abs()).max((a.yaw - b.yaw).abs() * 500.0).max((a.roll - b.roll).abs() * 500.0);
                let off = |p: &Pose| (p.x - 960.0).abs() / (1.0 + p.z / 2500.0) > 960.0 + p.w * 0.35;
                assert!(move_ < 30.0 || last.alpha.max(s.alpha) < 0.06 || off(a) && off(b), "{} n={n} k={k} at {}: {a:?} {b:?} alpha {}", presets()[style].id, i as f32 / 500.0, s.alpha); last = s;
            } }
        } }
    }
    #[test] fn springs_overshoot_only_when_asked() {
        for z in [1.0, 0.6] { let mut g = Glide::at(0.0); g.to = 1.0; let (mut top, mut n) = (0f32, 0); while g.spring(0.01, 11.0, z) { top = top.max(g.x); n += 1; assert!(n < 300); } assert_eq!(g.x, 1.0); assert_eq!(top > 1.01, z < 1.0, "{z}: {top}"); }
        // cutting a step in two changes nothing: a late frame does not alter the motion
        let (mut a, mut b) = (Glide { x: 0.0, v: 3.0, to: 1.0 }, Glide { x: 0.0, v: 3.0, to: 1.0 }); a.spring(0.03, 11.0, 0.6); b.spring(0.01, 11.0, 0.6); b.spring(0.02, 11.0, 0.6); assert!((a.x - b.x).abs() < 1e-4 && (a.v - b.v).abs() < 1e-3);
    }
    #[test] fn the_ring_is_closed_and_keeps_its_order() {
        for n in [4usize, 5, 8, 20, 60] { let mut last = -4.0; for k in 0..=200 { let d = -(n as f32) / 2.0 + 0.001 + k as f32 / 200.0 * (n as f32 - 0.002); let a = angle(d, n); assert!(a >= last && a.abs() <= 3.1416, "{n} {d} {a} {last}"); last = a; }
            assert!(angle(1.0, n) > 0.7, "{n}: neighbours too close"); assert!((angle(n as f32 / 2.0 - 0.001, n) + angle(n as f32 / 2.0 + 0.001, n)).abs() < 0.02); }
    }
}
