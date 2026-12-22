<p align="center"><img src="docs/img/icon.png" alt="Hyprdows icon" width="96"></p>
<h1 align="center">Hyprdows</h1>
<p align="center"><b>Hyprland-style virtual desktops for Windows 11</b><br>Win+1–9 with a GPU slide-through animation, satisfying switch sounds, and a native WinUI 3 settings app.</p>

<p align="center">
  <a href="https://github.com/rafiferdos/hyprdows/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/rafiferdos/hyprdows?style=flat-square&color=5C7CFA"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11%2024H2%2B-0078D4?style=flat-square&logo=windows11&logoColor=white">
  <img alt="Rust engine" src="https://img.shields.io/badge/engine-Rust-DEA584?style=flat-square&logo=rust&logoColor=black">
  <img alt="WinUI 3 app" src="https://img.shields.io/badge/app-WinUI%203-8E3CD6?style=flat-square">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/rafiferdos/hyprdows?style=flat-square"></a>
</p>

<p align="center">
  <img src="docs/img/hero.gif" alt="Pressing Win+4 on Windows 11: desktops 2, 3 and 4 slide past in one smooth motion, then Win+2 slides back" width="760">
</p>

<p align="center"><sub>Real recording of the engine: <b>Win + 4</b> from desktop 2 slides through desktop 3 in one continuous motion, then <b>Win + 2</b> slides back.</sub></p>

---

## Why Hyprdows

Windows 11 has virtual desktops but no "go to desktop N" shortcut, and its switch animation steps through each desktop one by one. If you came from Hyprland, i3 or sway you expect **Win+3 to take you to workspace 3, directly, with a motion that feels good**. Hyprdows does that:

- **Win + 1 … 9** jumps straight to the desktop, creating it if needed.
- **Slide-through animation:** going 1 → 3 shows desktop 2 flying past in a single GPU-drawn slide along a bezier curve you can edit, instead of Windows' stepwise animation.
- **Sound:** a soft tick per desktop you pass and a landing thump, pitched and panned with the direction of travel. Four synthesized packs.
- **Everything configurable in a native app** that shows what a setting does: small animated pictures, shortcuts drawn as keys and a live animation preview.
- **A first-run setup check** that tells you which shortcuts already mean something on your PC and lets you decide.

## Features

