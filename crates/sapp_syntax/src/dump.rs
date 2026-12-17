//! Pretty-printer for the syntax tree (`.ast` files and `sapp ast`).
//!
//! One statement per line, prefixed with its `line:column`; blocks are
//! indented by two spaces; expressions are written as S-expressions.

use crate::ast::*;
use crate::source::SourceFile;
use crate::token::quote_text;

/// Renders a module.
pub fn dump_module(source: &SourceFile, module: &Module) -> String {
    let mut d = Dumper {
        source,
        out: String::new(),
    };
    d.block(&module.body, 0);
    d.out
}

struct Dumper<'a> {
    source: &'a SourceFile,
    out: String,
}

impl Dumper<'_> {
    fn line(&mut self, depth: usize, span: sapp_diag::Span, text: &str) {
        let loc = self.source.location(span.start);
        self.out.push_str(&"  ".repeat(depth));
        self.out
            .push_str(&format!("{}:{} {}\n", loc.line, loc.column, text));
    }

    fn label(&mut self, depth: usize, text: &str) {
        self.out.push_str(&"  ".repeat(depth));
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn block(&mut self, body: &[Stmt], depth: usize) {
        for s in body {
            self.stmt(s, depth);
        }
    }

    fn stmt(&mut self, s: &Stmt, depth: usize) {
        let sp = s.span;
        match &s.kind {
            StmtKind::Expr(e) => self.line(depth, sp, &format!("expr {}", expr(e))),
            StmtKind::Assign { target, value } => self.line(
                depth,
                sp,
                &format!("assign {} = {}", expr(target), expr(value)),
            ),
            StmtKind::AugAssign { target, op, value } => self.line(
                depth,
                sp,
                &format!(
                    "augassign {} {}= {}",
                    expr(target),
                    op.as_str(),
                    expr(value)
                ),
            ),
            StmtKind::AnnAssign {
                target,
                annotation,
                value,
            } => {
                let v = value
                    .as_ref()
                    .map(|v| format!(" = {}", expr(v)))
                    .unwrap_or_default();
                self.line(
                    depth,
                    sp,
                    &format!("annassign {} : {}{v}", target.name, expr(annotation)),
                )
            }
            StmtKind::Return(v) => self.line(depth, sp, &opt("return", v.as_ref())),
            StmtKind::Raise(v) => self.line(depth, sp, &opt("raise", v.as_ref())),
            StmtKind::Pass => self.line(depth, sp, "pass"),
            StmtKind::Break => self.line(depth, sp, "break"),
            StmtKind::Continue => self.line(depth, sp, "continue"),
            StmtKind::Import(aliases) => {
                let parts: Vec<String> = aliases
                    .iter()
                    .map(|a| {
                        let mut s = dotted(&a.path);
                        if let Some(al) = &a.alias {
                            s.push_str(&format!(" as {}", al.name));
                        }
                        s
                    })
                    .collect();
                self.line(depth, sp, &format!("import {}", parts.join(", ")))
            }
            StmtKind::FromImport { module, names } => {
                let parts: Vec<String> = names
                    .iter()
                    .map(|(n, a)| match a {
                        Some(a) => format!("{} as {}", n.name, a.name),
                        None => n.name.clone(),
                    })
                    .collect();
                self.line(
                    depth,
                    sp,
                    &format!("from {} import {}", dotted(module), parts.join(", ")),
                )
            }
            StmtKind::Del(ts) => self.line(depth, sp, &format!("del {}", list(ts))),
            StmtKind::Assert { test, msg } => {
                let m = msg
                    .as_ref()
                    .map(|m| format!(", {}", expr(m)))
                    .unwrap_or_default();
                self.line(depth, sp, &format!("assert {}{m}", expr(test)))
            }
            StmtKind::Global(ns) => self.line(depth, sp, &format!("global {}", names(ns))),
            StmtKind::Nonlocal(ns) => self.line(depth, sp, &format!("nonlocal {}", names(ns))),
            StmtKind::If { branches, orelse } => {
                for (i, (test, body)) in branches.iter().enumerate() {
                    let word = if i == 0 { "if" } else { "elif" };
                    if i == 0 {
                        self.line(depth, sp, &format!("{word} {}", expr(test)));
                    } else {
                        self.label(depth, &format!("{word} {}", expr(test)));
                    }
                    self.block(body, depth + 1);
                }
                if let Some(body) = orelse {
                    self.label(depth, "else");
                    self.block(body, depth + 1);
                }
            }
            StmtKind::While { test, body } => {
                self.line(depth, sp, &format!("while {}", expr(test)));
                self.block(body, depth + 1);
            }
            StmtKind::For { target, iter, body } => {
                self.line(
                    depth,
                    sp,
                    &format!("for {} in {}", expr(target), expr(iter)),
                );
                self.block(body, depth + 1);
            }
            StmtKind::Try {
                body,
                handlers,
                finally,
            } => {
                self.line(depth, sp, "try");
                self.block(body, depth + 1);
                for h in handlers {
                    let mut head = String::from("except");
                    if let Some(t) = &h.ty {
                        head.push(' ');
                        head.push_str(&expr(t));
                    }
                    if let Some(n) = &h.name {
                        head.push_str(&format!(" as {}", n.name));
                    }
                    self.line(depth, h.span, &head);
                    self.block(&h.body, depth + 1);
                }
                if let Some(f) = finally {
                    self.label(depth, "finally");
                    self.block(f, depth + 1);
                }
            }
            StmtKind::With {
                context,
                target,
                body,
            } => {
                let t = target
                    .as_ref()
                    .map(|t| format!(" as {}", expr(t)))
                    .unwrap_or_default();
                self.line(depth, sp, &format!("with {}{t}", expr(context)));
                self.block(body, depth + 1);
            }
            StmtKind::FunctionDef(f) => {
                let r = f
                    .returns
                    .as_ref()
                    .map(|r| format!(" -> {}", expr(r)))
                    .unwrap_or_default();
                self.line(
                    depth,
                    sp,
                    &format!("def {}({}){r}", f.name.name, params(&f.params)),
                );
                self.block(&f.body, depth + 1);
            }
            StmtKind::ClassDef { name, base, body } => {
                let b = base
                    .as_ref()
                    .map(|b| format!("({})", expr(b)))
                    .unwrap_or_default();
                self.line(depth, sp, &format!("class {}{b}", name.name));
                self.block(body, depth + 1);
            }
        }
    }
}

