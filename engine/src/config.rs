use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AnimCfg {
    /// "hyprdows" (custom GPU slide), "native" (Windows' own animation) or "off"
    pub mode: String,
    /// transition, see presets/styles.json
    pub style: String,
    pub duration_ms: u32,
    /// preset from presets/curves.json, or "custom" for `bezier`. Empty (2.2 and older): worked out from `bezier`.
    pub curve: String,
    pub bezier: [f32; 4],
    /// extra duration per desktop passed (fraction of duration_ms)
    pub distance_scale: f32,
    /// show intermediate desktops flying past (false = one direct slide)
    pub pass_through: bool,
}
impl Default for AnimCfg {
    fn default() -> Self {
        Self { mode: "hyprdows".into(), style: "slide".into(), duration_ms: 320, curve: String::new(), bezier: [0.23, 1.0, 0.32, 1.0], distance_scale: 0.35, pass_through: true }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct SoundCfg {
    /// one of audio::PACKS, or "off"
    pub pack: String,
    pub volume: f32,
    /// semitones
    pub pitch: f32,
    pub ticks: bool,
    pub pan: bool,
}
impl Default for SoundCfg {
    fn default() -> Self { Self { pack: "detent".into(), volume: 0.45, pitch: 0.0, ticks: true, pan: true } }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct OverviewCfg {
    /// "orbit" (the current workspace large in the middle) or "grid"
    pub layout: String,
    /// "zoom", "cascade", "float" or "fade"
    pub animation: String,
    pub duration_ms: u32,
    /// preset from presets/curves.json
    pub curve: String,
    /// windows keep moving in the overview; false = one picture of each
    pub live: bool,
}
impl Default for OverviewCfg {
    fn default() -> Self { Self { layout: "orbit".into(), animation: "zoom".into(), duration_ms: 420, curve: "hyprland".into(), live: true } }
}

/// The ring of windows: with Win+Tab twice, and with Alt+Tab if wanted.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct CarouselCfg {
    /// preset from presets/carousels.json
    pub style: String,
    /// Alt+Tab opens it instead of Windows' own switcher
    pub alt_tab: bool,
    /// Alt+Tab shows the windows of every workspace; false = only of the current one
    pub all_workspaces: bool,
    /// 0.5-2
    pub speed: f32,
    /// how far it reaches into the distance, 0.3-1.6
    pub depth: f32,
    pub reflections: bool,
    /// every carousel has its own sound; false = the chosen sound pack
    pub own_sound: bool,
}
impl Default for CarouselCfg {
    fn default() -> Self { Self { style: "ring".into(), alt_tab: false, all_workspaces: true, speed: 1.0, depth: 1.0, reflections: true, own_sound: true } }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Shortcut {
    /// goto:N | move:N | last | pin | next | prev | scratch | scratch_set | overview
    pub action: String,
    /// e.g. "Win+Shift+3"
    pub keys: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub engine_enabled: bool,
    /// "windows" (as Windows does it) or "hyprland" (every app stays on the taskbar, which stands still; own overview)
    pub workspace_style: String,
    pub overview: OverviewCfg,
    pub carousel: CarouselCfg,
    pub desktops: u32,
    pub back_and_forth: bool,
    pub smart_focus: bool,
    pub follow_on_move: bool,
    pub create_on_demand: bool,
    pub skip_anim_fullscreen: bool,
    pub autostart: bool,
    /// the first-run setup check has been completed
    pub onboarded: bool,
    /// popup with the desktop number after each switch
    pub popup: bool,
    /// Win + mouse wheel goes to the previous / next desktop
    pub wheel: bool,
    /// program file name ("slack.exe") -> desktop number its new windows are sent to
    pub rules: HashMap<String, u32>,
    pub animation: AnimCfg,
    pub sound: SoundCfg,
    pub shortcuts: Vec<Shortcut>,
    /// desktop number (as string) -> command to run when switching to an empty desktop
    pub launch: HashMap<String, String>,
}

pub fn default_shortcuts(n: u32) -> Vec<Shortcut> {
    let mut v = vec![];
    for i in 1..=n.min(9) {
        v.push(Shortcut { action: format!("goto:{i}"), keys: format!("Win+{i}") });
        v.push(Shortcut { action: format!("move:{i}"), keys: format!("Win+Shift+{i}") });
    }
    v.push(Shortcut { action: "last".into(), keys: "Win+Grave".into() });
    v.push(Shortcut { action: "pin".into(), keys: "Win+Shift+P".into() });
    v.push(Shortcut { action: "prev".into(), keys: "Win+Shift+Left".into() });
    v.push(Shortcut { action: "next".into(), keys: "Win+Shift+Right".into() });
    v.push(Shortcut { action: "scratch".into(), keys: "Win+Shift+Grave".into() });
    v.push(Shortcut { action: "scratch_set".into(), keys: "Win+Shift+X".into() });
    v.push(Shortcut { action: "overview".into(), keys: "Win+Tab".into() }); // only bound in Hyprland style
    v
}

/// Add the default binding for every action that has none (more desktops, or a new version with new actions).
/// A shortcut the user disabled stays: it is listed with empty keys.
pub fn fill_shortcuts(v: &mut Vec<Shortcut>, n: u32) {
    for d in default_shortcuts(n) {
        if !v.iter().any(|s| s.action == d.action) { v.push(d); }
    }
}

/// 0-based desktop for a program's new windows, if there is a rule for it.
pub fn rule_for(rules: &HashMap<String, u32>, exe: &str) -> Option<usize> {
    rules.iter().find(|(k, _)| k.eq_ignore_ascii_case(exe)).filter(|(_, n)| (1..=9).contains(*n)).map(|(_, n)| *n as usize - 1)
}

impl Default for Config {
    fn default() -> Self {
        Self {
            engine_enabled: true, workspace_style: "windows".into(), overview: OverviewCfg::default(), carousel: CarouselCfg::default(), desktops: 9, back_and_forth: true, smart_focus: true, follow_on_move: true,
            create_on_demand: true, skip_anim_fullscreen: true, autostart: true, onboarded: false, popup: false, wheel: true, rules: HashMap::new(),
            animation: AnimCfg::default(), sound: SoundCfg::default(),
            shortcuts: default_shortcuts(9), launch: HashMap::new(),
        }
    }
}

/// Dev/test instances (own config folder) get their own mutex and pipes, so they run beside the installed engine.
pub fn suffix() -> &'static str { if std::env::var_os("HYPRDOWS_CONFIG_DIR").is_some() { "-dev" } else { "" } }

pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("HYPRDOWS_CONFIG_DIR") { return PathBuf::from(d); } // portable mode / dev
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(base).join("Hyprdows")
}
/// Timestamped, size-capped log at %APPDATA%\\Hyprdows\\engine.log (the engine has no console, so this is the only diagnostics channel).
pub fn log(msg: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(dir());
    let p = dir().join("engine.log");
    if std::fs::metadata(&p).map_or(false, |m| m.len() > 1_000_000) { let _ = std::fs::rename(&p, dir().join("engine.log.old")); }
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{:02}:{:02}:{:02}.{:03} {msg}", t.wHour, t.wMinute, t.wSecond, t.wMilliseconds);
    }
}
pub fn path() -> PathBuf { dir().join("config.json") }

impl Config {
    pub fn hyprland(&self) -> bool { self.workspace_style == "hyprland" }
    /// Something that draws windows is in use: the overview or Alt+Tab.
    pub fn draws_windows(&self) -> bool { self.hyprland() || self.carousel.alt_tab }
    /// The shortcuts that are in use with the current settings.
    pub fn active_shortcuts(&self) -> impl Iterator<Item = &Shortcut> {
        self.shortcuts.iter().filter(|s| match s.action.split_once(':') { Some((_, n)) => n.parse::<u32>().is_ok_and(|n| n <= self.desktops), None => s.action != "overview" || self.hyprland() })
    }
    pub fn load() -> Config {
        let mut c = match std::fs::read_to_string(path()) {
            Ok(s) => serde_json::from_str(s.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
                // keep the user's file: defaults would otherwise overwrite it on the next save
                let bad = dir().join("config.json.bad");
                if std::fs::read_to_string(&bad).ok().as_deref() != Some(s.as_str()) {
                    let _ = std::fs::write(&bad, &s);
                    log(&format!("config.json is unreadable ({e}); using defaults, original copied to config.json.bad"));
                }
                Config::default()
            }),
            Err(_) => Config::default(),
        };
        c.desktops = c.desktops.clamp(1, 9);
        c.animation.duration_ms = c.animation.duration_ms.clamp(40, 3000);
        c.overview.duration_ms = c.overview.duration_ms.clamp(40, 3000);
        c.carousel.speed = c.carousel.speed.clamp(0.5, 2.0); c.carousel.depth = c.carousel.depth.clamp(0.3, 1.6);
        if c.animation.curve.is_empty() { c.animation.curve = crate::curves::preset_of(c.animation.bezier).into(); }
        c.sound.volume = c.sound.volume.clamp(0.0, 1.0);
        fill_shortcuts(&mut c.shortcuts, c.desktops);
        c
    }
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(dir());
        let _ = std::fs::write(path(), serde_json::to_string_pretty(self).unwrap());
    }
}

