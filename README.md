# SATURN 86 — Retro-Futuristic Game Launcher

Offline, portable game library manager and launcher for Windows 10 (LTSC friendly).
Single 5 MB executable, no installer, no runtime, no store logins.

```
dist\SATURN86.exe      <- run this
source\                <- Rust source (egui / eframe, glow OpenGL backend)
screenshots\           <- preview captures
```

## Running

Copy `SATURN86.exe` anywhere writable (e.g. `D:\Games\SATURN86\`) and start it.
Data is stored **next to the exe** in `saturn86_data\library.json` (portable). If that folder is
not writable (e.g. Program Files) it falls back to `%APPDATA%\SATURN86`.

The pixel font is embedded. To use a different terminal font, put a `.ttf`/`.otf` into a
`font\` folder next to the exe — the first one found overrides the built-in font.

Requirements: Windows 10/11 x64 with an OpenGL 2+ capable GPU driver (any normal Intel/AMD/NVIDIA
driver). In a VM with no GPU driver, drop Mesa3D's `opengl32.dll` (llvmpipe) next to the exe.

## Features (per brief)

| Brief item | Where |
|---|---|
| Borderless fullscreen, no resize/restore, custom `_` / `X` controls | top-right of the top bar |
| Custom DOS cursor with idle animation (pixel arrow / block / crosshair) | CONFIG > FX & AUDIO |
| Boot sequence (memory check, uplink handshake, progress bar) | on start, any key skips; toggle in CONFIG > SYSTEM |
| Scanlines, CRT grid, vignette, radar sweep, telemetry wave, blinking LEDs, rotating wireframe planets | FX level FULL / LITE / OFF |
| Dark + Light modes, presets (Nostromo Green, Saturn Amber, Deep Void, Sulaco Olive, Red Alert, Orbital Daylight, Paper Terminal, Lab White) | CONFIG > COLOR SCHEMES |
| Theme customizer (primary, secondary, background, border, text) + save / name / export / import (`.s86theme`) | CONFIG > COLOR SCHEMES |
| Zone 1: sectors (root folders) with game counts, favorites / priority targets | left panel |
| Zone 2: instant search, favorites-only toggle, list with title / year / star | center panel |
| Zone 3: cover (dithered to theme colors or original) or procedural planet, year, playtime HH:MM:SS, launch count, path + OPEN DIR, LAUNCH / EDIT / STAR / REMOVE / HIDE | right panel |
| Recursive auto-scanner with junk filter (unins000, crash reporters, redists, anti-cheat, DirectX, vcredist, …) | + SECTOR, F5 |
| Manual add of a single exe; edit title, year, cover, launch args, pre-launch command | + TARGET / INS, EDIT / E |
| Remove (files untouched) and Hide (ignored on rescans, restorable in CONFIG > IGNORE LIST) | DEL / SHIFT+DEL |
| Session tracking: launch counter + playtime, follows launchers that hand off to another exe in the game folder | automatic |
| Keyboard-only navigation | see F1 |
| Retro sounds (clicks, beeps, launch sweep, optional CRT hum) | CONFIG > FX & AUDIO |
| CPU / RAM / local time telemetry widget | bottom-right |
| Jump to Hyperspace — random unplayed or favorite game | HYPERSPACE button / H |

### Scanner behaviour
* **Best exe per game folder** (default): every subfolder of a sector is one game; the main exe is
  chosen by name match with the folder, size, depth, and penalties for tools/servers/editors/config.
  Steam library roots (`…\SteamLibrary`) are detected and `steamapps\common` is used.
  Category folders (e.g. `Retro Archive\DOS\…`) are descended automatically.
* **Every executable**: lists every non-junk `.exe` (prune with HIDE).
  Switch per sector: right-click a sector > CONFIGURE SECTOR.
* Release year is pre-filled from the exe's PE link timestamp when plausible (shown as `~1999 (EST.)`);
  edit it to make it exact.
* Executables that need administrator rights are launched through the UAC prompt automatically.

### Performance
* Minimized or a game running in the background: no redraws (0% CPU).
* FX FULL: ~30 fps redraw while focused; LITE: 4 fps; OFF: redraw only on input + 2 Hz cursor blink.
* Interface scale 100% / 200% keeps the pixel font perfectly crisp.

## Keyboard

| Key | Action |
|---|---|
| Up/Down, PgUp/PgDn, Home/End | move selection |
| Left/Right | cycle sectors (All / folders / Manual / Favorites) |
| Enter, double-click | launch |
| F | toggle favorite |
| `/` or Ctrl+F | search (Esc clears, Down/Enter returns to list) |
| E / O | edit / open folder |
| Del / Shift+Del | remove / hide |
| Ins | add single exe |
| H | hyperspace (random) |
| F5 | rescan all sectors |
| F1 / F2 | help / configuration |

## Building from source

Native on Windows (rustup, MSVC or GNU toolchain):

```
cd source
cargo build --release
```

Cross-compile from Debian/Ubuntu:

```
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64
cd source
cargo build --release --target x86_64-pc-windows-gnu
```

Output: `target\…\release\saturn86.exe`.
