//! A11yBeacon -- Live Region Accessibility Integration.
//!
//! Provides screen reader announcements for dynamic content changes.
//! Wraps any view and announces messages when content changes.

use cvkg_core::{AnnouncementPriority, Never, Rect, Renderer, View};
use std::sync::{Arc, Mutex};

/// Thread-safe queue for live-region announcements produced by event handlers.
///
/// Event handlers receive an `Event` and cannot borrow `&mut dyn Renderer`, so
/// they push messages here; the next `View::render` drains the queue via
/// [`Renderer::announce`]. This lets interactive widgets (menus, dialogs,
/// async IDE status updates) emit real screen-reader announcements.
#[derive(Clone, Default, Debug)]
pub struct A11yLiveQueue {
    pending: Arc<Mutex<Vec<(String, AnnouncementPriority)>>>,
}

impl A11yLiveQueue {
    /// Queue a polite announcement for the next render.
    pub fn announce(&self, message: impl Into<String>) {
        self.announce_with(message, AnnouncementPriority::Polite);
    }

    /// Queue an announcement with explicit priority.
    pub fn announce_with(&self, message: impl Into<String>, priority: AnnouncementPriority) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.push((message.into(), priority));
        }
    }

    /// Drain queued messages and forward them to `renderer.announce`.
    pub fn flush(&self, renderer: &mut dyn Renderer) {
        let messages: Vec<_> = self
            .pending
            .lock()
            .map(|mut p| std::mem::take(&mut *p))
            .unwrap_or_default();
        for (message, priority) in messages {
            renderer.announce(&message, priority);
        }
    }

    /// Number of messages waiting to be flushed.
    pub fn pending_count(&self) -> usize {
        self.pending.lock().map(|p| p.len()).unwrap_or(0)
    }
}

/// A wrapper that announces content changes to screen readers.
///
/// Use A11yBeacon for dynamic content that screen reader users need to be
/// notified about: toast notifications, form validation errors, streaming
/// text updates, search result counts.
#[derive(Clone)]
pub struct A11yBeacon<V: View> {
    content: V,
    message: String,
    priority: AnnouncementPriority,
}

impl<V: View> A11yBeacon<V> {
    /// Create a new A11yBeacon that announces `message` with the given `priority`.
    pub fn new(content: V, message: impl Into<String>, priority: AnnouncementPriority) -> Self {
        Self {
            content,
            message: message.into(),
            priority,
        }
    }

    /// Set a new announcement message.
    pub fn set_message(&mut self, message: impl Into<String>) {
        self.message = message.into();
    }

    /// Get the current announcement message.
    pub fn message(&self) -> &str {
        &self.message
    }
}

impl<V: View> View for A11yBeacon<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        // Announce the message (renderer queues it for the screen reader).
        // Only announce non-empty messages.
        if !self.message.is_empty() {
            renderer.announce(&self.message, self.priority);
        }
        self.content.render(renderer, rect);
    }
}

/// Extension trait for adding accessibility announcements to any view.
pub trait A11yBeaconExt: View + Sized {
    /// Wrap this view with a polite accessibility announcement.
    fn announce(self, message: impl Into<String>) -> A11yBeacon<Self> {
        A11yBeacon::new(self, message, AnnouncementPriority::Polite)
    }

    /// Wrap this view with an assertive accessibility announcement.
    fn announce_urgent(self, message: impl Into<String>) -> A11yBeacon<Self> {
        A11yBeacon::new(self, message, AnnouncementPriority::Assertive)
    }
}

impl<T: View + Sized> A11yBeaconExt for T {}
