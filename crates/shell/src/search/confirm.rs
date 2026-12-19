//! Shared uninstall confirmation dialog and copy for Start search and HyperSearch.
//!
//! The dialog renders above the search content using existing panel and
//! popover tokens. It is a Rune modal rooted in a focusable No button, so the
//! surface behind stays inert and fields stop receiving keys until the dialog
//! closes. No is the safe default and Yes is the emphasised action.

use openotch_platform::search::{ActionTarget, CatalogLauncher, SearchHit, UninstallVia};
use openotch_ui::rune::{El, Key, KeyEvent, Tx, col, el, row, text};
use openotch_ui::theme::{BarTokens, PanelTokens};
use openotch_ui::tokens;

use super::state::{ConfirmButton, ConfirmUninstall, SearchUiEvent, SearchUiState};
use super::surface::SearchSurface;
use crate::taskbar::{PopoverClip, popover_surface};

/// Stable Rune key of the focused default No button.
pub(crate) const CONFIRM_NO_KEY: &str = "uninstall-confirm-no";
const CONFIRM_POPUP_KEY: &str = "uninstall-confirm-popup";
const CONFIRM_TITLE_KEY: &str = "uninstall-confirm-title";
const CONFIRM_BODY_KEY: &str = "uninstall-confirm-body";
const CONFIRM_YES_KEY: &str = "uninstall-confirm-yes";
/// Honest, mode-agnostic body copy under the dialog title.
const CONFIRM_BODY: &str =
    "This opens the app's uninstaller or Apps settings. Windows may ask for permission.";

/// The app display name used in the dialog title, notices and pin labels.
#[must_use]
pub(crate) fn app_display_name(hit: &SearchHit) -> String {
    match &hit.target {
        ActionTarget::App { name, .. } if !name.trim().is_empty() => name.clone(),
        _ => hit.title.clone(),
    }
}

/// The exact honest notice after a confirmed uninstall action finishes.
#[must_use]
pub(crate) fn uninstall_done_notice(via: UninstallVia, name: &str) -> String {
    match via {
        UninstallVia::Direct | UninstallVia::Msi => {
            format!("Opened the uninstaller for {name}. Finish in its window.")
        }
        UninstallVia::Msix => format!("Windows finished removing {name}."),
        UninstallVia::AppsSettings => {
            format!("Opened Apps settings. Finish uninstalling {name} there.")
        }
    }
}

/// The honest confirmation body for the target: packaged catalog AUMIDs in
/// Direct mode state that Windows closes the app and removes it for this
/// account, with Apps settings as the fallback; other targets keep the
/// mode-agnostic uninstaller or Apps settings copy.
#[must_use]
pub(crate) fn confirm_body(hit: Option<&SearchHit>, name: &str) -> String {
    if matches!(
        hit.map(|hit| &hit.target),
        Some(ActionTarget::App {
            launcher: CatalogLauncher::Aumid(_),
            ..
        })
    ) {
        format!(
            "Windows will close {name} and remove it for your account, or open Apps settings for you to finish."
        )
    } else {
        String::from(CONFIRM_BODY)
    }
}

/// Map one key while the confirmation dialog is open.
///
/// Returns the dialog event for Escape, Left/Right/Tab, Enter and Space on the
/// focused button; every other key is consumed without an event.
#[must_use]
pub(crate) fn map_confirm_key(event: &KeyEvent, focus: ConfirmButton) -> Option<SearchUiEvent> {
    if event.mods.ctrl || event.mods.cmd || event.mods.alt {
        return None;
    }
    let activate = |focus: ConfirmButton| {
        Some(match focus {
            ConfirmButton::No => SearchUiEvent::ConfirmCancel,
            ConfirmButton::Yes => SearchUiEvent::ConfirmYes,
        })
    };
    match &event.key {
        Key::Escape => Some(SearchUiEvent::ConfirmCancel),
        Key::Left => Some(SearchUiEvent::ConfirmMove(-1)),
        Key::Right => Some(SearchUiEvent::ConfirmMove(1)),
        Key::Tab if event.mods.shift => Some(SearchUiEvent::ConfirmMove(-1)),
        Key::Tab => Some(SearchUiEvent::ConfirmMove(1)),
        Key::Enter => activate(focus),
        Key::Text(value) if value == " " => activate(focus),
        _ => None,
    }
}

/// The dialog event for one key while a confirmation is open, if any.
#[must_use]
pub(crate) fn confirm_event(event: &KeyEvent, state: &SearchUiState) -> Option<SearchUiEvent> {
    state
        .confirm_uninstall
        .as_ref()
        .and_then(|confirm| map_confirm_key(event, confirm.focus))
}

