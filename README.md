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

Pre-alpha. The macroquad prototype is archived at `../research/prototype/`; it
is a behaviour oracle and a PNG reference, not the foundation. The production
workspace is created after ADR-0001 (UI stack) is accepted and the Stage 0
overlay spike passes. No production code is committed before that gate on
purpose.

## Target shape: vertical slices

Every feature is an end-to-end slice that owns its state, settings, view,
platform port and tests. Shared code exists only where sharing is proven.

```text
app/
├─ crates/
│  ├─ kernel/       ids, geometry, time, events, config IO, errors
│  ├─ platform/     Win32/WinRT adapters + fake platform for tests
│  ├─ ui/           Rune facade, tokens, primitives, motion, fonts, icons
│  └─ shell/        stage host, phase machine, router, tab registry, settings window
├─ slices/
│  ├─ clock/  media/  timer/  clipboard/  shelf/  notes/  controls/
├─ apps/
│  └─ openotch/     composition root + --snap/--tree/--self-test/--measure
└─ design/
   └─ tokens.toml   single source of truth for colour, type, space, radius, motion
```

Dependency direction is one-way: `app -> shell/slices -> ui/platform -> kernel`.
A slice never imports another slice; cross-slice traffic is a typed event in
`kernel`. See `../docs/architecture.md` for the contract.

## Build and check (after scaffold)

```powershell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p openotch -- --snap shots/collapsed.png --state collapsed
cargo run -p openotch -- --self-test shots/self-test.json
```

The toolchain is pinned to `1.99.1` in `rust-toolchain.toml`.

## Licence

MIT. See `LICENSE`. No code, assets or strings from Fenn or NotchPixel are
included; see `../reference/README.md` for the legal boundary.