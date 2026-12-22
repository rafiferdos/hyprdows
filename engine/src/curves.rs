//! Curve and transition presets, shared with the app (engine/presets/*.json), and the motion they produce.
use crate::config::{easing, AnimCfg};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Deserialize)]
pub struct Curve { pub id: String, #[serde(default)] pub bezier: Option<[f32; 4]>, #[serde(default)] pub points: Vec<f32>, #[cfg_attr(not(test), allow(dead_code))] pub ms: u32 }
#[derive(Deserialize)]
pub struct Style { pub id: String, pub pass: bool, pub curve: String, pub ms: u32, /** an overshoot can be seen: the desktops themselves move */ pub past: bool }

pub fn curves() -> &'static [Curve] { static C: OnceLock<Vec<Curve>> = OnceLock::new(); C.get_or_init(|| serde_json::from_str(include_str!("../presets/curves.json")).unwrap()) }
pub fn styles() -> &'static [Style] { static C: OnceLock<Vec<Style>> = OnceLock::new(); C.get_or_init(|| serde_json::from_str(include_str!("../presets/styles.json")).unwrap()) }
/// An unknown name (a config from a newer version, a typo) falls back to the slide.
pub fn style(id: &str) -> &'static Style { styles().iter().find(|s| s.id == id).unwrap_or(&styles()[0]) }

impl Curve {
    fn at(&self, t: f32) -> f32 {
        if let Some(b) = self.bezier { return easing(b, t); }
        let x = t.clamp(0.0, 1.0) * (self.points.len() - 1) as f32; let i = (x as usize).min(self.points.len() - 2);
        self.points[i] + (self.points[i + 1] - self.points[i]) * (x - i as f32)
    }
}

/// Name of the preset a config without a `curve` key was using (2.2 and older only stored the bezier).
pub fn preset_of(b: [f32; 4]) -> &'static str {
    match b { [0.23, 1.0, 0.32, 1.0] => "hyprland", [0.2, 0.9, 0.1, 1.0] => "snappy", [0.4, 0.0, 0.2, 1.0] => "smooth", [0.05, 0.9, 0.1, 1.1] => "overshoot", [0.0, 0.0, 1.0, 1.0] => "linear", _ => "custom" }
}

/// The curve of `cfg` at time `t` (0..1).
pub fn ease(cfg: &AnimCfg, t: f32) -> f32 {
    match curves().iter().find(|c| c.id == cfg.curve) { Some(c) => c.at(t), None => easing(cfg.bezier, t) }
}

/// Position over `k` desktops at time `t`. Leaning back, overshooting and bouncing are measured in one screen however far
/// the jump is: scaled with the distance, a 12 % overshoot on 1 -> 9 would fly a whole desktop too far.
pub struct Motion { k: f32, arrive: f32 }
impl Motion {
    pub fn new(cfg: &AnimCfg, k: f32) -> Motion {
        let arrive = (1..=1000).map(|i| i as f32 / 1000.0).find(|&t| ease(cfg, t) >= 0.999).unwrap_or(1.0);
        Motion { k, arrive }
    }
    pub fn pos(&self, cfg: &AnimCfg, t: f32) -> f32 {
        if t >= 1.0 { return self.k; }
        let e = ease(cfg, t);
        if e < 0.0 { e } else if t >= self.arrive { self.k + (e - 1.0) } else { e.min(1.0) * self.k }
    }
    /// when the destination is reached for the first time (0..1)
    pub fn arrive(&self) -> f32 { self.arrive }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cfg(id: &str) -> AnimCfg { AnimCfg { curve: id.into(), ..Default::default() } }

    #[test] fn presets_do_not_feel_alike() {
        // at their own durations, any two presets are more than 10 % of a screen apart for at least 90 ms
        let at = |c: &Curve, ms: f32| c.at((ms / c.ms as f32).min(1.0));
        for (i, a) in curves().iter().enumerate() { for b in &curves()[..i] {
            let apart = (0..1000).step_by(5).filter(|&ms| (at(a, ms as f32) - at(b, ms as f32)).abs() > 0.10).count() * 5;
            assert!(apart >= 90, "{} and {} are only {apart} ms apart", a.id, b.id);
        } }
    }
    #[test] fn every_curve_starts_at_0_and_ends_at_1() {
        for c in curves() { assert_eq!(c.at(0.0), 0.0, "{}", c.id); assert_eq!(c.at(1.0), 1.0, "{}", c.id); assert!(c.bezier.is_some() || c.points.len() > 2); }
    }
    #[test] fn long_jumps_do_not_overshoot_by_a_desktop() {
        for c in curves() { for k in [1.0, 2.0, 8.0] {
            let (a, m) = (cfg(&c.id), Motion::new(&cfg(&c.id), k));
            let mut last = 0.0;
            for i in 0..=2000 { let v = m.pos(&a, i as f32 / 2000.0); assert!(v > -0.2 && v < k + 0.3, "{} k={k} at {i}: {v}", c.id); assert!((v - last as f32).abs() < 0.08 * k, "{} jumps at {i}: {last} -> {v}", c.id); last = v; }
            assert_eq!(last, k);
        } }
    }
    #[test] fn styles_name_real_curves() {
        for s in styles() { assert!(curves().iter().any(|c| c.id == s.curve), "{}", s.id); }
        assert_eq!(style("nonsense").id, "slide");
    }
    #[test] fn old_configs_keep_their_preset() { assert_eq!(preset_of([0.05, 0.9, 0.1, 1.1]), "overshoot"); assert_eq!(preset_of([0.3, 0.3, 0.3, 0.3]), "custom"); }
}
