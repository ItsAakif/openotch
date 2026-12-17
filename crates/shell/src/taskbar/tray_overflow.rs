//! Tray-overflow flyout state, event application and keyboard navigation.
//!
//! The flyout owns one snapshot and one optional worker channel. Opening it
//! requests exactly one `Refresh`; a press sends `Invoke { id }` for the id
//! minted by the latest snapshot. A successful invoke closes the flyout, while
//! a failure keeps it open with an honest notice. The view only reads this
//! state, so no OS call ever runs in the frame loop.

use std::sync::mpsc::Sender;

use openotch_platform::tray_overflow::{
    MAX_TRAY_ICON_SIDE, MAX_TRAY_OVERFLOW_ITEMS, TrayIcon, TrayIconImage, TrayOverflowCommand,
    TrayOverflowEvent, TrayOverflowSnapshot,
};
use openotch_ui::rune::{Key, Pixels, Tx};

use super::BarState;
use super::flyout::FlyoutState;

/// Why the flyout body is loading, ready or unavailable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TrayOverflowPhase {
    /// A refresh is in flight and no snapshot has arrived yet.
    #[default]
    Loading,
    /// The probe succeeded; an empty item list is the honest empty state.
    Ready,
    /// The probe failed, with a human-readable reason.
    Unavailable(String),
}

/// Everything the tray-overflow flyout body and keyboard path read.
#[derive(Clone)]
pub struct TrayOverflowUi {
    /// Current loading/ready/unavailable state.
    pub phase: TrayOverflowPhase,
    /// Hidden tray icons from the latest ready snapshot.
    pub items: Vec<TrayIcon>,
    /// Keyboard focus index into [`Self::items`].
    pub focus: Option<usize>,
    /// Invoke failure notice shown inside the flyout.
    pub notice: Option<String>,
    /// Worker command channel; `None` in headless scenes and tests.
    pub tx: Option<Sender<TrayOverflowCommand>>,
    icon_pixels: Vec<Option<Pixels>>,
}

impl Default for TrayOverflowUi {
    fn default() -> Self {
        Self {
            phase: TrayOverflowPhase::Loading,
            items: Vec::new(),
            focus: None,
            notice: None,
            tx: None,
            icon_pixels: Vec::new(),
        }
    }
}

impl TrayOverflowUi {
    /// Apply one snapshot, uploading bounded icon pixels when it changed.
    ///
    /// Returns whether the visible state changed. A malformed icon is dropped
    /// to the view's monogram fallback instead of being painted.
    pub fn apply_snapshot(&mut self, snapshot: TrayOverflowSnapshot) -> bool {
        let next_phase = match snapshot.availability {
            openotch_platform::tray_overflow::TrayAvailability::Ready => TrayOverflowPhase::Ready,
            openotch_platform::tray_overflow::TrayAvailability::Unavailable(reason) => {
                TrayOverflowPhase::Unavailable(reason)
            }
        };
        let items: Vec<TrayIcon> = snapshot
            .items
            .into_iter()
            .take(MAX_TRAY_OVERFLOW_ITEMS)
            .map(|mut item| {
                item.icon = item.icon.filter(TrayIconImage::is_valid);
                item
            })
            .collect();
        let mut changed = self.phase != next_phase || self.items != items;
        if self.focus.take().is_some() {
            changed = true;
        }
        if self.notice.take().is_some() {
            changed = true;
        }
        self.phase = next_phase;
        self.items = items;
        if changed {
            self.icon_pixels = self
                .items
                .iter()
                .map(|item| item.icon.as_ref().and_then(upload_icon))
                .collect();
        }
        changed
    }

    /// Request one fresh snapshot and enter the loading state.
    ///
    /// Called once when the flyout opens and on an explicit Refresh action.
    /// With no worker channel the state becomes an honest unavailable reason
    /// instead of inventing icons.
    pub fn request_refresh(&mut self) -> bool {
        self.focus = None;
        self.notice = None;
        self.items.clear();
        self.icon_pixels.clear();
        self.phase = TrayOverflowPhase::Loading;
        let Some(tx) = &self.tx else {
            self.phase = TrayOverflowPhase::Unavailable(String::from(
                "Tray icons are unavailable in this run",
            ));
            return true;
        };
        if tx.send(TrayOverflowCommand::Refresh).is_err() {
            self.phase =
                TrayOverflowPhase::Unavailable(String::from("The tray icons worker has stopped"));
        }
        true
    }

    /// Open the flyout by clearing transient state and requesting one refresh.
    pub fn open(&mut self) -> bool {
        self.request_refresh()
    }

    /// Invoke one visible item by snapshot index.
    ///
    /// Returns `true` when the command reached the worker. A missing item,
    /// missing channel or stopped worker sets an honest notice instead.
    pub fn invoke(&mut self, index: usize) -> bool {
        let Some(item) = self.items.get(index) else {
            return false;
        };
        let id = item.id;
        let Some(tx) = &self.tx else {
            self.notice = Some(String::from("Tray icons are unavailable in this run"));
            return false;
        };
        match tx.send(TrayOverflowCommand::Invoke { id }) {
            Ok(()) => true,
            Err(_) => {
                self.notice = Some(String::from("The tray icons worker has stopped"));
                false
            }
        }
    }

