# Changelog

## 2.5.0
**Alt+Tab**
- Alt+Tab can open the carousel: hold Alt and press Tab to go through your windows, let go to be there. Shift+Tab goes back, Esc stays. A quick tap goes straight to the last window.
- Shows the windows of all workspaces, last used first, each with the number of its workspace. Or only the current one.
- Off until you turn it on, in Setup, on the Home page or on the new Carousel page.
- Windows' own Alt+Tab still appears in front of fullscreen games, while an app running as administrator is in front, and when Hyprdows is paused.

**Thirteen carousels**
- New besides the Ring: Covers, Time Tunnel, Card Fan, Deck, Helix, Globe, Vortex, Constellation, Ferris Wheel, Panorama, Gallery and Domino. Each has its own shape, movement, light, scenery and sound.
- The one you choose is used for Alt+Tab and for Win+Tab twice. Speed, depth and reflections can be set.

**Installing**
- One file, `Hyprdows-Setup.exe`, instead of a zip with scripts. It updates older versions, keeps your settings and needs no administrator rights.
- The download is 64 MB instead of 115: parts of the Windows App SDK that Hyprdows never used are gone.

**Fixed**
- Windows sometimes refused to bring the wanted window to the front, so the old one kept the keyboard. Hyprdows now makes sure it arrives.
- Closing a window while it is shown in the overview no longer leaves its picture behind.

## 2.4.0
**Windows style or Hyprland style**
- A new choice in Setup and on the Home page. Windows style is what you had. Hyprland style makes the desktops feel like one place: the apps of every workspace stay on the taskbar and in Alt+Tab, the taskbar stands still during a switch, and Win+Tab opens the new overview.
- The taskbar and Alt+Tab part uses Windows' own options (Settings > System > Multitasking). Your old values are kept and put back when you switch style or uninstall.
- Updating changes nothing by itself: you stay on Windows style until you choose.