/// Dialog-root key preview: consumes every key while the confirmation is open.
pub(crate) fn confirm_key_preview<S: SearchSurface>(
    state: &mut S,
    event: &KeyEvent,
    _tx: &mut Tx,
) -> bool {
    if state.search_ui().confirm_uninstall.is_none() {
        return false;
    }
    if let Some(ui_event) = confirm_event(event, state.search_ui()) {
        state.apply_surface_event(ui_event);
    }
    true
}

/// Build the modal confirmation layer placed above search content.
pub(crate) fn confirm_overlay<S: SearchSurface>(
    state: &S,
    bar: &BarTokens,
    panel: &PanelTokens,
    confirm: &ConfirmUninstall,
) -> El {
    let search = panel.search;
    let title = format!("Uninstall {}?", confirm.name);
    let hit = state.search_ui().hit(&confirm.hit_id);
    let body_text = confirm_body(hit, &confirm.name);
    let fill = if bar.body.a >= 0.5 {
        bar.body
    } else {
        bar.chip
    };
    let focus_ink = search.focus_ring_color.unwrap_or(bar.accent);
    let no_focused = confirm.focus == ConfirmButton::No;
    let yes_focused = confirm.focus == ConfirmButton::Yes;

    let no_button = el()
        .key(CONFIRM_NO_KEY)
        .h(tokens::CONTROL_HEIGHT)
        .min_w(tokens::CONTROL_HEIGHT * 2.0)
        .px(tokens::BUTTON_PILL_PADDING)
        .radius(tokens::BUTTON_PILL_RADIUS)
        .fill(if no_focused {
            search.focus_fill
        } else {
            tokens::TRANSPARENT
        })
        .border(
            if no_focused {
                search.focus_ring
            } else {
                tokens::CARD_BORDER_WIDTH
            },
            if no_focused {
                focus_ink
            } else {
                tokens::HAIRLINE
            },
        )
        .center()
        .hit()
        .role("button")
        .label_static("No")
        .help("No")
        .focusable(true)
        .autofocus()
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut S| s.apply_surface_event(SearchUiEvent::ConfirmCancel))
        .child(
            text(String::from("No"))
                .font(tokens::PILL_TEXT)
                .color(bar.text),
        );

    let mut yes_button = el()
        .key(CONFIRM_YES_KEY)
        .h(tokens::CONTROL_HEIGHT)
        .min_w(tokens::CONTROL_HEIGHT * 2.0)
        .px(tokens::BUTTON_PILL_PADDING)
        .radius(tokens::BUTTON_PILL_RADIUS)
        .fill(bar.accent)
        .center()
        .hit()
        .role("button")
        .label_static("Yes")
        .help("Yes")
        .focusable(true)
        .hover(panel.state_hover)
        .press_scale(tokens::PRESS_SCALE)
        .on_press(|s: &mut S| s.apply_surface_event(SearchUiEvent::ConfirmYes))
        .child(
            text(String::from("Yes"))
                .font(tokens::PILL_TEXT)
                .color(bar.on_accent),
        );
    if yes_focused {
        yes_button = yes_button.border(search.focus_ring, bar.text);
    }

    let body = col()
        .w_full()
        .padding(tokens::SEARCH_CONFIRM_PADDING)
        .gap(tokens::SEARCH_CONFIRM_GAP)
        .child(
            text(title.clone())
                .key(CONFIRM_TITLE_KEY)
                .font(search.action_text)
                .color(bar.text)
                .wrap(),
        )
        .child(
            text(body_text)
                .key(CONFIRM_BODY_KEY)
                .font(search.hit_meta_text)
                .color(bar.text_secondary)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(search.icon_gap)
                .items_center()
                .justify_end()
                .child(no_button)
                .child(yes_button),
        );

    let dialog = popover_surface(
        panel,
        bar,
        fill,
        tokens::CARD_RADIUS,
        PopoverClip::Rounded,
        body,
    )
    .w(tokens::SEARCH_CONFIRM_WIDTH)
    .key(CONFIRM_POPUP_KEY)
    .role("dialog")
    .label(title)
    .modal(true, |s: &mut S| {
        s.apply_surface_event(SearchUiEvent::ConfirmCancel);
    })
    .on_key_preview(confirm_key_preview::<S>);

    el().absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .radius(tokens::CARD_RADIUS)
        .fill(tokens::SEARCH_CONFIRM_SCRIM)
        .center()
        .child(dialog)
}