// ---- hotkey parsing ----
pub const MOD_WIN: u8 = 1;
pub const MOD_SHIFT: u8 = 2;
pub const MOD_CTRL: u8 = 4;
pub const MOD_ALT: u8 = 8;

/// "Win+Shift+3" -> (mods, vk)
pub fn parse_keys(s: &str) -> Option<(u8, u32)> {
    let mut mods = 0u8; let mut vk = None;
    for p in s.split('+').map(|p| p.trim()) {
        match p.to_ascii_lowercase().as_str() {
            "win" | "super" => mods |= MOD_WIN,
            "shift" => mods |= MOD_SHIFT,
            "ctrl" | "control" => mods |= MOD_CTRL,
            "alt" => mods |= MOD_ALT,
            k => vk = Some(match k {
                "grave" | "`" | "tilde" => 0xC0,
                "left" => 0x25, "up" => 0x26, "right" => 0x27, "down" => 0x28,
                "tab" => 0x09, "space" => 0x20, "enter" => 0x0D, "escape" | "esc" => 0x1B,
                "minus" | "-" => 0xBD, "equals" | "=" => 0xBB, "comma" | "," => 0xBC, "period" | "." => 0xBE,
                "slash" | "/" => 0xBF, "semicolon" | ";" => 0xBA, "quote" | "'" => 0xDE,
                "lbracket" | "[" => 0xDB, "rbracket" | "]" => 0xDD, "backslash" | "\\" => 0xDC,
                _ if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => k.to_ascii_uppercase().as_bytes()[0] as u32,
                _ if k.starts_with('f') && k[1..].parse::<u32>().map_or(false, |n| (1..=24).contains(&n)) => 0x6F + k[1..].parse::<u32>().unwrap(),
                _ => return None,
            }),
        }
    }
    vk.map(|v| (mods, v))
}

