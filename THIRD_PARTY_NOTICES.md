# Third-party notices

Openotch's icon catalogue bundles glyphs from the two Apache-2.0 sources below,
and the app embeds the three fonts listed under Bundled fonts.
The two identity marks in `crates/ui/src/icons.rs` (`WORDMARK`, `WINDOWS`) are
original Openotch drawings and are not from either source. The project's own
licence is in `LICENSE`.

The full Apache License, Version 2.0 text for both sources is in
`LICENSE-APACHE-2.0` (exact copy of the `google/material-design-icons`
`LICENSE` file at the pinned commit: 11,357 bytes, SHA-256
`58d1e17ffe5109a7ae296caafcadfdbe6a7d176f0bc4ab01e12a689b0499d8bd`).

## Google Material Symbols Rounded

- Source: Google Material Symbols Rounded,
  [`google/material-design-icons`](https://github.com/google/material-design-icons),
  commit `10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7`.
- Copyright: Google LLC.
- Licence: Apache License, Version 2.0 (see `LICENSE-APACHE-2.0`).
- Files used (paths relative to the repository root):
  `symbols/web/<symbol>/materialsymbolsrounded/<symbol>_24px.svg` (fill0,
  weight 400) for:
  `add`, `airplanemode_active`, `accessibility_new`, `battery_android_alert`, `battery_android_bolt`, `battery_android_full`, `battery_android_question`, `bedtime`, `bluetooth`, `bluetooth_connected`, `brightness_high`, `calculate`, `calendar_month`, `call`, `cast`, `chevron_left`, `chevron_right`, `content_copy`, `description`, `download`, `expand_more`, `folder`, `grid_view`, `headphones`, `language`, `lock`, `memory`, `mic`, `monitoring`, `more_horiz`, `music_note`, `network_wifi`, `nightlight`, `notifications`, `notifications_active`, `notifications_off`, `pause`, `person`, `photo_camera`, `play_arrow`, `power_settings_new`, `push_pin`, `restart_alt`, `schedule`, `search`, `send`, `settings`, `settings_ethernet`, `skip_next`, `skip_previous`, `speed`, `timer`, `tune`, `volume_down`, `volume_off`, `volume_up`, `wifi`, `wifi_off`.
- Fill1 files (`<symbol>_fill1_24px.svg`, weight 400) for:
  `bedtime`, `brightness_high`, `nightlight`, `volume_down`, `volume_off`, `volume_up`.
- On-state overrides: at the pinned commit `wifi_fill1_24px.svg` is
  byte-identical to `wifi_24px.svg` and `bluetooth_fill1_24px.svg` is
  byte-identical to `bluetooth_24px.svg`. The catalogue's `WIFI_FILLED` const
  (icon name `openotch-ms-network_wifi`) therefore uses
  `network_wifi_24px.svg` (fill0) as the solid fan on state, and
  `BLUETOOTH_FILLED` (icon name `openotch-ms-bluetooth_connected`) uses
  `bluetooth_connected_24px.svg` (fill0) as the connected on state. `WIFI` and
  `BLUETOOTH` keep the `wifi` and `bluetooth` outline symbols.
- Modifications: each SVG's single `<path d="...">` was extracted to a Rust
  `const` and wrapped as
  `<svg viewBox="0 -960 960 960"><path fill="currentColor" d="..."/></svg>`;
  `fill="currentColor"` was added so the element's colour applies. The
  upstream `xmlns`, `height` and `width` attributes are not copied. One
  source file, `push_pin_24px.svg`, ships at the pinned commit as a legacy
  24-grid asset without a `viewBox`; its path was scaled 40x and shifted by
  `-960` on the y axis onto the 960 grid so it renders with the same family.
  No other geometry was changed.
- No endorsement: Google LLC does not sponsor or endorse Openotch or this use
  of Material Symbols. The Material Symbols name is used only for attribution;
  Openotch UI copy never names Google, Android or Material You.

## Android Open Source Project (AOSP) `ic_hotspot`

- Source file: `packages/SystemUI/res/drawable/ic_hotspot.xml` from
  [`aosp-mirror/platform_frameworks_base`](https://github.com/aosp-mirror/platform_frameworks_base),
  commit `ad29e938d4976913a62f9c01713583e5b4c278b2`.
- Copyright: Copyright (C) 2017 The Android Open Source Project.
- Licence: Apache License, Version 2.0 (the source file carries the standard
  Apache-2.0 header; see `LICENSE-APACHE-2.0`). The upstream frameworks_base
  `NOTICE` at the same commit (18,182 bytes) is included verbatim as
  `NOTICE-AOSP` alongside this file, per Apache-2.0 section 4(d); its Android
  Code notice reads "Copyright 2005-2008 The Android Open Source Project".
- Modifications: the single `android:pathData` string was extracted to a Rust
  `const` on its original 24 grid (`view: 24.0`),
  `android:fillColor="#FFFFFF"` was replaced with `fill="currentColor"`, and
  the icon name is `openotch-aosp-ic_hotspot`. The vector's 18dp width/height
  and XML/vector wrapper are not copied.
- No endorsement: The Android Open Source Project does not sponsor or endorse
  Openotch.

## PixelPerch (design adaptation)

- Source: PixelPerch by Rover1218 (MIT), <https://github.com/Rover1218/PixelPerch>;
  reference checkout used for study: `src/taskbar/launcher/{draw,layout,scenery,apps}.rs`,
  `src/search/panel.rs`, `src/render/{image,panes,sheet}.rs` and
  `docs/pictures/{start,search,dock-search}.png`.
- Copyright: Copyright (c) 2026 Rover1218.
- Licence: MIT License (reproduced below).
- Use: Openotch's Haze theme Start panel (`crates/shell/src/taskbar/start/haze.rs`)
  and Haze HyperSearch overlay (`crates/shell/src/search/overlay_view.rs`) adapt
  PixelPerch's layout, card geometry, palette and selection treatment, and port
  its icon-shade colour derivation (`accent_from_pixels`/`shade_of`) to Rust.
  No PixelPerch assets, fonts, icons or screenshots are copied; every Openotch
  colour lives in local tokens and every asset is Openotch's own.

```text
MIT License

Copyright (c) 2026 Rover1218

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
## Bundled fonts

Three typefaces are embedded in the app binary:

- **Geist** and **Geist Mono** - Copyright (c) 2023 Vercel, in collaboration
  with basement.studio. Licensed under the SIL Open Font License, Version 1.1;
  the full licence text is in `assets/fonts/geist-OFL.txt`. The bundled files
  are `assets/fonts/geist.ttf` and `assets/fonts/geist-mono.ttf`.
- **dotmatrix.otf** - family "Nothing Font (5x7)". Supplied by the Openotch
  project owner, who states it is free for any use. No separate licence text
  was provided; `assets/fonts/dotmatrix-NOTICE.txt` records that statement
  only and does not restate or invent a licence.

`assets/fonts/doto.ttf` is an unused reference asset retained with its licence
text `assets/fonts/doto-OFL.txt` (Copyright 2024 The Doto Project Authors,
SIL Open Font License 1.1); it is not embedded in the app.

## Removed third-party notice

The former `crates/ui/src/icons_material.rs` carried outline paths derived
from the MIT-licensed kubai-icons set (Copyright (c) 2026 Kubai087 and the
Kubai Icons contributors). These paths and that MIT notice have been removed;
no kubai-icons code or assets remain in the icon catalogue.
