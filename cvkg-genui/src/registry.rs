//! The rendering seam between this crate and a host.
//!
//! `cvkg-genui` never depends on a renderer or on component implementations.
//! The harness or CLI implements [`GenUiComponentRegistry`] to turn evaluated
//! element trees into its own view type (for CVKG, a `cvkg_core::View`).

use crate::types::ElementNode;
use crate::value::Value;

/// Maps evaluated generative-UI elements to a host's rendered output.
pub trait GenUiComponentRegistry {
    /// The host's rendered output (for CVKG, a view tree).
    type Output;
    /// The host's render error.
    type Error: std::error::Error;

    /// Whether the registry can render a component name.
    fn knows(&self, component: &str) -> bool;

    /// Every component name the registry renders, for prompt generation.
    fn catalog(&self) -> Vec<String>;

    /// Render one evaluated element. Props are already evaluated; nested
    /// elements appear as [`Value::Element`] and must be rendered recursively
    /// through this same method.
    fn render(&mut self, element: &ElementNode) -> Result<Self::Output, Self::Error>;

    /// Render a primitive or data value (text, a number, a nested list).
    fn render_value(&mut self, value: &Value) -> Result<Self::Output, Self::Error>;
}
