//! Tests for the pure quick-command evaluator and HyperSearch wiring.

use std::sync::mpsc;

use openotch_platform::clipboard::ClipboardWrite;
use openotch_platform::search::{
    ActionTarget, FIXTURE_NOW_UNIX_SECS, SearchAction, SearchActionCommand, SearchActionKind,
    SearchScope, fixture_snapshot,
};
use openotch_ui::rune::{Env, Runtime};

use super::*;
use crate::Theme;
use crate::search::overlay::{HyperSearchChannels, HyperSearchState, HyperSearchSurface};
use crate::search::state::{SearchPane, SearchUiEvent, SearchUiState};
use crate::search::surface::SearchSurface;

fn math(query: &str) -> String {
    match evaluate(query) {
        Some(QuickCommand::Math { result, .. }) => result,
        other => panic!("{query} did not evaluate as math: {other:?}"),
    }
}

fn unit(query: &str) -> String {
    match evaluate(query) {
        Some(QuickCommand::Unit { result, .. }) => result,
        other => panic!("{query} did not evaluate as a unit conversion: {other:?}"),
    }
}

#[test]
fn math_respects_precedence_parentheses_and_unary() {
    assert_eq!(math("2+2"), "4");
    assert_eq!(math("2 + 3 * 4"), "14");
    assert_eq!(math("(2 + 3) * 4"), "20");
    assert_eq!(math("10 - 4 / 2"), "8");
    assert_eq!(math("2^3^2"), "512");
    assert_eq!(math("-2^2"), "-4");
    assert_eq!(math("(-2)^2"), "4");
    assert_eq!(math("2^-2"), "0.25");
    assert_eq!(math("10 % 3"), "1");
    assert_eq!(math("--5"), "5");
    assert_eq!(math("+3"), "3");
    assert_eq!(math("-(-4)"), "4");
    assert_eq!(math("  ( 1 + 2 ) * ( 3 + 4 ) "), "21");
}

#[test]
fn math_supports_constants_and_functions() {
    assert_eq!(math("pi"), "3.141592654");
    assert_eq!(math("e"), "2.718281828");
    assert_eq!(math("sqrt(16)"), "4");
    assert_eq!(math("sin(0)"), "0");
    assert_eq!(math("cos(0)"), "1");
    assert_eq!(math("tan(0)"), "0");
    assert_eq!(math("log(1000)"), "3");
    assert_eq!(math("ln(e)"), "1");
    assert_eq!(math("abs(-3.5)"), "3.5");
    assert_eq!(math("round(2.6)"), "3");
    assert_eq!(math("floor(2.9)"), "2");
    assert_eq!(math("ceil(2.1)"), "3");
    assert_eq!(math("min(3, 5)"), "3");
    assert_eq!(math("max(3, 5)"), "5");
    assert_eq!(math("max(2, min(7, 4))"), "4");
}

#[test]
fn math_formats_to_ten_significant_digits_and_trims_zeros() {
    assert_eq!(math("1 / 4"), "0.25");
    assert_eq!(math("1.500"), "1.5");
    assert_eq!(math("0.1 + 0.2"), "0.3");
    assert_eq!(math("1 / 3"), "0.3333333333");
    assert_eq!(math("1000000 * 1000000"), "1000000000000");
    assert_eq!(math("0.0001 / 10"), "0.00001");
    assert_eq!(math("100000000000000 * 100"), "1e16");
    assert_eq!(math(".5 + .5"), "1");
    assert_eq!(math("5. + 1"), "6");
}

#[test]
fn math_rejects_invalid_input_and_non_finite_results() {
    for query in [
        "1 / 0",
        "1 % 0",
        "sqrt(-1)",
        "log(0)",
        "log(-5)",
        "ln(-1)",
        "2 +",
        "(2 + 3",
        "2(3)",
        "2pi",
        "foo(2)",
        "min(1)",
        "min(1, 2, 3)",
        "12abc",
        "2fa",
        "hello",
        "search",
        "chrome",
        "   ",
        "",
    ] {
        assert!(evaluate(query).is_none(), "{query} must not evaluate");
    }
    // Valid bare numbers still evaluate as math, not as words.
    assert_eq!(math("42"), "42");
}

