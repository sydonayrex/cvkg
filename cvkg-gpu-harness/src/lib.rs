//! Headless analytic GPU test harness for CVKG's wgpu/WGSL rendering.
//!
//! Renders offscreen, reads pixels back, and asserts against analytic
//! references — never against screenshots. Fixed seed, fixed camera, no
//! accumulated time. `push_error_scope` stays empty; any NaN/Inf fails.

pub mod gpu;
pub mod reference;
