# Changelog

## Unreleased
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
