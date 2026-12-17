# Openotch

A notch overlay for Windows 10 and 11, written in Rust.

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
  Material 3 Expressive, Haze floating sheets and the Nthing capsule.
- Full Start, All apps, Search, Quick Settings, notification centre with month
  calendar, power menu, overflow and menus across the four taskbar themes.
- Two silhouettes: a 220 x 28 bar flush with the top edge, or a 132 x 30
  floating island. Both open into the same 500 x 250 panel.
- Timer with a 25 minute ring, start/pause and reset.
- Clipboard history for text and images, with pinning, filters and copy-back.
- Now playing from any Windows media app: cover art, transport, progress and
  drag-to-seek.
- System tiles for CPU, memory and battery.
- Controls for volume, display brightness, Wi-Fi and Bluetooth.
- Calculator with an on-screen keypad.
- Settings window with search, a live notch preview, appearance, motion, media,
  clipboard, accessibility and advanced pages.
- Black, Graphite and translucent Glass surfaces; accents follow Windows.
- Tray icon, `Ctrl + Alt + N`, launch at login, top-strip reservation, capture
  exclusion and fullscreen hiding.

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