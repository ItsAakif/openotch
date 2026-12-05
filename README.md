# Openotch

Openotch is an open-source Windows notch overlay: a small shape at the top edge
that opens into tools, media, clipboard, files and system controls.

This repository contains **code only**. Research, design and agent context live
one level up and are deliberately not part of this repository:

| Path | Purpose |
|---|---|
| `../research/` | Evidence: Fenn/NotchPixel/QNotch/NotchX analysis, pinned source checkouts, extracted strings, the archived prototype |
| `../docs/` | Canonical product docs: design language, architecture, roadmap, ADRs, standards |
| `../Inspo/` | Reference screenshots |
| `../AGENTS.md` | Rules every agent and contributor must follow |
| `../.opencode/skills/` | Rust, Rune and design skills |

## Status

Pre-alpha, Stage 22. The shell has a gradient rim, density-aware type scale, full-width icon rail, tinted tiles, stacked empty states and neutral switches. The settings window uses the reference row grammar: wordmark header, uppercase sections, bold titles with descriptions, segmented pills, iOS-like switches and hairline separators. Stateful accents follow the Windows accent colour, with cyan as the headless fallback. Settings can place the notch on the primary display, the first secondary display, or follow the cursor; Secondary is disabled when there is no second display. The open panel uses the measured NotchPixel/Fenn grammar: a 34 pt icon rail with a selected dot, a content band and a footer tray instead of one raised card, a rim plus inner band instead of a lip, vertical body gradients, a cyan timer ring, tinted system/control tiles, media art/progress, and a calculator keypad. The open panel adds a Calculator tab with an on-screen keypad; arithmetic is live-proven (1 + 2 = 3). Settings includes Black, Graphite and Glass surface presets; Glass is translucent, not blurred. An optional Reserve top space setting shifts the Windows work area below the notch using the AppBar API. The release build is a GUI-subsystem exe with a PerMonitorV2 manifest, icon, version metadata and a Windows CI workflow. Geist typography, icon tabs and AccessKit roles/names are in; the 500x250 panel is unchanged. The Controls tab reads the real endpoint volume and mute state and can change both. Only one live instance runs; Settings has a Launch at login toggle that writes the current user Run entry. The open panel has Timer, Clipboard, Media and System tabs. System shows CPU, memory and battery; Media shows the current Windows session. Both silhouettes work, the collapsed bar carries the real local clock, and the shape is persisted. A tray icon and `Ctrl+Alt+N` show or hide the notch; the tray menu can quit.

- **Notch**: 220 x 28 collapsed, flush with the top edge, square top corners,
  14 pt bottom corners; opens to 500 x 250.
- **Island**: 132 x 30 rounded pill 6 pt below the edge; opens to 500 x 250.

A separate 520 x 468 settings window opens from the tray or the open panel. The notch hides while a fullscreen app or video is foreground and returns only if you had not hidden it. Hover opens after 120 ms, leaving collapses after 250 ms, and a click pins the
panel. Only the shape is an input region; every click outside it passes through
to the desktop. Tray and hotkey are live-proven; the full-display overlay has no
taskbar entry and no focus steal. Visual hover/click gestures, Windows 10 and
the remaining DPI scales are still manual rows in `../docs/compat-matrix.md`.

## Workspace

```text
app/
  crates/
    ui/           Rune facade (only crate naming rune) + design tokens
    platform/     local clock, JSON store, foreground/fullscreen watcher
    shell/        shapes, timer, clipboard, media, system, controls, visibility, clock poll, view, tests`nassets/fonts/  Geist + Geist Mono (OFL)
  apps/
    openotch/     composition root: live overlay + headless export path
  shots/          headless evidence for all four shape/visibility states
  Cargo.toml      workspace, pinned Rune, patch table, lints
  Cargo.lock
```

Planned next: settings persistence and the settings window, then tray, hotkeys
and fullscreen hardening. Dependency direction stays one-way:
`app -> shell/slices -> ui/platform -> kernel`.

## Build and check

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Live: starts as the Notch; --island starts as the floating island
cargo run -p openotch
cargo run -p openotch -- --island

# Headless evidence
cargo run -p openotch -- --snap shots/notch-collapsed.png --scene notch-collapsed
cargo run -p openotch -- --snap shots/notch-open.png --scene notch-open
cargo run -p openotch -- --snap shots/island-collapsed.png --scene island-collapsed
cargo run -p openotch -- --snap shots/island-open.png --scene island-open
```

The toolchain is pinned to `1.99.1`. Rune is pinned to
`d4cf8549d68d77c4284bbb34b0301ebc350f2984`; the workspace repeats Rune's
`[patch.crates-io]` table at the same revision.

## Licence

MIT. See `LICENSE`.