#[test]
fn unit_length_conversions_cover_the_family() {
    assert_eq!(unit("10 km to miles"), "6.21371 mi");
    assert_eq!(unit("100 cm in m"), "1 m");
    assert_eq!(unit("1 in to cm"), "2.54 cm");
    assert_eq!(unit("3 ft to in"), "36 in");
    assert_eq!(unit("1 mi to km"), "1.60934 km");
    assert_eq!(unit("2 yd to ft"), "6 ft");
    assert_eq!(unit("1500 mm to m"), "1.5 m");
    assert_eq!(unit("1 m to mm"), "1000 mm");
}

#[test]
fn unit_mass_conversions_cover_the_family() {
    assert_eq!(unit("1 kg to lb"), "2.20462 lb");
    assert_eq!(unit("16 oz to lb"), "1 lb");
    assert_eq!(unit("1 st to lb"), "14 lb");
    assert_eq!(unit("1000 g to kg"), "1 kg");
    assert_eq!(unit("1 t to kg"), "1000 kg");
    assert_eq!(unit("500 mg to g"), "0.5 g");
    assert_eq!(unit("2 lbs to kilograms"), "0.907185 kg");
}

#[test]
fn unit_temperature_conversions_handle_offsets() {
    assert_eq!(unit("0 c to f"), "32 \u{00b0}F");
    assert_eq!(unit("100 c to f"), "212 \u{00b0}F");
    assert_eq!(unit("32 f to c"), "0 \u{00b0}C");
    assert_eq!(unit("212 f to k"), "373.15 K");
    assert_eq!(unit("273.15 k to c"), "0 \u{00b0}C");
    assert_eq!(unit("-40 c to f"), "-40 \u{00b0}F");
    assert_eq!(unit("-40 f to c"), "-40 \u{00b0}C");
    assert_eq!(unit("37 celsius to fahrenheit"), "98.6 \u{00b0}F");
    assert_eq!(unit("100 \u{00b0}C to \u{00b0}F"), "212 \u{00b0}F");
}

#[test]
fn unit_data_conversions_are_decimal_with_optional_binary() {
    assert_eq!(unit("1 kb to b"), "1000 b");
    assert_eq!(unit("1 mb to kb"), "1000 kb");
    assert_eq!(unit("1 gb to mb"), "1000 mb");
    assert_eq!(unit("1 tb to gb"), "1000 gb");
    assert_eq!(unit("1 kib to b"), "1024 b");
    assert_eq!(unit("1 mib to kib"), "1024 kib");
    assert_eq!(unit("1 gib to mib"), "1024 mib");
    assert_eq!(unit("1 kb to kib"), "0.976562 kib");
}

#[test]
fn unit_time_and_speed_conversions_cover_the_families() {
    assert_eq!(unit("500 ms to s"), "0.5 s");
    assert_eq!(unit("1 min to s"), "60 s");
    assert_eq!(unit("3600 sec to hr"), "1 h");
    assert_eq!(unit("2 h to min"), "120 min");
    assert_eq!(unit("1 day to h"), "24 h");
    assert_eq!(unit("1 week to day"), "7 day");
    assert_eq!(unit("100 km/h to mph"), "62.1371 mph");
    assert_eq!(unit("60 mph to km/h"), "96.5606 km/h");
    assert_eq!(unit("10 m/s to km/h"), "36 km/h");
    assert_eq!(unit("1 m/s to mph"), "2.23694 mph");
}

#[test]
fn unit_rejects_incompatible_or_malformed_queries() {
    for query in [
        "10 km to kg",
        "10 km to",
        "10 to km",
        "10 km in",
        "10.5.5 km to m",
        "km to m",
        "NaN km to m",
        "inf km to m",
        "10 parsecs to m",
        "10 km to miles extra",
        "10 apples to oranges",
        "ten km to miles",
    ] {
        assert!(evaluate(query).is_none(), "{query} must not convert");
    }
    let parsed = evaluate("10 km in mi").expect("separator in is accepted");
    assert_eq!(parsed.copy_text(), Some("6.21371 mi"));
}