fn opt(word: &str, e: Option<&Expr>) -> String {
    match e {
        Some(e) => format!("{word} {}", expr(e)),
        None => word.to_owned(),
    }
}

fn dotted(path: &[Ident]) -> String {
    path.iter()
        .map(|i| i.name.as_str())
        .collect::<Vec<_>>()
        .join(".")
}

fn names(ns: &[Ident]) -> String {
    ns.iter()
        .map(|i| i.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

fn list(es: &[Expr]) -> String {
    es.iter().map(expr).collect::<Vec<_>>().join(" ")
}

fn params(ps: &[Param]) -> String {
    ps.iter()
        .map(|p| {
            let mut s = p.name.name.clone();
            if let Some(a) = &p.annotation {
                s.push_str(&format!(": {}", expr(a)));
            }
            if let Some(d) = &p.default {
                s.push_str(&format!(" = {}", expr(d)));
            }
            s
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn sexpr(head: &str, items: &[Expr]) -> String {
    if items.is_empty() {
        format!("({head})")
    } else {
        format!("({head} {})", list(items))
    }
}

fn opt_box(e: Option<&Expr>) -> String {
    e.map(expr).unwrap_or_else(|| "_".to_owned())
}

/// Renders one expression as an S-expression.
pub fn expr(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Name(n) => format!("(name {n})"),
        ExprKind::Int(i) => format!("(int {i})"),
        ExprKind::Float(f) => format!("(float {f})"),
        ExprKind::Str(s) => format!("(str {})", quote_text(s)),
        ExprKind::True => "true".to_owned(),
        ExprKind::False => "false".to_owned(),
        ExprKind::None => "none".to_owned(),
        ExprKind::Tuple(items) => sexpr("tuple", items),
        ExprKind::List(items) => sexpr("list", items),
        ExprKind::Set(items) => sexpr("set", items),
        ExprKind::Dict(pairs) => {
            let inner: Vec<String> = pairs
                .iter()
                .map(|(k, v)| format!("({} {})", expr(k), expr(v)))
                .collect();
            if inner.is_empty() {
                "(dict)".to_owned()
            } else {
                format!("(dict {})", inner.join(" "))
            }
        }
        ExprKind::Attribute { value, attr } => format!("(. {} {})", expr(value), attr.name),
        ExprKind::Subscript { value, index } => format!("([] {} {})", expr(value), expr(index)),
        ExprKind::Slice { lower, upper, step } => format!(
            "(slice {} {} {})",
            opt_box(lower.as_deref()),
            opt_box(upper.as_deref()),
            opt_box(step.as_deref())
        ),
        ExprKind::Call { func, args, kwargs } => {
            let mut parts = vec![expr(func)];
            parts.extend(args.iter().map(expr));
            parts.extend(
                kwargs
                    .iter()
                    .map(|(n, v)| format!("(kw {} {})", n.name, expr(v))),
            );
            format!("(call {})", parts.join(" "))
        }
        ExprKind::Unary { op, operand } => {
            let head = match op {
                UnaryOp::Neg => "neg",
                UnaryOp::Pos => "pos",
                UnaryOp::Invert => "~",
                UnaryOp::Not => "not",
            };
            format!("({head} {})", expr(operand))
        }
        ExprKind::Binary { op, left, right } => {
            format!("({} {} {})", op.as_str(), expr(left), expr(right))
        }
        ExprKind::Bool { op, left, right } => {
            let head = match op {
                BoolOp::And => "and",
                BoolOp::Or => "or",
            };
            format!("({head} {} {})", expr(left), expr(right))
        }
        ExprKind::Compare { left, rest } => {
            let mut s = format!("(cmp {}", expr(left));
            for (op, e) in rest {
                s.push_str(&format!(" {} {}", op.as_str(), expr(e)));
            }
            s.push(')');
            s
        }
        ExprKind::IfExp { test, body, orelse } => {
            format!("(if-exp {} {} {})", expr(test), expr(body), expr(orelse))
        }
        ExprKind::Lambda(l) => format!("(lambda ({}) {})", params(&l.params), expr(&l.body)),
    }
}
