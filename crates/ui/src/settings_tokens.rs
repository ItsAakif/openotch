//! Layout, typography and control geometry for the settings window.
//!
//! The redesigned chrome uses a 220 pt navigation rail, a 40 pt title bar, an
//! 86 pt page header, translucent hairline cards and compact controls. Colours
//! reuse the shared ink-and-bone palette in [`crate::tokens`]; the older
//! `SETTINGS_*` constants there stay untouched so callers that have not moved
//! over still compile.

use rune::Color;
use rune::tok::TextStyle;

use crate::tokens;

/// A translucent wash of the primary text colour, used for raised dark fills.
const fn text_wash(alpha: f32) -> Color {
    Color {
        r: tokens::TEXT_PRIMARY.r,
        g: tokens::TEXT_PRIMARY.g,
        b: tokens::TEXT_PRIMARY.b,
        a: alpha,
    }
}

/// Default settings window width in points.
pub const WINDOW_WIDTH: f32 = 1080.0;
/// Default settings window height in points.
pub const WINDOW_HEIGHT: f32 = 720.0;
/// Smallest settings window width in points.
pub const WINDOW_MIN_WIDTH: f32 = 900.0;
/// Smallest settings window height in points.
pub const WINDOW_MIN_HEIGHT: f32 = 600.0;
/// Margin kept between the settings window and the work area edge.
pub const WINDOW_MARGIN: f32 = tokens::SETTINGS_WINDOW_MARGIN;

/// Height of the custom title bar above the content column.
pub const TITLE_BAR_HEIGHT: f32 = 40.0;
/// Horizontal padding inside the title bar.
pub const TITLE_BAR_PADDING_X: f32 = 12.0;
/// Side of the close button target.
pub const CLOSE_BUTTON_SIZE: f32 = 28.0;
/// Corner radius of the close button.
pub const CLOSE_BUTTON_RADIUS: f32 = 8.0;
/// Box of the close glyph inside its button.
pub const CLOSE_GLYPH_SIZE: f32 = 14.0;

/// Width of the left navigation rail.
pub const RAIL_WIDTH: f32 = 220.0;
/// Horizontal padding inside the rail.
pub const RAIL_PADDING_X: f32 = 12.0;
/// Height of the brand row at the top of the rail.
pub const RAIL_HEADER_HEIGHT: f32 = 56.0;
/// Side of the brand mark drawn in the rail header.
pub const RAIL_BRAND_MARK_SIZE: f32 = 30.0;
/// Gap between the brand mark and the wordmark.
pub const RAIL_BRAND_GAP: f32 = 8.0;
/// Type of the Openotch wordmark in the rail header.
pub const RAIL_BRAND_TEXT: TextStyle = TextStyle::new(14.0, 600.0);
/// Flat black of the brand mark tile and camera dot.
pub const BRAND_BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};
/// Flat white of the brand mark rim, notch, ring and bar.
pub const BRAND_WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
/// Brand mark tile corner radius as a fraction of its side (216/1024).
pub const BRAND_MARK_RADIUS_RATIO: f32 = 216.0 / 1024.0;
/// White rim thickness around the black tile (16/1024 of the side).
pub const BRAND_RIM_RATIO: f32 = 16.0 / 1024.0;
/// Hanging notch left offset (306/1024 of the side).
pub const BRAND_NOTCH_LEFT_RATIO: f32 = 306.0 / 1024.0;
/// Hanging notch width (412/1024 of the side).
pub const BRAND_NOTCH_WIDTH_RATIO: f32 = 412.0 / 1024.0;
/// Hanging notch height from the tile top (172/1024 of the side).
pub const BRAND_NOTCH_HEIGHT_RATIO: f32 = 172.0 / 1024.0;
/// Hanging notch bottom corner radius (86/1024 of the side).
pub const BRAND_NOTCH_RADIUS_RATIO: f32 = 86.0 / 1024.0;
/// Black camera dot diameter inside the notch (54/1024 of the side).
pub const BRAND_CAMERA_DIAMETER_RATIO: f32 = 54.0 / 1024.0;
/// O ring left offset (302/1024 of the side).
pub const BRAND_RING_LEFT_RATIO: f32 = 302.0 / 1024.0;
/// O ring top offset (336/1024 of the side).
pub const BRAND_RING_TOP_RATIO: f32 = 336.0 / 1024.0;
/// O ring outer side (420/1024 of the side).
pub const BRAND_RING_SIZE_RATIO: f32 = 420.0 / 1024.0;
/// O ring outer corner radius (98/1024 of the side).
pub const BRAND_RING_RADIUS_RATIO: f32 = 98.0 / 1024.0;
/// O ring stroke width (86/1024 of the side).
pub const BRAND_RING_STROKE_RATIO: f32 = 86.0 / 1024.0;
/// Bar left offset under the O ring (394/1024 of the side).
pub const BRAND_BAR_LEFT_RATIO: f32 = 394.0 / 1024.0;
/// Bar top offset under the O ring (801/1024 of the side).
pub const BRAND_BAR_TOP_RATIO: f32 = 801.0 / 1024.0;
/// Bar width under the O ring (236/1024 of the side).
pub const BRAND_BAR_WIDTH_RATIO: f32 = 236.0 / 1024.0;
/// Bar height under the O ring (60/1024 of the side).
pub const BRAND_BAR_HEIGHT_RATIO: f32 = 60.0 / 1024.0;
/// Bar corner radius under the O ring (30/1024 of the side).
pub const BRAND_BAR_RADIUS_RATIO: f32 = 30.0 / 1024.0;

