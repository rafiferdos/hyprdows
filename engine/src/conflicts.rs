//! First-run setup check: which of our shortcuts already mean something on this PC?
//! Sources: a table of Windows' own Win-key shortcuts, known shortcuts of running apps, and a RegisterHotKey probe.
//! Windows offers no way to list other programs' keyboard hooks, so this can't be complete.
use crate::config::{parse_keys, Shortcut, MOD_ALT, MOD_CTRL, MOD_SHIFT, MOD_WIN};
use serde::Serialize;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CMONITORS};

#[derive(Serialize, Debug, Clone)]
pub struct Item { pub action: String, pub keys: String, /// a free combo to offer instead, empty if none
    pub alt: String }

#[derive(Serialize, Debug, Clone)]
pub struct Conflict { pub title: String, pub owner: String, pub detail: String, pub items: Vec<Item> }

/// Windows' own meaning of a Win combo (only the ones someone might bind).
fn windows_use(mods: u8, vk: u32, monitors: i32) -> Option<&'static str> {
    let digit = (0x31..=0x39).contains(&vk);
    if mods == MOD_WIN {
        if digit { return Some("Opens the matching pinned taskbar app"); }
        return match vk {
            0x41 => Some("Quick settings"), 0x44 => Some("Show desktop"), 0x45 => Some("File Explorer"), 0x47 => Some("Game Bar"), 0x48 => Some("Voice typing"),
            0x49 => Some("Settings"), 0x4C => Some("Lock the PC (cannot be overridden)"), 0x4D => Some("Minimize all"), 0x4E => Some("Notifications"), 0x50 => Some("Project to a screen"),
            0x52 => Some("Run"), 0x53 => Some("Search"), 0x56 => Some("Clipboard history"), 0x57 => Some("Widgets"), 0x58 => Some("Power user menu"), 0x5A => Some("Snap layouts"),
            0x09 => Some("Task view"), 0x20 => Some("Switch input language"), 0xBE => Some("Emoji panel"), 0x25..=0x28 => Some("Snap the window"), _ => None,
        };
    }
    if mods == MOD_WIN | MOD_SHIFT {
        if digit { return Some("Opens a new window of the matching taskbar app"); }
        return match vk {
            0x53 => Some("Screenshot (Snipping Tool)"), 0x4D => Some("Restore minimized windows"), 0x26 | 0x28 => Some("Stretch or restore the window"),
            0x25 | 0x27 if monitors > 1 => Some("Moves the window to the other monitor"), _ => None,
        };
    }
    None
}

/// Shortcuts that a running program is known to use.
fn app_use(process: &str, mods: u8, vk: u32) -> Option<(&'static str, &'static str)> {
    match process.to_ascii_lowercase().as_str() {
        "windowsterminal.exe" if mods == MOD_WIN && vk == 0xC0 => Some(("Windows Terminal", "Opens the drop-down (quake mode) terminal")),
        "powertoys.exe" if mods == MOD_WIN | MOD_SHIFT && (0x25..=0x28).contains(&vk) => Some(("PowerToys", "FancyZones moves windows between zones")),
        "powertoys.exe" if mods == MOD_WIN | MOD_SHIFT && vk == 0x43 => Some(("PowerToys", "Color picker")),
        "powertoys.exe" if mods == MOD_WIN | MOD_SHIFT && vk == 0x54 => Some(("PowerToys", "Text extractor")),
        "wispr flow.exe" if mods & MOD_WIN != 0 && mods & (MOD_CTRL | MOD_ALT) != 0 => Some(("Wispr Flow", "Uses Ctrl+Win and Alt+Win for dictation")),
        _ => None,
    }
}

/// Programs whose shortcuts we can't know, but which very likely overlap.
fn general_warning(process: &str) -> Option<(&'static str, &'static str)> {
    let p = process.to_ascii_lowercase();
    if p.starts_with("autohotkey") { return Some(("AutoHotkey", "A script is running. If it binds Win+number too, both will react: close or edit it.")); }
    if p == "komorebi.exe" || p == "glazewm.exe" { return Some(("Tiling window manager", "It manages workspaces too. Use one of the two for Win+number.")); }
    None
}

const ALTERNATIVES: [&str; 8] = ["Win+Shift+Z", "Win+Shift+Y", "Win+Shift+J", "Win+Shift+K", "Win+Shift+O", "Win+Y", "Win+J", "Win+Backslash"];

fn title_for(items: &[Item]) -> String {
    match items { [one] => one.keys.clone(), [first, .., last] => format!("{} … {} ({} shortcuts)", first.keys, last.keys, items.len()), [] => String::new() }
}