**Overview**
- Every workspace with its real windows, live. Click to go there, drag a window to another workspace, or type to find one. Arrow keys, Tab, 1–9, Enter and Esc work too.
- Win+Tab again flies into the selected workspace: its windows, minimized ones too, form a ring in space with reflections on the floor. Win+Tab or the arrow keys turn it from window to window, Up and Down go to another workspace, and you can grab it with the mouse and spin it.
- The mouse wheel zooms: from the workspaces into the one under the pointer, closer, into the window in front, and back out.
- Layouts Orbit (current workspace large in the middle) and Grid. Opens with Zoom, Cascade, Float or Fade, with its own speed and curve, in light or dark and your accent colour.
- Inspired by the overview of the [iNiR](https://github.com/snowarch/iNiR) shell. All code and drawing here is our own.
- On a weak GPU it shows fewer live pictures and drops its shadows, but it can still lose frames there. Turning off "Live windows" helps.

**Good to know**
- Clicking an app of another workspace on the taskbar goes there at once, without a transition: Windows has already switched when Hyprdows hears of it.
- The overview is on the main monitor only. The three-finger swipe still opens Windows' Task View. Minimized windows are icons, or their last picture in the ring, because Windows has no live picture of them.
- With a different wallpaper on each desktop, the overview and the two glides show the one of the current desktop for all of them.

**Transitions**
- New: Windows glide and Windows glide up. Only the windows move, wallpaper and taskbar stand still, as in Hyprland and niri. 16 transitions now.

**App**
- The old Overview page is now called Home, and Overview has the settings of the new overview.

## 2.3.0
**Smoother**
- The start of a switch no longer stutters. 2.2 lost two or three refreshes in a row there, every time. In 300 measured slides on an integrated GPU at 100 Hz, 286 had no gap longer than two refreshes, and the longest was 30 ms (`--bench`).
- A late first frame delays the motion instead of skipping the start of the curve.
- Transitions are drawn by GPU shaders. If a GPU cannot keep up, the effects step down by themselves; without a working graphics driver, Windows' own animation is used.

**14 transitions**
- Minimal: Slide, Slide up, Fade, Slide and fade, Parallax, Zoom. Modern: Curtain, Card deck, Circle reveal, Whip. Fancy: Cube, Liquid, Water ripple, Ribbed glass.
- The Animation page shows each one with moving pictures made by the real effects.

**10 curves that feel different**
- New: Spring, Bounce, Anticipate, Glide, Cinematic. Snappy and Overshoot are redone. Every preset brings its own duration, and a test keeps any two from becoming alike.
- If you used Snappy or Overshoot, you now get the new shape with the duration you had. Curves you drew yourself are untouched.

**12 sound packs in stereo**
- New: Swoosh, Deep sweep, Key press, Wood knock, Light switch, Paper, Droplet, Notes. The first two travel from ear to ear with the slide, for up to 1.2 seconds. Paper turns over beside you on the way.
- All packs are equally loud now. The four older ones are a little quieter than before at the same volume setting.

**App**
- New Author page. Screen readers now read the names of buttons with an icon.

## 2.2.1
- The desktop popup is now off by default, so only Windows' own desktop name shows. Existing installs keep their saved setting: turn it off under Behavior.
- Scratchpad notices show even when the popup is off.
- The old desktop's windows can no longer show for a moment after the slide ends: the slide now stays up until Windows has finished the switch (#1, reported and first patched by nicolasdesenv).

## 2.2.0
- New icon: two staggered desktops joined by a sliding bar, used for the window, taskbar, Start, Apps list and both programs. The tray number is restyled to match.
- Every page uses the window's width: up to three columns when wide, one when narrow, with the sidebar collapsing to icons or a menu button.
- Settings are easier to read: small animated pictures show what each behavior, sound and rule setting does, and shortcuts are drawn as keys.
- The animation preview sits at the top, follows the chosen mode and direction, and plays once instead of looping.
- Calmer look: plain page titles and colored icons replace the gradient banners and icon squares.
- The window opens at the right size on scaled displays and has a minimum size.

## 2.1.1
- Picking Light or Dark in the app (different from Windows) no longer leaves white text on white: desktop cards, hints, the curve editor and dialogs now follow the chosen theme.

## 2.1.0
**Slide-through animation, fixed**
- No more black flash or old picture at the start: the overlay stays ready and is only cloaked between switches.
- Motion starts at once (the new desktop updates live as it slides) instead of waiting for a capture.
- Pressing another number mid-slide continues from the picture on screen; a Win press no longer cuts the slide short; a backlog of presses collapses to the last one.
- Never-seen desktops are left out instead of shown as a copy of the destination; snapshots refresh on every Win press; resolution changes rebuild the animator.

**New**
- First-run setup check for conflicting shortcuts, with free alternatives.
- Desktop popup, Win + mouse wheel, app rules, scratchpad.
- Gradient tabs and page headers; shortcuts can be turned off.
- `Install.cmd`, uninstaller and Settings > Apps entry; Windows version check.

**Reliability**
- Idle CPU down about 7x. Only one settings window. Raising the desktop count adds the missing hotkeys. An unreadable `config.json` is kept as `config.json.bad`. Clicking the current desktop card no longer jumps back.
- **Security:** the engine's pipes are now restricted to the current user (plus SYSTEM/Administrators) and reject remote clients. The developer-only `dump_frame` command (which wrote a screenshot to a client-supplied path) is no longer in release builds, and in debug builds writes only to `frame.bmp` in the config folder.

## 2.0.2
- **Fix:** pages could render blank, or only their first few rows, after navigating or scrolling. The entrance animation kept one unreferenced timer per row and the garbage collector removed the ones with longer delays, leaving those rows invisible. It now uses a single timer that is kept alive.
- Shortcuts page groups rows by action ("Switch desktop", "Move window", "Other") instead of repeating headers.
- Docs: GIFs and screenshots, sound samples (`docs/sounds`), architecture and config reference, issue templates, CI.
- `HYPRDOWS_CONFIG_DIR` environment variable (portable mode / testing) for both the app and the engine.
- `hyprdows-engine.exe --export-sounds <dir>` writes the synthesized sound packs as WAV files.

## 2.0.1
- **Fix:** the engine froze whenever the settings app was open (single synchronous pipe handle shared by a blocking read and a write). Hotkeys queued up and ran when you next clicked in the app. Now two pipes and the engine never blocks on the app.
- Keyboard hook on its own thread, based on Windows' real key state, with a Raw Input watchdog that reinstalls it if Windows removes it.
- Engine off / Pause really releases Win+number to Windows.
- Worker retries at startup, reacquires shell interfaces after an Explorer restart, tray icon is re-added.
- Timestamped `engine.log`, Diagnostics in the app, perceptual volume curve, XAudio2 errors reported.

## 2.0.0
- Rust engine + WinUI 3 settings app, GPU slide-through animation, synthesized sound packs, tray indicator, move/pin/back-and-forth/smart focus/launch-on-empty.