/// Width of the pill search field inside the rail.
pub const SEARCH_FIELD_WIDTH: f32 = RAIL_WIDTH - 2.0 * RAIL_PADDING_X;
/// Height of the pill search field.
pub const SEARCH_HEIGHT: f32 = 34.0;
/// Corner radius of the pill search field.
pub const SEARCH_RADIUS: f32 = 17.0;
/// Horizontal padding inside the search field.
pub const SEARCH_PADDING_X: f32 = 12.0;
/// Gap between the magnifier, input and clear button.
pub const SEARCH_GAP: f32 = 8.0;
/// Box of the magnifier glyph.
pub const SEARCH_ICON_SIZE: f32 = 16.0;
/// Type of the search input.
pub const SEARCH_TEXT: TextStyle = TextStyle::new(12.5, 450.0);
/// Fill of the search field.
pub const SEARCH_FILL: Color = text_wash(0.06);
/// Side of the clear-search button inside the field.
pub const SEARCH_CLEAR_SIZE: f32 = 20.0;
/// Corner radius of the clear-search button.
pub const SEARCH_CLEAR_RADIUS: f32 = 10.0;
/// Box of the clear glyph.
pub const SEARCH_CLEAR_GLYPH: f32 = 12.0;
/// Gap between the search field and the navigation list.
pub const RAIL_SEARCH_GAP: f32 = 12.0;

/// Uppercase caption above the rail list.
pub const RAIL_CAPTION_TEXT: TextStyle = TextStyle::new(10.5, 600.0).tracking(1.2);
/// Gap below the rail caption.
pub const RAIL_CAPTION_GAP: f32 = 6.0;
/// Vertical padding of the navigation list.
pub const NAV_PADDING_Y: f32 = 4.0;
/// Gap between two category rows.
pub const NAV_ITEM_GAP: f32 = 2.0;
/// Height of one category row.
pub const NAV_ROW_HEIGHT: f32 = 36.0;
/// Corner radius of the selected category pill.
pub const NAV_ROW_RADIUS: f32 = 10.0;
/// Horizontal padding inside a category row.
pub const NAV_ROW_PADDING_X: f32 = 10.0;
/// Box of a category icon.
pub const NAV_ICON_SIZE: f32 = 18.0;
/// Gap between icon, label and selection dot.
pub const NAV_ICON_GAP: f32 = 10.0;
/// Type of an unselected category label.
pub const NAV_TEXT: TextStyle = TextStyle::new(13.0, 500.0);
/// Type of the selected category label.
pub const NAV_TEXT_SELECTED: TextStyle = TextStyle::new(13.0, 600.0);
/// Fill of the selected category pill.
pub const NAV_SELECTED_FILL: Color = tokens::SURFACE_HOVER;
/// Colour of the selected category icon and selection dot.
pub const NAV_ACCENT: Color = tokens::ACCENT_CYAN;
/// Diameter of the selection dot on the selected category row.
pub const NAV_DOT_SIZE: f32 = 6.0;
/// Corner radius of the selection dot.
pub const NAV_DOT_RADIUS: f32 = 3.0;

