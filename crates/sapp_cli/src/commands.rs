//! Subcommands of `sapp`.

use sapp_diag::catalogue::USAGE;
use sapp_diag::{Code, Diagnostic};
use sapp_syntax::SourceFile;
use std::io::Write;

/// Exit code: success.
pub const OK: u8 = 0;
/// Exit code: uncaught run-time error.
pub const RUNTIME_ERROR: u8 = 1;
/// Exit code: compile-time (lex/parse) error, or a usage error.
pub const COMPILE_ERROR: u8 = 2;

/// Runs the command line `args` (without the program name).
pub fn dispatch(args: &[String]) -> u8 {
    let mut it = args.iter().map(String::as_str);
    match (it.next(), it.next(), it.next()) {
        (None, ..) | (Some("help" | "ਮਦਦ" | "--help" | "-h"), None, _) => {
            print!("{USAGE}");
            OK
        }
        (Some("tokens"), Some(file), None) => tokens(file),
        (Some("ast"), Some(file), None) => ast(file),
        (Some(cmd), ..) => {
            eprintln!("{}", plain(&Diagnostic::new(Code::E0302).arg("cmd", cmd)));
            COMPILE_ERROR
        }
    }
}

/// A diagnostic without a source location.
pub fn plain(d: &Diagnostic) -> String {
    format!("ਗਲਤੀ[{}]: {}", d.code.as_str(), d.message())
}

/// Reads and normalizes a file, printing E0301/E0007 on failure.
pub fn load(path: &str) -> Result<SourceFile, u8> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(_) => {
            eprintln!("{}", plain(&Diagnostic::new(Code::E0301).arg("file", path)));
            return Err(COMPILE_ERROR);
        }
    };
    SourceFile::from_bytes(path, &bytes).map_err(|e| {
        eprint!("{}", e.diagnostic.render(&e.file));
        COMPILE_ERROR
    })
}

/// Writes to stdout, ignoring a closed pipe (`sapp tokens f | head`).
pub fn out(text: &str) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.flush();
}

fn tokens(path: &str) -> u8 {
    let src = match load(path) {
        Ok(s) => s,
        Err(code) => return code,
    };
    match sapp_syntax::lex(&src) {
        Ok(t) => {
            out(&sapp_syntax::dump_tokens(&src, &t));
            OK
        }
        Err(d) => {
            eprint!("{}", d.render(&src));
            COMPILE_ERROR
        }
    }
}

fn ast(path: &str) -> u8 {
    let src = match load(path) {
        Ok(s) => s,
        Err(code) => return code,
    };
    match sapp_syntax::compile(&src) {
        Ok(m) => {
            out(&sapp_syntax::dump_module(&src, &m));
            OK
        }
        Err(d) => {
            eprint!("{}", d.render(&src));
            COMPILE_ERROR
        }
    }
}

#[allow(dead_code)]
const _: u8 = RUNTIME_ERROR;
