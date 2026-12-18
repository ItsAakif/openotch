//! Original, neutral fixture app artwork for the headless island scenes.
//!
//! The live path uploads Windows' extracted program icons. A headless scene has
//! no shell to ask, so each fixture app paints its own geometric mark here:
//! 192 x 192 straight-alpha RGBA, a 22% corner radius, 6% inner padding and a
//! one-pixel darker bottom edge, with transparent corners.
//!
//! Nothing here is traced from a proprietary icon set. Every mark is built from
//! plain rounded rects, circles, segments and triangles, and none of them uses
//! text or letters.

use std::sync::OnceLock;

use openotch_platform::taskbar::IconImage;

/// The canvas edge of every painted fixture icon.
pub const ICON_SIZE: u32 = 192;
/// Corner radius of the plate, as a fraction of the canvas edge.
const CORNER_FRACTION: f32 = 0.22;
/// Plate inset from the canvas edge, as a fraction of the canvas edge.
const PADDING_FRACTION: f32 = 0.06;
/// Alpha a plate's bottom edge is darkened by, so the mark sits on a surface.
const EDGE_SHADE: f32 = 0.14;

/// One straight-alpha RGBA byte quad.
type Rgba = [u8; 4];

const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    [r, g, b, 255]
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    [r, g, b, a]
}

/// The Explorer plate: amber, top-lit.
const EXPLORER_TOP: Rgba = rgb(0xF9, 0xC6, 0x5C);
const EXPLORER_BOTTOM: Rgba = rgb(0xDC, 0x98, 0x2B);
const EXPLORER_TAB: Rgba = rgb(0xFF, 0xE0, 0xA0);
const EXPLORER_FACE_TOP: Rgba = rgb(0xFF, 0xD2, 0x7A);
const EXPLORER_FACE_BOTTOM: Rgba = rgb(0xF0, 0xB3, 0x44);

/// The Notepad page: warm white, a grey fold and blue/grey ink.
const PAGE_TOP: Rgba = rgb(0xFB, 0xFA, 0xF6);
const PAGE_BOTTOM: Rgba = rgb(0xE6, 0xE4, 0xDB);
const PAGE_FOLD: Rgba = rgb(0xCD, 0xCA, 0xC0);
const PAGE_TITLE: Rgba = rgb(0x37, 0x74, 0xD0);
const PAGE_RULE: Rgba = rgb(0xB6, 0xB3, 0xA9);

/// The Calculator: charcoal body, warm display, grey keys.
const CALC_TOP: Rgba = rgb(0x39, 0x3C, 0x43);
const CALC_BOTTOM: Rgba = rgb(0x1F, 0x21, 0x26);
const CALC_DISPLAY: Rgba = rgb(0xF2, 0xC2, 0x77);
const CALC_KEY: Rgba = rgb(0x55, 0x5A, 0x64);

/// The Media Player: deep violet with a white play mark.
const MEDIA_TOP: Rgba = rgb(0x5D, 0x40, 0xAB);
const MEDIA_BOTTOM: Rgba = rgb(0x2A, 0x1C, 0x53);
const MEDIA_HALO: Rgba = rgba(0xFF, 0xFF, 0xFF, 0x24);
const MEDIA_PLAY: Rgba = rgb(0xFF, 0xFF, 0xFF);

/// Windows Terminal: near-black with a white prompt.
const TERM_TOP: Rgba = rgb(0x1C, 0x1E, 0x23);
const TERM_BOTTOM: Rgba = rgb(0x0D, 0x0E, 0x10);
const TERM_PROMPT: Rgba = rgb(0xF1, 0xF1, 0xEF);

/// A neutral slate plate for the overflow fixture apps.
const EXTRA_TOP: Rgba = rgb(0x3D, 0x44, 0x52);
const EXTRA_BOTTOM: Rgba = rgb(0x22, 0x27, 0x30);
const EXTRA_MARK: Rgba = rgba(0xFF, 0xFF, 0xFF, 0xE8);