/// Height of the fixed page header block.
pub const PAGE_HEADER_HEIGHT: f32 = 86.0;
/// Top padding of the page header block.
pub const PAGE_HEADER_PADDING_TOP: f32 = 12.0;
/// Gap between the page caption, title and subtitle.
pub const PAGE_HEAD_GAP: f32 = 3.0;
/// Type of the small uppercase page caption.
pub const PAGE_CAPTION_TEXT: TextStyle = TextStyle::new(10.5, 600.0).tracking(1.2);
/// Type of the large page title.
pub const PAGE_TITLE_TEXT: TextStyle = TextStyle::new(24.0, 600.0);
/// Type of the muted page subtitle.
pub const PAGE_SUBTITLE_TEXT: TextStyle = TextStyle::new(12.5, 450.0);

/// Horizontal padding of the content viewport and page header.
pub const CONTENT_PADDING: f32 = 24.0;
/// Bottom padding inside the content viewport.
pub const CONTENT_BOTTOM_PADDING: f32 = 24.0;
/// Widest content column inside the viewport.
pub const CONTENT_MAX_WIDTH: f32 = 760.0;
/// Vertical gap between the title bar and the scrolling body.
pub const CONTENT_TOP_GAP: f32 = 8.0;
/// Gap between section groups on a page.
pub const SECTION_GAP: f32 = 24.0;
/// Type of an uppercase section caption above a card.
pub const SECTION_LABEL_TEXT: TextStyle = TextStyle::new(10.5, 600.0).tracking(1.0);
/// Gap between a section caption and its card.
pub const SECTION_LABEL_GAP: f32 = 8.0;

/// Corner radius of a grouped settings card.
pub const CARD_RADIUS: f32 = 16.0;
/// Width of a card hairline.
pub const CARD_BORDER_WIDTH: f32 = 1.0;
/// Fill of a grouped settings card: primary text at 7% on the dark base.
pub const CARD_FILL: Color = text_wash(0.07);
/// Border of a grouped settings card: primary text at 8%.
pub const CARD_BORDER: Color = tokens::CARD_BORDER;
/// Horizontal padding inside a card row.
pub const ROW_PADDING_X: f32 = 16.0;
/// Vertical padding inside a card row.
pub const ROW_PADDING_Y: f32 = 12.0;
/// Minimum height of a settings row.
pub const ROW_MIN_HEIGHT: f32 = 58.0;
/// Gap between a row's text column and its control.
pub const ROW_GAP: f32 = 14.0;
/// Gap between a row title and its description.
pub const ROW_TEXT_GAP: f32 = 3.0;
/// Type of a row title.
pub const ROW_TITLE_TEXT: TextStyle = TextStyle::new(13.5, 600.0);
/// Type of a row description.
pub const ROW_DESCRIPTION_TEXT: TextStyle = TextStyle::new(11.5, 450.0);
/// Type of a read-only status value.
pub const STATUS_TEXT: TextStyle = TextStyle::new(12.0, 500.0);
/// Type of a numeric readout in a value pill.
pub const VALUE_TEXT: TextStyle = TextStyle::new(11.5, 500.0).mono();
/// Disabled opacity shared by rows and controls.
pub const DISABLED_OPACITY: f32 = 0.5;

/// Width of the compact switch track.
pub const TOGGLE_WIDTH: f32 = 38.0;
/// Height of the compact switch track.
pub const TOGGLE_HEIGHT: f32 = 22.0;
/// Corner radius of the switch track.
pub const TOGGLE_RADIUS: f32 = 11.0;
/// Diameter of the switch knob.
pub const TOGGLE_KNOB_SIZE: f32 = 18.0;
/// Corner radius of the switch knob.
pub const TOGGLE_KNOB_RADIUS: f32 = 9.0;
/// Inset of the knob from the track edge.
pub const TOGGLE_INSET: f32 = 2.0;
/// Horizontal travel of the knob between off and on.
pub const TOGGLE_TRAVEL: f32 = TOGGLE_WIDTH - 2.0 * TOGGLE_INSET - TOGGLE_KNOB_SIZE;
/// On-state track fill: the single state accent.
pub const TOGGLE_ON_FILL: Color = tokens::ACCENT_CYAN;
/// Off-state track fill: a raised neutral surface.
pub const TOGGLE_OFF_FILL: Color = text_wash(0.16);
/// Knob fill for both switch states.
pub const TOGGLE_KNOB_FILL: Color = tokens::TEXT_PRIMARY;