/// Pure check, so it can be unit-tested. `taken(mods, vk)` = somebody already registered this as a global hotkey.
pub fn check(shortcuts: &[Shortcut], processes: &[String], monitors: i32, taken: &dyn Fn(u8, u32) -> bool) -> Vec<Conflict> {
    let mut used: Vec<(u8, u32)> = shortcuts.iter().filter_map(|s| parse_keys(&s.keys)).collect();
    let mut out: Vec<(String, Conflict)> = vec![]; // grouped by (owner, kind of action)
    for s in shortcuts {
        let Some((mods, vk)) = parse_keys(&s.keys) else { continue }; // disabled
        // Windows registers these even with a single monitor, where they do nothing: not a conflict worth asking about
        let idle_arrows = monitors <= 1 && mods == MOD_WIN | MOD_SHIFT && matches!(vk, 0x25 | 0x27);
        let found = processes.iter().find_map(|p| app_use(p, mods, vk)).map(|(o, d)| (o.to_string(), d.to_string()))
            .or_else(|| windows_use(mods, vk, monitors).map(|d| ("Windows".to_string(), d.to_string())))
            .or_else(|| (!idle_arrows && taken(mods, vk)).then(|| ("Windows or another program".to_string(), "Already registered as a global shortcut".to_string())));
        let Some((owner, detail)) = found else { continue };
        let kind = s.action.split(':').next().unwrap_or("");
        let alt = if (0x31..=0x39).contains(&vk) && kind != "" {
            // a whole row of digits needs a whole alternative row
            format!("{}{}", if mods & MOD_SHIFT != 0 { "Ctrl+Alt+Shift+" } else { "Ctrl+Alt+" }, vk - 0x30)
        } else {
            let pick = ALTERNATIVES.iter().find(|a| parse_keys(a).is_some_and(|(m, v)| !used.contains(&(m, v)) && windows_use(m, v, monitors).is_none() && !processes.iter().any(|p| app_use(p, m, v).is_some()) && !taken(m, v)));
            if let Some((m, v)) = pick.and_then(|a| parse_keys(a)) { used.push((m, v)); }
            pick.map_or(String::new(), |a| a.to_string())
        };
        let item = Item { action: s.action.clone(), keys: s.keys.clone(), alt };
        let group = format!("{owner}|{kind}|{detail}");
        match out.iter_mut().find(|(g, _)| *g == group) {
            Some((_, c)) => c.items.push(item),
            None => out.push((group, Conflict { title: String::new(), owner, detail, items: vec![item] })),
        }
    }
    let mut result: Vec<Conflict> = out.into_iter().map(|(_, mut c)| { c.title = title_for(&c.items); c }).collect();
    let mut seen = vec![];
    for (owner, detail) in processes.iter().filter_map(|p| general_warning(p)) {
        if !seen.contains(&owner) { seen.push(owner); result.push(Conflict { title: owner.to_string(), owner: owner.to_string(), detail: detail.to_string(), items: vec![] }); }
    }
    result
}

fn running_processes() -> Vec<String> {
    let mut v = vec![];
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            v.push(String::from_utf16_lossy(&e.szExeFile[..n]));
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    v
}

/// True if RegisterHotKey refuses the combo (registered and released again at once).
fn probe(mods: u8, vk: u32) -> bool {
    let mut m = MOD_NOREPEAT;
    if mods & MOD_WIN != 0 { m |= windows::Win32::UI::Input::KeyboardAndMouse::MOD_WIN; }
    if mods & MOD_SHIFT != 0 { m |= windows::Win32::UI::Input::KeyboardAndMouse::MOD_SHIFT; }
    if mods & MOD_CTRL != 0 { m |= MOD_CONTROL; }
    if mods & MOD_ALT != 0 { m |= windows::Win32::UI::Input::KeyboardAndMouse::MOD_ALT; }
    unsafe {
        match RegisterHotKey(None, 0x4859, m, vk) {
            Ok(()) => { let _ = UnregisterHotKey(None, 0x4859); false }
            Err(_) => true,
        }
    }
}

pub fn scan(shortcuts: &[Shortcut], desktops: u32) -> Vec<Conflict> {
    // bindings above the desktop count are inactive: nothing to ask about
    let active: Vec<Shortcut> = shortcuts.iter().filter(|s| s.action.split(':').nth(1).and_then(|n| n.parse::<u32>().ok()).map_or(true, |n| n <= desktops)).cloned().collect();
    check(&active, &running_processes(), unsafe { GetSystemMetrics(SM_CMONITORS) }, &probe)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_shortcuts;
    fn free(_: u8, _: u32) -> bool { false }

    #[test] fn taskbar_digits_are_grouped_with_alternatives() {
        let c = check(&default_shortcuts(9), &[], 1, &free);
        let goto = c.iter().find(|c| c.items.iter().any(|i| i.action == "goto:1")).unwrap();
        assert_eq!((goto.owner.as_str(), goto.items.len()), ("Windows", 9));
        assert_eq!(goto.items[4].alt, "Ctrl+Alt+5");
        assert!(!c.iter().any(|c| c.items.iter().any(|i| i.action == "next")), "one monitor: Win+Shift+arrows are free");
        assert!(check(&default_shortcuts(9), &[], 2, &free).iter().any(|c| c.items.iter().any(|i| i.action == "next")));
    }
    #[test] fn terminal_quake_key_gets_a_free_alternative() {
        let c = check(&default_shortcuts(1), &["WindowsTerminal.exe".into()], 1, &free);
        let wt = c.iter().find(|c| c.owner == "Windows Terminal").unwrap();
        assert_eq!(wt.items[0].action, "last");
        assert_eq!(wt.items[0].alt, "Win+Shift+Z");
    }
    #[test] fn disabled_shortcuts_and_unrelated_apps_are_ignored() {
        let s = vec![Shortcut { action: "goto:1".into(), keys: "".into() }];
        assert!(check(&s, &["notepad.exe".into()], 1, &free).is_empty());
        assert_eq!(check(&s, &["AutoHotkey64.exe".into()], 1, &free)[0].owner, "AutoHotkey");
    }
    #[test] fn unknown_owner_is_reported_from_the_probe() {
        let s = vec![Shortcut { action: "pin".into(), keys: "Win+Shift+P".into() }];
        assert_eq!(check(&s, &[], 1, &|_, v| v == 0x50)[0].owner, "Windows or another program");
        let arrows = vec![Shortcut { action: "prev".into(), keys: "Win+Shift+Left".into() }];
        assert!(check(&arrows, &[], 1, &|_, _| true).is_empty());
    }
}
