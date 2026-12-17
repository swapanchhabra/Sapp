//! Diagnostics for the Sapp language.
//!
//! Every user-facing message has a stable code (`E0xxx` for compile-time,
//! `R0xxx` for run-time errors) and Punjabi text, catalogued from SPEC §7.3.
//! Rendering follows SPEC §7.1. Filled in during execution phase 3.

#![forbid(unsafe_code)]
