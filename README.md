<p align="center"><img src="docs/img/icon.png" alt="Hyprdows icon: two staggered desktops joined by a bar" width="96"></p>
<h1 align="center">Hyprdows: Hyprland-style workspaces for Windows 11</h1>
<p align="center"><b>Alt+Tab, but beautiful.</b><br>13 animated 3D window switchers for <b>Alt+Tab</b>, a live workspace overview, instant <b>Win+1–9</b> virtual desktop switching<br>and 16 GPU-drawn transitions. Free, open source, written in Rust.</p>

<p align="center">
  <a href="https://github.com/rafiferdos/hyprdows/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/rafiferdos/hyprdows?style=flat-square&color=5C7CFA"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11%2024H2%2B-0078D4?style=flat-square&logo=windows11&logoColor=white">
  <img alt="Rust engine" src="https://img.shields.io/badge/engine-Rust-DEA584?style=flat-square&logo=rust&logoColor=black">
  <img alt="WinUI 3 app" src="https://img.shields.io/badge/app-WinUI%203-8E3CD6?style=flat-square">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/github/license/rafiferdos/hyprdows?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/rafiferdos/hyprdows/releases/latest/download/Hyprdows-Setup.exe"><img alt="Download Hyprdows for Windows 11" src="https://img.shields.io/badge/Download-Hyprdows--Setup.exe-5C7CFA?style=for-the-badge&logo=windows11&logoColor=white"></a>
</p>

<p align="center">
  <a href="https://hyprdows.vercel.app"><b>Website</b></a> ·
  <a href="#all-features">All features</a> ·
  <a href="#thirteen-carousels">Carousels</a> ·
  <a href="#install">Install</a> ·
  <a href="#keyboard-shortcuts">Shortcuts</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="CHANGELOG.md">What's new</a>
</p>

<p align="center">
  <img src="docs/img/alt-tab.gif" alt="Alt+Tab replacement for Windows 11: open windows circle a planet, spiral out of a black hole, climb a helix and fan out like a hand of cards" width="860">
</p>

<p align="center"><sub>Globe, Vortex, Helix and Card Fan, drawn by the engine over made-up windows. On your PC they are your real windows.</sub></p>

---

## A better Alt+Tab

Hold **Alt**, press **Tab**, and your windows come to the front one by one, in 3D, last used first. Let go and you are there. **A quick tap goes straight to the last window**, as fast as you are used to.

- **All your windows, from every virtual desktop**, each with the number of its workspace. Or only the current one, if you prefer.
- **Shift+Tab** goes back, **Esc** stays where you are, the arrow keys, a click, dragging and the mouse wheel work too.
- Turn it on during setup or on the Carousel page. Off, Windows' own Alt+Tab is back at once.

## Thirteen carousels

<p align="center">
  <img src="docs/img/carousels.gif" alt="Thirteen animated 3D task switchers for Windows 11 side by side: ring, covers, time tunnel, card fan, deck, helix, globe, vortex, constellation, ferris wheel, panorama, gallery and domino" width="860">
</p>

Every one has its own shape, movement, light and sound. Choose how fast it turns, how deep it reaches and whether the floor is a mirror.

## Fly into a workspace

<p align="center">
  <img src="docs/img/ring.gif" alt="Window switcher for Windows 11: flying into a workspace, its open windows leave their places and form a 3D ring with floor reflections that turns, zooms in and flies back out" width="860">
</p>

Press **Win+Tab** and you see every workspace. Press it **again** and you fly into the active one: its windows leave their places and form your carousel, the last used one in front.

- **Win+Tab once more**, or the arrow keys, brings the next window to the front.
- **The mouse wheel zooms.** From the workspaces into the carousel, closer, straight into the window in front, and all the way back out.
- **Grab it and give it a push.** It rolls on and stops with a window in front.
- **Minimized windows are in it too**, with their last picture or their icon.

## Every workspace at a glance

<p align="center">
  <img src="docs/img/overview.gif" alt="Workspace overview on Windows 11, a Task View alternative: the desktop shrinks into the middle of the screen while four other workspaces appear around it" width="860">
</p>

