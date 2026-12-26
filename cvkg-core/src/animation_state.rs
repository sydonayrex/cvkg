//! Global counter of in-flight micro-animations.
//!
//! The native frame loop uses this to keep requesting redraws while any spring
//! is unsettled, without requiring every animated component to override
//! `View::needs_update()`.

use std::sync::atomic::{AtomicUsize, Ordering};

static ACTIVE_SPRINGS: AtomicUsize = AtomicUsize::new(0);

/// Record that one spring is currently in motion.
pub fn note_active_spring() {
    ACTIVE_SPRINGS.fetch_add(1, Ordering::Relaxed);
}

/// Record that one spring has settled (pairs with [`note_active_spring`]).
pub fn note_settled_spring() {
    ACTIVE_SPRINGS.fetch_sub(1, Ordering::Relaxed);
}

/// True when at least one spring is still animating.
pub fn has_active_springs() -> bool {
    ACTIVE_SPRINGS.load(Ordering::Relaxed) > 0
}

/// Reset the counter (for tests / headless frame resets).
pub fn reset_active_springs() {
    ACTIVE_SPRINGS.store(0, Ordering::Relaxed);
}
