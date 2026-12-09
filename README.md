# Hyprdows 2: Hyprland-style Virtual Desktop Switcher for Windows 11 (Win+1–9, GPU slide animation, sounds)

**Hyprdows** turns Windows 11 virtual desktops into Hyprland / i3 / sway-style workspaces. Press **Win + 1 … 9** to jump to a desktop, **Win + Shift + N** to send the active window there, and watch desktops **slide through each other in one smooth motion**: going from desktop 1 to 3 shows desktop 2 flying past, instead of Windows' step-by-step animation. Every switch has a short, satisfying sound, and everything is configurable in a native **WinUI 3** settings app with Mica, Fluent controls and a live curve editor.

- **Engine: Rust.** Low-level keyboard hook, Direct3D 11 + DXGI Desktop Duplication animator, XAudio2 synthesized sounds.
- **App: WinUI 3 (Windows App SDK).** Native Windows 11 look, real animations, every setting exposed.
- Open source, MIT.

## Features

| | |
|---|---|
| **Win+1…9** | Jump to desktop N. Missing desktops are created on demand. |
| **Slide-through animation** | Hyprland-style: one continuous GPU slide along your bezier curve; intermediate desktops fly past at peak speed. Horizontal or vertical. |
| **Native mode** | Prefer Windows' own animation? One click. Or turn animation off. |
| **Sounds** | Procedurally synthesized packs (Detent, Glass, Air, Pebble). One soft tick per desktop passed, then a landing thock. Pitch and stereo pan follow the direction. |
| **Win+Shift+1…9** | Move the active window to desktop N and follow it. |
| **Back-and-forth** | Win+N on the current desktop returns to the previous one. **Win+\`** toggles the last desktop. |
| **Smart focus** | After a switch, a window on the new desktop gets focus so you can type immediately. |
| **Pin to all desktops** | Win+Shift+P. |
| **Launch on empty** | Bind an app to a desktop; switching to it while empty starts it. |
| **Tray indicator** | Shows the current desktop number, in sync with Win+Tab and Ctrl+Win+Arrow too. |
| **Rebindable shortcuts** | Conflict warnings for Wispr Flow's Ctrl+Win / Alt+Win combos and for duplicates. |
| **Desktop names** | Rename desktops from the app. |
| **Fullscreen-safe** | Skips the custom overlay when a fullscreen app or game is in front. |

## How the animation works

1. A topmost overlay window, excluded from screen capture, shows a pixel-identical copy of the current desktop.
2. Hyprdows switches desktops **instantly** underneath it. The new desktop is captured with DXGI Desktop Duplication about 10 ms later.
3. A strip of `[old, cached intermediate desktops…, new]` slides through the overlay along a single cubic-bezier curve (default: Hyprland-like ease-out-quint, 320 ms).
4. The overlay disappears, seamless because its last frame equals the live desktop.

The overlay draws with GPU copies only (no shaders), and frame pacing follows vsync.

## Sound design

Researched against [Material Design's sound guidance](https://m2.material.io/design/sound/applying-sound-to-ui.html), its [sound attributes](https://m2.material.io/design/sound/sound-attributes.html), and [notification-sound design write-ups](https://medium.com/@fivepointseven/how-to-design-a-pleasant-alert-sound-2ddf7a9724de): UI sounds should be very short (about 40–160 ms), have a soft transient so headphones aren't startled, stay neutral in tone, be repeatable, and sit at a restrained volume (default 45%). The default pack is a detent-wheel metaphor: a soft notch for every desktop you pass and a lower, warmer landing.

## Install

Requires **Windows 11 (24H2 or newer interface layout)**.

```powershell
git clone https://github.com/rafiferdos/hyprdows.git
cd hyprdows
.\build.ps1      # needs Rust (cargo) and the .NET 10 SDK
.\install.ps1    # installs to %LOCALAPPDATA%\Hyprdows, starts engine + app
```

Or download the zip from the [Releases](https://github.com/rafiferdos/hyprdows/releases) page, extract it and run `install.ps1`. The release is self-contained (about 230 MB extracted: it bundles .NET and the Windows App SDK, so nothing else needs installing).

The engine runs in the background (tray icon) and starts with Windows. Open **Hyprdows** from the Start menu or by double-clicking the tray icon.

## Usage

| Shortcut | Action |
|----------|--------|
| `Win + 1` – `9` | Switch to desktop N (jumps back if already there) |
| `Win + Shift + 1` – `9` | Move active window to desktop N and follow |
| `Win + \`` | Toggle last desktop |
| `Win + Shift + P` | Pin / unpin window on all desktops |
| `Win + Shift + ←/→` | Previous / next desktop |

