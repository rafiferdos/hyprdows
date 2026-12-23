# Contributing

Thanks for helping! Hyprdows is a small project: a Rust engine (`engine/`) and a WinUI 3 app (`app/`).

## Build and test

Requirements: Windows 11, Rust (stable, MSVC), .NET 10 SDK.

```powershell
cd engine; cargo test --release          # hook logic, bezier, config, sound sanity
cd ..; .\build.ps1                       # builds engine + app into dist\Hyprdows
.\dist\Hyprdows\hyprdows-engine.exe --selftest   # real animated switches on your screen, don't touch anything meanwhile
.\installer\build.ps1                    # dist\Hyprdows-Setup.exe, needs Inno Setup 6
```

Handy environment variables: `HYPRDOWS_CONFIG_DIR` (use a separate config/log folder), `HYPRDOWS_RECORD=1` (leave the animation overlay visible to screen recorders and never touch the autostart entry).

A ready-made GitHub Actions workflow (engine tests + app build) is in `docs/ci.yml.example`; move it to `.github/workflows/ci.yml` to enable CI.

The website (`website/`, Next.js) needs Node 24 and pnpm: `cd website; pnpm install; pnpm dev`. Its clips are drawn by the engine: `python tools/make_clips.py --web website/public/clips carousels` (also `transitions`, `overview`, `hero`; needs Pillow, ffmpeg and a release build of the engine). The programs in them are drawn in `tools/windows/windows.html`. Pushes to `main` publish it.

## Guidelines

- Keep the keyboard hook callback tiny: no I/O, no locks that can block (`try_lock`), hand work to the worker through the channel. Windows silently removes slow low-level hooks.
- Never share one synchronous pipe handle between a reader and a writer thread. See `engine/src/ipc.rs`.
- Add a unit test for pure logic. For anything touching the shell or the GPU, describe how you verified it in the PR.
- The virtual desktop COM interfaces are undocumented; changes to the vtable slots in `engine/src/vd.rs` should cite the source (for example MScholtes/VirtualDesktop).

## Reporting bugs

Open an issue with the template. Please include your Windows build (`winver`) and the last lines of `%APPDATA%\Hyprdows\engine.log`, and check the log for anything private before pasting.