#[test]
fn site_shortcuts_require_a_query_and_are_url_encoded() {
    assert_eq!(
        evaluate("yt rust lang"),
        Some(QuickCommand::Site {
            label: String::from("Search YouTube: rust lang"),
            url: String::from("https://www.youtube.com/results?search_query=rust%20lang"),
        })
    );
    assert_eq!(
        evaluate("gh a+b"),
        Some(QuickCommand::Site {
            label: String::from("Search GitHub: a+b"),
            url: String::from("https://github.com/search?q=a%2Bb"),
        })
    );
    assert_eq!(
        evaluate("w c++ & rust"),
        Some(QuickCommand::Site {
            label: String::from("Search Wikipedia: c++ & rust"),
            url: String::from("https://en.wikipedia.org/w/index.php?search=c%2B%2B%20%26%20rust"),
        })
    );
    assert_eq!(
        evaluate("w caf\u{00e9}"),
        Some(QuickCommand::Site {
            label: String::from("Search Wikipedia: caf\u{00e9}"),
            url: String::from("https://en.wikipedia.org/w/index.php?search=caf%C3%A9"),
        })
    );
    for query in [
        "yt",
        "yt   ",
        "gh",
        "w",
        "w   ",
        "youtube rust",
        "github rust",
        "wat rust",
        "wish list",
    ] {
        assert!(evaluate(query).is_none(), "{query} must not shortcut");
    }
}

#[test]
fn ordinary_words_never_trigger_quick_commands() {
    for query in [
        "notes",
        "project plan",
        "settings",
        "visual studio code",
        "edge",
        "docs",
        "documents",
        "weather",
        "todays notes",
        "welcome",
    ] {
        assert!(evaluate(query).is_none(), "{query} must be ordinary search");
    }
}

fn fixture_ui(query: &str) -> SearchUiState {
    let snapshot = fixture_snapshot(SearchScope::Global, query, FIXTURE_NOW_UNIX_SECS);
    let mut ui = SearchUiState::fixture(query, snapshot);
    ui.scope = SearchScope::Global;
    ui
}

fn fixture_surface(query: &str, channels: HyperSearchChannels) -> HyperSearchSurface {
    let mut surface = HyperSearchSurface::fixture(
        HyperSearchState::open_fixture(fixture_ui(query), SearchPane::Results),
        Theme::Ios,
        openotch_ui::tokens::ACCENT_CYAN,
    );
    surface.channels = channels;
    surface
}

