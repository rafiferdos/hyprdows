# Configuration reference

Settings live in `%APPDATA%\Hyprdows\config.json` (override the folder with the `HYPRDOWS_CONFIG_DIR` environment variable). The app edits this file; the engine reloads it within a second of any change, so you can also edit it by hand. Missing keys fall back to their defaults.

| Key | Default | Meaning |
|---|---|---|
| `engine_enabled` | `true` | `false` hands every shortcut back to Windows |
| `workspace_style` | `"windows"` | `"hyprland"`: apps of every workspace on the taskbar and in Alt+Tab, the taskbar stands still, the `overview` shortcut is active |
| `overview.layout` | `"orbit"` | `orbit` or `grid` |
| `overview.animation` | `"zoom"` | `zoom`, `cascade`, `float`, `fade` |
| `overview.duration_ms` | `420` | Time to open (40–3000); closing is a little faster |
| `overview.curve` | `"hyprland"` | One of the curves below, except `custom` |
| `overview.live` | `true` | Windows keep moving in the overview; `false` = one picture of each |
| `carousel.style` | `"ring"` | `ring`, `covers`, `tunnel`, `fan`, `deck`, `helix`, `globe`, `vortex`, `constellation`, `ferris`, `panorama`, `gallery`, `domino`. For Alt+Tab and Win+Tab twice |
| `carousel.alt_tab` | `false` | Alt+Tab opens the carousel instead of Windows' own switcher |
| `carousel.all_workspaces` | `true` | Alt+Tab shows the windows of every workspace; `false` = only the current one |
| `carousel.speed` | `1` | 0.5–2 |
| `carousel.depth` | `1` | How far it reaches into the distance, 0.3–1.6 |
| `carousel.reflections` | `true` | Mirror images on the floor, for the carousels that have one |
| `carousel.own_sound` | `true` | Every carousel has its own sound; `false` = `sound.pack`. Silent if `sound.pack` is `off` |
| `desktops` | `9` | Highest N bound to Win+N (1–9) |
| `back_and_forth` | `true` | Win+N on the current desktop jumps to the previous one |
| `smart_focus` | `true` | Focus a window on the new desktop after switching |
| `follow_on_move` | `true` | Win+Shift+N also switches to desktop N |
| `create_on_demand` | `true` | Create missing desktops up to N |
| `skip_anim_fullscreen` | `true` | Use Windows' own switch when a fullscreen app is in front |
| `onboarded` | `false` | The setup check has been completed |
| `popup` | `false` | Show the desktop number and name in the middle of the screen after a switch |
| `wheel` | `true` | Win + mouse wheel switches desktops |
| `rules` | `{}` | `{"slack.exe": 4}`: new windows of that program go to desktop 4 |
| `autostart` | `true` | Start the engine at sign-in (HKCU `Run`) |
| `animation.mode` | `"hyprdows"` | `"hyprdows"` (GPU transitions), `"native"`, `"off"` |
| `animation.style` | `"slide"` | `slide`, `slidevert`, `glide`, `glidevert`, `fade`, `slidefade`, `parallax`, `zoom`, `curtain`, `cards`, `iris`, `whip`, `cube`, `liquid`, `ripple`, `glass` |
| `animation.duration_ms` | `320` | Base time for one desktop (40–3000) |
| `animation.curve` | `"hyprland"` | `hyprland`, `snappy`, `smooth`, `cinematic`, `glide`, `overshoot`, `spring`, `bounce`, `anticipate`, `linear`, or `custom` to use `bezier` |
| `animation.bezier` | `[0.23, 1, 0.32, 1]` | Your own curve: control points `x1, y1, x2, y2`; y may overshoot |
| `animation.distance_scale` | `0.35` | Extra duration per desktop passed (fraction of `duration_ms`) |
| `animation.pass_through` | `true` | Show intermediate desktops flying past; `false` = one direct slide. Only the slides, the glides, `cards` and `cube` do this |
| `sound.pack` | `"detent"` | `detent`, `glass`, `air`, `pebble`, `swoosh`, `deep`, `key`, `wood`, `switch`, `paper`, `droplet`, `notes` or `off` |
| `sound.volume` | `0.45` | 0–1, perceptual curve |
| `sound.pitch` | `0` | Semitones, shifts the whole pack |
| `sound.ticks` | `true` | One tick per desktop passed (off = only the landing sound) |
| `sound.pan` | `true` | Sounds move with the direction of travel |
| `shortcuts` | see below | List of `{ "action": ..., "keys": ... }` |
| `launch` | `{}` | `{"2": "msedge.exe"}`: command started when you switch to an empty desktop 2 |
| `theme` | `"system"` | App only: `system`, `light`, `dark` |

## Shortcuts

Actions: `goto:N`, `move:N`, `last`, `pin`, `next`, `prev`, `scratch`, `scratch_set`, `overview` (only in Hyprland style). Empty `keys` turns a shortcut off. Keys are `Modifier+Modifier+Key`, for example `Win+Shift+3`.

- Modifiers: `Win`, `Shift`, `Ctrl`, `Alt`
- Keys: `0`–`9`, `A`–`Z`, `F1`–`F24`, `Left`, `Right`, `Up`, `Down`, `Tab`, `Space`, `Enter`, `Escape`, `Grave`, `Minus`, `Equals`, `Comma`, `Period`, `Slash`, `Semicolon`, `Quote`, `LBracket`, `RBracket`, `Backslash`

Hyprdows only claims the exact modifier set you write, so `Win+1` does not fire for `Win+Shift+1`, and other tools' `Ctrl+Win` or `Alt+Win` shortcuts keep working.

Defaults: `Win+1…9` (go), `Win+Shift+1…9` (move window), `Win+Grave` (last), `Win+Shift+P` (pin), `Win+Shift+Left/Right` (previous/next), `Win+Shift+X` (mark scratchpad), `Win+Shift+Grave` (show/minimize scratchpad), `Win+Tab` (overview).

## Environment variables

| Variable | Effect |
|---|---|
| `HYPRDOWS_CONFIG_DIR` | Use this folder for `config.json` and `engine.log` (app and engine) |
| `HYPRDOWS_RECORD=1` | Engine only: leave the animation overlay visible to screen recorders and never write the autostart entry |

## Files

- `config.json`: settings
- `taskbar-backup.json`: exists while Hyprland style is on. The two Windows settings it changed, as they were before
- `engine.log` (rotates to `engine.log.old` at 1 MB): timestamped engine activity. A Win+key press is logged with the modifiers seen and the action chosen, only while Win is held.
