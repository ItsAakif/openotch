//! In-memory text clipboard history for the open panel.
//!
//! Newest text is first. Pushing text that already exists moves it back to the
//! front instead of adding a duplicate. The history keeps at most
//! [`CLIPBOARD_CAPACITY`] entries and never touches the disk or network; it is
//! cleared when the process exits.

use std::collections::VecDeque;

/// Number of text entries kept in memory.
const CLIPBOARD_CAPACITY: usize = 10;

/// A bounded, newest-first history of copied text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ClipboardHistory {
    entries: VecDeque<String>,
}

impl ClipboardHistory {
    /// Add text as the newest entry, moving any duplicate to the front.
    ///
    /// Empty text is ignored, and the oldest entry is dropped once the history
    /// is full.
    pub fn push(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        if let Some(index) = self.entries.iter().position(|entry| entry == &text) {
            self.entries.remove(index);
        }
        self.entries.push_front(text);
        self.entries.truncate(CLIPBOARD_CAPACITY);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn entries(history: &ClipboardHistory, count: usize) -> Vec<String> {
        history.recent(count).map(str::to_string).collect()
    }

    #[test]
    fn push_is_newest_first_and_caps_at_ten() {
        let mut history = ClipboardHistory::default();
        assert!(history.is_empty());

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
