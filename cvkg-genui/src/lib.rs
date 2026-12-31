//! # cvkg-genui
//!
//! The generative-UI program layer for CVKG. A model writes a compact,
//! statement-oriented program (generative UI language compatible); this crate parses it
//! (including streaming), validates it against a declared component library,
//! evaluates expressions and actions against a synchronous reactive state
//! store, merges incremental edit patches, serializes programs back to source,
//! decodes the response envelope, and projects evaluated programs to generative UI protocol v1.0
//! envelopes.
//!
//! The crate is deliberately dependency-light: `serde`, `serde_json` and
//! `cvkg-core` only. Rendering is a host concern: the host implements
//! [`registry::GenUiComponentRegistry`] to turn evaluated element trees into
//! its own view type. `cvkg_core` is touched only at host boundaries
//! (`State`/`Binding`, `ValidationRule`/`ValidationSchema`).
//!
//! ## Pipeline
//!
//! 1. [`parser::parse`] / [`parser::StreamParser`] — source text to a
//!    [`types::ParseResult`] (entry tree, errors, unresolved names, orphans,
//!    state defaults, query/mutation statements).
//! 2. [`evaluator::evaluate`] / [`runtime::GenUiRuntime`] — expressions,
//!    bindings, actions, forms, queries and mutations.
//! 3. [`merge::merge_statements`] / [`serialize::json_to_openui`] — incremental
//!    edits and the round trip back to source.
//! 4. [`message`] / [`a2ui`] — response envelope and generative UI protocol projection.

pub mod a2ui;
pub mod ast;
pub mod builtins;
pub mod composites;
pub mod evaluator;
pub mod expressions;
pub mod library;
pub mod materialize;
pub mod merge;
pub mod message;
pub mod parser;
pub mod prompt;
pub mod query;
pub mod registry;
pub mod runtime;
pub mod semantic_tokens;
pub mod serialize;
pub mod state;
pub mod statements;
pub mod summary;
pub mod tokens;
pub mod types;
pub mod validation;
pub mod validation_rules;
pub mod value;

pub use library::{GenUiLibrary, ParamMap, compile_schema};
pub use parser::{Parser, StreamParser, create_parser, create_streaming_parser, parse};
pub use registry::GenUiComponentRegistry;
pub use runtime::GenUiRuntime;
pub use state::GenUiState;
pub use types::{ElementNode, ErrorCode, GenUiError, ParseResult};
pub use value::Value;

pub use composites::{cvkg_composite_library, cvkg_composite_params, cvkg_composite_schema};
pub use semantic_tokens::{RgbaToken, SemanticTokens, TypographyRole};