    /// Clear the keyboard cursor and invoke notice without touching the list.
    pub fn clear_transient(&mut self) -> bool {
        let mut changed = false;
        if self.focus.take().is_some() {
            changed = true;
        }
        if self.notice.take().is_some() {
            changed = true;
        }
        changed
    }

    /// The uploaded pixels for the item at `index`, when extraction succeeded.
    #[must_use]
    pub fn icon_pixels(&self, index: usize) -> Option<&Pixels> {
        self.icon_pixels.get(index).and_then(Option::as_ref)
    }

    /// Whether any focusable item is visible.
    #[must_use]
    pub fn has_items(&self) -> bool {
        self.phase == TrayOverflowPhase::Ready && !self.items.is_empty()
    }
}

/// Upload one bounded tray icon into a Rune pixel handle.
fn upload_icon(icon: &TrayIconImage) -> Option<Pixels> {
    if !icon.is_valid() || icon.width > MAX_TRAY_ICON_SIDE || icon.height > MAX_TRAY_ICON_SIDE {
        return None;
    }
    let pixels = Pixels::new();
    pixels.set(icon.width, icon.height, icon.rgba.clone());
    Some(pixels)
}

impl BarState {
    /// Apply one tray-overflow worker event to the bar.
    ///
    /// A snapshot replaces the body state; a successful invoke closes an open
    /// tray-overflow flyout, while a failure keeps it open with an honest
    /// notice. A late result for a closed or reopened flyout (an id outside
    /// the current snapshot) changes nothing.
    pub fn apply_tray_overflow_event(&mut self, event: TrayOverflowEvent) -> bool {
        match event {
            TrayOverflowEvent::Snapshot(snapshot) => self.tray_overflow.apply_snapshot(snapshot),
            TrayOverflowEvent::InvokeResult { id, result } => {
                if !matches!(self.flyout, FlyoutState::TrayOverflow { .. }) {
                    return false;
                }
                if !self.tray_overflow.items.iter().any(|item| item.id == id) {
                    return false;
                }
                match result {
                    Ok(()) => {
                        self.flyout.close();
                        self.tray_overflow.focus = None;
                        self.tray_overflow.notice = None;
                        true
                    }
                    Err(reason) => {
                        let notice = if reason.trim().is_empty() {
                            String::from("The tray icon could not be invoked")
                        } else {
                            reason
                        };
                        if self.tray_overflow.notice.as_deref() == Some(notice.as_str()) {
                            return false;
                        }
                        self.tray_overflow.notice = Some(notice);
                        true
                    }
                }
            }
        }
    }
}

/// Handle one root-preview key while the tray-overflow flyout is showing.
///
/// Arrows move the grid cursor, Enter or Space invokes the focused item and
/// scrolls the selected tile into view. Escape is handled by the root preview
/// so one press closes the flyout without touching Quick Settings.
pub(crate) fn key(state: &mut BarState, key: &Key, tx: &mut Tx) -> bool {
    if !state.tray_overflow.has_items() {
        return false;
    }
    let count = state.tray_overflow.items.len().min(MAX_TRAY_OVERFLOW_ITEMS);
    let columns = state.tokens().panel().tray_overflow.columns.max(1);
    match key {
        Key::Left => move_focus(state, -1, count, tx),
        Key::Right => move_focus(state, 1, count, tx),
        Key::Up => move_focus(state, -(columns as isize), count, tx),
        Key::Down => move_focus(state, columns as isize, count, tx),
        Key::Home => set_focus(state, 0, tx),
        Key::End => set_focus(state, count.saturating_sub(1), tx),
        Key::Enter => {
            let Some(index) = state.tray_overflow.focus else {
                return false;
            };
            if index < count {
                state.tray_overflow.invoke(index);
            }
            true
        }
        Key::Text(text) if text == " " => {
            let Some(index) = state.tray_overflow.focus else {
                return false;
            };
            if index < count {
                state.tray_overflow.invoke(index);
            }
            true
        }
        _ => false,
    }
}

/// Move the grid cursor by a signed delta, wrapping inside the visible items.
fn move_focus(state: &mut BarState, delta: isize, count: usize, tx: &mut Tx) -> bool {
    if count == 0 {
        return false;
    }
    let next = match state.tray_overflow.focus {
        Some(index) => (index as isize + delta).rem_euclid(count as isize) as usize,
        None if delta >= 0 => 0,
        None => count - 1,
    };
    set_focus(state, next, tx)
}

/// Place the grid cursor on one index and scroll its tile into view.
fn set_focus(state: &mut BarState, index: usize, tx: &mut Tx) -> bool {
    state.tray_overflow.focus = Some(index);
    tx.scroll_into_view(format!("tray-overflow-icon-{index}"));
    true
}

/// The neutral monogram plate text derived from an accessible name.
///
/// Up to two word initials are used (`USB eject` -> `UE`, `Docker` -> `D`);
/// a name with no alphanumeric character falls back to a question mark. It
/// never guesses or copies an application logo.
#[must_use]
pub fn monogram_label(name: &str) -> String {
    let mut letters = String::new();
    for word in name.split_whitespace() {
        if let Some(character) = word.chars().find(|character| character.is_alphanumeric()) {
            letters.extend(character.to_uppercase());
            if letters.chars().count() >= 2 {
                break;
            }
        }
    }
    if letters.is_empty() {
        String::from("?")
    } else {
        letters
    }
}