/// One original fixture mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FixtureIcon {
    /// File Explorer: an amber folder.
    Explorer,
    /// Notepad: a white page with a folded corner and ruled lines.
    Notepad,
    /// Calculator: a dark body, a warm display and a 3 x 3 key grid.
    Calculator,
    /// Media Player: a violet body with a play triangle in a soft circle.
    MediaPlayer,
    /// Windows Terminal: a near-black body with a prompt.
    Terminal,
    /// One of the neutral overflow marks, chosen by seed.
    Extra(u8),
}

impl FixtureIcon {
    /// Paint the mark into a new straight-alpha RGBA image.
    pub(super) fn art(self) -> IconImage {
        // Existing marks keep their exact pixels; the shared cache below reuses
        // them for deterministic search-fixture icons without repainting.
        self.paint()
    }

    /// Paint the mark into a fresh straight-alpha RGBA image.
    fn paint(self) -> IconImage {
        let mut canvas = Canvas::new(ICON_SIZE);
        let edge = ICON_SIZE as f32;
        let pad = edge * PADDING_FRACTION;
        let extent = edge - pad * 2.0;
        match self {
            Self::Explorer => canvas.explorer(pad, extent),
            Self::Notepad => canvas.notepad(pad, extent),
            Self::Calculator => canvas.calculator(pad, extent),
            Self::MediaPlayer => canvas.media_player(pad, extent),
            Self::Terminal => canvas.terminal(pad, extent),
            Self::Extra(seed) => canvas.extra(pad, extent, seed),
        }
        canvas.darken_bottom_edge(pad, extent);
        canvas.into_image()
    }
}

/// One deterministic painted mark for a search-fixture app id.
///
/// The mark is chosen by the first alphabetic letter of the app id's leaf, so
/// the synthetic Aurora/Blueprint/Cobalt/Drift/Ember/Fjord apps each get a
/// distinct mark. The marks are painted once per process so headless
/// HyperSearch scenes can prefill an icon book without repainting 192 px images
/// per scene.
pub(crate) fn fixture_app_art(id: &str) -> IconImage {
    const MARKS: [FixtureIcon; 6] = [
        FixtureIcon::Extra(0),
        FixtureIcon::Extra(1),
        FixtureIcon::Extra(2),
        FixtureIcon::Extra(3),
        FixtureIcon::Extra(4),
        FixtureIcon::Extra(5),
    ];
    static ARTS: OnceLock<[IconImage; 6]> = OnceLock::new();
    let leaf = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let first = leaf
        .bytes()
        .find(u8::is_ascii_alphabetic)
        .unwrap_or(b'a')
        .to_ascii_lowercase();
    let index = usize::from(first.saturating_sub(b'a')) % MARKS.len();
    ARTS.get_or_init(|| MARKS.map(FixtureIcon::paint))[index].clone()
}

/// A small straight-alpha painting surface.
struct Canvas {
    size: u32,
    pixels: Vec<u8>,
}

impl Canvas {
    fn new(size: u32) -> Self {
        Self {
            size,
            pixels: vec![0; (size as usize).pow(2) * 4],
        }
    }

    fn into_image(self) -> IconImage {
        IconImage::new(self.size, self.size, self.pixels).unwrap_or_default()
    }

