use crate::Renderer;
use std::cell::Cell;
use std::sync::Arc;

/// Type for frame callback lists.
pub(crate) type SubscriberList<T> = Arc<std::sync::Mutex<Vec<Box<dyn Fn(&T) + Send + Sync>>>>;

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
pub(crate) fn invoke_subscribers_safely<T>(subs: &SubscriberList<T>, val: &T) -> usize
where
    T: 'static,
{
    let guard = match subs.lock() {
        Ok(g) => g,
        Err(poisoned) => {
            tracing::warn!("[invoke_subscribers_safely] subscriber lock poisoned, recovering");
            poisoned.into_inner()
        }
    };
    for cb in guard.iter() {
        cb(val);
    }
    guard.len()
}

/// Invoke only subscribers with the given component IDs.
/// The subscriber list is indexed by component ID (position in vec).
pub(crate) fn invoke_subscribers_by_id<T>(subs: &SubscriberList<T>, val: &T, ids: &[u64]) -> usize
where
    T: 'static,
{
    let guard = match subs.lock() {
        Ok(g) => g,
        Err(poisoned) => {
            tracing::warn!("[invoke_subscribers_by_id] subscriber lock poisoned, recovering");
            poisoned.into_inner()
        }
    };
    let mut count = 0;
    for id in ids {
        if let Some(cb) = guard.get(*id as usize) {
            cb(val);
            count += 1;
        }
    }
    count
}
