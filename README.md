# Hyprdows: Win+1–5 Virtual Desktop Switcher for Windows 11 (animated, native)

**Hyprdows** is a tiny, open-source Windows 11 workspace switcher. Press **Win + 1 … 5** to jump straight to virtual desktop 1–5 with Windows' own slide animation, the same one you get after picking a desktop in Win+Tab, without opening the Task View switcher. If you miss the Hyprland / i3 / sway style of switching workspaces by number, this gives you the same keybindings on Windows.

Built with [AutoHotkey v2](https://www.autohotkey.com/) and the Windows shell's own virtual desktop API (`IVirtualDesktopManagerInternal::SwitchDesktopWithAnimation`). It has no extra DLLs, no background service and no UI. It is one ~100-line script.

## Features

- **Win+1 … Win+5 switches virtual desktops**, going straight to the target in one slide, not one step at a time.
- **Native Windows 11 animation**: it calls the same shell function as Win+Tab.
- **Creates missing desktops on demand**: Win+4 on a 2-desktop setup creates desktops 3 and 4.
- **Doesn't clobber other shortcuts**: it only reacts to Win + digit with no other modifier, so combos such as Ctrl+Win or Alt+Win+1 are left alone.
- **Replaces the taskbar's Win+number app launcher** while it runs. Exit the script to get it back.
- **Self-test included**: `hyprdows.ahk --selftest` switches desktops, checks the result and the animation time, and writes `selftest.log`.

## Install

Requires Windows 11 (24H2 or newer interface layout) and [winget](https://learn.microsoft.com/windows/package-manager/).

```powershell
git clone https://github.com/rafiferdos/hyprdows.git
cd hyprdows
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

The installer adds AutoHotkey v2 if needed, creates a Startup shortcut and starts Hyprdows. Or install [AutoHotkey v2](https://www.autohotkey.com/) yourself and double-click `hyprdows.ahk`.

## Usage

| Shortcut | Action |
|----------|--------|
| `Win + 1` – `Win + 5` | Switch to virtual desktop 1–5 (creates it if missing) |

To change the keys or add more desktops, edit the `#1::Go(1)` lines at the bottom of `hyprdows.ahk`.

## How it works

Windows has no documented API for animated desktop switching. Hyprdows obtains the shell's `IVirtualDesktopManagerInternal` through the Immersive Shell service provider and calls `SwitchDesktopWithAnimation` directly. A plain `SwitchDesktop` jumps instantly with no animation, which is why most scripts and DLLs feel abrupt.

## Compatibility and limits

- Tested on Windows 11 Insider build 26300. Other builds are untested.
- The virtual desktop COM interfaces are **undocumented** and can change between Windows builds. If that happens, Hyprdows shows a tray notification and does nothing until the GUIDs in the script are updated. Issues and PRs are welcome.
- It plays the animation Windows provides, so your Windows "animation effects" setting applies.

## FAQ

**How do I switch virtual desktops with Win+number on Windows 11?** Run Hyprdows. Windows has no built-in Win+number desktop switch.

**Does it work with Wispr Flow or other hotkey tools?** It only claims plain Win+digit, so combos that include Ctrl or Alt are unaffected. Another tool that also grabs plain Win+digit will conflict.

**Can I get a Hyprland-style workspace switcher on Windows?** This covers the workspace-switching keybindings. It is not a tiling window manager.

## Related

[VirtualDesktopAccessor](https://github.com/Ciantic/VirtualDesktopAccessor) and [MScholtes/VirtualDesktop](https://github.com/MScholtes/VirtualDesktop) are useful references. Hyprdows borrows the interface layout documented in the MScholtes project.

## License

[MIT](LICENSE)
