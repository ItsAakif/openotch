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

Pre-alpha, Stage 3. Both silhouettes work, and the collapsed bar now carries the real local 12-hour clock on a minute-aligned timer. The clock is read through `openotch-platform` and stays deterministic in headless snapshots.

- **Notch**: 220 x 28 collapsed, flush with the top edge, square top corners,`n  14 pt bottom corners; opens to 500 x 250.
- **Island**: 132 x 30 rounded pill 6 pt below the edge; opens to 500 x 250.

Hover opens after 120 ms, leaving collapses after 250 ms, and a click pins the
panel. Only the shape is an input region; every click outside it passes through
to the desktop. The live probe confirms the full-display overlay styles, no
taskbar entry and no focus steal. Visual hover/click gestures, Windows 10 and
the remaining DPI scales are still manual rows in `../docs/compat-matrix.md`.

## Workspace

```text
app/
  crates/
    ui/           Rune facade (only crate naming rune) + design tokens
    platform/     local clock; settings/store ports next
    shell/        shapes, visibility, metrics, pure step, clock poll, view, tests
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

MIT. See `LICENSE`. No code, assets or strings from Fenn or NotchPixel are
included; see `../reference/README.md` for the legal boundary.