Mission control for your virtual desktops. Every workspace is a tile, with its windows where they really are, **still moving**. Click a workspace or window to go there, **drag a window to another workspace**, or just **start typing** to find one.

<p align="center">
  <img src="docs/img/overview-grid.png" alt="Grid layout of the overview in the light theme: a window is being dragged from workspace 1 to workspace 3" width="49%">
  <img src="docs/img/overview-search.png" alt="Searching open windows across all virtual desktops: typing mail brings up the workspace with the mail window" width="49%">
</p>

Two layouts (**Orbit**, **Grid**), four ways to open (**Zoom**, **Cascade**, **Float**, **Fade**), any speed and curve, light or dark.

## Win+1 to 9: straight to any desktop

<p align="center">
  <img src="docs/img/hero.gif" alt="Switching virtual desktops with Win+number on Windows 11: after Win+4 the windows of desktops 2, 3 and 4 glide past in one smooth motion over a still wallpaper and taskbar, then Win+2 glides back" width="860">
</p>

<p align="center"><sub><b>Win+4</b> from desktop 2 glides past desktop 3 in one continuous motion, then <b>Win+2</b> glides back. Shown here: the "Windows glide" transition, drawn by the engine over made-up windows.</sub></p>

Windows 11 has virtual desktops but **no "go to desktop N" shortcut**, and its own animation steps through them one by one. If you know Hyprland, niri, i3 or sway, you expect Win+3 to take you to workspace 3, directly, with a motion that feels good. Now it does.

## Hyprland style, or Windows style

You choose, on first start or any time later:

- **Hyprland style** makes all desktops feel like one place. The apps of **every workspace stay on the taskbar** and in Alt+Tab, the taskbar stands still while you switch, and Win+Tab opens the overview.
- **Windows style** keeps taskbar, Alt+Tab and Task View as Windows does them, and adds the shortcuts, transitions and sounds.

Your old taskbar settings come back when you switch style or uninstall.

## 16 transitions, 10 curves

<p align="center">
  <img src="docs/img/transitions.gif" alt="All 16 animated virtual desktop transitions for Windows 11 side by side: windows glide, windows glide up, curtain, card deck, cube, circle reveal, liquid, water ripple, ribbed glass, whip, parallax, zoom, slide, slide up, slide and fade, fade" width="860">
</p>

<p align="center"><sub>All 16, drawn by the engine's own shaders. In the two <b>glides</b> only the windows move and the wallpaper stands still, as in Hyprland and niri.</sub></p>

From a plain fade to a cube, a curtain or a drop of water. Each has its own feel, and you can draw your own curve.

## Switches you can hear

Twelve stereo sound packs: a soft tick per desktop you pass and a landing, panned with the direction you travel. [Listen to them](#sounds).

## Compared with Windows 11

| | Windows 11 | With Hyprdows |
|---|---|---|
| Alt+Tab | A flat grid of windows | **13 animated 3D carousels** |
| Go to desktop N | Ctrl+Win+←/→, one step at a time | **Win+1…9**, directly |
| Send a window to desktop N | Through Task View | **Win+Shift+1…9** |
| Overview of all desktops | Task View: windows of one desktop at a time | **All desktops with all their windows, live** |
| Find an open window by typing | No | **Yes, across all desktops** |
| Switch animation | One | **16, with 10 curves**, or none |
| Switch sounds | No | **12 stereo packs** |
| Open an app always on the same desktop | No | **App rules** |
| Scratchpad window | No | **Win+Shift+X, Win+Shift+`** |

## All features

**Workspaces and windows**

| | |
|---|---|
| ⌨️ **Win+1…9** | Switch desktop, and create it if it doesn't exist yet. On the desktop you're already on it jumps back to the previous one (back-and-forth). **Win+\`** toggles the last desktop. |
| 🪟 **Win+Shift+1…9** | Move the active window to desktop N and follow it, or stay where you are. **Win+Shift+P** pins it to all desktops. **Win+Shift+←/→** previous/next. |
| 🔄 **Alt+Tab** | Your windows in 3D, last used first, from all workspaces. A quick tap goes to the last one. Optional. |
| 🎡 **13 carousels** | Ring, Covers, Time Tunnel, Card Fan, Deck, Helix, Globe, Vortex, Constellation, Ferris Wheel, Panorama, Gallery, Domino. For Alt+Tab, and for **Win+Tab** twice. |
| 🔭 **Overview** | **Win+Tab:** all workspaces and windows, live, with drag and drop and search. Mouse, wheel and keyboard. |
| 🧱 **One taskbar for all** | Hyprland style: apps of every workspace on the taskbar and in Alt+Tab. |
| 🖱️ **Win + mouse wheel** | Hold Win and scroll to go to the previous or next desktop. |
| 📌 **App rules** | "Slack always opens on desktop 4": new windows of a program are sent to its desktop. |
| 🗂️ **Scratchpad** | Mark any window (**Win+Shift+X**), then bring it to you or minimize it from any desktop (**Win+Shift+`**). |
| 🎯 **Smart focus** | After a switch a window on the new desktop gets focus, so you can type immediately. |
| 🚀 **Launch on empty** | Bind an app to a desktop; switching to it while empty starts it. |
| 🏷️ **Desktop names** | Name your desktops in the app; the overview shows the names. |
| 🔢 **Tray indicator** | Shows the current desktop number, in sync with Task View and Ctrl+Win+Arrow too. |
| 💬 **Desktop popup** | Optional, off by default: a large desktop number and name appear for a moment after each switch, in every animation mode. |

