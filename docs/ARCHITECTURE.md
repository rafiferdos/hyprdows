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

Commands: `reload`, `goto{n}`, `move{n}`, `preview`, `play_sound{pack}`, `rename{n,name}`, `pause{on}`, `status`, `debug{what}`, `focus_app`, `conflicts`, `overview`, `quit` (debug builds also have `dump_frame`, which writes `frame.bmp` into the config folder). Both pipes are created with an owner/SYSTEM/Administrators-only DACL and `PIPE_REJECT_REMOTE_CLIENTS`.

## Animation

1. One topmost, no-activate overlay window is created at startup and stays shown but **cloaked** (`DWMWA_CLOAK`). Showing a hidden window flashed its old swap chain and background.
2. It draws a pixel-identical copy of the current desktop (DXGI Desktop Duplication frame), presents, then uncloaks.
3. The desktop is switched instantly underneath (`SwitchDesktop`). The overlay is excluded from capture at this point, so duplication sees the new desktop below it. One frame composed after Explorer has finished becomes the target picture (usually 15 ms after the switch; the remembered picture is used if it takes over 45 ms).
4. A pixel shader (`fx.hlsl`, one entry point per style, compiled on first use) plays the transition over `[old, remembered intermediates…, new]` along the curve, one frame per compositor tick.
5. The last picture stays until the old windows are cloaked, the new ones are not, and that state has been composed (at most 250 ms). Then the overlay is cloaked again. A new switch mid-way stops the loop with the overlay up; the next run starts from the picture on screen.

What made it smooth, found by measuring on an integrated GPU at 100 Hz:

- The swap chain uses the copy (blt) model. With a flip-model one Windows changed how it displays the full-screen window during its first frames, which lost 2-3 refreshes on every switch.
- The overlay is excluded from capture only until the target picture is taken. While it is excluded, Windows composes the desktop twice.
- Alpha-blended or DirectComposition overlays were much slower (up to 120 ms for a frame).
- During the first 100 ms the animation clock advances at most 1.25 refreshes per frame, so a late frame delays the motion instead of skipping it.

Presets live in `engine/presets/*.json` (written by `tools/make_curves.py`) and are embedded in both programs. `curves.rs` turns them into positions: overshoot and bounce are measured in one screen, however far the jump. The GPU time of the frames is measured with timestamp queries (the CPU side cannot see frames that Windows drops). If it is over 38 % of a refresh in two switches in a row, `quality` drops (full, reduced, plain slide) for ten minutes. `HYPRDOWS_FX_REPEAT=8` draws every frame eight times, to try this on a fast PC. With no working display driver the animator declines and Windows' animation is used. Single primary monitor, SDR (BGRA8) only; otherwise it falls back to Windows' native animation.

Checks:

| Command | What it does |
|---|---|
| `--selftest-fx` | Off-screen, on the GPU and on Windows' software renderer: every style must start and end on exactly the real pictures. Prints ms per frame |
| `--bench N [idle_ms] [style]` | N switches there and back, with numbered frames that a second process (`--watch`) reads from the screen: frames lost and worst gap |
| `--selftest` | Switching, retargeting, rules, scratchpad, popup, and the frame gap as seen on screen |
| `--bench-overview N` | Opens and closes the overview N times, measured the same way |
| `--render-overview` | The overview over made-up windows, off-screen (`tools/make_clips.py --overview`) |
| `--render-clips` | (`tools/make_clips.py`, and `--readme` for the README animations) Film strips for the app's pictures (`tools/make_clips.py`) |

## Overview

`overview.rs` runs it on the worker thread, on the animator's overlay window, until something is chosen. `scene.rs` holds layout, input logic and painting and knows no real windows, so `--render-overview` can draw it off-screen.

