//! Shared spring-state driver for micro-interactions.
//!
//! Components that animate a scalar between two states (hover, press, focus,
//! enter, exit) all need the same three things: a persistent solver keyed by a
//! stable component hash, a frame tick driven by `renderer.delta_time()`, and a
//! redraw request while the spring is still moving. `use_spring` centralizes
//! that pattern so individual components do not repeat solver bookkeeping.
//!
//! Reduced motion is honored at the solver level: `cvkg_anim::SpringSolver`
//! snaps straight to its target when `set_reduce_motion(true)` is set.

use cvkg_anim::{SpringParams, SpringSolver};
use cvkg_core::{Renderer, load_system_state, update_system_state};

/// Marker recording that a given spring solver is currently counted as active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SpringActiveMarker;

/// Result of stepping a spring for one frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringFrame {
    /// Current interpolated value.
    pub value: f32,
    /// True while the spring has not yet settled at its target.
    pub animating: bool,
}

/// Returns true when motion should be suppressed for this frame.
///
/// Checks the system accessibility preference and the `NO_ANIMATIONS` escape
/// hatch used by tests and CI.
pub fn motion_reduced() -> bool {
    cvkg_core::is_reduced_motion()
        || std::env::var("NO_ANIMATIONS")
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false)
}

/// Initialize a persistent `SpringSolver` under `id` if absent.
///
/// The solver starts at `initial` with `target` so the first frame never jumps.
pub fn init_spring(id: u64, params: SpringParams, initial: f32, target: f32) {
    let exists = load_system_state()
        .get_component_state::<SpringSolver>(id)
        .is_some();
    if !exists {
        let mut solver = SpringSolver::new(params, target, initial);
        solver.set_reduce_motion(motion_reduced());
        update_system_state(|st| {
            let mut next = st.clone();
            next.set_component_state(id, solver);
            next
        });
    }
}

/// Advance the persistent spring `id` toward `target` by one frame.
///
/// Initializes the solver at `target` on first sight, so mounting an animated
/// view does not animate in from zero unless the caller explicitly initialized
/// it otherwise (see `init_spring`).
pub fn tick_spring(
    id: u64,
    params: SpringParams,
    target: f32,
    dt: f32,
    renderer: &mut dyn Renderer,
) -> SpringFrame {
    let state = load_system_state();
    if state.get_component_state::<SpringSolver>(id).is_none() {
        drop(state);
        init_spring(id, params, target, target);
    }

    let state = load_system_state();
    let Some(arc) = state.get_component_state::<SpringSolver>(id) else {
        return SpringFrame {
            value: target,
            animating: false,
        };
    };

    let mut solver = arc.write().unwrap_or_else(|e| e.into_inner());
    solver.set_reduce_motion(motion_reduced());
    solver.set_target(target);
    let value = solver.tick(dt);
    let animating = !solver.is_settled();
    drop(solver);
    drop(arc);

    // Keep the global active count in sync with this solver's transitions.
    let marker_id = spring_hash(id, "spring_active_marker");
    let was_active = state
        .get_component_state::<SpringActiveMarker>(marker_id)
        .is_some();
    if animating && !was_active {
        cvkg_core::note_active_spring();
        update_system_state(|st| {
            let mut next = st.clone();
            next.set_component_state(marker_id, SpringActiveMarker);
            next
        });
    } else if !animating && was_active {
        cvkg_core::note_settled_spring();
        update_system_state(|st| {
            let mut next = st.clone();
            next.component_states.remove(&marker_id);
            next
        });
    }

    if animating {
        renderer.request_redraw();
    }
    SpringFrame { value, animating }
}

/// Convenience wrapper around [`init_spring`] + [`tick_spring`] for a single call.
pub fn use_spring(
    id: u64,
    params: SpringParams,
    target: f32,
    dt: f32,
    renderer: &mut dyn Renderer,
) -> SpringFrame {
    tick_spring(id, params, target, dt, renderer)
}

/// Returns true when any persistent spring solver is still moving.
///
/// Used by the native frame loop to keep requesting redraws while a
/// micro-animation is in flight, without requiring every animated component
/// to override `View::needs_update()`.
pub fn has_active_springs() -> bool {
    cvkg_core::has_active_springs() || load_system_state().has_active_springs()
}

/// Derive a stable secondary animation hash from a state hash and a tag.
pub fn spring_hash(state_hash: u64, tag: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    state_hash.hash(&mut hasher);
    tag.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_hash_is_stable_and_distinct_by_tag() {
        let a = spring_hash(42, "hover");
        let b = spring_hash(42, "press");
        assert_eq!(a, spring_hash(42, "hover"));
        assert_ne!(a, b);
    }
}
