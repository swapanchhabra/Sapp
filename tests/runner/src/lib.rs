//! Conformance test runner.
//!
//! Discovers every `tests/conformance/**/<name>.sapp` and compares the
//! engine's behaviour with the expectation files next to it:
//! `.tokens` (lexer), `.ast` (parser), `.out` (stdout of a run) and `.err`
//! (diagnostics in the one-line form of `Diagnostic::short`).
//! Adding a test means adding files only. Files whose names start with `_`
//! are helpers (modules imported by tests), not tests.
//!
//! Set `SAPP_BLESS=1` to rewrite existing expectation files with the
//! current output (review the diff before committing).

#![forbid(unsafe_code)]

use sapp_diag::Diagnostic;
use sapp_syntax::SourceFile;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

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
            let helper = p
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with('_'));
            if p.is_dir() && !helper {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "sapp") && !helper {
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
    SourceFile::from_bytes(name, &bytes)
        .map(|s| s.with_origin(path))
        .map_err(|e| short(&e.file, &e.diagnostic))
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

/// A writer the test can read back.
#[derive(Clone, Default)]
pub struct Captured(Rc<RefCell<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Captured {
    /// Everything written so far.
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.borrow()).into_owned()
    }
}

/// Which engine runs a program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineKind {
    /// Tree-walking interpreter.
    Eval,
    /// Bytecode VM.
    Vm,
}

/// Runs a program: (stdout, compile error or traceback).
pub fn run(path: &Path, engine: EngineKind) -> (String, String) {
    let src = match load(path) {
        Ok(s) => Rc::new(s),
        Err(e) => return (String::new(), e),
    };
    let module = match sapp_syntax::compile(&src) {
        Ok(m) => m,
        Err(d) => return (String::new(), short(&src, &d)),
    };
    let input = std::fs::read(path.with_extension("in")).unwrap_or_default();
    let out = Captured::default();
    let result = match engine {
        EngineKind::Eval => sapp_eval::run(
            src,
            &module,
            Box::new(out.clone()),
            Box::new(std::io::Cursor::new(input)),
        ),
        EngineKind::Vm => sapp_vm::run(
            src,
            &module,
            Box::new(out.clone()),
            Box::new(std::io::Cursor::new(input)),
        ),
    };
    (out.text(), result.err().unwrap_or_default())
}

/// All engines.
pub const ENGINES: &[EngineKind] = &[EngineKind::Eval, EngineKind::Vm];

/// The furthest stage available, for `.err` files.
pub fn diagnostics(path: &Path) -> String {
    match ast(path) {
        Outcome::Err(e) => e,
        Outcome::Ok(_) => run(path, EngineKind::Eval).1,
    }
}

/// Checks one test file. Returns a description of each mismatch.
pub fn check(path: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let bless = std::env::var_os("SAPP_BLESS").is_some();
    let mut expectations = 0;
    let mut unexpected = Vec::new();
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
    let runs = path.with_extension("out").exists() || path.with_extension("err").exists();
    if runs {
        for &engine in ENGINES {
            let (out, err) = match ast(path) {
                Outcome::Err(e) => (String::new(), e),
                Outcome::Ok(_) => run(path, engine),
            };
            if path.with_extension("out").exists() {
                compare("out", out);
            }
            if path.with_extension("err").exists() {
                compare("err", err);
            } else if !err.is_empty() {
                unexpected.push(format!(
                    "{}: unexpected error ({engine:?}):\n{err}",
                    path.display()
                ));
            }
        }
    }
    problems.extend(unexpected);
    if expectations == 0 {
        problems.push(format!("{}: no expectation file", path.display()));
    }
    problems
}