**Look and sound**

| | |
|---|---|
| 🎞️ **Transitions** | Slide, Slide up, Windows glide, Windows glide up, Fade, Slide and fade, Parallax, Zoom, Curtain, Card deck, Circle reveal, Whip, Cube, Liquid, Water ripple, Ribbed glass. Or Windows' native animation, or none. |
| 🛤️ **Slide-through** | Going 1 → 3 shows desktop 2 flying past in a single motion. A key press midway turns it around smoothly. |
| 📈 **Curves** | Hyprland, Snappy, Smooth, Cinematic, Glide, Overshoot, Spring, Bounce, Anticipate, Linear, or draw your own. Any duration. |
| 🔊 **Switch sounds** | Twelve packs in real stereo, equally loud, with volume, pitch, tick and direction controls. |
| ⚡ **Made for small GPUs** | Developed on an integrated GPU at 100 Hz. Effects step down by themselves when a GPU cannot keep up. |

**The app and the engine**

| | |
|---|---|
| 🧭 **Setup check** | On first run: finds shortcuts already used by Windows or running apps (Windows Terminal, PowerToys, AutoHotkey…). Keep yours, keep theirs, or take a free alternative. |
| 🎛️ **Every shortcut rebindable** | Shown as keys, with a warning when a combination is already taken. |
| 🖼️ **Settings you can see** | Behavior, sound, app rule and scratchpad settings act themselves out in a small picture of your desktops. Point at a row to replay it. |
| 📐 **Any window size** | Up to three columns on a wide window, one column and a menu button on a narrow one. |
| 🎮 **Stays out of games** | In front of a fullscreen app it leaves the switch animation to Windows. |
| 🛡️ **Plays nicely** | Claims only the exact combos you bind, so Ctrl+Win / Alt+Win tools (for example Wispr Flow) keep working. Pause or turn off to hand Win+number back to Windows instantly. |
| 🩺 **Self-healing** | Re-installs its keyboard hook if Windows drops it, recovers after an Explorer restart, logs every decision to `engine.log`. |
| 🔒 **Offline** | No network code, no account, no telemetry. |

## Install

Requires **Windows 11 24H2 or newer** (the virtual desktop interface layout it uses).

