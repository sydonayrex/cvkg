//! Game UI primitives for CVKG.
//!
//! HealthBar, MiniMap, and DPadControl components for common game screens,
//! plus the theme-derived game palette and wave game component modules.

pub mod ability_slots;
pub mod compass_styles;
pub mod dpad;
pub mod health_bar;
pub mod hotbar_styles;
pub mod inventory;
pub mod inventory_view;
pub mod journal_views;
pub mod menus;
pub mod meter_styles;
pub mod meters;
pub mod minimap;
pub mod minimap_styles;
pub mod narrative;
pub mod palette;
pub mod prompts;
pub mod social;
pub mod spatial;

pub use compass_styles::{CompassWaypoint, StyledCompass};
pub use dpad::{DPadControl, DPadDirection};
pub use health_bar::HealthBar;
pub use hotbar_styles::{StyledAbility, StyledHotbar};
pub use inventory_view::{InventoryItem, InventoryScreen};
pub use journal_views::{JournalObjective, JournalOverview};
pub use meters::*;
pub use minimap::{MapMarker, MiniMap};
pub use minimap_styles::{MapPoint, MapPointKind, StyledMiniMap};
pub use palette::*;
