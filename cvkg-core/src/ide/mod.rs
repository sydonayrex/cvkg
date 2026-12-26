//! Pure IDE data model shared by CVKG UI components and host applications.
//!
//! This module contains no LSP, DAP, filesystem, or GUI logic; it only models
//! workspace files, diagnostics, breakpoints, and search results so that UI
//! layers can consume a stable, testable representation.

pub mod file_model;
pub use file_model::*;
