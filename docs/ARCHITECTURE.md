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

Commands: `reload`, `goto{n}`, `move{n}`, `preview`, `play_sound{pack}`, `rename{n,name}`, `pause{on}`, `status`, `debug{what}`, `focus_app`, `conflicts`, `quit` (debug builds also have `dump_frame`, which writes `frame.bmp` into the config folder). Both pipes are created with an owner/SYSTEM/Administrators-only DACL and `PIPE_REJECT_REMOTE_CLIENTS`.

## Animation

1. One topmost, no-activate overlay window, excluded from capture, is created at startup and stays shown but **cloaked** (`DWMWA_CLOAK`). Showing a hidden window flashed its old swap chain and background.
2. It draws a pixel-identical copy of the current desktop (DXGI Desktop Duplication frame), presents, then uncloaks.
3. The desktop is switched instantly underneath (`SwitchDesktop`).
4. A strip of `[old, cached intermediates…, new]` slides along one cubic-bezier curve (`CopySubresourceRegion`, vsync). The new desktop starts as its cached snapshot and is replaced by live frames presented after the switch. `SwitchDesktop` returns before Explorer has finished, so the overlay is only removed once the old windows are cloaked, the new ones are not, and a later frame is in the picture (waiting at most 250 ms).
5. A new switch mid-slide stops the loop with the overlay up; the next run uses the picture on screen as its first tile. Otherwise the overlay is cloaked again.

Each switch logs `first motion`, frame count and worst frame gap; `--selftest` fails if they regress. Single primary monitor, SDR (BGRA8) only; otherwise it falls back to Windows' native animation.

## Other parts

- `conflicts.rs`: setup check (table of Windows shortcuts, known apps, `RegisterHotKey` probe).
- `osd.rs`: the desktop popup.
- App rules: `SetWinEventHook` for shown/uncloaked windows; windows that already existed are ignored.
- Win + wheel: a `WH_MOUSE_LL` hook that exists only while Win is held.
- Dev instances (`HYPRDOWS_CONFIG_DIR` set) add `-dev` to the mutex and pipe names, so they run beside the installed engine.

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
