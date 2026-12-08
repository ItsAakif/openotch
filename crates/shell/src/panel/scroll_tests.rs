//! The shared panel scroll affordance: every list tab gets a bounded vertical
//! viewport, an edge fade and two page chevrons.

use openotch_ui::rune::{Env, Runtime};
use openotch_ui::theme::Theme;
use openotch_ui::tokens;

use crate::notch::{NotchState, PanelTab, Visibility, view};
use crate::panel::notifications::{NotificationEntry, NotificationFeed};

fn runtime(state: NotchState) -> Runtime<NotchState> {
    let viewport = (tokens::PANEL_WIDTH * 2.0, tokens::PANEL_HEIGHT * 2.0);
    let mut rt = Runtime::new(state, view, viewport, Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn element(rt: &Runtime<NotchState>, key: &str) -> openotch_ui::rune::ElementInfo {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn filled_notifications() -> NotificationFeed {
    let mut feed = NotificationFeed::default();
    for index in 0..18 {
        feed.push(NotificationEntry::new(
            index,
            "App",
            format!("Alert {index}"),
            String::from("Detail"),
            u64::from(index) * 60,
            String::from("14:32"),
        ));
    }
    feed
}

fn list_state(theme: Theme, panel: PanelTab) -> NotchState {
    NotchState {
        visibility: Visibility::Open,
        theme,
        panel,
        notifications: filled_notifications(),
        ..Default::default()
    }
}

fn viewport_key(theme: Theme, panel: PanelTab) -> &'static str {
    match theme {
        Theme::Haze | Theme::Nothing => "notifications-panel-scroll-area",
        _ => match panel {
            PanelTab::Clipboard => "clipboard-panel-scroll-area",
            PanelTab::Calls => "calls-panel-scroll-area",
            PanelTab::Notifications => "notifications-panel-scroll-area",
            PanelTab::Links => "links-panel-scroll-area",
            PanelTab::Shelf => "shelf-panel-scroll-area",
            _ => unreachable!("only list tabs are asserted here"),
        },
    }
}

#[test]
fn every_list_tab_has_the_shared_scroll_affordance() {
    for theme in [Theme::Ios, Theme::Material] {
        for panel in [
            PanelTab::Clipboard,
            PanelTab::Calls,
            PanelTab::Notifications,
            PanelTab::Links,
            PanelTab::Shelf,
        ] {
            let rt = runtime(list_state(theme, panel));
            assert!(
                rt.find(viewport_key(theme, panel)).is_some(),
                "{theme:?} {panel:?} exposes the scroll area"
            );
        }
    }
}

#[test]
fn empty_lists_keep_the_viewport_but_draw_no_chevrons() {
    let rt = runtime(NotchState {
        visibility: Visibility::Open,
        theme: Theme::Material,
        panel: PanelTab::Notifications,
        ..Default::default()
    });
    assert!(rt.find("notifications-panel-scroll-area").is_some());
    assert!(
        rt.find("notifications-panel-scroll-down").is_none(),
        "an empty list has nothing to page"
    );
}

#[test]
fn the_notification_viewport_is_bounded_and_overflows() {
    let rt = runtime(list_state(Theme::Material, PanelTab::Notifications));
    let panel = element(&rt, "notifications-panel");
    assert_eq!(
        panel.scroll_axes,
        [false, true],
        "the shared region scrolls vertically"
    );
    assert!(
        rt.scroll_at_bottom("notifications-panel").is_some(),
        "the notification list registers a scroll viewport"
    );
    let list = element(&rt, "notifications-list");
    assert!(
        list.rect[3] > panel.rect[3],
        "18 rows ({}) overflow the {} pt viewport",
        list.rect[3],
        panel.rect[3]
    );

    let down = element(&rt, "notifications-panel-scroll-down");
    let up = element(&rt, "notifications-panel-scroll-up");
    assert_eq!(down.role, "button");
    assert_eq!(down.label.as_deref(), Some("Scroll down"));
    assert!(down.focusable, "the down chevron takes focus");
    assert_eq!(up.label.as_deref(), Some("Scroll up"));
    assert!(up.focusable, "the up chevron takes focus");
    assert!(
        (down.rect[0] - up.rect[0]).abs() < 0.5,
        "the chevrons share one column: {:?} {:?}",
        up.rect,
        down.rect
    );
}

#[test]
fn an_overfull_clipboard_reveals_the_chevrons() {
    let mut state = list_state(Theme::Material, PanelTab::Clipboard);
    for index in 0..5 {
        state.clipboard.push(format!("entry {index}"));
    }
    let rt = runtime(state);
    assert!(
        rt.find("clipboard-row-4").is_some(),
        "the scroll region mounts rows past the three that fit"
    );
    assert!(rt.find("clipboard-panel-scroll-down").is_some());
    assert!(rt.find("clipboard-panel-scroll-up").is_some());
}