All shortcuts can be changed in the app. They replace the taskbar's Win+number app launcher while the engine runs; turn the engine off from the Overview page or the tray to get that back.

## Architecture

```
engine/  Rust, hyprdows-engine.exe: keyboard hook, virtual desktop COM, GPU animator, audio, tray, IPC
app/     C# WinUI 3, Hyprdows.exe: settings UI (talks to the engine over \\.\pipe\hyprdows)
legacy/  v1 AutoHotkey script
```

Settings live in `%APPDATA%\Hyprdows\config.json`; the engine reloads them when the file changes. The app talks to the engine over two named pipes (`\.\pipe\hyprdows` for commands, `\.\pipe\hyprdows-events` for status), and the engine never blocks on the app.

## Troubleshooting

Everything the engine does is written to `%APPDATA%\Hyprdows\engine.log` (General → Diagnostics → Open log). Each Win+key press is logged with the modifiers it saw and the action it chose (only while Win is held; other keys are never logged).

- **Win+N does nothing:** check General → Diagnostics. The engine re-installs its keyboard hook automatically if Windows removes it (it watches Raw Input for keys the hook missed), and it re-acquires the shell interfaces after an Explorer restart or sleep. The log says when it did.
- **Modifier state:** Windows' own key state is the source of truth, so a lost key-up can't leave Shift/Ctrl "stuck".
- **No sound:** Sound → Play, or General → Test sound. A failing XAudio2 call is shown in the app and logged.
- **Turn it off temporarily:** the Engine switch on Overview or the tray's Pause releases Win+number back to Windows immediately.

`hyprdows-engine.exe --selftest` switches desktops through the custom animator, checks the frame rate, back-and-forth, native and instant modes. `cargo test` covers hotkey parsing, the bezier solver, config round-trip and sound sanity.

## Compatibility and limits

- Tested on Windows 11 Insider build 26300, single 1920×1080 monitor. Other builds and multi-monitor setups are untested; the animator currently draws on the primary monitor only.
- The virtual desktop COM interfaces are **undocumented** and can change between Windows builds. If that happens the engine can't start, and the reason is written to `engine.log`; updating the GUIDs/vtable slots in `engine/src/vd.rs` fixes it.
- Intermediate desktops fly past as the last snapshot Hyprdows saw of them (or the destination if it hasn't seen them yet), so live video on a passed-over desktop appears frozen for that moment.
- The animator expects an SDR display (BGRA8). HDR desktops fall back to Windows' native animation.
- Moving or pinning elevated windows isn't possible from a non-elevated process.
- The engine uses about 50 MB of RAM, and the app about 170 MB while it is open.

## FAQ

**How do I switch virtual desktops with Win+number on Windows 11?** Install Hyprdows. Windows has no built-in Win+number desktop switch.

**How do I get a Hyprland-style workspace animation on Windows?** Hyprdows draws the slide itself, so moving across several desktops shows each one passing by in one continuous motion.

**Does it work with Wispr Flow or other hotkey tools?** It only claims the exact combos you bind (plain Win+key and Win+Shift+key by default), so Ctrl+Win and Alt+Win shortcuts keep working. The app warns when a binding collides with them.

**Is it a tiling window manager?** No, only workspace switching and window moves.

## Related

[VirtualDesktopAccessor](https://github.com/Ciantic/VirtualDesktopAccessor) and [MScholtes/VirtualDesktop](https://github.com/MScholtes/VirtualDesktop) are useful references. Hyprdows uses the interface layout documented in the MScholtes project. Inspired by [Hyprland](https://hypr.land/)'s workspace animations.

## License

[MIT](LICENSE)