/// Outer height of a segmented pill control.
pub const SEGMENTED_HEIGHT: f32 = 28.0;
/// Corner radius of the segmented track.
pub const SEGMENTED_RADIUS: f32 = 14.0;
/// Padding inside the segmented track.
pub const SEGMENTED_PADDING: f32 = 2.0;
/// Gap between segments.
pub const SEGMENTED_GAP: f32 = 2.0;
/// Height of one segment pill.
pub const SEGMENTED_ITEM_HEIGHT: f32 = 24.0;
/// Corner radius of one segment pill.
pub const SEGMENTED_ITEM_RADIUS: f32 = 12.0;
/// Horizontal padding inside one segment.
pub const SEGMENTED_ITEM_PADDING: f32 = 11.0;
/// Recessed track fill behind the segments.
pub const SEGMENTED_TRACK_FILL: Color = tokens::SURFACE_BASE;
/// Raised fill of the selected segment.
pub const SEGMENTED_SELECTED_FILL: Color = text_wash(0.18);
/// Type of an unselected segment label.
pub const SEGMENTED_TEXT: TextStyle = TextStyle::new(12.0, 500.0);
/// Type of the selected segment label.
pub const SEGMENTED_TEXT_SELECTED: TextStyle = TextStyle::new(12.0, 600.0);

/// Height of a small pill button.
pub const BUTTON_HEIGHT: f32 = 30.0;
/// Corner radius of a small pill button.
pub const BUTTON_RADIUS: f32 = 15.0;
/// Horizontal padding inside a pill button.
pub const BUTTON_PADDING_X: f32 = 12.0;
/// Fill of a neutral pill button.
pub const BUTTON_FILL: Color = text_wash(0.06);
/// Border of a neutral pill button.
pub const BUTTON_BORDER: Color = tokens::CARD_BORDER;
/// Type of a pill button label.
pub const BUTTON_TEXT: TextStyle = TextStyle::new(12.0, 600.0);
/// Width of a read-only value pill.
pub const VALUE_PILL_WIDTH: f32 = 46.0;
/// Height of a read-only value pill.
pub const VALUE_PILL_HEIGHT: f32 = 22.0;
/// Corner radius of a read-only value pill.
pub const VALUE_PILL_RADIUS: f32 = 11.0;
/// Fill of a read-only value pill.
pub const VALUE_PILL_FILL: Color = text_wash(0.06);

/// Gap between stepper controls.
pub const STEPPER_GAP: f32 = 4.0;
/// Side of a circular stepper button.
pub const STEPPER_BUTTON_SIZE: f32 = 28.0;
/// Corner radius of a circular stepper button.
pub const STEPPER_BUTTON_RADIUS: f32 = 14.0;
/// Width of the custom accent hex input.
pub const ACCENT_HEX_INPUT_WIDTH: f32 = 156.0;

/// Width of the compact slider track.
pub const SLIDER_WIDTH: f32 = 140.0;
/// Height of the compact slider track.
pub const SLIDER_TRACK_HEIGHT: f32 = 4.0;
/// Corner radius of the compact slider track.
pub const SLIDER_TRACK_RADIUS: f32 = 2.0;
/// Diameter of the compact slider knob.
pub const SLIDER_KNOB_SIZE: f32 = 14.0;
/// Width of the value pill beside a slider.
pub const SLIDER_VALUE_PILL_WIDTH: f32 = 46.0;
/// Height of the value pill beside a slider.
pub const SLIDER_VALUE_PILL_HEIGHT: f32 = 22.0;
/// Unfilled slider track colour.
pub const SLIDER_TRACK_FILL: Color = tokens::TRACK;

/// Height of a dropdown pill.
pub const DROPDOWN_HEIGHT: f32 = 30.0;
/// Corner radius of a dropdown pill.
pub const DROPDOWN_RADIUS: f32 = 15.0;
/// Box of the dropdown chevron.
pub const DROPDOWN_CHEVRON: f32 = 14.0;

/// Diameter of an accent swatch.
pub const SWATCH_SIZE: f32 = 20.0;
/// Corner radius of an accent swatch.
pub const SWATCH_RADIUS: f32 = 10.0;
/// Gap between accent swatches.
pub const SWATCH_GAP: f32 = 8.0;
/// Border width of an unselected swatch.
pub const SWATCH_BORDER_WIDTH: f32 = 1.0;
/// Border width of the selected swatch ring.
pub const SWATCH_SELECTED_BORDER_WIDTH: f32 = 2.0;
/// Border colour of the selected swatch ring.
pub const SWATCH_SELECTED_BORDER: Color = tokens::TEXT_PRIMARY;

