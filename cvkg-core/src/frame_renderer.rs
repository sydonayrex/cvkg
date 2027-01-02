use crate::Renderer;
use std::cell::Cell;
use std::sync::Arc;

/// Type for frame callback lists.
pub(crate) type SubscriberList<T> = Arc<std::sync::Mutex<Vec<Arc<dyn Fn(&T) + Send + Sync>>>>;

pub trait FrameRenderer<E = ()>: Renderer {
    fn begin_frame(&mut self) -> E;
    fn render_frame(&mut self) {
        // Default implementation does nothing - override for custom frame rendering
    }
    fn end_frame(&mut self, encoder: E);
}

thread_local! {
    /// Phase 3b/3c: per-thread translation set by the owning `GpuRenderer`
    /// (`push_vnode` / `push_translation`). Drawing primitives that emit
    /// screen-pixel rects/lines/text read it via
    /// `current_renderer_translation()` and add it to their vertices.
    ///
    /// This is **thread-local, not process-global**: each window renders on
    /// its own thread, so a shared atomic would let one window's `push_vnode`
    /// offset leak into another window's frame. The default is `(0.0, 0.0)`.
    ///
    /// Packed as `u64`: low 32 bits = `x.to_bits()`, high 32 = `y.to_bits()`.
    static RENDERER_TRANSLATION: Cell<u64> = const { Cell::new(0) };
}

#[inline(always)]
fn pack_translation(t: glam::Vec2) -> u64 {
    let x_bits = t.x.to_bits() as u64;
    let y_bits = t.y.to_bits() as u64;
    (y_bits << 32) | x_bits
}

#[inline(always)]
fn unpack_translation(bits: u64) -> glam::Vec2 {
    let x = f32::from_bits(bits as u32);
    let y = f32::from_bits((bits >> 32) as u32);
    glam::Vec2::new(x, y)
}

/// Read the current cumulative translation pushed by the owning
/// Renderer via `push_translation` / `push_vnode` on this thread.
/// Returns `glam::Vec2::ZERO` if no translation is active.
#[inline(always)]
pub fn current_renderer_translation() -> glam::Vec2 {
    RENDERER_TRANSLATION.with(|bits| unpack_translation(bits.get()))
}

/// Set the current cumulative translation. Called by the owning
/// Renderer's `push_vnode` / `push_translation`. Components and
/// primitives should not call this directly.
#[inline(always)]
#[doc(hidden)]
pub fn set_renderer_translation(translation: glam::Vec2) {
    RENDERER_TRANSLATION.with(|bits| bits.set(pack_translation(translation)));
}

/// Safely invoke all subscribers with a value, returning the count of successful invocations.
///
/// Snapshots the subscriber list under the mutex and releases the lock before
/// invoking callbacks so reentrant `subscribe` / `set` calls cannot deadlock.
/// Each callback is wrapped in `catch_unwind` so a panicking subscriber cannot
/// abort notification of subsequent subscribers or poison the mutex.
pub(crate) fn invoke_subscribers_safely<T>(subs: &SubscriberList<T>, val: &T) -> usize
where
    T: 'static,
{
    let snapshot = {
        let guard = match subs.lock() {
            Ok(g) => g,
            Err(poisoned) => {
                tracing::warn!("[invoke_subscribers_safely] subscriber lock poisoned, recovering");
                poisoned.into_inner()
            }
        };
        guard.clone()
    };

    let mut succeeded = 0usize;
    for cb in &snapshot {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cb(val))) {
            Ok(()) => succeeded += 1,
            Err(_) => {
                tracing::error!("[invoke_subscribers_safely] subscriber callback panicked");
            }
        }
    }
    succeeded
}

#[cfg(test)]
mod p0_subscriber_tests {
    use super::*;
    use crate::State;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn reentrant_subscribe_inside_callback_does_not_deadlock() {
        let state = State::new(0u32);
        let state_clone = state.clone();
        let inner_fired = Arc::new(AtomicUsize::new(0));
        let inner_fired_clone = Arc::clone(&inner_fired);

        state.subscribe(move |&v| {
            if v == 1 {
                let c = Arc::clone(&inner_fired_clone);
                state_clone.subscribe(move |&v2| {
                    c.store(v2 as usize, Ordering::SeqCst);
                });
            }
        });

        state.set(1);
        state.set(2);
        assert_eq!(inner_fired.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn panicking_subscriber_isolated_and_does_not_poison() {
        let state = State::new(0u32);
        let count = Arc::new(AtomicUsize::new(0));
        let count_clone = Arc::clone(&count);

        state.subscribe(|_| panic!("boom"));
        state.subscribe(move |&v| {
            count_clone.store(v as usize, Ordering::SeqCst);
        });

        state.set(7);
        assert_eq!(count.load(Ordering::SeqCst), 7);
    }
}
