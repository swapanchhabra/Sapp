//! Subcommands of `sapp`.

use sapp_diag::catalogue::{fill, FMT_DONE, FMT_NEEDED, USAGE, VERSION};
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
    if args.first().map(String::as_str) == Some("fmt") {
        return fmt(args.get(1..).unwrap_or_default());
    }
    let mut it = args.iter().map(String::as_str);
    match (it.next(), it.next(), it.next()) {
        (None, ..) | (Some("help" | "ਮਦਦ" | "--help" | "-h"), None, _) => {
            out(USAGE);
            OK
        }
        (Some("version" | "--version" | "-V"), None, _) => {
            let version = env!("CARGO_PKG_VERSION").to_string();
            out(&line(&fill(VERSION, &[("version", version)])));
            OK
        }
        (Some("run" | "ਚਲਾਓ"), Some("--vm"), Some(file)) if it.len() == 0 => {
            run(file, Engine::Vm)
        }
        (Some("run" | "ਚਲਾਓ"), Some("--eval"), Some(file)) if it.len() == 0 => {
            run(file, Engine::Eval)
        }
        (Some("run" | "ਚਲਾਓ"), Some("--vm" | "--eval"), None) => usage_error(),
        (Some("run" | "ਚਲਾਓ"), Some(file), None) => run(file, Engine::default()),
        (Some("repl"), None, _) => repl(),
        (Some("lsp"), None, _) => crate::lsp::serve(),
        (Some(file), None, _) if file.ends_with(".sapp") => run(file, Engine::default()),
        (Some("tokens"), Some(file), None) => tokens(file),
        (Some("ast"), Some(file), None) => ast(file),
        // A known command with missing or extra arguments.
        (Some("run" | "ਚਲਾਓ" | "tokens" | "ast" | "repl" | "lsp"), ..) => usage_error(),
        (Some(cmd), ..) => {
            err(&line(&plain(&Diagnostic::new(Code::E0302).arg("cmd", cmd))));
            COMPILE_ERROR
        }
    }
}

/// Shows the help on stderr, for a command that is missing its arguments.
fn usage_error() -> u8 {
    err(USAGE);
    COMPILE_ERROR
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
            err(&line(&plain(
                &Diagnostic::new(Code::E0301).arg("file", path),
            )));
            return Err(COMPILE_ERROR);
        }
    };
    SourceFile::from_bytes(path, &bytes).map_err(|e| {
        err(&e.diagnostic.render(&e.file));
        COMPILE_ERROR
    })
}

/// Writes to stdout, ignoring a closed pipe (`sapp tokens f | head`).
/// Used instead of `print!`, which panics when the reader has gone away.
pub fn out(text: &str) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.flush();
}

/// Writes to stderr, ignoring a closed pipe; the counterpart of [`out`].
pub fn err(text: &str) {
    let _ = std::io::stderr().lock().write_all(text.as_bytes());
}

/// `text` with a line break at the end.
fn line(text: &str) -> String {
    format!("{text}\n")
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
            err(&d.render(&src));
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
            err(&d.render(&src));
            COMPILE_ERROR
        }
    }
}

/// Which engine `sapp run` uses.
#[derive(Clone, Copy, Default)]
enum Engine {
    /// The tree-walking reference interpreter.
    Eval,
    /// The bytecode VM (default).
    #[default]
    Vm,
}

fn run(path: &str, engine: Engine) -> u8 {
    let src = match load(path) {
        Ok(s) => std::rc::Rc::new(s),
        Err(code) => return code,
    };
    let module = match sapp_syntax::compile(&src) {
        Ok(m) => m,
        Err(d) => {
            err(&d.render(&*src));
            return COMPILE_ERROR;
        }
    };
    let out = Box::new(std::io::BufWriter::new(std::io::stdout()));
    let input = Box::new(std::io::BufReader::new(std::io::stdin()));
    let result = match engine {
        Engine::Eval => sapp_eval::run(src, &module, out, input),
        Engine::Vm => sapp_vm::run(src, &module, out, input),
    };
    match result {
        Ok(()) => OK,
        Err(trace) => {
            err(&trace.to_string());
            RUNTIME_ERROR
        }
    }
}

/// Interactive mode: a line ending in `:` starts a block that ends at an
/// empty line.
fn repl() -> u8 {
    let input = Box::new(std::io::stdin().lock());
    let mut session = sapp_eval::Repl::new(Box::new(std::io::stdout()), input);
    let mut chunk = String::new();
    loop {
        out(if chunk.is_empty() {
            "ਸੱਪ> "
        } else {
            "...  "
        });
        let mut text = String::new();
        if matches!(session.read_line(&mut text), Ok(0) | Err(_)) {
            out("\n");
            return OK;
        }
        let in_block = !chunk.is_empty();
        chunk.push_str(text.trim_end_matches(['\r', '\n']));
        chunk.push('\n');
        if (in_block && !text.trim().is_empty()) || (!in_block && text.trim_end().ends_with(':')) {
            continue;
        }
        match session.feed(&chunk) {
            Ok(Some(v)) => out(&line(&v.to_string())),
            Ok(None) => {}
            Err(e) => err(&e.to_string()),
        }
        chunk.clear();
    }
}

/// `sapp fmt [--check] files…`: exit 1 with `--check` if any file would change.
fn fmt(args: &[String]) -> u8 {
    let check = args.first().map(String::as_str) == Some("--check");
    let files = if check {
        args.get(1..).unwrap_or_default()
    } else {
        args
    };
    if files.is_empty() {
        return usage_error();
    }
    let mut status = OK;
    for path in files {
        let src = match load(path) {
            Ok(s) => s,
            Err(code) => return code,
        };
        let formatted = match sapp_syntax::format_source(&src) {
            Ok(f) => f,
            Err(d) => {
                err(&d.render(&src));
                return COMPILE_ERROR;
            }
        };
        if formatted == src.original() {
            continue;
        }
        let msg = |t: &str| fill(t, &[("file", path.clone())]);
        if check {
            out(&line(&msg(FMT_NEEDED)));
            status = RUNTIME_ERROR;
        } else if std::fs::write(path, formatted).is_ok() {
            out(&line(&msg(FMT_DONE)));
        } else {
            let d = Diagnostic::new(Code::E0301).arg("file", path.as_str());
            err(&line(&plain(&d)));
            return COMPILE_ERROR;
        }
    }
    status
}