/// Side of a checkbox.
pub const CHECKBOX_SIZE: f32 = 18.0;
/// Corner radius of a checkbox.
pub const CHECKBOX_RADIUS: f32 = 5.0;
/// Side of the checkbox mark.
pub const CHECKBOX_MARK_SIZE: f32 = 8.0;
/// Corner radius of the checkbox mark.
pub const CHECKBOX_MARK_RADIUS: f32 = 2.0;
/// Checked checkbox fill: the single state accent.
pub const CHECKBOX_CHECKED_FILL: Color = tokens::ACCENT_CYAN;
/// Minimum height of a checkbox row.
pub const CHECK_ROW_HEIGHT: f32 = 50.0;

/// Height of a compact text input.
pub const TEXT_INPUT_HEIGHT: f32 = 30.0;
/// Corner radius of a compact text input.
pub const TEXT_INPUT_RADIUS: f32 = 10.0;
/// Horizontal padding inside a compact text input.
pub const TEXT_INPUT_PADDING_X: f32 = 10.0;
/// Fill of a compact text input.
pub const TEXT_INPUT_FILL: Color = tokens::SURFACE_BASE;
/// Type of a compact text input.
pub const TEXT_INPUT_TEXT: TextStyle = TextStyle::new(12.5, 450.0);

/// Gap between a search result title and its page breadcrumb.
pub const RESULT_GAP: f32 = 2.0;
/// Gap between no-results copy and its clear action.
pub const RESULT_ACTION_GAP: f32 = 8.0;
/// Minimum height of one search result row.
pub const RESULT_MIN_HEIGHT: f32 = 52.0;
/// Duration of the post-navigation row highlight in milliseconds.
pub const HIGHLIGHT_MS: u64 = tokens::SETTINGS_HIGHLIGHT_MS;
/// Soft edge fade of the scrolling settings viewport.
pub const SCROLL_FADE: f32 = tokens::SETTINGS_SCROLL_FADE;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_dimensions_match_the_design() {
        assert_eq!((WINDOW_WIDTH, WINDOW_HEIGHT), (1080.0, 720.0));
        assert_eq!(RAIL_WIDTH, 220.0);
        assert_eq!(TITLE_BAR_HEIGHT, 40.0);
        assert_eq!(PAGE_HEADER_HEIGHT, 86.0);
        assert_eq!(CONTENT_PADDING, 24.0);
        assert_eq!(ROW_MIN_HEIGHT, 58.0);
        assert_eq!(CARD_RADIUS, 16.0);
        assert_eq!(RAIL_PADDING_X, 12.0);
        assert_eq!(SEARCH_FIELD_WIDTH, 196.0);
    }

    #[test]
    fn brand_mark_tokens_match_the_cutout() {
        assert!((28.0..=32.0).contains(&RAIL_BRAND_MARK_SIZE));
        assert_eq!(
            (BRAND_BLACK.r, BRAND_BLACK.g, BRAND_BLACK.b, BRAND_BLACK.a),
            (0.0, 0.0, 0.0, 1.0)
        );
        assert_eq!(
            (BRAND_WHITE.r, BRAND_WHITE.g, BRAND_WHITE.b, BRAND_WHITE.a),
            (1.0, 1.0, 1.0, 1.0)
        );
        let notch = BRAND_NOTCH_LEFT_RATIO + BRAND_NOTCH_WIDTH_RATIO / 2.0;
        assert!((notch - 0.5).abs() < 1e-6, "the notch is centred");
        let ring = BRAND_RING_LEFT_RATIO + BRAND_RING_SIZE_RATIO / 2.0;
        assert!((ring - 0.5).abs() < 1e-6, "the O ring is centred");
        let bar = BRAND_BAR_LEFT_RATIO + BRAND_BAR_WIDTH_RATIO / 2.0;
        assert!((bar - 0.5).abs() < 1e-6, "the bar is centred");
    }

    #[test]
    fn toggle_and_control_geometry_match_the_design() {
        assert_eq!((TOGGLE_WIDTH, TOGGLE_HEIGHT), (38.0, 22.0));
        assert_eq!(TOGGLE_KNOB_SIZE, 18.0);
        assert_eq!(TOGGLE_TRAVEL, 16.0);
        assert_eq!(SLIDER_WIDTH, 140.0);
        assert_eq!(SLIDER_TRACK_HEIGHT, 4.0);
        assert_eq!(SLIDER_VALUE_PILL_WIDTH, 46.0);
        assert_eq!(BUTTON_HEIGHT, 30.0);
        assert_eq!(SWATCH_SIZE, 20.0);
        assert_eq!(SEGMENTED_HEIGHT, 28.0);
    }
}