    /// Source-over blend one coverage-weighted colour at one pixel.
    fn blend(&mut self, x: i32, y: i32, colour: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x >= self.size as i32 || y >= self.size as i32 {
            return;
        }
        let coverage = coverage.clamp(0.0, 1.0);
        let src_alpha = f32::from(colour[3]) / 255.0 * coverage;
        if src_alpha <= 0.0 {
            return;
        }
        let offset = ((y as u32 * self.size + x as u32) * 4) as usize;
        let dst = &mut self.pixels[offset..offset + 4];
        let dst_alpha = f32::from(dst[3]) / 255.0;
        let out_alpha = src_alpha + dst_alpha * (1.0 - src_alpha);
        if out_alpha <= 0.0 {
            dst.fill(0);
            return;
        }
        for channel in 0..3 {
            let src = f32::from(colour[channel]) / 255.0;
            let below = f32::from(dst[channel]) / 255.0;
            let mixed = (src * src_alpha + below * dst_alpha * (1.0 - src_alpha)) / out_alpha;
            dst[channel] = (mixed.clamp(0.0, 1.0) * 255.0).round() as u8;
        }
        dst[3] = (out_alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    /// Paint one pixel's coverage of a colour.
    fn paint(&mut self, x: i32, y: i32, colour: Rgba, coverage: f32) {
        if coverage > 0.0 {
            self.blend(x, y, colour, coverage);
        }
    }

    /// Fill every pixel whose centre is inside a rounded rect.
    fn fill_rounded(&mut self, x: f32, y: f32, width: f32, height: f32, radius: f32, colour: Rgba) {
        self.fill_rounded_shaded(x, y, width, height, radius, colour, colour);
    }

    /// Fill a rounded rect with a vertical top-to-bottom gradient.
    ///
    /// A private anti-aliasing primitive: the geometry is passed whole rather
    /// than through a wrapper so the art code stays a flat list of shapes.
    #[allow(clippy::too_many_arguments)]
    fn fill_rounded_shaded(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        radius: f32,
        top: Rgba,
        bottom: Rgba,
    ) {
        let left = x.floor() as i32;
        let right = (x + width).ceil() as i32;
        let first = y.floor() as i32;
        let last = (y + height).ceil() as i32;
        for py in first..=last {
            for px in left..=right {
                let distance = rounded_rect_sdf(
                    px as f32 + 0.5,
                    py as f32 + 0.5,
                    x,
                    y,
                    width,
                    height,
                    radius,
                );
                let coverage = (0.5 - distance).clamp(0.0, 1.0);
                if coverage <= 0.0 {
                    continue;
                }
                let t = ((py as f32 + 0.5 - y) / height.max(1.0)).clamp(0.0, 1.0);
                self.paint(px, py, mix(top, bottom, t), coverage);
            }
        }
    }

    /// Fill a circle with a flat colour.
    fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, colour: Rgba) {
        let first = (cy - radius).floor() as i32;
        let last = (cy + radius).ceil() as i32;
        let left = (cx - radius).floor() as i32;
        let right = (cx + radius).ceil() as i32;
        for py in first..=last {
            for px in left..=right {
                let dx = px as f32 + 0.5 - cx;
                let dy = py as f32 + 0.5 - cy;
                let coverage = (0.5 - ((dx * dx + dy * dy).sqrt() - radius)).clamp(0.0, 1.0);
                self.paint(px, py, colour, coverage);
            }
        }
    }

    /// Fill a three-point triangle, anti-aliased by four subsamples.
    fn fill_triangle(&mut self, a: (f32, f32), b: (f32, f32), c: (f32, f32), colour: Rgba) {
        let min_x = a.0.min(b.0).min(c.0).floor() as i32;
        let max_x = a.0.max(b.0).max(c.0).ceil() as i32;
        let min_y = a.1.min(b.1).min(c.1).floor() as i32;
        let max_y = a.1.max(b.1).max(c.1).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let mut hits = 0.0;
                for sy in [0.25, 0.75] {
                    for sx in [0.25, 0.75] {
                        if point_in_triangle(px as f32 + sx, py as f32 + sy, a, b, c) {
                            hits += 1.0;
                        }
                    }
                }
                self.paint(px, py, colour, hits / 4.0);
            }
        }
    }

    /// Stroke a round-capped segment.
    fn stroke(&mut self, from: (f32, f32), to: (f32, f32), width: f32, colour: Rgba) {
        let radius = width * 0.5;
        let min_x = (from.0.min(to.0) - radius).floor() as i32;
        let max_x = (from.0.max(to.0) + radius).ceil() as i32;
        let min_y = (from.1.min(to.1) - radius).floor() as i32;
        let max_y = (from.1.max(to.1) + radius).ceil() as i32;
        for py in min_y..=max_y {
            for px in min_x..=max_x {
                let distance = segment_distance((px as f32 + 0.5, py as f32 + 0.5), from, to);
                let coverage = (0.5 - (distance - radius)).clamp(0.0, 1.0);
                self.paint(px, py, colour, coverage);
            }
        }
    }

    /// The Explorer mark: an amber plate carrying a lighter folder.
    fn explorer(&mut self, pad: f32, extent: f32) {
        let radius = extent * CORNER_FRACTION;
        self.fill_rounded_shaded(
            pad,
            pad,
            extent,
            extent,
            radius,
            EXPLORER_TOP,
            EXPLORER_BOTTOM,
        );
        let tab_x = pad + extent * 0.16;
        let tab_y = pad + extent * 0.20;
        let tab_w = extent * 0.46;
        let tab_h = extent * 0.19;
        self.fill_rounded(tab_x, tab_y, tab_w, tab_h, tab_h * 0.45, EXPLORER_TAB);
        let face_x = pad + extent * 0.12;
        let face_y = pad + extent * 0.32;
        let face_w = extent * 0.76;
        let face_h = extent * 0.50;
        self.fill_rounded_shaded(
            face_x,
            face_y,
            face_w,
            face_h,
            extent * 0.09,
            EXPLORER_FACE_TOP,
            EXPLORER_FACE_BOTTOM,
        );
        self.fill_rounded(
            face_x + extent * 0.06,
            face_y + extent * 0.06,
            face_w - extent * 0.12,
            extent * 0.035,
            extent * 0.017,
            rgba(0xFF, 0xFF, 0xFF, 0x2E),
        );
    }

    /// The Notepad mark: a page with a fold, a title line and three rules.
    fn notepad(&mut self, pad: f32, extent: f32) {
        let radius = extent * CORNER_FRACTION;
        self.fill_rounded_shaded(pad, pad, extent, extent, radius, PAGE_TOP, PAGE_BOTTOM);
        let fold = extent * 0.28;
        let corner = (pad + extent, pad);
        self.fill_triangle(
            (corner.0 - fold, corner.1),
            (corner.0, corner.1),
            (corner.0, corner.1 + fold),
            PAGE_FOLD,
        );
        self.stroke(
            (corner.0 - fold, corner.1),
            (corner.0, corner.1 + fold),
            extent * 0.02,
            rgba(0xFF, 0xFF, 0xFF, 0x55),
        );
        self.fill_rounded(
            pad + extent * 0.17,
            pad + extent * 0.22,
            extent * 0.42,
            extent * 0.075,
            extent * 0.037,
            PAGE_TITLE,
        );
        let rule_x = pad + extent * 0.17;
        for (offset, width) in [(0.40, 0.57), (0.53, 0.63), (0.66, 0.40)] {
            self.fill_rounded(
                rule_x,
                pad + extent * offset,
                extent * width,
                extent * 0.055,
                extent * 0.027,
                PAGE_RULE,
            );
        }
    }

    /// The Calculator mark: a dark body, warm display and a 3 x 3 key grid.
    fn calculator(&mut self, pad: f32, extent: f32) {
        let radius = extent * CORNER_FRACTION;
        self.fill_rounded_shaded(pad, pad, extent, extent, radius, CALC_TOP, CALC_BOTTOM);
        self.fill_rounded(
            pad + extent * 0.12,
            pad + extent * 0.11,
            extent * 0.76,
            extent * 0.19,
            extent * 0.07,
            CALC_DISPLAY,
        );
        let key = extent * 0.17;
        let gap = extent * 0.045;
        let grid = key * 3.0 + gap * 2.0;
        let origin_x = pad + (extent - grid) * 0.5;
        let origin_y = pad + extent * 0.36;
        for row in 0..3 {
            for column in 0..3 {
                self.fill_rounded(
                    origin_x + column as f32 * (key + gap),
                    origin_y + row as f32 * (key + gap),
                    key,
                    key,
                    key * 0.28,
                    CALC_KEY,
                );
            }
        }
    }

    /// The Media Player mark: a violet plate, a soft halo and a play triangle.
    fn media_player(&mut self, pad: f32, extent: f32) {
        let radius = extent * CORNER_FRACTION;
        self.fill_rounded_shaded(pad, pad, extent, extent, radius, MEDIA_TOP, MEDIA_BOTTOM);
        let centre = pad + extent * 0.5;
        let halo = extent * 0.34;
        self.fill_circle(centre, centre, halo, MEDIA_HALO);
        let reach = extent * 0.17;
        self.fill_triangle(
            (centre - reach * 0.72, centre - reach),
            (centre - reach * 0.72, centre + reach),
            (centre + reach, centre),
            MEDIA_PLAY,
        );
    }

    /// The Terminal mark: a near-black plate with a chevron and a caret.
    fn terminal(&mut self, pad: f32, extent: f32) {
        let radius = extent * CORNER_FRACTION;
        self.fill_rounded_shaded(pad, pad, extent, extent, radius, TERM_TOP, TERM_BOTTOM);
        let left = pad + extent * 0.24;
        let middle = pad + extent * 0.44;
        let top = pad + extent * 0.33;
        let bottom = pad + extent * 0.67;
        let stroke = extent * 0.075;
        self.stroke(
            (left, top),
            (middle, (top + bottom) * 0.5),
            stroke,
            TERM_PROMPT,
        );
        self.stroke(
            (middle, (top + bottom) * 0.5),
            (left, bottom),
            stroke,
            TERM_PROMPT,
        );
        self.fill_rounded(
            pad + extent * 0.53,
            bottom - stroke * 0.5,
            extent * 0.24,
            stroke,
            stroke * 0.5,
            TERM_PROMPT,
        );
    }

    /// A neutral overflow mark: a slate plate with one geometric shape.
    fn extra(&mut self, pad: f32, extent: f32, seed: u8) {
        let radius = extent * CORNER_FRACTION;
        self.fill_rounded_shaded(pad, pad, extent, extent, radius, EXTRA_TOP, EXTRA_BOTTOM);
        let centre = pad + extent * 0.5;
        let reach = extent * 0.21;
        match seed % 6 {
            0 => self.fill_circle(centre, centre, reach, EXTRA_MARK),
            1 => self.fill_rounded(
                centre - reach,
                centre - reach,
                reach * 2.0,
                reach * 2.0,
                reach * 0.3,
                EXTRA_MARK,
            ),
            2 => self.fill_triangle(
                (centre, centre - reach),
                (centre + reach, centre + reach),
                (centre - reach, centre + reach),
                EXTRA_MARK,
            ),
            3 => {
                for offset in [-0.55, 0.0, 0.55] {
                    self.fill_rounded(
                        centre - reach,
                        centre + reach * offset - reach * 0.11,
                        reach * 2.0,
                        reach * 0.22,
                        reach * 0.11,
                        EXTRA_MARK,
                    );
                }
            }
            4 => self.fill_circle(centre, centre, reach * 0.55, EXTRA_MARK),
            _ => {
                self.stroke(
                    (centre - reach, centre),
                    (centre, centre - reach),
                    reach * 0.36,
                    EXTRA_MARK,
                );
                self.stroke(
                    (centre, centre - reach),
                    (centre + reach, centre),
                    reach * 0.36,
                    EXTRA_MARK,
                );
                self.stroke(
                    (centre + reach, centre),
                    (centre, centre + reach),
                    reach * 0.36,
                    EXTRA_MARK,
                );
                self.stroke(
                    (centre, centre + reach),
                    (centre - reach, centre),
                    reach * 0.36,
                    EXTRA_MARK,
                );
            }
        }
    }

    /// Darken the plate's last row so the mark reads as an object, not a sticker.
    fn darken_bottom_edge(&mut self, pad: f32, extent: f32) {
        let radius = extent * CORNER_FRACTION;
        let y = pad + extent - 1.0;
        for px in (pad.floor() as i32)..=((pad + extent).ceil() as i32) {
            let distance =
                rounded_rect_sdf(px as f32 + 0.5, y + 0.5, pad, pad, extent, extent, radius);
            let coverage = (0.5 - distance).clamp(0.0, 1.0) * EDGE_SHADE;
            self.paint(px, y as i32, rgba(0, 0, 0, 255), coverage);
        }
    }
}

