//! The `sapp` command-line tool.
//!
//! Subcommands (`tokens`, `ast`, later `run`) arrive in execution phase 5.
//! Exit codes follow SPEC §7.2.

#![forbid(unsafe_code)]

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::SUCCESS
}
