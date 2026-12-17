//! Static scope analysis (SPEC §5.6): which names a function assigns
//! (its locals), and which it declares `ਸਾਂਝਾ` or `ਬਾਹਰਲਾ`.

use sapp_syntax::ast::*;
use std::collections::HashSet;

/// Names of one function scope.
#[derive(Debug, Default, Clone)]
pub struct ScopeInfo {
    /// Assigned in the function and not declared global/nonlocal (includes parameters).
    pub locals: HashSet<String>,
    /// Declared `ਸਾਂਝਾ`.
    pub globals: HashSet<String>,
    /// Declared `ਬਾਹਰਲਾ`.
    pub nonlocals: HashSet<String>,
}

/// Analyzes a function body with its parameters.
pub fn analyze(params: &[Param], body: &[Stmt]) -> ScopeInfo {
    let mut info = ScopeInfo::default();
    let mut assigned = HashSet::new();
    for p in params {
        assigned.insert(p.name.name.clone());
    }
    block(body, &mut assigned, &mut info);
    info.locals = assigned
        .into_iter()
        .filter(|n| !info.globals.contains(n) && !info.nonlocals.contains(n))
        .collect();
    info
}

/// Analyzes a lambda (parameters only).
pub fn analyze_lambda(params: &[Param]) -> ScopeInfo {
    ScopeInfo {
        locals: params.iter().map(|p| p.name.name.clone()).collect(),
        ..ScopeInfo::default()
    }
}

fn block(body: &[Stmt], assigned: &mut HashSet<String>, info: &mut ScopeInfo) {
    for s in body {
        stmt(s, assigned, info);
    }
}

/// Names bound by an assignment target.
pub fn target_names(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Name(n) => {
            out.insert(n.clone());
        }
        ExprKind::Tuple(items) | ExprKind::List(items) => {
            for i in items {
                target_names(i, out);
            }
        }
        _ => {}
    }
}

fn stmt(s: &Stmt, assigned: &mut HashSet<String>, info: &mut ScopeInfo) {
    match &s.kind {
        StmtKind::Assign { target, .. } | StmtKind::AugAssign { target, .. } => {
            target_names(target, assigned)
        }
        StmtKind::AnnAssign { target, .. } => {
            assigned.insert(target.name.clone());
        }
        StmtKind::Del(targets) => {
            for t in targets {
                target_names(t, assigned);
            }
        }
        StmtKind::Import(aliases) => {
            for a in aliases {
                let name = match (&a.alias, a.path.first()) {
                    (Some(al), _) => Some(al.name.clone()),
                    (None, Some(first)) => Some(first.name.clone()),
                    _ => None,
                };
                assigned.extend(name);
            }
        }
        StmtKind::FromImport { names, .. } => {
            for (n, alias) in names {
                assigned.insert(alias.as_ref().unwrap_or(n).name.clone());
            }
        }
        StmtKind::Global(names) => info.globals.extend(names.iter().map(|n| n.name.clone())),
        StmtKind::Nonlocal(names) => info.nonlocals.extend(names.iter().map(|n| n.name.clone())),
        StmtKind::If { branches, orelse } => {
            for (_, b) in branches {
                block(b, assigned, info);
            }
            if let Some(b) = orelse {
                block(b, assigned, info);
            }
        }
        StmtKind::While { body, .. } => block(body, assigned, info),
        StmtKind::For { target, body, .. } => {
            target_names(target, assigned);
            block(body, assigned, info);
        }
        StmtKind::Try {
            body,
            handlers,
            finally,
        } => {
            block(body, assigned, info);
            for h in handlers {
                if let Some(n) = &h.name {
                    assigned.insert(n.name.clone());
                }
                block(&h.body, assigned, info);
            }
            if let Some(f) = finally {
                block(f, assigned, info);
            }
        }
        StmtKind::With { target, body, .. } => {
            if let Some(t) = target {
                target_names(t, assigned);
            }
            block(body, assigned, info);
        }
        StmtKind::FunctionDef(f) => {
            assigned.insert(f.name.name.clone());
        }
        StmtKind::ClassDef { name, .. } => {
            assigned.insert(name.name.clone());
        }
        StmtKind::Expr(_)
        | StmtKind::Return(_)
        | StmtKind::Raise(_)
        | StmtKind::Pass
        | StmtKind::Break
        | StmtKind::Continue
        | StmtKind::Assert { .. } => {}
    }
}
