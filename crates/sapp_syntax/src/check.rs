//! Compile-time checks after parsing (SPEC §4 notes):
//! E0105 `ਮੋੜੋ` outside a function, E0106 `ਰੁਕੋ`/`ਅੱਗੇ` outside a loop.
//! (E0108, invalid assignment targets, is reported by the parser.)
//! E0110 is reported for `ਨਾਲ` (with), whose semantics are not defined yet
//! (SPEC §5.12).

use crate::ast::*;
use crate::keywords::Keyword;
use sapp_diag::{Code, Diagnostic};

/// Runs every check; returns the first error.
pub fn check(module: &Module) -> Result<(), Diagnostic> {
    block(
        &module.body,
        Ctx {
            in_function: false,
            in_loop: false,
        },
    )
}

#[derive(Clone, Copy)]
struct Ctx {
    in_function: bool,
    in_loop: bool,
}

fn block(body: &[Stmt], ctx: Ctx) -> Result<(), Diagnostic> {
    body.iter().try_for_each(|s| stmt(s, ctx))
}

fn stmt(s: &Stmt, ctx: Ctx) -> Result<(), Diagnostic> {
    match &s.kind {
        StmtKind::Return(_) if !ctx.in_function => Err(Diagnostic::new(Code::E0105)
            .arg("kw", Keyword::Return.canonical())
            .at(s.span)),
        StmtKind::Break if !ctx.in_loop => Err(Diagnostic::new(Code::E0106)
            .arg("kw", Keyword::Break.canonical())
            .at(s.span)),
        StmtKind::Continue if !ctx.in_loop => Err(Diagnostic::new(Code::E0106)
            .arg("kw", Keyword::Continue.canonical())
            .at(s.span)),
        StmtKind::If { branches, orelse } => {
            for (_, b) in branches {
                block(b, ctx)?;
            }
            orelse.as_ref().map_or(Ok(()), |b| block(b, ctx))
        }
        StmtKind::While { body, .. } | StmtKind::For { body, .. } => block(
            body,
            Ctx {
                in_loop: true,
                ..ctx
            },
        ),
        StmtKind::Try {
            body,
            handlers,
            finally,
        } => {
            block(body, ctx)?;
            for h in handlers {
                block(&h.body, ctx)?;
            }
            finally.as_ref().map_or(Ok(()), |b| block(b, ctx))
        }
        StmtKind::With { .. } => Err(Diagnostic::new(Code::E0110)
            .arg("feature", Keyword::With.canonical())
            .at(s.span)),
        StmtKind::FunctionDef(f) => block(
            &f.body,
            Ctx {
                in_function: true,
                in_loop: false,
            },
        ),
        StmtKind::ClassDef { body, .. } => block(
            body,
            Ctx {
                in_function: false,
                in_loop: false,
            },
        ),
        _ => Ok(()),
    }
}
