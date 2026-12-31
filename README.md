<p align="center">
  <img src="assets/brand/readme-header.svg" alt="Openotch - a native Rust notch overlay and taskbar replacement for Windows 10 and 11" width="100%">
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-2ea44f?style=flat-square"></a>
  <img alt="Rust 1.99.1" src="https://img.shields.io/badge/rust-1.99.1-orange?style=flat-square">
  <img alt="Platform: Windows 10 / 11" src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4?style=flat-square">
  <img alt="UI: Rune" src="https://img.shields.io/badge/UI-Rune-8b5cf6?style=flat-square">
</p>

**Openotch** is an open-source (MIT) notch overlay and Windows taskbar replacement, written in native Rust. It builds a physical-feeling notch at the top of your screen that opens into a full control surface with a spring, and it can replace the Windows taskbar with one of four hand-built themes: **iOS**, **Material 3 Expressive**, **Haze** and **Nothing**. Everything runs locally: no account, no telemetry, no cloud dependency, no .NET or Electron runtime.

---

## Table of contents

- [Highlights](#highlights)
- [Screenshots](#screenshots)
  - [Taskbar themes](#taskbar-themes)
  - [Notch panels](#notch-panels)
  - [HyperSearch](#hypersearch)
  - [Settings](#settings)
- [Features](#features)
- [Themes and design language](#themes-and-design-language)
- [Extras](#extras)
- [Install](#install)
- [Releases](#releases)
- [Keyboard and controls](#keyboard-and-controls)
- [Build from source](#build-from-source)
- [Architecture](#architecture)
- [Privacy, performance and accessibility](#privacy-performance-and-accessibility)
- [Memory footprint](#memory-footprint)
- [Testing and quality gates](#testing-and-quality-gates)
- [Known limits](#known-limits)
- [Credits and licence](#credits-and-licence)

---

## Highlights

- **A real notch for Windows** - two silhouettes: a flush top-edge bar or a floating island, both opening into the same panel. Hover opens it; leaving collapses it with a spring. `Ctrl + Alt + N` closes and snoozes it.
- **Replace the Windows taskbar** - a width-driven dock in four themes (iOS, Material 3 Expressive, Haze, Nothing) with real app icons, running indicators, Start, search, quick settings, notification centre with calendar, power menu, app menus, previews, tray icons and auto-hide.
- **Frosted glass, done natively** - per-theme glass recipes (tint, gradient, rim, sheen, shadow) rendered by Rune, with host backdrop blur where Windows supports it. No grain, no forced colour cast; accents follow the live theme/accent rules.
- **Full notch panel suite** - Media, Controls (volume, brightness, Wi-Fi, Bluetooth), System (CPU, memory, battery), Timer, Calculator, Apps, Links, Notifications, Calls, File Shelf, Clipboard history and an optional Capture tab.
- **HyperSearch** - `Alt + Space` opens a floating search overlay with fuzzy apps, indexed files, built-in actions and quick commands (math, units, web, GitHub, YouTube).
- **File Shelf and Clipboard** - drag files onto the notch, drag them back out; clipboard history for text and images with pinning, filters, copy-back and drag-out.
- **One settings window** - searchable, borderless, with a live preview, appearance, motion, media, panels, taskbar, search, clipboard, extras, accessibility and advanced pages.
- **Small and quiet** - one static-CRT `Openotch.exe` (about 42 MB, no Visual C++ runtime), 1900+ unit tests, zero frames presented while idle.

---

## Screenshots

Every image is a real headless render from the test suite (`shots/`, 394 baselines) and opens full size when clicked. Unless noted, the notch screenshots show the default iOS skin.

### Taskbar themes

Openotch replaces the Windows taskbar with three floating islands (start/search, apps, tray) or one capsule, depending on the theme.

| Theme | Dock | Start | Quick settings |
|---|---|---|---|
| **iOS** - glass floor split into three floating islands | [![iOS dock](shots/taskbar-islands.png)](shots/taskbar-islands.png) | [![iOS Start](shots/taskbar-islands-start.png)](shots/taskbar-islands-start.png) | [![iOS quick settings](shots/taskbar-islands-control.png)](shots/taskbar-islands-control.png) |
| **Material 3 Expressive** - neutral glass plates, tonal active states | [![Material dock](shots/taskbar-material-islands.png)](shots/taskbar-material-islands.png) | [![Material Start](shots/taskbar-material-islands-start.png)](shots/taskbar-material-islands-start.png) | [![Material quick settings](shots/taskbar-material-islands-control.png)](shots/taskbar-material-islands-control.png) |
| **Haze** - PixelPerch-inspired frosted glass sheets | [![Haze dock](shots/taskbar-haze-islands.png)](shots/taskbar-haze-islands.png) | [![Haze Start](shots/taskbar-haze-islands-start.png)](shots/taskbar-haze-islands-start.png) | [![Haze quick settings](shots/taskbar-haze-islands-control.png)](shots/taskbar-haze-islands-control.png) |
| **Nothing** - monochrome capsule, dot-matrix display, red only for state | [![Nothing dock](shots/taskbar-nothing.png)](shots/taskbar-nothing.png) | [![Nothing Start](shots/taskbar-nothing-start.png)](shots/taskbar-nothing-start.png) | [![Nothing quick settings](shots/taskbar-nothing-control.png)](shots/taskbar-nothing-control.png) |

### Notch panels

| | | |
|---|---|---|
| [![Collapsed notch](shots/notch-collapsed.png)](shots/notch-collapsed.png) **Collapsed** | [![Open notch](shots/notch-open.png)](shots/notch-open.png) **Open notch** | [![Island](shots/island-open.png)](shots/island-open.png) **Floating island** |
| [![Media playing](shots/notch-media-playing.png)](shots/notch-media-playing.png) **Now playing** | [![Controls](shots/notch-controls-bright.png)](shots/notch-controls-bright.png) **Controls** | [![System](shots/notch-system.png)](shots/notch-system.png) **System** |
| [![Shelf files](shots/notch-shelf-files.png)](shots/notch-shelf-files.png) **File Shelf** | [![Shelf tiles](shots/notch-shelf-redesign.png)](shots/notch-shelf-redesign.png) **Shelf tiles** | [![Clipboard](shots/notch-clipboard-redesign.png)](shots/notch-clipboard-redesign.png) **Clipboard history** |
| [![Notifications](shots/notch-notifications.png)](shots/notch-notifications.png) **Notifications** | [![Calculator](shots/notch-calc.png)](shots/notch-calc.png) **Calculator** | [![Capture](shots/notch-capture-panel.png)](shots/notch-capture-panel.png) **Capture (optional)** |

The same panels are themed to match each taskbar theme:

| | | |
|---|---|---|
| [![Haze media](shots/notch-media-playing-haze.png)](shots/notch-media-playing-haze.png) **Haze media** | [![Haze controls](shots/notch-controls-haze.png)](shots/notch-controls-haze.png) **Haze controls** | [![Haze Links](shots/notch-links-haze.png)](shots/notch-links-haze.png) **Haze Links** |
| [![Material media](shots/notch-media-playing-material.png)](shots/notch-media-playing-material.png) **Material media** | [![Material controls](shots/notch-controls-material.png)](shots/notch-controls-material.png) **Material controls** | [![Material shelf](shots/notch-shelf-files-material.png)](shots/notch-shelf-files-material.png) **Material shelf** |
| [![Nothing media](shots/notch-media-playing-nothing.png)](shots/notch-media-playing-nothing.png) **Nothing media** | [![Nothing controls](shots/notch-controls-nothing.png)](shots/notch-controls-nothing.png) **Nothing controls** | [![Nothing calculator](shots/notch-calc-nothing.png)](shots/notch-calc-nothing.png) **Nothing calculator** |

### HyperSearch

| iOS | Material | Haze | Nothing |
|---|---|---|---|
| [![iOS HyperSearch](shots/hypersearch-results.png)](shots/hypersearch-results.png) | [![Material HyperSearch](shots/hypersearch-material-results.png)](shots/hypersearch-material-results.png) | [![Haze HyperSearch](shots/hypersearch-haze-results.png)](shots/hypersearch-haze-results.png) | [![Nothing HyperSearch](shots/hypersearch-nothing-results.png)](shots/hypersearch-nothing-results.png) |

### Settings

| | | |
|---|---|---|
| [![General](shots/settings-general.png)](shots/settings-general.png) **General** | [![Appearance](shots/settings-appearance.png)](shots/settings-appearance.png) **Appearance** | [![Taskbar](shots/settings-taskbar.png)](shots/settings-taskbar.png) **Taskbar** |
| [![Panels](shots/settings-panels.png)](shots/settings-panels.png) **Panels** | [![Extras](shots/settings-extras.png)](shots/settings-extras.png) **Extras** | [![About](shots/settings-about.png)](shots/settings-about.png) **About** |

---

## Features

### Notch overlay

- **Two silhouettes**: a flush top-edge notch (square top, rounded bottom) or a floating island, both opening into the same 500 x 250 panel. Hover opens at the top edge; leaving collapses after a configurable delay.
- **Themed panels**: Media, Controls, System, Timer, Calculator, Apps, Links, Notifications, Calls, File Shelf, Clipboard and Capture, each matching the active theme.
- **Now playing**: cover art, title, artist, transport controls, progress bar with drag-to-seek, from any Windows media app.
- **Controls**: volume slider with mute, display brightness, Wi-Fi and Bluetooth toggles with sub-menus, output device row, quick tiles, real radio state and honest `Unavailable` states.
- **System**: CPU, memory and battery tiles; an optional Memory & storage panel with clean-RAM, auto-clean threshold and a temp/cache cleaner (gated extra).
- **File Shelf**: drag files from Explorer onto the notch (the whole notch is a drop target) and drag them back out; dropped files persist across restarts. Optional 5-tile paged layout and clipboard tab.
- **Clipboard history**: text and images with pinning, All / Text / Images / Snippets filters, copy-back, drag-out and Clear.
- **Calculator**: full keypad with a themed neutral-glass key layout.
- **Timer**: 25 minute ring with start/pause, reset and minute stepper.
- **Capture** (optional extra): full-screen screenshot saved as PNG into `%LOCALAPPDATA%\Openotch\captures`, 6 quick-launch slots from your saved Links and a recent-captures row. Snip and Record are honestly shown as unavailable.
- **HyperSearch** (`Alt + Space`): floating search pill with a rounded result card, fuzzy apps and indexed files, selected-row accent, action pane (`Tab`), web fallback and quick commands (math/units, YouTube, GitHub, web).
- **Apps and Links**: browse and launch installed apps with search, pin apps, save sites, add/edit links.

### Taskbar replacement

- **Four themes**: iOS, Material 3 Expressive, Haze and Nothing, each with its own dock geometry, typography, panel tokens and glass/tonal treatment.
- **Width-driven dock**: every app that fits shows directly; overflow only when the width runs out. The roster refreshes live as windows open, close or change focus; middle-click or menu can end a task.
- **Three-island / capsule layouts**: start + search, app strip, and tray + clock (or Nothing's single capsule).
- **Start, All apps and Search**: shared layout across themes, real pinned apps, recently added, recent files, avatar/search/gear/power footer.
- **Quick settings**: real Wi-Fi, Bluetooth, airplane, night light, cast, accessibility, volume and brightness controls, battery and clock, per-theme layouts including Haze's PixelPerch-inspired card and tile grid.
- **Notification centre and calendar**: month calendar, notification rows with app icons, per-theme sizing and empty states.
- **Menus, previews, power menu and tray overflow**: jump lists and context menus, hover previews with app-icon fallback, a power menu with confirm-to-restart/shut down, and a compact tray overflow strip.
- **Auto-hide**: the dock hides after leaving and returns when the pointer reaches the screen edge.
- **Safe takeover**: replacing the taskbar uses an app-bar reservation and a backup of the original state; `--restore-taskbar` always restores the Windows taskbar, including on uninstall/upgrade.

### Settings

A single borderless settings window with a draggable title bar and a single custom close button. Searchable, with a live notch preview and pages for General, Appearance, Motion, Media, Panels, Taskbar, Search, Search index, Clipboard, Extras, Accessibility, Advanced and About. Toggles only exist for features that are actually implemented; unfinished extras are marked "coming soon" and forced off.

---

## Themes and design language

| Theme | Character | Dock form | Accent | Glass |
|---|---|---|---|---|
| **iOS** | Apple Liquid Glass: deep blue-black tinted translucent glass, crisp white rim and sheen, soft shadow, white default accent | Three floating glass islands | White (iOS monochrome) or custom | Tint `#0A0C11` @ .48, dark gradient, 28/10% white rim, 8% sheen |
| **Material 3 Expressive** | Neutral glass surfaces, tonal containers, large radii, live teal only for active states | Three neutral glass plates | Material dynamic/accent | Neutral glass `#101010`, Smooth-style rim and two-part shadow, r28 |
| **Haze** | PixelPerch-inspired frosted sheets: compact card grid, pill sliders, soft cards | Three frosted glass sheets | Live accent | Neutral `#1C1C1E` @ .60, white 20/6% rim, 10% sheen |
| **Nothing** | Monochrome, dot-matrix display typography, red only for state, high-contrast capsule | One capsule | Nothing red (state only) | Deep `#0A0A0B` body, 7%/12% surfaces, 14% hairline |

Design principles: tokens only (no raw colours or magic sizes), one-way dependency (`app -> shell -> ui/platform -> kernel`), explicit state machines, no file/network/blocking work on the UI thread, bounded caches and zero frames when idle.

---

## Extras

Optional tools live behind `Extras` in Settings and are all off by default:

| Extra | Status |
|---|---|
| Memory panel, auto-clean RAM + threshold, storage cleaner | Available |
| Shelf tile view, Clipboard categories | Available |
| Wallpaper picker | Available |
| HyperSearch quick commands | Available |
| Capture tools (Screenshot, quick launch slots, recent captures) | Available (Snip/Record not yet) |
| Live wallpaper, system widgets, weather, GitHub, AI usage, media lyrics, to-do, clipboard manager shortcut, Quick Look previews, dock extras | Coming soon (shown disabled) |

---

## Install

### Installer (recommended)

1. Download `Openotch-Setup-0.1.0.exe` from the [latest release](#releases).
2. Run it. It installs per-user into `%LOCALAPPDATA%\Programs\Openotch` - no administrator rights required - and adds a Start Menu shortcut (desktop shortcut optional).
3. Start Openotch from the Start Menu. The notch appears at the top of the screen; enable the taskbar replacement and pick a theme in **Settings > Taskbar**.

Uninstalling runs `Openotch.exe --restore-taskbar` first, so the Windows taskbar is restored before the binary is removed. Upgrading restores the taskbar before replacing the executable.

The binary is unsigned, so Windows SmartScreen may show a warning on first run ("More info" > "Run anyway").

### Portable

`Openotch.exe` from the release page is fully portable (it still writes settings and caches to `%LOCALAPPDATA%\Openotch`). Run it directly:

```powershell
Openotch.exe                 # notch overlay only
Openotch.exe --taskbar       # taskbar replacement (requires --takeover to hide the Windows taskbar)
Openotch.exe --takeover
Openotch.exe --island        # floating island shape
Openotch.exe --settings      # open Settings at launch
Openotch.exe --restore-taskbar
```

Requirements: Windows 10 version 19041 or later / Windows 11, x64. The release uses the static MSVC C runtime, so there is no Visual C++ redistributable to install.

---

## Releases

| Artifact | Size | SHA-256 |
|---|---|---|
| `Openotch.exe` - portable release executable (static CRT) | 43,716,608 bytes (41.69 MiB) | `eae14a12a37126de3998d6043032421e77dd981dbcf8afe5218b78695f14b546` |
| `Openotch-Setup-0.1.0.exe` - per-user Inno Setup installer | 13,073,569 bytes (12.47 MiB) | `47025e6078b0f2310c340fbaef61dbb4619afc4baec9046c30bed069f21cad1d` |

- Latest release: [github.com/ItsAakif/openotch/releases](https://github.com/ItsAakif/openotch/releases) (built from commit `1de18b4`).
- The installer bundles the same `Openotch.exe` and registers the Start Menu shortcut, uninstaller and `--restore-taskbar` hooks.
- Source for this build: `apps/openotch` plus `crates/{shell,platform,ui}` on `main`.
- Release builds are produced with `cargo build --release -p openotch` and `installer/build-installer.ps1` (Inno Setup 6).

---

## Keyboard and controls

| Shortcut / control | Action |
|---|---|
| `Ctrl + Alt + N` | Close and snooze the notch for 35 seconds (or toggle) |
| `Alt + Space` | Open HyperSearch |
| `Win` | Open/close Start (works with auto-hide on during taskbar replacement) |
| `Enter` | Open the selected app/file or confirm |
| `Ctrl + Enter` | Reveal file location in Explorer |
| `Ctrl + Shift + Enter` | Run as administrator (where supported) |
| `Tab` | Switch to the action pane / next focus target |
| `Esc` | Close the current panel, menu or overlay |
| Arrow keys | Move selection in lists, grids and sliders |
| Drag on sliders | Set volume/brightness/seek; `+` / `-` step buttons where shown |
| Drag files onto the notch | Add them to the Shelf and open Shelf > Files |
| Drag clipboard/shelf rows out | Drop into Explorer or another app |
| Right-click taskbar app | App menu (close window, End task, pin, run as administrator) |

---

## Build from source

Toolchain: Rust **1.99.1** (see `rust-toolchain.toml`). The UI layer uses a pinned [Rune](https://github.com/anomalyco/rune) revision declared in `Cargo.toml`.

```powershell
# from the repository root (the app crate lives at the root of this repo)
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p openotch

# run
cargo run -p openotch
cargo run -p openotch -- --island
cargo run -p openotch -- --taskbar --takeover
cargo run -p openotch -- --restore-taskbar
```

Headless render of any scene into a PNG (all `shots/` baselines are produced this way):

```powershell
cargo run -p openotch -- --snap shots/notch-open.png --scene notch-open
cargo run -p openotch -- --snap shots/taskbar-haze-islands-start.png --scene taskbar-haze-islands-start --scale 1
```

Rebuild the brand mark and the installer:

```powershell
powershell -File assets/brand/render-logo.ps1
# copy target\release\openotch.exe to dist\Openotch.exe first
powershell -File installer/build-installer.ps1
```

Workspace layout:

| Path | Role |
|---|---|
| `apps/openotch` | Binary: windows, wiring, CLI flags, workers |
| `crates/shell` | Vertical slices: notch, panels, taskbar themes, settings, search, scenes, state machines |
| `crates/platform` | Win32/WinRT ports behind traits: audio, memory, storage, wallpaper, capture, taskbar takeover, tray, clipboard, search index, media |
| `crates/ui` | Design tokens, glass/slider/components, icons, fonts, theme tables |
| `assets/brand`, `assets/fonts` | Logo source and embedded fonts |
| `shots` | 394 headless render baselines |
| `installer` | Inno Setup script and build script |

---

## Architecture

- **One-way dependencies**: `apps/openotch -> shell -> platform/ui -> kernel`. `platform` holds all OS calls behind traits and returns `Unavailable(reason)` on failure instead of degrading silently; `kernel` has no OS, window or UI dependencies.
- **Vertical slices**: a feature owns its state, settings, view, platform port and tests. Shared code is promoted only after a second consumer exists.
- **Explicit state machines**: hover, pin, drag, tabs, opening and IME are a single `enum State` plus `fn step(state, event) -> Effects`.
- **UI**: Rune elements with token-only styling; no raw hex colours, magic radii or pixel paddings in shared slice code.
- **Concurrency**: no file, network or blocking work on the UI thread; bounded channels, workers and atomic temp+rename persistence.
- **Windows as a port**: DPI (PerMonitorV2), display changes, power/session events, Explorer restarts, non-activating overlays, fullscreen hiding, app-bar takeover with restore, tray, hotkeys and autostart all have documented degradation paths.

---

## Privacy, performance and accessibility

- **Local-first**: no account, no telemetry, no network calls unless you explicitly enable an online extra. Settings, caches, captures, the search index and the taskbar backup stay under `%LOCALAPPDATA%\Openotch`.
- **Idle means zero frames**: `poll` returns true only when visible state changes; no heartbeat, no periodic repaint, no always-on sampling. Memory and storage sampling only runs while its panel is visible.
- **Bounded resources**: one static executable (~42 MB installed), shared services between notch and taskbar, bounded caches by entries and bytes.
- **Accessibility**: roles, labels, focus rings and arrow/Enter/Tab navigation on every control; reduced-motion support; system reduced-transparency fallback.

---

## Memory footprint

A single-machine sample of the release build (`Openotch.exe`, static CRT) compared with Windows' own shell process. `explorer.exe` is the native **Windows File Explorer** and shell (desktop, taskbar, Start and File Explorer windows all run inside it).

Measured on Windows 11, 1920 x 1080 display, Intel UHD integrated graphics, 15.6 GB RAM; Openotch launched with its data folder redirected and sampled 10-12 seconds after launch; `explorer.exe` is the long-running shell process started at login.

| Process | Working set | Private bytes | Threads |
|---|---|---|---|
| Openotch - notch overlay only | 181.8 MB | 142.7 MB | 69 |
| Openotch - notch + taskbar replacement | 158.2 MB + 12.9 MB helper | 123.3 MB + 2.1 MB | 90 + 4 |
| Windows `explorer.exe` (shell + File Explorer) | 81.2 MB | 168.9 MB | 63 |

Reading the numbers honestly:

- **Private memory** (memory that cannot be shared or paged out to another process) is lower for Openotch (about 123-143 MB) than for `explorer.exe` (about 169 MB), even with the full taskbar replacement running.
- **Working set** (physical RAM currently attributed to the process, including shared GPU-backed mappings) is higher for Openotch (about 160-180 MB) than for `explorer.exe` (about 81 MB). Openotch's working set is dominated by its Rune GPU surfaces (the full-display notch overlay and the per-display bar surfaces); GPU dedicated memory is not included in these process figures.
- `explorer.exe` working set grows with open File Explorer windows and shell uptime; the sample above is one machine, one moment, not a benchmark. Openotch keeps some idle periods at zero frames presented, and its memory panel, storage sampling and search indexing only run while their feature is enabled and visible.
## Testing and quality gates

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` are required on every change (CI runs the same on Windows).
- Current suite: **1,910 tests passing** (binary, platform, shell, ui, doc), 2 ignored live-host tests.
- **394 headless render baselines** in `shots/`, including 150% DPI variants, covering every theme, panel, taskbar theme, HyperSearch and settings page.
- Pure unit tests for state machines and geometry; fake-only tests for OS actions (real Win32 paths are exercised live); theme-guard tests enforce token-only shared panel bodies.

---

## Known limits

- **Windows 10/11 only** (x64); the notch and taskbar replacement are Windows-specific by design.
- **Unsigned binary**: SmartScreen may warn on first launch.
- **Exclusive fullscreen** cannot be overlaid; Openotch hides itself and reports it in the UI.
- **Capture**: Screenshot works; Snip and Record are shown as unavailable rather than faked.
- **Send to phone** in the Shelf is shown disabled (no companion app yet).
- **Extras marked coming soon** are disabled and cannot be enabled until their feature ships.
- Host blur (`SystemMaterial::Glass`) depends on Windows 11 transparency effects; where unavailable, the themes fall back to their dense translucent glass tint.
- Live checks on real hardware (host glass, hover/drag, DPI, installer upgrade) are performed manually; the automated suite is headless.

---

## Credits and licence

Openotch is released under the **MIT License** - see [`LICENSE`](LICENSE).

- **Rune** - UI runtime ([anomalyco/rune](https://github.com/anomalyco/rune)), pinned revision in `Cargo.toml`.
- **PixelPerch** (MIT, (c) Rover1218) - Haze layout, glass and component design adapted with attribution; see [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).
- **Material Symbols Rounded** (Apache-2.0, with AOSP `ic_hotspot`) - icon set; see `LICENSE-APACHE-2.0`, `NOTICE-AOSP` and `THIRD_PARTY_NOTICES.md`.
- **Geist and Geist Mono** (SIL OFL 1.1) and the owner-supplied dot-matrix display font - see `assets/fonts/` notices.
- **OpenPixel** and **Smooth** - design references only (ideas, no code or assets copied).
- Thanks to the Rust, Rune and Windows desktop communities.
