# Openotch

<img src="assets/brand/openotch-logo-256.png" alt="Openotch logo" width="128" height="128" align="right">

A notch overlay for Windows 10 and 11, written in Rust.

## Install

Run `dist/Openotch-Setup-0.1.0.exe` for a per-user install (no administrator
rights required) into `%LOCALAPPDATA%\Programs\Openotch`. It adds a Start
Menu shortcut and an optional desktop shortcut. Uninstalling runs
`Openotch.exe --restore-taskbar` first, so the Windows taskbar is restored
before the binary is removed; upgrading an existing install also restores the
taskbar before replacing the executable.

The release executable uses the static MSVC C runtime (see
`.cargo/config.toml`), so the installer ships a single `Openotch.exe` with no
Visual C++ runtime DLL to install. `dist/Openotch.exe` still works as a
portable build without installing.

To rebuild the installer: build the release app, copy `openotch.exe` to
`dist/Openotch.exe`, then run `powershell -File installer/build-installer.ps1`
(requires Inno Setup 6). The brand mark in `assets/brand/` can be regenerated
with `assets/brand/render-logo.ps1`.

## Screenshots

Click any image to open the full-size render.

| Notch, open | Island, open |
|---|---|
| [![Open notch panel](shots/notch-open.png)](shots/notch-open.png) | [![Open island panel](shots/island-open.png)](shots/island-open.png) |

| Media | Controls |
|---|---|
| [![Media tab](shots/notch-media-playing.png)](shots/notch-media-playing.png) | [![Controls tab](shots/notch-controls-radio.png)](shots/notch-controls-radio.png) |

| Clipboard | Settings |
|---|---|
| [![Clipboard tab](shots/notch-clipboard-images.png)](shots/notch-clipboard-images.png) | [![Settings window](shots/settings-general.png)](shots/settings-general.png) |

## What it does

- Optional Windows taskbar replacement with four themes: the iOS Dock,
  Material 3 Expressive, Haze floating sheets and the Nthing capsule. The dock
  is width-driven: every app that fits shows directly, overflow only when the
  width runs out; the live roster refreshes as windows open, close or change
  focus, and right-click End task terminates the app.
- Tray icons from a `Shell_TrayWnd` host in front of Explorer, with a compact
  icon-only overflow strip behind the chevron (toggle open/closed).
- Full Start, All apps, Search, Quick Settings, notification centre with month
  calendar, power menu, overflow and app menus across all four taskbar themes.
  The Start gear opens Windows Settings; Win opens/closes Start reliably even
  with auto-hide on.
- Two silhouettes: a 220 x 28 bar flush with the top edge, or a 132 x 30
  floating island, both opening into the same 500 x 250 panel. Hover opens at
  the top edge and collapses cleanly after leaving; `Ctrl + Alt + N` closes and
  snoozes the notch for 35 seconds.
- File Shelf: drag files from Explorer onto the shelf (the whole notch is a
  drop field and opens Shelf > Files), then drag them back out to Explorer or
  other apps. Dropped files persist across restarts.
- Focused app previews on hover, with app-icon fallback for minimized or
  no-redirection windows, and HyperSearch (`Alt + Space`) with a shared file
  index, fuzzy app/file results and the bar search entry.
- Timer with a 25 minute ring, start/pause and reset.
- Clipboard history for text and images, with pinning, filters, drag-out and
  copy-back.
- Now playing from any Windows media app: cover art, transport, progress and
  drag-to-seek.
- System tiles for CPU, memory and battery.
- Controls for volume, display brightness, Wi-Fi and Bluetooth.
- Calculator with an on-screen keypad.
- Settings window with search, a live notch preview, appearance, motion, media,
  clipboard, accessibility and advanced pages.
- Black, Graphite and translucent Glass surfaces; accents follow Windows.
- Tray icon, `Ctrl + Alt + N`, launch at login, top-strip reservation, capture
  exclusion, fullscreen hiding for notch and dock, and an auto-hide bar that
  leaves the pointer promptly.
- Memory-conscious: notch overlay uses a bounded top-center GPU surface,
  services are shared between notch and taskbar, the search index shares one
  string set, and icons are sized for the dock (128 px roster, 64 px recent).

## Build and run

```powershell
cargo run -p openotch
cargo run -p openotch -- --island
cargo test --workspace
cargo run -p openotch -- --taskbar --takeover
cargo run -p openotch -- --restore-taskbar
```

Headless renders:

```powershell
cargo run -p openotch -- --snap shots/notch-open.png --scene notch-open
```

Toolchain `1.99.1`. Rune is pinned in `Cargo.toml`.

## Licence

MIT. See `LICENSE`. Icon and font attribution is in `THIRD_PARTY_NOTICES.md`.