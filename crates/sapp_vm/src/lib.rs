//! Bytecode compiler and virtual machine for Sapp (roadmap phase 3).
//!
//! The VM shares the object model and built-ins of `sapp_eval`
//! (DECISIONS D018) and must behave exactly like the tree-walking
//! interpreter; the conformance runner checks both.

// The only crate allowed to contain `unsafe`, and only in blocks that carry a
// comment justifying them (CLAUDE.md, Style). There are none so far.
#![deny(unsafe_code)]

pub mod code;
pub mod compiler;
pub mod vm;

use sapp_eval::runtime::{format_traceback, Engine, Runtime};
use sapp_syntax::ast::Module;
use sapp_syntax::SourceFile;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::rc::Rc;

/// Compiles and runs a program. On an uncaught exception, returns the
/// traceback text (SPEC §7.2).
pub fn run(
    file: Rc<SourceFile>,
    module: &Module,
    out: Box<dyn Write>,
    input: Box<dyn BufRead>,
) -> Result<(), String> {
    let code = compiler::compile_module(module, file.clone());
    let mut machine = vm::Vm::new(file, Runtime::new(out, input));
    let globals = sapp_eval::gc::vars(HashMap::new());
    let r = machine.run_module(code, globals);
    let _ = machine.rt().out.borrow_mut().flush();
    match r {
        Ok(()) => Ok(()),
        Err(exc) => Err(format_traceback(&mut machine, &exc)),
    }
}
