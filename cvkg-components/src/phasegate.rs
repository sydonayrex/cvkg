//! PhaseGate -- Portal/teleport rendering system.
//!
//! PhaseGate allows overlay content (dropdowns, tooltips, popovers, modals, toasts)
//! to render at the root level instead of inline in the component tree. This prevents
//! clipping by parent scroll containers and ensures correct z-index stacking.

use cvkg_core::{Never, Rect, Renderer, View, load_system_state, update_system_state};
use std::collections::BTreeSet;

/// A portal renders its content at the root level instead of inline.
///
/// Use portals for overlays that must escape their parent's clipping
/// context: dropdowns, tooltips, popovers, modals, toasts.
///
/// # Left limit: Never render portal content inline. If the renderer doesn't
/// support portals, render NOTHING (not the content inline). Rendering inline
/// defeats the entire purpose.
///
/// # Right limit: Don't implement portal nesting. A portal inside a portal
/// is undefined behavior. If detected, the inner portal renders inline into
/// the outer portal's buffer.
#[derive(Clone)]
pub struct PhaseGate<V: View> {
    content: V,
    layer: GateTier,
}

/// Named z-index layers for portals.
///
/// Using named layers instead of raw z-index values prevents z-index
/// arms races where every component picks an arbitrary number and the
/// developer has no idea which layer wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateTier {
    /// Tooltip layer. Highest priority overlay.
    Tooltip = 500,
    /// Dropdown/popover layer.
    Dropdown = 400,
    /// Modal dialog layer.
    Modal = 300,
    /// Toast notification layer.
    Toast = 200,
    /// Floating panel layer (e.g., devtools).
    Floating = 100,
}

impl GateTier {
    /// Numeric z-index used by the renderer's portal stack.
    pub fn z_index(self) -> i32 {
        self as i32
    }

    /// True when `self` stacks above `other`.
    pub fn stacks_above(self, other: Self) -> bool {
        self.z_index() > other.z_index()
    }
}

/// System-state key for the active portal tiers set.
const ACTIVE_PORTAL_TIERS_HASH: u64 = 0x9A7E_0001;

/// Snapshot of currently mounted portal layers, ordered by z-index.
///
/// Named tiers eliminate z-index arms races: callers push a tier when
/// mounting a portal and pop it on unmount, then query
/// [`Self::active_tiers`] to verify which layer wins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PortalLayerStack {
    tiers: BTreeSet<i32>,
}

impl PortalLayerStack {
    /// Mount a portal layer, returning the updated stack.
    pub fn push(tier: GateTier) {
        update_system_state(|s| {
            let mut s = s.clone();
            let mut stack = Self::load();
            stack.tiers.insert(tier.z_index());
            s.set_component_state(ACTIVE_PORTAL_TIERS_HASH, stack);
            s
        });
    }

    /// Unmount a portal layer.
    pub fn pop(tier: GateTier) {
        update_system_state(|s| {
            let mut s = s.clone();
            let mut stack = Self::load();
            stack.tiers.remove(&tier.z_index());
            s.set_component_state(ACTIVE_PORTAL_TIERS_HASH, stack);
            s
        });
    }

    /// Load the active stack from system state.
    pub fn load() -> Self {
        load_system_state()
            .get_component_state::<Self>(ACTIVE_PORTAL_TIERS_HASH)
            .and_then(|g| g.read().ok().map(|v| v.clone()))
            .unwrap_or_default()
    }

    /// Active tiers sorted by z-index ascending (last wins).
    pub fn active_tiers(&self) -> Vec<GateTier> {
        self.tiers
            .iter()
            .filter_map(|&z| match z {
                100 => Some(GateTier::Floating),
                200 => Some(GateTier::Toast),
                300 => Some(GateTier::Modal),
                400 => Some(GateTier::Dropdown),
                500 => Some(GateTier::Tooltip),
                _ => None,
            })
            .collect()
    }
}

impl<V: View> PhaseGate<V> {
    /// Create a new PhaseGate portal wrapping `content` at the given `layer`.
    pub fn new(content: V, layer: GateTier) -> Self {
        Self { content, layer }
    }

    /// Named layer this portal renders into.
    pub fn layer(&self) -> GateTier {
        self.layer
    }
}

impl<V: View> View for PhaseGate<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, _rect: Rect) {
        // Portal content does NOT participate in parent layout.
        // It renders at the full viewport size, ignoring the parent's rect.
        PortalLayerStack::push(self.layer);
        renderer.enter_portal(self.layer.z_index());
        let viewport = renderer.viewport_size();
        self.content.render(renderer, viewport);
        renderer.exit_portal();
        PortalLayerStack::pop(self.layer);
    }
}
