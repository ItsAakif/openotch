# Openotch

Openotch is an open-source Windows notch overlay: a small shape at the top edge
that opens into tools, media, clipboard, files and system controls.

This repository contains **code only**. Research, design and agent context live
one level up and are deliberately not part of this repository:

| Path | Purpose |
|---|---|
| `../research/` | Evidence: Fenn/NotchPixel/QNotch/NotchX analysis, pinned source checkouts, extracted strings, the archived prototype |
| `../docs/` | Canonical product docs: features, design language, architecture, ADRs, standards |
| `../Inspo/` | Reference screenshots |
| `../AGENTS.md` | Rules every agent and contributor must follow |
| `../.opencode/skills/` | Rust, Rune and design skills |

## Status

Pre-alpha, Stage 0. The Rune overlay proof is implemented: one full-display
transparent overlay on the primary display, a closed pill and an open panel,
with headless snapshots. The live Windows gate - transparency over a real
desktop, click-through, no-activate, DPI, idle frames and working set - is
**NOT RUN**. ADR-0001 stays Proposed until it passes.

The macroquad prototype is archived at `../research/prototype/`; it is a
behaviour oracle and a PNG reference, not the foundation.

## Implemented workspace

```text
app/
├─ crates/
│  ├─ ui/           Rune facade (only crate naming rune) + design tokens
│  └─ shell/        NotchState, metrics, view, app_spec, unit tests
├─ apps/
│  └─ openotch/     composition root: one primary-display overlay
├─ shots/           headless evidence (collapsed, open)
├─ Cargo.toml       workspace, pinned Rune, patch table, lints
└─ Cargo.lock
```

Planned next: `kernel`, `platform`, and feature slices under `slices/`
(`clock`, `media`, `timer`, `clipboard`, `shelf`, `notes`, `controls`). The
dependency direction stays one-way: `app -> shell/slices -> ui/platform ->
kernel`; a slice never imports another slice.

## Build and check

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Live window (primary display, full-display overlay)
cargo run -p openotch

# Headless evidence
cargo run -p openotch -- --snap shots/stage0-collapsed.png --scene collapsed
cargo run -p openotch -- --snap shots/stage0-open.png --scene open
```

The toolchain is pinned to `1.99.1` in `rust-toolchain.toml`. Rune is pinned to
`d4cf8549d68d77c4284bbb34b0301ebc350f2984`; the workspace repeats Rune's
`[patch.crates-io]` table at the same revision.

## Licence

MIT. See `LICENSE`. No code, assets or strings from Fenn or NotchPixel are
included; see `../reference/README.md` for the legal boundary.
