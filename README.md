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

Pre-alpha, Stage 25. The shell uses the measured NotchPixel/Fenn grammar: a 2 pt
bone rim and 4 pt inner band on the island, a 1 pt dark rim on the notch,
vertical body gradients, a 34 pt full-width rail with six tools, More and the
settings gear, and a content band with a per-tab footer tray instead of one
raised card. The collapsed bar carries the clock, or the album cover with a
progress line when media plays. The 500 x 250 panel has Timer, Clipboard, Media,
System, Controls, Calculator and More: an 88 pt timer ring; text and image
clipboard history with copy-back; SMTC artwork, transport and a draggable
progress bar; CPU, memory and battery tiles; real volume and brightness (the
latter only where the display answers DDC/CI, with the reason otherwise); Wi-Fi
and Bluetooth radios; and the calculator keypad. Settings is a 720 x 560
navigable window with search, seven pages, schema-3 persistence and a live notch
preview. Surfaces are Black, Graphite and translucent Glass; accents follow
Windows with cyan as the headless fallback. Settings covers startup, top-strip
reservation, capture exclusion, display choice, motion, last tool, clock seconds
and clipboard retention. Packaging is a GUI-subsystem exe with a PerMonitorV2
manifest, icon, version metadata and CI. Live checks cover the timer, calculator,
volume and mute, clipboard copy and image capture, media artwork, and radio
toggles; the DPI matrix, Windows 10 and multi-monitor rows remain unexercised.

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