pub fn easing(b: [f32; 4], t: f32) -> f32 {
    // solve cubic-bezier x(s)=t for s by Newton + bisection fallback, return y(s)
    if t <= 0.0 { return 0.0; } if t >= 1.0 { return 1.0; }
    let (x1, y1, x2, y2) = (b[0], b[1], b[2], b[3]);
    let cx = 3.0 * x1; let bx = 3.0 * (x2 - x1) - cx; let ax = 1.0 - cx - bx;
    let cy = 3.0 * y1; let by = 3.0 * (y2 - y1) - cy; let ay = 1.0 - cy - by;
    let x = |s: f32| ((ax * s + bx) * s + cx) * s;
    let dx = |s: f32| (3.0 * ax * s + 2.0 * bx) * s + cx;
    let mut s = t;
    for _ in 0..8 { let e = x(s) - t; if e.abs() < 1e-5 { return ((ay * s + by) * s + cy) * s; } let d = dx(s); if d.abs() < 1e-6 { break; } s -= e / d; }
    let (mut lo, mut hi) = (0.0f32, 1.0f32); s = t;
    for _ in 0..32 { let e = x(s); if (e - t).abs() < 1e-5 { break; } if e < t { lo = s } else { hi = s } s = (lo + hi) * 0.5; }
    ((ay * s + by) * s + cy) * s
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parse() {
        assert_eq!(parse_keys("Win+Shift+3"), Some((MOD_WIN | MOD_SHIFT, b'3' as u32)));
        assert_eq!(parse_keys("Win+Grave"), Some((MOD_WIN, 0xC0)));
        assert_eq!(parse_keys("Ctrl+Alt+F5"), Some((MOD_CTRL | MOD_ALT, 0x74)));
        assert_eq!(parse_keys("Win+"), None);
    }
    #[test] fn bezier() {
        let b = [0.23, 1.0, 0.32, 1.0];
        assert!(easing(b, 0.0) == 0.0 && easing(b, 1.0) == 1.0);
        let mid = easing(b, 0.3); assert!(mid > 0.6 && mid < 1.0, "fast start, got {mid}");
        let mut last = 0.0; for i in 0..=100 { let v = easing(b, i as f32 / 100.0); assert!(v >= last - 1e-4); last = v; }
        assert!((easing([0.0, 0.0, 1.0, 1.0], 0.5) - 0.5).abs() < 1e-3);
    }
    #[test] fn shortcuts_are_filled_but_never_overwritten() {
        let mut v = vec![Shortcut { action: "goto:1".into(), keys: "".into() }, Shortcut { action: "goto:2".into(), keys: "Win+F2".into() }];
        fill_shortcuts(&mut v, 3);
        assert_eq!(v.iter().filter(|s| s.action == "goto:1").count(), 1);
        assert_eq!(v[0].keys, ""); assert_eq!(v[1].keys, "Win+F2");
        assert!(v.iter().any(|s| s.action == "move:3" && s.keys == "Win+Shift+3"));
        assert_eq!(parse_keys(""), None);
    }
    #[test] fn win_tab_stays_with_windows_until_hyprland_style_is_chosen() {
        let mut c: Config = serde_json::from_str("{\"desktops\":4}").unwrap(); assert!(!c.hyprland()); // an update from 2.3
        assert!(c.shortcuts.iter().any(|s| s.action == "overview")); assert!(!c.active_shortcuts().any(|s| s.action == "overview" || s.action == "goto:5"));
        c.workspace_style = "hyprland".into(); assert!(c.active_shortcuts().any(|s| s.action == "overview"));
    }
    #[test] fn rules_match_the_exe_name() {
        let r = HashMap::from([("Slack.exe".to_string(), 4), ("bad.exe".to_string(), 12)]);
        assert_eq!(rule_for(&r, "slack.EXE"), Some(3));
        assert_eq!(rule_for(&r, "code.exe"), None);
        assert_eq!(rule_for(&r, "bad.exe"), None);
    }
    #[test] fn config_roundtrip() {
        let c = Config::default(); let s = serde_json::to_string(&c).unwrap(); let d: Config = serde_json::from_str(&s).unwrap(); assert_eq!(c, d);
        let partial: Config = serde_json::from_str("{\"desktops\":4}").unwrap(); assert_eq!(partial.desktops, 4); assert!(partial.back_and_forth);
    }
}
