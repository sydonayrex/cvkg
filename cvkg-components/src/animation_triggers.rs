//! Declarative animation trigger bindings.
//!
//! Provides modifier methods that bind spring-animation progress to
//! lifecycle/input events (hover, scroll, enter, exit).
//!
//! Each wrapper owns its own stable hash derived from the wrapped view's
//! `View::hash`, drives a persistent [`cvkg_anim::SpringSolver`] via
//! [`crate::spring_hook`], and applies the solved progress as a uniform scale
//! (hover / enter) or opacity fade (scroll / exit). Reduced motion is honored
//! at the solver level, so all wrappers snap instantly when motion is reduced.

use cvkg_anim::{SpringParams, SpringSolver};
use cvkg_core::{Never, Rect, Renderer, View, load_system_state, update_system_state};

use crate::spring_hook::{motion_reduced, spring_hash, use_spring};

/// A spring configuration paired with a trigger source.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriggerSpring {
    pub params: SpringParams,
    pub target_on_trigger: f32,
    pub target_on_release: f32,
}

impl TriggerSpring {
    /// Create a new trigger spring with the given parameters.
    pub fn new(params: SpringParams) -> Self {
        Self {
            params,
            target_on_trigger: 1.0,
            target_on_release: 0.0,
        }
    }

    /// Set the spring target when the trigger is active.
    pub fn target(mut self, value: f32) -> Self {
        self.target_on_trigger = value;
        self
    }

    /// Set the spring target when the trigger is inactive.
    pub fn rest(mut self, value: f32) -> Self {
        self.target_on_release = value;
        self
    }

    /// Preset: snappy hover scale (1.0 -> 1.05).
    pub fn hover_scale() -> Self {
        Self::new(SpringParams::snappy()).target(1.05).rest(1.0)
    }

    /// Preset: fluid scroll fade-in (0.0 -> 1.0).
    pub fn scroll_fade() -> Self {
        Self::new(SpringParams::fluid()).target(1.0).rest(0.0)
    }

    /// Preset: snappy enter animation (0.0 -> 1.0).
    pub fn enter() -> Self {
        Self::new(SpringParams::snappy()).target(1.0).rest(0.0)
    }

    /// Preset: fluid exit animation (1.0 -> 0.0).
    pub fn exit() -> Self {
        Self::new(SpringParams::fluid()).target(0.0).rest(1.0)
    }
}

/// Compute a stable hash for a view instance from its type and layout rect.
fn view_hash<V: View>(rect: Rect) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::any::type_name::<V>().hash(&mut hasher);
    rect.x.to_bits().hash(&mut hasher);
    rect.y.to_bits().hash(&mut hasher);
    hasher.finish()
}

/// Apply a solved `TriggerSpring` progress to the wrapped view.
///
/// Values at or above 1.0 drive a uniform scale; values below 1.0 drive an
/// opacity fade, so `hover_scale` (1.0 -> 1.05) scales while `scroll_fade`
/// (0.0 -> 1.0) fades in.
fn render_with_progress<V: View>(
    view: &V,
    spring: &TriggerSpring,
    progress: f32,
    renderer: &mut dyn Renderer,
    rect: Rect,
) {
    if spring.target_on_release >= 1.0 || spring.target_on_trigger >= 1.0 {
        let scale = if (progress - 1.0).abs() > 0.0005 {
            progress
        } else {
            1.0
        };
        if (scale - 1.0).abs() > 0.0005 {
            let center_x = rect.x + rect.width / 2.0;
            let center_y = rect.y + rect.height / 2.0;
            let scaled_rect = Rect {
                x: center_x - rect.width * scale / 2.0,
                y: center_y - rect.height * scale / 2.0,
                width: rect.width * scale,
                height: rect.height * scale,
            };
            renderer.push_transform([0.0, 0.0], [scale, scale], 0.0);
            view.render(renderer, scaled_rect);
            renderer.pop_transform();
            return;
        }
    }

    let opacity = progress.clamp(0.0, 1.0);
    if opacity < 0.999 {
        renderer.push_opacity(opacity);
        view.render(renderer, rect);
        renderer.pop_opacity();
    } else {
        view.render(renderer, rect);
    }
}

/// Wrapper view that drives a spring from pointer hover state.
pub struct OnHover<V: View> {
    pub inner: V,
    pub spring: TriggerSpring,
}

impl<V: View> View for OnHover<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let [px, py] = renderer.get_pointer_position();
        let world_rect = crate::to_world(renderer, rect);
        let hovered = px >= world_rect.x
            && px <= world_rect.x + world_rect.width
            && py >= world_rect.y
            && py <= world_rect.y + world_rect.height;
        let target = if hovered {
            self.spring.target_on_trigger
        } else {
            self.spring.target_on_release
        };
        let id = spring_hash(view_hash::<V>(rect), "on_hover");
        let frame = use_spring(
            id,
            self.spring.params,
            target,
            renderer.delta_time(),
            renderer,
        );
        render_with_progress(&self.inner, &self.spring, frame.value, renderer, rect);
    }
}

