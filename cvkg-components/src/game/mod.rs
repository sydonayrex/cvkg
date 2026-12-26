//! Game UI primitives for CVKG.
//!
//! HealthBar, MiniMap, and DPadControl components for common game screens,
//! plus the theme-derived game palette and wave game component modules.

pub mod ability_slots;
pub mod dpad;
pub mod health_bar;
pub mod inventory;
pub mod inventory_view;
pub mod menus;
pub mod meter_styles;
pub mod meters;
pub mod minimap;
pub mod narrative;
pub mod palette;
pub mod prompts;
pub mod social;
pub mod spatial;

pub use dpad::{DPadControl, DPadDirection};
pub use health_bar::HealthBar;
pub use inventory_view::{InventoryItem, InventoryScreen};
pub use meters::*;
pub use minimap::{MapMarker, MiniMap};
pub use palette::*;
