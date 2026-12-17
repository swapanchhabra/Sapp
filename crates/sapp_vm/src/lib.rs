//! Bytecode compiler, virtual machine and mark-and-sweep garbage collector.
//!
//! Empty until roadmap phase 3.

// The only crate allowed to contain `unsafe`, and only in blocks that carry a
// comment justifying them (CLAUDE.md, Style). `deny` rather than `forbid` so a
// justified block can opt in with a local `#[allow(unsafe_code)]`.
#![deny(unsafe_code)]