1. Download **[Hyprdows-Setup.exe](https://github.com/rafiferdos/hyprdows/releases/latest/download/Hyprdows-Setup.exe)** (about 65 MB).
2. Double-click it, then **Next** and **Install**. No administrator rights needed.
3. Choose your style, and press **Win+2** or **Alt+Tab**.

> **"Windows protected your PC"?** Windows shows this for new programs without a paid signature. Click **More info**, then **Run anyway**. The program is open source, and the SHA-256 checksum of the file is on the [release page](https://github.com/rafiferdos/hyprdows/releases/latest).

Everything it needs is included (about 230 MB installed). It goes to `%LOCALAPPDATA%\Hyprdows` and starts with Windows. A newer setup file updates it and keeps your settings. `Hyprdows-Setup.exe /SILENT` installs without questions.

**From source** (Rust + .NET 10 SDK):

```powershell
git clone https://github.com/rafiferdos/hyprdows.git
cd hyprdows
.\build.ps1
.\install.ps1            # or .\installer\build.ps1 for a setup file (needs Inno Setup 6)
```

To remove it, use Settings → Apps → Installed apps → Hyprdows (your settings are kept, and the taskbar options of Windows go back to what they were).

The engine lives in the tray. Open the settings from the Start menu or by double-clicking the tray icon.

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Win + 1` – `9` | Go to desktop N (creates it if missing). On the current desktop: back to the previous one |
| `Win + Shift + 1` – `9` | Move the active window to desktop N and follow it |
| `Alt + Tab` | If turned on: next window. `Shift` goes back, `Esc` stays. A quick tap goes to the last window |
| `Win + Tab` | Hyprland style: overview, then the carousel, then the next window |
| `Win + \`` | Toggle to the last desktop |
| `Win + Shift + P` | Pin / unpin the window on all desktops |
| `Win + Shift + X` | Mark the focused window as the scratchpad (again: clear it) |
| `Win + Shift + \`` | Bring the scratchpad window here, or minimize it |
| `Win` + mouse wheel | Previous / next desktop |
| `Win + Shift + ←` / `→` | Previous / next desktop |

In the overview and the carousel:

| Key | Action |
|---|---|
| Mouse wheel | Zoom in, up to entering the front window, or out |
| `←` `→` | Previous / next workspace, or window in the carousel |
| `↑` `↓` | Another workspace |
| `Tab` | Mark the next window, or turn the carousel |
| `1` – `9` | Go to that workspace |
| Letters | Find a window by title or program |
| `Enter` / `Esc` | Go there / one step back |

The Win shortcuts are rebindable (Shortcuts page) and replace the taskbar's Win+number launcher while the engine runs; turn the engine off on the Home page or in the tray to get it back. Full list of settings: [docs/CONFIG.md](docs/CONFIG.md).

## The app

<p align="center">
  <img src="docs/img/app-home.png" alt="Hyprdows Home page: current desktop, desktop buttons, the choice of style and quick settings" width="49%">
  <img src="docs/img/app-carousel.png" alt="Hyprdows Carousel page: the Alt+Tab switch and thirteen moving previews" width="49%">
  <img src="docs/img/app-overview.png" alt="Hyprdows Overview page: layouts and opening animations as pictures" width="49%">
  <img src="docs/img/app-setup.png" alt="Hyprdows setup: Windows style or Hyprland style, and conflicting shortcuts with a choice for each" width="49%">
  <img src="docs/img/app-animation.png" alt="Hyprdows Animation page: live preview above a gallery of transitions" width="49%">
  <img src="docs/img/app-rules.png" alt="Hyprdows Rules page: app rules and scratchpad" width="49%">
</p>

A real Windows 11 app: WinUI 3 / Windows App SDK, Mica backdrop, Fluent controls, system accent colour and light/dark theme.

<p align="center">
  <img src="docs/img/setting-pictures.gif" alt="Behavior page: each setting plays a small animation of desktops showing what it does" width="720">
</p>

<p align="center"><sub>Each picture follows the setting's current value. Point at a row to replay its picture.</sub></p>

<p align="center">
  <img src="docs/img/app-curve.png" alt="Ten curve presets drawn on the same time axis" width="640">
</p>

<p align="center"><sub>Every plot covers the same 0.9 seconds, so you can see how the presets differ. Or drag two handles to draw your own.</sub></p>

<details>
<summary><b>More screenshots</b> (Shortcuts, Sound, Desktops, Behavior, Author, General)</summary>
<br>
<p align="center">
  <img src="docs/img/app-shortcuts.png" alt="Shortcuts page with every hotkey rebindable" width="49%">
  <img src="docs/img/app-sound.png" alt="Sound page with twelve packs in groups" width="49%">
  <img src="docs/img/app-desktops.png" alt="Desktops page: desktop count, names and launch-on-empty apps" width="49%">
  <img src="docs/img/app-behavior.png" alt="Behavior page: popup, mouse wheel, back-and-forth, smart focus and more, each with a picture" width="49%">
  <img src="docs/img/app-author.png" alt="Author page: profile, links and a star button" width="49%">
  <img src="docs/img/app-general.png" alt="General page: autostart, theme, diagnostics and about" width="49%">
</p>
</details>

## Sounds

Swoosh, Deep sweep and Paper travel from one ear to the other with the slide. The others play a tick per desktop you pass and a landing, from the side you are moving to. Direction is done the way ears hear it: the far ear gets the sound quieter, duller and a fraction of a millisecond later. All packs are matched in loudness (ITU-R BS.1770 weighting) and kept short and soft, after Material Design's [sound guidance](https://m2.material.io/design/sound/applying-sound-to-ui.html). Key press, Wood knock, Light switch and Paper are cut from Kenney's CC0 recordings; the rest is synthesized.

| Pack | Character | 1 → 3 |
|---|---|---|
| **Swoosh** | Air rushing past, timed to the slide | [play](docs/sounds/swoosh-jump-1-to-3.wav) |
| **Deep sweep** | A low swell that rolls across and settles | [play](docs/sounds/deep-jump-1-to-3.wav) |
| **Paper** | A sheet turned over, then laid down | [play](docs/sounds/paper-jump-1-to-3.wav) |
| **Detent** (default) | A soft notch per desktop, then a warm thock | [play](docs/sounds/detent-jump-1-to-3.wav) |
| **Key press** | One crisp key, down and up | [play](docs/sounds/key-jump-1-to-3.wav) |
| **Wood knock** | A knuckle on a table | [play](docs/sounds/wood-jump-1-to-3.wav) |
| **Light switch** | Click-clack | [play](docs/sounds/switch-jump-1-to-3.wav) |
| **Notes** | Every desktop has its own note | [play](docs/sounds/notes-jump-1-to-3.wav) |
| **Glass** | Bright bell ticks, shimmering landing | [play](docs/sounds/glass-jump-1-to-3.wav) |
| **Droplet** | A drop into still water | [play](docs/sounds/droplet-jump-1-to-3.wav) |
| **Pebble** | Tiny pops that fall in pitch | [play](docs/sounds/pebble-jump-1-to-3.wav) |
| **Air** | Short, fine puffs of air | [play](docs/sounds/air-jump-1-to-3.wav) |

The samples are exported straight from the engine (`hyprdows-engine.exe --export-sounds <dir>`).

## How it works

An opaque overlay (kept ready and merely hidden from view between switches, so it never flashes) shows the old desktop, the desktop is switched instantly underneath, and a shader plays the transition between the two pictures along the chosen curve. A second key press mid-slide continues from the picture on screen. The overview captures each window on the GPU and places it as a rectangle in space, so the flight from its spot on the desktop into the carousel is one motion that can turn around at any moment. The keyboard hook lives on its own thread with a Raw Input watchdog, and the app talks to the engine over two named pipes so the engine never blocks on the UI. Details, thread model and the undocumented COM slots: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Troubleshooting

Everything the engine does is written to `%APPDATA%\Hyprdows\engine.log` (General → Diagnostics → Open log). Each Win+key press is logged with the modifiers it saw and the action it chose, only while Win is held; other keys are never logged.

- **Win+N does nothing:** open General → Diagnostics. The engine reinstalls its hook automatically if Windows removes it and reacquires the shell interfaces after an Explorer restart; the log says when.
- **Windows' own Alt+Tab appears:** that happens in front of a fullscreen game, while an app running as administrator is in front, and when the engine is paused.
- **Win+Tab still opens Task View:** the overview belongs to Hyprland style. Choose it on the Home page.
- **No sound:** Sound → Play, or General → Test sound. A failing XAudio2 call is shown in the app and logged.
- **The overview stutters:** turn off "Live windows" on the Overview page.
- **Turn it off temporarily:** the Engine switch on the Home page or the tray's Pause releases Win+number immediately.

## Known limits

- Tested on Windows 11 Insider build 26300 with one 1920×1080 monitor. Transitions and the overview are drawn on the primary monitor only; HDR displays fall back to Windows' native animation and Task View. Other builds and multi-monitor setups are untested.
- The virtual desktop interfaces are **undocumented** and can change between Windows builds; if one does, the engine reports it in `engine.log`. The same goes for the switch that keeps all apps on the taskbar.
- Alt+Tab lists windows of every monitor, but the carousel is drawn on the main one. Only the window in front is live there, the others show their last picture. A minimized window shows its last picture or its icon.
- Clicking an app of another workspace on the taskbar goes there at once, without a transition. The three-finger swipe still opens Task View.
- With a different wallpaper on each desktop, the overview and the two glides show the one of the current desktop for all of them.
- Desktops you pass over show their last snapshot (frozen); one that Hyprdows has never seen is left out of the slide. The new desktop is a still picture until the transition ends.
- While an app running as administrator has focus, Windows does not deliver hotkeys to Hyprdows, and such windows can't be moved or pinned.
- App rules apply to windows opened after Hyprdows started, once per window.
- The setup check cannot see other programs' keyboard hooks, only registered hotkeys and known apps.
- The engine uses about 150 MB of memory when the overview or Alt+Tab is on, because it keeps window pictures ready; the settings app about 170 MB while open.

## FAQ

### How do I switch virtual desktops with Win+number on Windows 11?
Install Hyprdows and press Win+1 to Win+9. Windows itself has no shortcut for going to a certain desktop, only Ctrl+Win+←/→ for the next one.

### Is there something like Hyprland for Windows?
Hyprdows brings Hyprland's workspace feel to Windows 11: numbered workspaces, animated switching, a workspace overview and a scratchpad. It works on top of Windows' own virtual desktops and does not replace the window manager.

### Is it a tiling window manager?
No. It switches workspaces and moves windows between them, but does not arrange windows on the screen. For tiling, look at komorebi or GlazeWM; both manage workspaces themselves, so give Win+number to only one of them.

### Can I replace Alt+Tab in Windows 11?
Yes. Turn on "Alt+Tab opens the carousel" and pick one of 13 looks. It shows the windows of all virtual desktops, and a quick tap still jumps to the last window. Turn it off and Windows' own Alt+Tab is back.

### Is there something like Flip 3D or Cover Flow for Windows 11?
Time Tunnel is close to Flip 3D from Windows Vista and 7, and Covers to Cover Flow. Both are among the 13 carousels.

### Can it replace Task View on Win+Tab?
Yes, in Hyprland style. The overview shows all desktops with all their windows at once, live, with search and drag and drop. In Windows style Task View stays.

### How do I see the apps of all virtual desktops on the taskbar?
Choose Hyprland style. Hyprdows then turns on Windows' own option for it (Settings → System → Multitasking), for Alt+Tab too, and puts your old setting back when you switch style or uninstall.

### Can I change or turn off the virtual desktop animation in Windows 11?
Yes: 16 transitions with any speed and curve, Windows' native animation, or none for instant switching.

### Does it work with Wispr Flow, PowerToys or AutoHotkey?
It only claims the exact combos you bind (plain Win+key and Win+Shift+key by default), so Ctrl+Win and Alt+Win shortcuts are untouched. Another tool that grabs the same combos will conflict.

### Is it free? Does it send anything anywhere?
Free and open source (MIT). It has no network code. Window pictures for the overview stay in memory and are never saved.

## Contributing

Issues and PRs are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md). The history of changes is in [CHANGELOG.md](CHANGELOG.md). If Hyprdows makes your day smoother, **a star helps other people find it**.

## Credits

Interface layout of the undocumented virtual desktop API: [MScholtes/VirtualDesktop](https://github.com/MScholtes/VirtualDesktop) and [Ciantic/VirtualDesktopAccessor](https://github.com/Ciantic/VirtualDesktopAccessor). Inspired by [Hyprland](https://hypr.land/)'s workspace animations, [niri](https://github.com/niri-wm/niri), and the overview of the [iNiR](https://github.com/snowarch/iNiR) shell (idea only, no code).

Water ripple and Ribbed glass are adapted from [gl-transitions](https://github.com/gl-transitions/gl-transitions) (Paweł Płóciennik and gre, MIT); recorded sounds by [Kenney](https://kenney.nl) (CC0). See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## License

[MIT](LICENSE)
