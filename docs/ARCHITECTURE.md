# Architecture

```
engine/  Rust, hyprdows-engine.exe   hotkeys, virtual desktop COM, GPU animator, audio, tray, IPC
app/     C# WinUI 3, Hyprdows.exe    settings UI (code-only pages, Mica, Fluent controls)
legacy/  v1 AutoHotkey script
docs/    this folder (sounds/ = exported WAV samples, img/ = screenshots and GIFs)
```

## Threads (engine)

| Thread | Job |
|---|---|
| main | tray icon + menu (`Shell_NotifyIcon` can block on Explorer, so nothing time-critical lives here) |
| hook | `WH_KEYBOARD_LL` hook, time-critical priority. The callback only reads state, `try_send`s a command and returns |
| hook-watchdog | Raw Input (`RIDEV_INPUTSINK`) on a hidden window: if a key reaches the system but the hook never sees it, the hook is reinstalled. Also reinstalls on unlock and resume |
| worker | owns every COM/D3D/XAudio2 object; executes commands from the channel |
| ipc-accept / ipc-events | named pipes (below) |

## Keyboard hook

Microsoft documents that a low-level hook that is too slow is removed silently on Windows 7+, so the callback is minimal and runs on its own thread. Modifier state comes from `GetAsyncKeyState`; event-tracked state is only a 150 ms fallback for injected bursts, so a lost key-up can never leave Shift or Ctrl "stuck". Swallowed keys never reach the system's key state, so auto-repeat protection is time-based. See `engine/src/input.rs` (the pure logic is unit-tested).

## IPC

Two pipes, deliberately: `\.\pipe\hyprdows` (commands app → engine, JSON lines) and `\.\pipe\hyprdows-events` (status engine → app). Windows serializes I/O on a synchronous handle, so a write blocks while another thread is blocked in a read on the same handle; the first version shared one handle and froze the worker. The worker only ever `try_send`s into a bounded channel.

Commands: `reload`, `goto{n}`, `move{n}`, `preview`, `play_sound{pack}`, `rename{n,name}`, `pause{on}`, `status`, `debug{what}`, `dump_frame{path}`, `quit`.

## Animation

1. A topmost, no-activate overlay window, excluded from screen capture (`WDA_EXCLUDEFROMCAPTURE`), shows a pixel-identical copy of the current desktop (DXGI Desktop Duplication frame, kept up to date from the moment the Win key goes down).
2. The desktop is switched instantly underneath it (`IVirtualDesktopManagerInternal::SwitchDesktop`).
3. The new desktop appears in Desktop Duplication about 10 ms later (measured).
4. A strip of `[old, cached intermediates…, new]` is slid through the overlay with `CopySubresourceRegion` along one cubic-bezier curve (flip-model swap chain, vsync), then the overlay is hidden.

Intermediate desktops use the last snapshot the animator saw of them. Every attached monitor gets its own overlay, duplication and snapshots, on a device created on the adapter that drives it; all slide in lockstep, paced by `DwmFlush`. SDR (BGRA8) only: if any monitor cannot be animated it falls back to Windows' native animation. The animator is rebuilt when the monitor layout changes. The overlays are hidden only after the shell has finished the switch (old windows cloaked, new ones shown) and a frame of the finished desktop is on screen.

## Undocumented COM (Windows 11 24H2+ layout)

Verified against [MScholtes/VirtualDesktop](https://github.com/MScholtes/VirtualDesktop) `VirtualDesktop11-24H2.cs`:

| Interface | Slots used |
|---|---|
| `IVirtualDesktopManagerInternal` | GetCount 3, MoveViewToDesktop 4, GetCurrentDesktop 6, GetDesktops 7, SwitchDesktop 9, CreateDesktop 11, SetName 16, SwitchDesktopWithAnimation 22, WaitForAnimationToComplete 24 |
| `IApplicationViewCollection` | GetViewForHwnd 6 |
| `IVirtualDesktopPinnedApps` | IsViewPinned 6, PinView 7, UnpinView 8 |
| `IVirtualDesktop` | GetId 4, GetName 5 |

If a Windows build changes these, update `engine/src/vd.rs`.

## Sounds

Procedurally synthesized at startup (`engine/src/audio.rs`) and played through XAudio2 voices with per-play volume (perceptual curve), pitch (`SetFrequencyRatio`) and equal-power pan. `hyprdows-engine.exe --export-sounds <dir>` writes them as WAV (`docs/sounds`). Design notes: short (40–160 ms), soft transient, neutral tone, repeatable; guided by [Material Design sound guidance](https://m2.material.io/design/sound/applying-sound-to-ui.html).
