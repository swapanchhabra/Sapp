//! Front end of the Sapp language.
//!
//! Source map and NFC normalizer, lexer, tokens, syntax tree and parser.
//! Keyword tables are generated from `keywords.toml` by `build.rs`;
//! no Gurmukhi keyword is written by hand here.

#![forbid(unsafe_code)]

pub mod keywords;
pub mod source;

pub use sapp_diag::{Diagnostic, Location, Span};
pub use source::{InvalidUtf8, SourceFile};
