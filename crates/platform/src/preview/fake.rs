//! Deterministic shell-facing fake for the preview host port.
//!
//! The fake records every command the shell sends and lets tests inject the
//! events a live host or preview overlay would report. It never creates a
//! window, registers a DWM thumbnail or touches a real handle.

use std::collections::VecDeque;

use super::{PreviewCommand, PreviewEvent, PreviewHost, PreviewHostError, PreviewWindow};
use crate::taskbar::AppId;

/// A recording fake preview host for shell and state tests.
#[derive(Debug, Default)]
pub struct FakePreviewHost {
    /// Commands accepted in send order.
    commands: Vec<PreviewCommand>,
    /// Queued events waiting for the next poll.
    events: VecDeque<PreviewEvent>,
    /// When set, every send fails with this unavailable reason.
    unavailable: Option<String>,
    /// When true, the fake behaves like a stopped host.
    closed: bool,
}

impl FakePreviewHost {
    /// An empty fake host that records commands and drains no events.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue one event as if the host or overlay emitted it.
    pub fn push_event(&mut self, event: PreviewEvent) {
        self.events.push_back(event);
    }

    /// Queue one [`PreviewEvent::Windows`] answer for a queried app.
    pub fn push_windows(&mut self, app: AppId, windows: Vec<PreviewWindow>, overflow: usize) {
        self.events.push_back(PreviewEvent::Windows {
            app,
            windows,
            overflow,
        });
    }

    /// Make every subsequent send fail because the host is unavailable.
    pub fn fail(&mut self, reason: impl Into<String>) {
        self.unavailable = Some(reason.into());
    }

    /// Clear a previously set unavailable reason.
    pub fn recover(&mut self) {
        self.unavailable = None;
    }

    /// Mark the host stopped; subsequent sends fail as unavailable.
    pub fn close(&mut self) {
        self.closed = true;
    }

    /// Every command accepted so far, in order.
    #[must_use]
    pub fn commands(&self) -> &[PreviewCommand] {
        &self.commands
    }

    /// Move the accepted commands out for assertions and reset the log.
    pub fn take_commands(&mut self) -> Vec<PreviewCommand> {
        std::mem::take(&mut self.commands)
    }

    /// Number of queued events not yet polled.
    #[must_use]
    pub fn queued_events(&self) -> usize {
        self.events.len()
    }

    /// Why the fake currently refuses commands, if it does.
    #[must_use]
    pub fn unavailable_reason(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }
}

impl PreviewHost for FakePreviewHost {
    fn send(&mut self, command: PreviewCommand) -> Result<(), PreviewHostError> {
        if let Some(reason) = &self.unavailable {
            return Err(PreviewHostError::HostUnavailable(reason.clone()));
        }
        if self.closed {
            return Err(PreviewHostError::HostUnavailable(String::from(
                "the preview host has stopped",
            )));
        }
        self.commands.push(command);
        Ok(())
    }

    fn poll(&mut self) -> Option<PreviewEvent> {
        self.events.pop_front()
    }
}