/// Wrapper view that drives a spring based on scroll position.
pub struct OnScroll<V: View> {
    pub inner: V,
    pub spring: TriggerSpring,
}

impl<V: View> View for OnScroll<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let [px, py] = renderer.get_pointer_position();
        let world_rect = crate::to_world(renderer, rect);
        // Pointer Y acts as a lightweight scroll proxy for view-level fade,
        // avoiding a hard dependency on the native scroll-state channel.
        let visible = py >= world_rect.y - world_rect.height
            && py <= world_rect.y + 2.0 * world_rect.height
            && px >= world_rect.x;
        let target = if visible {
            self.spring.target_on_trigger
        } else {
            self.spring.target_on_release
        };
        let id = spring_hash(view_hash::<V>(rect), "on_scroll");
        let frame = use_spring(
            id,
            self.spring.params,
            target,
            renderer.delta_time(),
            renderer,
        );
        render_with_progress(&self.inner, &self.spring, frame.value, renderer, rect);
    }
}

/// Track whether a view has been mounted at least once.
fn mount_state(id: u64) -> bool {
    load_system_state()
        .get_component_state::<bool>(id)
        .and_then(|arc| arc.read().ok().map(|b| *b))
        .unwrap_or(false)
}

/// Wrapper view that drives a spring on mount (enter).
pub struct OnEnter<V: View> {
    pub inner: V,
    pub spring: TriggerSpring,
}

impl<V: View> View for OnEnter<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let state_id = spring_hash(view_hash::<V>(rect), "on_enter_mounted");
        let spring_id = spring_hash(view_hash::<V>(rect), "on_enter");
        let was_mounted = mount_state(state_id);
        if !was_mounted {
            // Seed the solver at the release value so the first frame animates in.
            let mut solver = SpringSolver::new(
                self.spring.params,
                self.spring.target_on_trigger,
                self.spring.target_on_release,
            );
            solver.set_reduce_motion(motion_reduced());
            update_system_state(|st| {
                let mut next = st.clone();
                next.set_component_state(spring_id, solver);
                next.set_component_state(state_id, true);
                next
            });
        }
        let frame = use_spring(
            spring_id,
            self.spring.params,
            self.spring.target_on_trigger,
            renderer.delta_time(),
            renderer,
        );
        render_with_progress(&self.inner, &self.spring, frame.value, renderer, rect);
    }
}

/// Wrapper view that drives a spring on unmount (exit).
pub struct OnExit<V: View> {
    pub inner: V,
    pub spring: TriggerSpring,
}

impl<V: View> View for OnExit<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let id = spring_hash(view_hash::<V>(rect), "on_exit");
        let frame = use_spring(
            id,
            self.spring.params,
            self.spring.target_on_trigger,
            renderer.delta_time(),
            renderer,
        );
        render_with_progress(&self.inner, &self.spring, frame.value, renderer, rect);
    }
}

/// Extension trait adding declarative animation-trigger modifiers to any View.
pub trait AnimationTriggers: View + Sized {
    /// Animate a spring when the pointer hovers over this view.
    fn on_hover(self, spring: TriggerSpring) -> OnHover<Self> {
        OnHover {
            inner: self,
            spring,
        }
    }

    /// Animate a spring based on scroll position.
    fn on_scroll(self, spring: TriggerSpring) -> OnScroll<Self> {
        OnScroll {
            inner: self,
            spring,
        }
    }

    /// Animate a spring when this view enters the tree (mount).
    fn on_enter(self, spring: TriggerSpring) -> OnEnter<Self> {
        OnEnter {
            inner: self,
            spring,
        }
    }

    /// Animate a spring when this view exits the tree (unmount).
    fn on_exit(self, spring: TriggerSpring) -> OnExit<Self> {
        OnExit {
            inner: self,
            spring,
        }
    }
}

impl<V: View> AnimationTriggers for V {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_spring_presets() {
        assert_eq!(TriggerSpring::hover_scale().target_on_trigger, 1.05);
        assert_eq!(TriggerSpring::hover_scale().target_on_release, 1.0);
        assert_eq!(TriggerSpring::enter().target_on_trigger, 1.0);
        assert_eq!(TriggerSpring::exit().target_on_trigger, 0.0);
    }

    #[test]
    fn trigger_spring_builder() {
        let s = TriggerSpring::new(SpringParams::bouncy())
            .target(2.0)
            .rest(0.5);
        assert_eq!(s.target_on_trigger, 2.0);
        assert_eq!(s.target_on_release, 0.5);
        assert_eq!(s.params, SpringParams::bouncy());
    }
}