/// The signed distance from a point to a rounded rect's edge.
fn rounded_rect_sdf(px: f32, py: f32, x: f32, y: f32, width: f32, height: f32, radius: f32) -> f32 {
    let half = (width * 0.5, height * 0.5);
    let radius = radius.min(half.0).min(half.1);
    let qx = (px - (x + half.0)).abs() - (half.0 - radius);
    let qy = (py - (y + half.1)).abs() - (half.1 - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

/// The distance from a point to a round-capped segment.
fn segment_distance(point: (f32, f32), from: (f32, f32), to: (f32, f32)) -> f32 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx * dx + dy * dy;
    if length <= f32::EPSILON {
        return ((point.0 - from.0).powi(2) + (point.1 - from.1).powi(2)).sqrt();
    }
    let t = (((point.0 - from.0) * dx + (point.1 - from.1) * dy) / length).clamp(0.0, 1.0);
    let cx = from.0 + t * dx;
    let cy = from.1 + t * dy;
    ((point.0 - cx).powi(2) + (point.1 - cy).powi(2)).sqrt()
}

/// Whether a point sits inside a triangle, in either winding.
fn point_in_triangle(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let cross = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
        (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
    };
    let point = (px, py);
    let first = cross(a, b, point);
    let second = cross(b, c, point);
    let third = cross(c, a, point);
    let has_negative = first < 0.0 || second < 0.0 || third < 0.0;
    let has_positive = first > 0.0 || second > 0.0 || third > 0.0;
    !(has_negative && has_positive)
}

/// Mix two opaque colours by `t`.
fn mix(from: Rgba, to: Rgba, t: f32) -> Rgba {
    let mix_channel = |a: u8, b: u8| {
        (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [
        mix_channel(from[0], to[0]),
        mix_channel(from[1], to[1]),
        mix_channel(from[2], to[2]),
        mix_channel(from[3], to[3]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every mark the fixture paints.
    const MARKS: [FixtureIcon; 6] = [
        FixtureIcon::Explorer,
        FixtureIcon::Notepad,
        FixtureIcon::Calculator,
        FixtureIcon::MediaPlayer,
        FixtureIcon::Terminal,
        FixtureIcon::Extra(0),
    ];

    /// The alpha at one pixel.
    fn alpha(image: &IconImage, x: u32, y: u32) -> u8 {
        image.as_bytes()[((y * image.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn every_fixture_mark_is_192_square_with_clean_corners() {
        for mark in MARKS {
            let image = mark.art();
            assert_eq!(image.width, ICON_SIZE, "{mark:?} width");
            assert_eq!(image.height, ICON_SIZE, "{mark:?} height");
            assert_eq!(image.as_bytes().len(), 192 * 192 * 4, "{mark:?} bytes");
            for (x, y) in [(0, 0), (191, 0), (0, 191), (191, 191)] {
                assert_eq!(alpha(&image, x, y), 0, "{mark:?} corner {x},{y}");
            }
            assert_eq!(alpha(&image, 96, 96), 255, "{mark:?} centre");
        }
    }

    #[test]
    fn two_apps_differ_in_more_than_ten_percent_of_pixels() {
        let explorer = FixtureIcon::Explorer.art();
        let notepad = FixtureIcon::Notepad.art();
        let (explorer, _) = explorer.as_bytes().as_chunks::<4>();
        let (notepad, _) = notepad.as_bytes().as_chunks::<4>();
        let different = explorer
            .iter()
            .zip(notepad)
            .filter(|(left, right)| left != right)
            .count();
        let total = 192 * 192;
        assert!(
            different * 10 > total,
            "Explorer and Notepad differ in only {different} of {total} pixels"
        );
    }

    #[test]
    fn the_plate_keeps_its_six_percent_padding() {
        for mark in MARKS {
            let image = mark.art();
            let edge = (ICON_SIZE as f32 * PADDING_FRACTION).floor() as u32;
            assert_eq!(alpha(&image, edge / 2, 96), 0, "{mark:?} left padding");
            assert_eq!(alpha(&image, 96, edge / 2), 0, "{mark:?} top padding");
            assert!(
                alpha(&image, edge + 2, 96) > 200,
                "{mark:?} plate starts inside the padding"
            );
        }
    }

    #[test]
    fn search_fixture_app_ids_get_distinct_marks() {
        let ids = [
            r"c:\openotch\apps\auroranotes.exe",
            r"c:\openotch\apps\blueprintstudio.exe",
            r"shell:appsfolder\openotch.synthetic.cobaltmail!app",
            r"c:\openotch\shortcuts\drift music.lnk",
            r"c:\openotch\apps\embercalculator.exe",
            r"c:\openotch\apps\fjordreader.exe",
        ];
        let arts: Vec<IconImage> = ids.iter().map(|id| fixture_app_art(id)).collect();
        for left in 0..arts.len() {
            for right in (left + 1)..arts.len() {
                assert_ne!(
                    arts[left], arts[right],
                    "{} and {} share a fixture mark",
                    ids[left], ids[right]
                );
            }
        }
    }
}
