//! In-memory text clipboard history for the open panel.
//!
//! Newest text is first. Pushing text that already exists moves it back to the
//! front instead of adding a duplicate. The history keeps at most
//! [`CLIPBOARD_CAPACITY`] entries and never touches the disk or network; it is
//! cleared when the process exits.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::config::{DEFAULT_CLIPBOARD_LIMIT, clamp_clipboard_limit};

/// A bounded, newest-first history of copied text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardHistory {
    entries: VecDeque<String>,
    limit: usize,
}

impl Default for ClipboardHistory {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            limit: usize::from(DEFAULT_CLIPBOARD_LIMIT),
        }
    }
}

impl ClipboardHistory {
    /// Add text as the newest entry, moving any duplicate to the front.
    ///
    /// Empty text is ignored, and the oldest entry is dropped once the history
    /// reaches the configured limit.
    pub fn push(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        if let Some(index) = self.entries.iter().position(|entry| entry == &text) {
            self.entries.remove(index);
        }
        self.entries.push_front(text);
        self.entries.truncate(self.limit);
    }

    /// Change the retained-entry limit, trimming the oldest entries at once.
    pub fn set_limit(&mut self, limit: u16) {
        self.limit = usize::from(clamp_clipboard_limit(limit));
        self.entries.truncate(self.limit);
    }

    /// The configured retained-entry limit.
    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// The number of stored entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Drop every entry.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Whether there is no stored text.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The newest `count` entries, newest first.
    pub fn recent(&self, count: usize) -> impl Iterator<Item = &str> + '_ {
        self.entries.iter().take(count).map(String::as_str)
    }
}

/// A shared count of live clipboard entries.
///
/// The clipboard worker updates it as text arrives and the settings page reads
/// it to enable Clear history. It never guards the history itself, so no UI
/// frame takes a lock.
#[derive(Clone, Debug, Default)]
pub struct ClipboardCount(Arc<AtomicUsize>);

impl ClipboardCount {
    /// Create an empty count.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The current entry count.
    #[must_use]
    pub fn get(&self) -> usize {
        self.0.load(Ordering::Relaxed)
    }

    /// Replace the count after a push or trim.
    pub fn set(&self, value: usize) {
        self.0.store(value, Ordering::Relaxed);
    }

    /// Mark the history empty after Clear.
    pub fn clear(&self) {
        self.set(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(history: &ClipboardHistory, count: usize) -> Vec<String> {
        history.recent(count).map(str::to_string).collect()
    }

    #[test]
    fn push_is_newest_first_and_caps_at_the_configured_limit() {
        let mut history = ClipboardHistory::default();
        assert!(history.is_empty());

        history.set_limit(10);
        for index in 0..12 {
            history.push(format!("item-{index}"));
        }

        assert_eq!(
            entries(&history, 20),
            (2..12)
                .rev()
                .map(|index| format!("item-{index}"))
                .collect::<Vec<_>>(),
            "the ten newest entries are kept newest first"
        );
        assert_eq!(history.len(), 10);
    }

    #[test]
    fn default_limit_is_fifty_and_set_limit_trims_at_once() {
        let mut history = ClipboardHistory::default();
        assert_eq!(history.limit(), usize::from(DEFAULT_CLIPBOARD_LIMIT));
        for index in 0..20 {
            history.push(format!("item-{index}"));
        }
        assert_eq!(history.len(), 20);

        history.set_limit(10);
        assert_eq!(history.limit(), 10);
        assert_eq!(history.len(), 10);
        assert_eq!(
            entries(&history, 20),
            (10..20)
                .rev()
                .map(|index| format!("item-{index}"))
                .collect::<Vec<_>>(),
            "trimming drops the oldest entries, not the newest"
        );

        history.set_limit(1);
        assert_eq!(history.limit(), 10, "the limit clamps to ten");
        history.set_limit(999);
        assert_eq!(history.limit(), 200, "the limit clamps to two hundred");
    }

    #[test]
    fn push_moves_a_duplicate_to_the_front() {
        let mut history = ClipboardHistory::default();
        history.push(String::from("alpha"));
        history.push(String::from("beta"));
        history.push(String::from("alpha"));

        assert_eq!(
            entries(&history, 10),
            vec![String::from("alpha"), String::from("beta")]
        );
    }

    #[test]
    fn push_ignores_empty_text() {
        let mut history = ClipboardHistory::default();
        history.push(String::new());
        assert!(history.is_empty());
    }

    #[test]
    fn clear_empties_the_history_and_recent_is_bounded() {
        let mut history = ClipboardHistory::default();
        history.push(String::from("one"));
        history.push(String::from("two"));
        history.push(String::from("three"));

        assert_eq!(
            entries(&history, 2),
            vec![String::from("three"), String::from("two")]
        );

        history.clear();
        assert!(history.is_empty());
        assert_eq!(history.recent(4).count(), 0);
    }
}
