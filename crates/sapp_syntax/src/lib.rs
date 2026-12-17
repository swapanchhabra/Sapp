//! Front end of the Sapp language.
//!
//! Source map and NFC normalizer, lexer, tokens, syntax tree and parser.
//! Keyword tables are generated from `keywords.toml` by `build.rs`
//! (execution phase 2); no Gurmukhi keyword is written by hand here.

#![forbid(unsafe_code)]

pub mod keywords;
