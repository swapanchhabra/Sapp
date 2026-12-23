//! Tree-walking reference interpreter for Sapp (roadmap phase 2), and the
//! object model it shares with the bytecode VM (`sapp_vm`).

#![forbid(unsafe_code)]

pub mod builtins;
pub mod docs;
pub mod gc;
pub mod int;
pub mod interp;
pub mod methods;
pub mod modules;
pub mod runtime;
pub mod scope;
pub mod stdlib;
pub mod text;
pub mod value;
pub mod words;

pub use interp::Interp;
pub use runtime::{Engine, Runtime};

use sapp_syntax::ast::{Module, StmtKind};
use sapp_syntax::SourceFile;
use std::io::{BufRead, Write};
use std::rc::Rc;

/// Runs a compiled program. On an uncaught exception, returns the traceback
/// text (SPEC §7.2).
pub fn run(
    file: Rc<SourceFile>,
    module: &Module,
    out: Box<dyn Write>,
    input: Box<dyn BufRead>,
) -> Result<(), String> {
    let mut interp = Interp::new(file.clone(), Runtime::new(out, input));
    let env = Interp::module_env();
    let r = interp.run_module(file, module, &env);
    let _ = interp.rt().out.borrow_mut().flush();
    match r {
        Ok(()) => Ok(()),
        Err(exc) => Err(runtime::format_traceback(&mut interp, &exc)),
    }
}

/// An interactive session: each chunk of code runs in the same module scope.
pub struct Repl {
    interp: Interp,
    env: Rc<interp::Env>,
}

impl Repl {
    /// A session writing to `out` and reading `ਪੁੱਛੋ` input from `input`.
    pub fn new(out: Box<dyn Write>, input: Box<dyn BufRead>) -> Repl {
        let file = Rc::new(SourceFile::new("<repl>", ""));
        Repl {
            interp: Interp::new(file, Runtime::new(out, input)),
            env: Interp::module_env(),
        }
    }

    /// Reads a command from the same buffered input used by the program.
    pub fn read_line(&mut self, line: &mut String) -> std::io::Result<usize> {
        self.interp.rt().input.borrow_mut().read_line(line)
    }

    /// Runs one chunk. A lone expression's value is returned for display.
    /// Errors (compile-time or uncaught) come back as rendered text.
    pub fn feed(&mut self, code: &str) -> Result<Option<String>, String> {
        let file = Rc::new(SourceFile::new("<repl>", code));
        let module = sapp_syntax::compile(&file).map_err(|d| d.render(&*file))?;
        let result = match module.body.as_slice() {
            [stmt] => match &stmt.kind {
                StmtKind::Expr(e) => {
                    self.interp
                        .eval_in(file.clone(), e, &self.env)
                        .and_then(|v| match v {
                            value::Value::None => Ok(None),
                            v => runtime::repr(&mut self.interp, &v).map(Some),
                        })
                }
                _ => self
                    .interp
                    .run_module(file.clone(), &module, &self.env)
                    .map(|()| None),
            },
            _ => self
                .interp
                .run_module(file.clone(), &module, &self.env)
                .map(|()| None),
        };
        let _ = self.interp.rt().out.borrow_mut().flush();
        result.map_err(|exc| runtime::format_traceback(&mut self.interp, &exc))
    }
}
