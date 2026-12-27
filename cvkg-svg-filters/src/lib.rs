#![allow(clippy::missing_fields_in_debug)]
#![allow(clippy::field_reassign_with_default)]
#![recursion_limit = "256"]
//! # CVKG SVG Filters
//!
//! WGPU-based SVG filter primitive evaluation.
//! Parses `usvg::filter::Filter` into a directed acyclic graph of filter primitives,
//! then evaluates each primitive as a WGPU render/compute pass.

pub mod benchmark;
pub mod diagnostics;
pub mod engine;
pub mod graph;
pub mod heatmap;
pub mod pipeline;
pub mod pool;
pub mod types;
pub mod validators;

pub use benchmark::*;
pub use diagnostics::*;
pub use engine::*;
pub use graph::*;
pub use heatmap::*;
pub use pool::*;
pub use types::*;
pub use validators::*;

#[cfg(test)]
mod svg_filters_shader_tests {
    use super::engine::FILTER_SHADER_WGSL;

    #[test]
    fn svg_filter_wgsl_validates_with_naga() {
        let mut frontend = naga::front::wgsl::Frontend::new();
        let module = frontend
            .parse(FILTER_SHADER_WGSL)
            .unwrap_or_else(|e| panic!("svg_filters.wgsl parse failed: {e:?}"));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("svg_filters.wgsl validation failed: {e:?}"));
    }
}