- The overlay normally never takes focus. For the overview `WS_EX_NOACTIVATE` is removed and its window procedure queues mouse and keyboard. Hotkeys keep arriving on the worker's channel, so Win+3 works in it.
- Windows are captured with Windows.Graphics.Capture, one session each (`live.rs`). That also works for windows on other desktops and Store apps; a minimized window gives no picture. DWM thumbnails were not used: no rounded corners, and nothing can be drawn over them.
- Starting a session takes about 7 ms, and capturing during an animation costs refreshes. So sessions start on their own thread after the overview has opened; it opens with the last picture of each window (kept at half size). `Prime` collects the first ones after the engine starts.
- Opening and closing begin and end pixel-identical to the real desktop, as with the transitions. On the way out the desktop is switched under the overlay first, and the tile dissolves into a picture of the finished desktop.
- The ring inside a workspace: every window is a rectangle in space (`Pose`), and its place in the workspace is just another pose, flat on the screen. `Pose::mix` between the two is the whole flight, so it can turn around at any moment. Everything that moves is a critically damped spring.
- `Painter` collects all rectangles of a frame first. The opaque ones go into a depth buffer without colour, then everything is drawn back to front with the depth test, so nothing hidden is shaded (5.7 to 3.4 ms per frame on an integrated GPU). It draws straight into the swap chain, not through `frame`.
- Live pictures pause while the ring turns.
- `--bench-overview N [animation|ring] [layout]` measures it on screen.

## Alt+Tab and the carousels

- `input.rs` swallows Alt+Tab and sends `AltTab(steps, session)`. The session number tells two quick Alt+Tabs (there and back) from Tab twice under one Alt. `alt_held()` ends it: the hook sees Alt go up, and if it missed that, the keyboard state decides.
- `Worker::switcher` lists the windows and waits 80 ms at most. If Alt is up by then it goes to the window directly, otherwise the overview's loop opens with `Scene::enter`: the camera is already inside the workspace.
- Last used first: `worker::RECENT`, filled by `EVENT_SYSTEM_FOREGROUND`. The stacking order alone would put a window that is always on top second every time.
- `activate` presses a meaningless key first: Windows only lets the program with the last input bring a window to the front.
- `carousel.rs` is pure geometry: `spot(style, window, count, turn, …)` gives a pose. Tests make sure that no two styles look or move alike, that the front window is never covered, and that nothing jumps where it can be seen. The scenery is `scenery()` in `overview.hlsl`; it moves with `turn` only, so nothing is drawn while a carousel stands still.
- Only the window in front is live there, and `Fresh` takes a new picture of each window when it is left.
- `--bench-alttab [id]` measures all or one with 16 windows. `python tools/make_clips.py --carousels <folder>` draws them.

## Setup file

`installer/hyprdows.iss` (Inno Setup 6), built by `installer/build.ps1`. Per user, into the folder of earlier versions. It empties that folder first, but only if Hyprdows is in it. Uninstalling runs `--restore-taskbar`.

## Hyprland style

The workspaces are still Windows' virtual desktops: hiding windows by hand on one desktop can lose them after a crash, and Windows keeps track of these. `taskbar.rs` sets "show windows of all desktops" for the taskbar and Alt+Tab. Explorer ignores a plain registry change, so it goes through the component behind Windows' Settings (`SettingsHandlers_nt.dll`, `GetSetting`), which is undocumented: it runs in a process of its own (`--taskbar`), checks the result, and falls back to the registry, which counts from the next sign-in.

The glide transitions need to know what is a window: `fx.hlsl` gets the window rectangles and a picture of the desktop without windows (a capture of `Progman`). What is neither window nor wallpaper, such as the taskbar, stays where it is.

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
| `IApplicationView` | GetAppUserModelId 17, GetShowInSwitchers 27 |
| `IApplicationViewCollection` | GetViewForHwnd 6 |
| `IVirtualDesktopPinnedApps` | IsViewPinned 6, PinView 7, UnpinView 8 |
| `IVirtualDesktop` | GetId 4, GetName 5 |

If a Windows build changes these, update `engine/src/vd.rs`.

## Sounds

`engine/src/audio.rs`: synthesized, or cut from CC0 recordings (`tools/make_sounds.py`), as stereo buffers played through XAudio2. Every play is placed in space first (level, a low-pass and up to 0.6 ms delay on the far ear), fixed or moving. A travelling sound is made for the length of the slide. All packs are levelled to the same K-weighted loudness; tests check loudness, clipping, travel direction and that no two packs are alike. `hyprdows-engine.exe --export-sounds <dir>` writes a 1 → 3 jump of each as WAV (`docs/sounds`). Design notes: short (40–160 ms), soft transient, neutral tone, repeatable; guided by [Material Design sound guidance](https://m2.material.io/design/sound/applying-sound-to-ui.html).