#[test]
fn gate_on_prepends_the_quick_command_hit_and_gate_off_leaves_hits_alone() {
    let mut off = fixture_surface("2+2", HyperSearchChannels::default());
    assert!(
        !off.search_ui().hits().any(is_quick_command_hit),
        "gate off produces no quick-command hit"
    );
    let off_first = off.search_ui().hits().next().map(|hit| hit.id.clone());
    assert!(!off.set_quick_commands(false));
    assert_eq!(
        off.search_ui().hits().next().map(|hit| hit.id.clone()),
        off_first,
        "gate off keeps the snapshot untouched"
    );

    let mut on = fixture_surface("2+2", HyperSearchChannels::default());
    assert!(on.set_quick_commands(true));
    let first = on.search_ui().hits().next().cloned().expect("quick hit");
    assert_eq!(first.id.as_str(), QUICK_MATH_ID);
    assert_eq!(first.title, "2+2 = 4");
    assert_eq!(first.subtitle, "Copy result");
    assert_eq!(on.search_ui().selected, Some(first.id.clone()));
    assert_eq!(crate::search::actions::hit_kind_label(&first), "Calculator");
    assert_eq!(
        crate::search::actions::first_enabled_action(&first),
        Some(SearchActionKind::CopyPath)
    );
    let mut rt = Runtime::new(
        on,
        crate::search::overlay::hypersearch_view,
        (1280.0, 760.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    assert!(
        rt.find("search-section-header-quick-command").is_some(),
        "quick section header renders with its own key"
    );

    let mut toggled = fixture_surface("2+2", HyperSearchChannels::default());
    assert!(!toggled.set_quick_commands(false));
    assert!(toggled.set_quick_commands(true));
    assert!(toggled.set_quick_commands(false));
    assert!(
        !toggled.search_ui().hits().any(is_quick_command_hit),
        "turning the gate off removes the quick row"
    );
}

#[test]
fn unit_quick_command_copies_the_result_through_fake_clipboard() {
    let (clip_tx, clip_rx) = mpsc::channel();
    let mut surface = fixture_surface(
        "10 km to miles",
        HyperSearchChannels {
            clipboard_tx: Some(clip_tx),
            ..HyperSearchChannels::default()
        },
    );
    assert!(surface.set_quick_commands(true));
    let first = surface
        .search_ui()
        .hits()
        .next()
        .cloned()
        .expect("quick hit");
    assert_eq!(first.id.as_str(), QUICK_UNIT_ID);
    assert_eq!(first.title, "10 km to miles = 6.21371 mi");
    assert_eq!(
        crate::search::actions::hit_kind_label(&first),
        "Unit conversion"
    );
    surface.apply_surface_event(SearchUiEvent::Activate);
    match clip_rx.try_recv().expect("clipboard copy") {
        ClipboardWrite::Text(text) => assert_eq!(text, "6.21371 mi"),
        other => panic!("unexpected clipboard payload: {other:?}"),
    }
    assert_eq!(surface.search_ui().notice.as_deref(), Some("Result copied"));
}

#[test]
fn math_quick_command_copies_the_result_through_fake_clipboard() {
    let (clip_tx, clip_rx) = mpsc::channel();
    let mut surface = fixture_surface(
        "2+2",
        HyperSearchChannels {
            clipboard_tx: Some(clip_tx),
            ..HyperSearchChannels::default()
        },
    );
    assert!(surface.set_quick_commands(true));
    surface.apply_surface_event(SearchUiEvent::Activate);
    match clip_rx.try_recv().expect("clipboard copy") {
        ClipboardWrite::Text(text) => assert_eq!(text, "4"),
        other => panic!("unexpected clipboard payload: {other:?}"),
    }
    assert_eq!(surface.search_ui().notice.as_deref(), Some("Result copied"));
}

#[test]
fn site_quick_command_opens_the_url_through_the_action_worker() {
    let (action_tx, action_rx) = mpsc::sync_channel(4);
    let mut surface = fixture_surface(
        "gh rust lang",
        HyperSearchChannels {
            search_action_tx: Some(action_tx),
            ..HyperSearchChannels::default()
        },
    );
    assert!(surface.set_quick_commands(true));
    let first = surface
        .search_ui()
        .hits()
        .next()
        .cloned()
        .expect("quick hit");
    assert_eq!(first.id.as_str(), QUICK_SITE_ID);
    assert_eq!(
        crate::search::actions::hit_kind_label(&first),
        "Web shortcut"
    );
    assert_eq!(
        crate::search::actions::first_enabled_action(&first),
        Some(SearchActionKind::Open)
    );
    surface.apply_surface_event(SearchUiEvent::Activate);
    let command = action_rx.try_recv().expect("action command");
    let SearchActionCommand::Execute(request) = command else {
        panic!("expected Execute, got {command:?}");
    };
    assert_eq!(request.action, SearchAction::Open);
    assert_eq!(
        request.target,
        ActionTarget::Bookmark {
            url: String::from("https://github.com/search?q=rust%20lang"),
        }
    );
    assert!(
        surface.search_ui().notice.is_none(),
        "opening a URL leaves no error notice"
    );
}

#[test]
fn snapshot_received_while_gate_on_selects_the_quick_command() {
    let (search_tx, _search_rx) = mpsc::channel();
    let mut surface = fixture_surface(
        "notes",
        HyperSearchChannels {
            search_tx: Some(search_tx),
            ..HyperSearchChannels::default()
        },
    );
    surface.set_quick_commands(true);
    assert!(!surface.search_ui().hits().any(is_quick_command_hit));
    surface.apply_surface_event(SearchUiEvent::EditQuery(String::from("2+2")));
    let first = surface
        .search_ui()
        .hits()
        .next()
        .cloned()
        .expect("quick hit");
    assert_eq!(first.id.as_str(), QUICK_MATH_ID);
    assert_eq!(surface.search_ui().selected, Some(first.id.clone()));
    let snapshot = fixture_snapshot(SearchScope::Global, "2+2", FIXTURE_NOW_UNIX_SECS);
    surface.apply_surface_event(SearchUiEvent::Snapshot(snapshot));
    let first = surface
        .search_ui()
        .hits()
        .next()
        .cloned()
        .expect("quick hit");
    assert_eq!(first.id.as_str(), QUICK_MATH_ID);
    assert_eq!(surface.search_ui().selected, Some(first.id));
}

#[test]
fn quick_command_scene_is_registered() {
    let names: Vec<&str> = crate::search::overlay::HYPERSEARCH_SCENES
        .iter()
        .map(|(name, _)| *name)
        .collect();
    assert!(names.contains(&"hypersearch-quick-commands"));
}
