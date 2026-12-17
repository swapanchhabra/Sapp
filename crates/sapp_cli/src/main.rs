//! The `sapp` command-line tool.
//!
//! Arguments are parsed by hand rather than with `clap`, so that every
//! message, including usage errors, is Punjabi and comes from the diagnostic
//! catalogue (DECISIONS D017). Exit codes follow SPEC §7.2.

#![forbid(unsafe_code)]
// This binary's job is to write to the terminal.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod commands;
mod json;
mod lsp;
mod words;

use std::process::ExitCode;

/// Stack for the engines, which recurse (SPEC §5.7 allows 1000 calls).
const STACK_SIZE: usize = 256 * 1024 * 1024;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let worker = std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || commands::dispatch(&args));
    match worker.map(|h| h.join()) {
        Ok(Ok(code)) => ExitCode::from(code),
        // A panic would be a bug in Sapp itself, never the user's fault.
        _ => ExitCode::from(70),
    }
}
