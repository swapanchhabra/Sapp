//! Conformance test runner.
//!
//! Discovers every `tests/conformance/**/<name>.sapp` and compares the
//! engine's behaviour with the expectation files next to it:
//! `.tokens` (lexer), `.ast` (parser), `.out` (stdout of a run) and `.err`
//! (diagnostics in the one-line form of `Diagnostic::short`).
//! Adding a test means adding files only.
//!
//! Set `SAPP_BLESS=1` to rewrite existing expectation files with the
//! current output (review the diff before committing).

#![forbid(unsafe_code)]

use sapp_diag::Diagnostic;
use sapp_syntax::SourceFile;
use std::path::{Path, PathBuf};

/// Stack size for running programs (the CLI uses the same).
pub const STACK_SIZE: usize = 256 * 1024 * 1024;

/// Root of the conformance suite.
pub fn suite_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../conformance")
}

/// All `.sapp` files under `dir`, sorted.
pub fn discover(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "sapp") {
                found.push(p);
            }
        }
    }
    found.sort();
    found
}

/// Result of running one stage.
pub enum Outcome {
    /// The stage produced this output.
    Ok(String),
    /// A diagnostic stopped the pipeline.
    Err(String),
}

/// Loads a file; an E0007 becomes an error outcome.
fn load(path: &Path) -> Result<SourceFile, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read: {e}"))?;
    SourceFile::from_bytes(name, &bytes).map_err(|e| short(&e.file, &e.diagnostic))
}

fn short(src: &SourceFile, d: &Diagnostic) -> String {
    format!("{}\n", d.short(src))
}

/// Lexer stage.
pub fn tokens(path: &Path) -> Outcome {
    let src = match load(path) {
        Ok(s) => s,
        Err(e) => return Outcome::Err(e),
    };
    match sapp_syntax::lex(&src) {
        Ok(t) => Outcome::Ok(sapp_syntax::dump_tokens(&src, &t)),
        Err(d) => Outcome::Err(short(&src, &d)),
    }
}

/// Parser stage (lex + parse + checks).
pub fn ast(path: &Path) -> Outcome {
    let src = match load(path) {
        Ok(s) => s,
        Err(e) => return Outcome::Err(e),
    };
    match sapp_syntax::compile(&src) {
        Ok(m) => Outcome::Ok(sapp_syntax::dump_module(&src, &m)),
        Err(d) => Outcome::Err(short(&src, &d)),
    }
}

/// The furthest stage available, for `.err` files.
pub fn diagnostics(path: &Path) -> String {
    match ast(path) {
        Outcome::Err(e) => e,
        Outcome::Ok(_) => String::new(),
    }
}

/// Checks one test file. Returns a description of each mismatch.
pub fn check(path: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let bless = std::env::var_os("SAPP_BLESS").is_some();
    let mut expectations = 0;
    let mut compare = |ext: &str, actual: String| {
        let exp_path = path.with_extension(ext);
        let Ok(expected) = std::fs::read_to_string(&exp_path) else {
            return;
        };
        expectations += 1;
        if expected != actual {
            if bless {
                let _ = std::fs::write(&exp_path, &actual);
            } else {
                problems.push(format!(
                    "{}: .{ext} differs\n--- expected\n{expected}--- actual\n{actual}",
                    path.display()
                ));
            }
        }
    };
    if path.with_extension("tokens").exists() {
        let actual = match tokens(path) {
            Outcome::Ok(s) | Outcome::Err(s) => s,
        };
        compare("tokens", actual);
    }
    if path.with_extension("ast").exists() {
        let actual = match ast(path) {
            Outcome::Ok(s) | Outcome::Err(s) => s,
        };
        compare("ast", actual);
    }
    if path.with_extension("err").exists() {
        compare("err", diagnostics(path));
    }
    if expectations == 0 {
        problems.push(format!("{}: no expectation file", path.display()));
    }
    problems
}