| | |
|---|---|
| ⌨️ **Win+1…9** | Switch desktop. On the desktop you're already on it jumps back to the previous one (back-and-forth). **Win+\`** toggles the last desktop. |
| 🪟 **Win+Shift+1…9** | Move the active window to desktop N and follow it. **Win+Shift+P** pins it to all desktops. **Win+Shift+←/→** previous/next. |
| 🎞️ **GPU slide-through** | Hyprland-style continuous slide, horizontal or vertical, any bezier curve, duration and "extra time per desktop passed". Or Windows' native animation, or none. |
| 🔊 **Switch sounds** | Detent, Glass, Air and Pebble packs, with volume, pitch, tick and stereo-pan controls. Samples below. |
| 🧭 **Setup check** | On first run: finds shortcuts already used by Windows or running apps (Windows Terminal, PowerToys, AutoHotkey…). Keep yours, keep theirs, or take a free alternative. |
| 💬 **Desktop popup** | Optional, off by default: a large desktop number and name appear for a moment after each switch, in every animation mode. |
| 🖱️ **Win + mouse wheel** | Hold Win and scroll to go to the previous or next desktop. |
| 📌 **App rules** | "Slack always opens on desktop 4": new windows of a program are sent to its desktop. |
| 🗂️ **Scratchpad** | Mark any window (**Win+Shift+X**), then bring it to you or minimize it from any desktop (**Win+Shift+`**). |
| 🎯 **Smart focus** | After a switch a window on the new desktop gets focus, so you can type immediately. |
| 🚀 **Launch on empty** | Bind an app to a desktop; switching to it while empty starts it. |
| 🖼️ **Settings you can see** | Behavior, sound, app rule and scratchpad settings act themselves out in a small picture of your desktops. Point at a row to replay it. |
| 📐 **Any window size** | Up to three columns on a wide window, one column and a menu button on a narrow one. |
| 🔢 **Tray indicator** | Shows the current desktop number, in sync with Win+Tab and Ctrl+Win+Arrow too. |
| 🛡️ **Plays nicely** | Claims only the exact combos you bind, so Ctrl+Win / Alt+Win tools (for example Wispr Flow) keep working. Pause or turn off to hand Win+number back to Windows instantly. |
| 🩺 **Self-healing** | Re-installs its keyboard hook if Windows drops it, recovers after an Explorer restart, logs every decision to `engine.log`. |

## The app

<p align="center">
  <img src="docs/img/app-overview.png" alt="Hyprdows Overview page: current desktop, desktop buttons, quick settings" width="49%">
  <img src="docs/img/app-setup.png" alt="Hyprdows setup check: conflicting shortcuts drawn as keys, with a choice for each" width="49%">
  <img src="docs/img/app-animation.png" alt="Hyprdows Animation page: live slide preview above the mode, direction and duration settings" width="49%">
  <img src="docs/img/app-rules.png" alt="Hyprdows Rules page: app rules and scratchpad" width="49%">
</p>

A real Windows 11 app: WinUI 3 / Windows App SDK, Mica backdrop, Fluent controls, system accent colour and light/dark theme.

<p align="center">
  <img src="docs/img/setting-pictures.gif" alt="Behavior page: each setting plays a small animation of desktops showing what it does" width="720">
</p>

<p align="center"><sub>Each picture follows the setting's current value. Point at a row to replay its picture.</sub></p>

<p align="center">
  <img src="docs/img/app-curve.png" alt="Curve editor with two draggable handles and presets" width="640">
</p>

<p align="center"><sub>The Animation page previews your curve with the same easing solver the engine uses: drag the two handles, or pick Hyprland, Snappy, Smooth, Overshoot or Linear.</sub></p>

<details>
<summary><b>More screenshots</b> (Shortcuts, Sound, Desktops, Behavior, General)</summary>
<br>
<p align="center">
  <img src="docs/img/app-shortcuts.png" alt="Shortcuts page with every hotkey rebindable" width="49%">
  <img src="docs/img/app-sound.png" alt="Sound page with four packs, volume, pitch, tick and stereo controls" width="49%">
  <img src="docs/img/app-desktops.png" alt="Desktops page: desktop count, names and launch-on-empty apps" width="49%">
  <img src="docs/img/app-behavior.png" alt="Behavior page: popup, mouse wheel, back-and-forth, smart focus and more, each with a picture" width="49%">
  <img src="docs/img/app-general.png" alt="General page: autostart, theme, diagnostics and about" width="49%">
</p>
</details>

## Sounds

Each sound is synthesized at startup (no sample files, no licensing). Design rules from Material Design's [sound guidance](https://m2.material.io/design/sound/applying-sound-to-ui.html) and [attributes](https://m2.material.io/design/sound/sound-attributes.html): very short (40–160 ms), soft transient so headphones aren't startled, neutral tone, repeatable, restrained volume. A jump from desktop 1 to 3 plays tick, a slightly higher tick, then the landing.

| Pack | Character | Listen |
|---|---|---|
| **Detent** (default) | A soft mechanical notch per desktop, then a warm landing | [tick](docs/sounds/detent-tick.wav) · [landing](docs/sounds/detent-land.wav) · [1→3](docs/sounds/detent-jump-1-to-3.wav) |
| **Glass** | Bright glass-bell ticks, longer shimmering landing | [tick](docs/sounds/glass-tick.wav) · [landing](docs/sounds/glass-land.wav) · [1→3](docs/sounds/glass-jump-1-to-3.wav) |
| **Air** | Fine band-limited whoosh that follows the motion | [tick](docs/sounds/air-tick.wav) · [landing](docs/sounds/air-land.wav) · [1→3](docs/sounds/air-jump-1-to-3.wav) |
| **Pebble** | Tiny pitch-dropping pops | [tick](docs/sounds/pebble-tick.wav) · [landing](docs/sounds/pebble-land.wav) · [1→3](docs/sounds/pebble-jump-1-to-3.wav) |

The samples are exported straight from the engine (`hyprdows-engine.exe --export-sounds <dir>`).

## Install

Requires **Windows 11 24H2 or newer** (the virtual desktop interface layout it uses).

**From a release:** download `Hyprdows-x.y.z-win-x64.zip` from [Releases](https://github.com/rafiferdos/hyprdows/releases/latest), extract it and **double-click `Install.cmd`**. It is self-contained (about 230 MB extracted: it bundles .NET and the Windows App SDK), copies to `%LOCALAPPDATA%\Hyprdows`, adds a Start menu entry and starts the engine, which then starts with Windows.

**From source** (Rust + .NET 10 SDK):

```powershell
git clone https://github.com/rafiferdos/hyprdows.git
cd hyprdows
.\build.ps1
.\install.ps1
```

To remove it, use Settings → Apps → Installed apps → Hyprdows (your settings are kept).

The engine lives in the tray. Open the settings from the Start menu or by double-clicking the tray icon.

## Shortcuts

| Shortcut | Action |
|---|---|
| `Win + 1` – `9` | Go to desktop N (creates it if missing). On the current desktop: back to the previous one |
| `Win + Shift + 1` – `9` | Move the active window to desktop N and follow it |
| `Win + \`` | Toggle to the last desktop |
| `Win + Shift + P` | Pin / unpin the window on all desktops |
| `Win + Shift + X` | Mark the focused window as the scratchpad (again: clear it) |
| `Win + Shift + \`` | Bring the scratchpad window here, or minimize it |
| `Win` + mouse wheel | Previous / next desktop |
| `Win + Shift + ←` / `→` | Previous / next desktop |

All are rebindable (Shortcuts page) and replace the taskbar's Win+number launcher while the engine runs; turn the engine off from Overview or the tray to get it back. Full list of settings: [docs/CONFIG.md](docs/CONFIG.md).

## How it works

An opaque overlay (kept ready and merely hidden from view between switches, so it never flashes) shows the old desktop, the desktop is switched instantly underneath, and a strip of `[old, intermediates, new]` is slid through along one bezier curve while the new desktop updates live. A second key press mid-slide continues from the picture on screen. The keyboard hook lives on its own thread with a Raw Input watchdog, and the app talks to the engine over two named pipes so the engine never blocks on the UI. Details, thread model and the undocumented COM slots: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Troubleshooting

Everything the engine does is written to `%APPDATA%\Hyprdows\engine.log` (General → Diagnostics → Open log). Each Win+key press is logged with the modifiers it saw and the action it chose, only while Win is held; other keys are never logged.

- **Win+N does nothing:** open General → Diagnostics. The engine reinstalls its hook automatically if Windows removes it and reacquires the shell interfaces after an Explorer restart; the log says when.
- **No sound:** Sound → Play, or General → Test sound. A failing XAudio2 call is shown in the app and logged.
- **Turn it off temporarily:** the Engine switch on Overview or the tray's Pause releases Win+number immediately.

## Known limits

- Tested on Windows 11 Insider build 26300 with one 1920×1080 monitor. The animation currently draws on the primary monitor only; HDR displays fall back to Windows' native animation. Other builds and multi-monitor setups are untested.
- The virtual desktop COM interfaces are **undocumented** and can change between Windows builds; if one does, the engine reports it in `engine.log`.
- Desktops you pass over show their last snapshot (frozen); one that Hyprdows has never seen is left out of the slide.
- While an app running as administrator has focus, Windows does not deliver hotkeys to Hyprdows, and such windows can't be moved or pinned.
- App rules apply to windows opened after Hyprdows started, once per window.
- The setup check cannot see other programs' keyboard hooks, only registered hotkeys and known apps.
- Engine ≈ 50 MB RAM; the settings app ≈ 170 MB while open.

## FAQ

**How do I switch virtual desktops with Win+number on Windows 11?** Install Hyprdows. Windows has no built-in Win+number desktop switch.

**How do I get Hyprland-style workspace animations on Windows?** Hyprdows draws the slide itself, so moving across several desktops shows each one passing in one continuous motion.

**Does it work with Wispr Flow, PowerToys or AutoHotkey?** It only claims the exact combos you bind (plain Win+key and Win+Shift+key by default), so Ctrl+Win and Alt+Win shortcuts are untouched. Another tool that grabs the same combos will conflict.

**Is it a tiling window manager?** No: workspace switching, window moves and pinning only.

## Contributing

Issues and PRs are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md). The history of changes is in [CHANGELOG.md](CHANGELOG.md).

## Credits

Interface layout of the undocumented virtual desktop API: [MScholtes/VirtualDesktop](https://github.com/MScholtes/VirtualDesktop) and [Ciantic/VirtualDesktopAccessor](https://github.com/Ciantic/VirtualDesktopAccessor). Inspired by [Hyprland](https://hypr.land/)'s workspace animations.

## License

[MIT](LICENSE)
