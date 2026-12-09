# Hyprdows: Win+1–9 Virtual Desktop Switcher for Windows 11 (animated, native)

**Hyprdows** is a tiny, open-source Windows 11 workspace manager. Press **Win + 1 … 9** to jump straight to virtual desktop 1–9 with Windows' own slide animation, the same one you get after picking a desktop in Win+Tab, without opening the Task View switcher. Press **Win + Shift + N** to send the active window to desktop N and follow it. If you miss the Hyprland / i3 / sway style of switching workspaces by number, this gives you the same keybindings on Windows.

Built with [AutoHotkey v2](https://www.autohotkey.com/) and the Windows shell's own virtual desktop API (`IVirtualDesktopManagerInternal::SwitchDesktopWithAnimation`). No extra DLLs, no background service, one script.

## Features

- **Win+1 … Win+9 switches virtual desktops** straight to the target in one native slide, not one step at a time.
- **Win+Shift+1 … 9 moves the active window** to that desktop and follows it.
- **Back-and-forth**: pressing the number of the desktop you're already on returns to the previous one (like i3's `workspace_auto_back_and_forth`). **Win+\`** also toggles to the last desktop.
- **Smart focus**: after a switch, a window on the new desktop gets keyboard focus, so you can type immediately.
- **Launch on empty desktop**: bind an app to a desktop in the config, and Win+N onto an empty desktop starts it.
- **Pin to all desktops**: **Win+Shift+P** toggles "show this window on all desktops".
- **Tray indicator** showing the current desktop number, kept in sync even when you switch with Win+Tab or Ctrl+Win+Arrow. Right-click for config, pause, reload and exit.
- **Creates missing desktops on demand**: Win+4 on a 2-desktop setup creates desktops 3 and 4.
- **Doesn't clobber other shortcuts**: it only claims Win+digit, Win+Shift+digit, Win+Shift+P and Win+\`, so Ctrl+Win and Alt+Win combos are left alone.
- **Live-reloaded config** (`hyprdows.ini`) and a built-in self-test (`hyprdows.ahk --selftest`).

## Install

Requires Windows 11 (24H2 or newer interface layout) and [winget](https://learn.microsoft.com/windows/package-manager/).

```powershell
git clone https://github.com/rafiferdos/hyprdows.git
cd hyprdows
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

The installer adds AutoHotkey v2 if needed, creates `hyprdows.ini`, adds a Startup shortcut and starts Hyprdows. Or install [AutoHotkey v2](https://www.autohotkey.com/) yourself and double-click `hyprdows.ahk`.

## Shortcuts

| Shortcut | Action |
|----------|--------|
| `Win + 1` – `Win + 9` | Switch to virtual desktop N (creates it if missing). On the current desktop: jump back to the previous one |
| `Win + Shift + 1` – `9` | Move the active window to desktop N and follow it |
| `Win + `` ` `` | Toggle to the last desktop |
| `Win + Shift + P` | Pin / unpin the active window on all desktops |

These replace the Windows taskbar's Win+number app launcher while Hyprdows runs. Exit it from the tray to get that back.

## Configuration

Edit `hyprdows.ini` (tray menu → Open config). Changes apply within a second.

```ini
[general]
; highest desktop number bound to Win+N (1-9)
desktops=9
backAndForth=1
smartFocus=1

[launch]
; Win+2 onto an empty desktop starts Edge (comments must be on their own line)
2=msedge.exe
3=code
```

## How it works

Windows has no documented API for animated desktop switching. Hyprdows obtains the shell's `IVirtualDesktopManagerInternal` through the Immersive Shell service provider and calls `SwitchDesktopWithAnimation` directly. A plain `SwitchDesktop` jumps instantly with no animation, which is why most scripts and DLLs feel abrupt. Window moves and pinning use `MoveViewToDesktop` and `IVirtualDesktopPinnedApps`.

## Compatibility and limits

- Tested on Windows 11 Insider build 26300. Other builds are untested.
- The virtual desktop COM interfaces are **undocumented** and can change between Windows builds. If that happens, Hyprdows shows a tray notification and does nothing until the GUIDs in the script are updated. Issues and PRs are welcome.
- The tray number is refreshed by polling every 300 ms.
- Some elevated or special windows can't be moved or pinned.
- It plays the animation Windows provides, so your Windows "animation effects" setting applies.

## FAQ

**How do I switch virtual desktops with Win+number on Windows 11?** Run Hyprdows. Windows has no built-in Win+number desktop switch.

**Does it work with Wispr Flow or other hotkey tools?** It only claims plain Win/Win+Shift combos, so shortcuts that include Ctrl or Alt are unaffected. Another tool that also grabs the same combos will conflict.

**Can I get a Hyprland-style workspace switcher on Windows?** This covers the workspace keybindings: switch, move window, back-and-forth. It is not a tiling window manager.

## Related

[VirtualDesktopAccessor](https://github.com/Ciantic/VirtualDesktopAccessor) and [MScholtes/VirtualDesktop](https://github.com/MScholtes/VirtualDesktop) are useful references. Hyprdows borrows the interface layout documented in the MScholtes project.

## License

[MIT](LICENSE)
