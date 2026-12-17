//! AST → bytecode. A first pass builds symbol tables (which names are
//! locals, cells and free variables in each scope); a second emits code.

use crate::code::{CodeKind, CodeObj, Instr, NameRef};
use sapp_eval::int::Int;
use sapp_eval::scope::{analyze, analyze_lambda, target_names};
use sapp_eval::value::Value;
use sapp_syntax::ast::*;
use sapp_syntax::keywords::Keyword;
use sapp_syntax::SourceFile;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

// ------------------------------------------------------------------ symbol tables

struct Sym {
    kind: CodeKind,
    parent: Option<usize>,
    locals: HashSet<String>,
    globals: HashSet<String>,
    nonlocals: HashSet<String>,
    used: Vec<String>,
    used_set: HashSet<String>,
    cells: Vec<String>,
    frees: Vec<String>,
}

impl Sym {
    fn new(kind: CodeKind, parent: Option<usize>) -> Sym {
        Sym {
            kind,
            parent,
            locals: HashSet::new(),
            globals: HashSet::new(),
            nonlocals: HashSet::new(),
            used: Vec::new(),
            used_set: HashSet::new(),
            cells: Vec::new(),
            frees: Vec::new(),
        }
    }

    fn use_name(&mut self, n: &str) {
        if self.used_set.insert(n.to_owned()) {
            self.used.push(n.to_owned());
        }
    }
}

fn push_unique(v: &mut Vec<String>, n: &str) {
    if !v.iter().any(|x| x == n) {
        v.push(n.to_owned());
    }
}

/// Address of an AST node, used to find its scope again during codegen.
fn key<T>(r: &T) -> usize {
    r as *const T as usize
}

struct Symtab {
    scopes: Vec<Sym>,
    by_node: HashMap<usize, usize>,
}

impl Symtab {
    fn build(module: &Module) -> Symtab {
        let mut t = Symtab {
            scopes: vec![Sym::new(CodeKind::Module, None)],
            by_node: HashMap::new(),
        };
        t.block(&module.body, 0);
        t.resolve();
        t
    }

    fn new_scope(&mut self, kind: CodeKind, parent: usize, node: usize) -> usize {
        let id = self.scopes.len();
        self.scopes.push(Sym::new(kind, Some(parent)));
        self.by_node.insert(node, id);
        id
    }

    fn use_name(&mut self, id: usize, n: &str) {
        if let Some(s) = self.scopes.get_mut(id) {
            s.use_name(n);
        }
    }

    fn set_info(&mut self, id: usize, info: sapp_eval::scope::ScopeInfo) {
        if let Some(s) = self.scopes.get_mut(id) {
            s.locals = info.locals;
            s.globals = info.globals;
            s.nonlocals = info.nonlocals;
        }
    }

    fn block(&mut self, body: &[Stmt], s: usize) {
        for st in body {
            self.stmt(st, s);
        }
    }

    fn defaults(&mut self, params: &[Param], s: usize) {
        for p in params {
            if let Some(d) = &p.default {
                let id = self.new_scope(CodeKind::Default, s, key(d));
                self.expr(d, id);
            }
        }
    }

    fn stmt(&mut self, st: &Stmt, s: usize) {
        match &st.kind {
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) | StmtKind::Raise(Some(e)) => {
                self.expr(e, s)
            }
            StmtKind::Assign { target, value } | StmtKind::AugAssign { target, value, .. } => {
                self.expr(value, s);
                self.expr(target, s);
            }
            StmtKind::AnnAssign { target, value, .. } => {
                if let Some(v) = value {
                    self.expr(v, s);
                }
                self.use_name(s, &target.name);
            }
            StmtKind::Return(None) | StmtKind::Raise(None) => {}
            StmtKind::Pass | StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Import(aliases) => {
                for a in aliases {
                    let n = a.alias.as_ref().or(a.path.first()).map(|i| i.name.clone());
                    if let Some(n) = n {
                        self.use_name(s, &n);
                    }
                }
            }
            StmtKind::FromImport { names, .. } => {
                for (n, alias) in names {
                    let name = alias.as_ref().unwrap_or(n).name.clone();
                    self.use_name(s, &name);
                }
            }
            StmtKind::Del(ts) => {
                for t in ts {
                    self.expr(t, s);
                }
            }
            StmtKind::Assert { test, msg } => {
                self.expr(test, s);
                if let Some(m) = msg {
                    self.expr(m, s);
                }
            }
            StmtKind::Global(ns) | StmtKind::Nonlocal(ns) => {
                for n in ns {
                    self.use_name(s, &n.name);
                }
            }
            StmtKind::If { branches, orelse } => {
                for (t, b) in branches {
                    self.expr(t, s);
                    self.block(b, s);
                }
                if let Some(b) = orelse {
                    self.block(b, s);
                }
            }
            StmtKind::While { test, body } => {
                self.expr(test, s);
                self.block(body, s);
            }
            StmtKind::For { target, iter, body } => {
                self.expr(iter, s);
                self.expr(target, s);
                self.block(body, s);
            }
            StmtKind::Try {
                body,
                handlers,
                finally,
            } => {
                self.block(body, s);
                for h in handlers {
                    if let Some(t) = &h.ty {
                        self.expr(t, s);
                    }
                    if let Some(n) = &h.name {
                        self.use_name(s, &n.name);
                    }
                    self.block(&h.body, s);
                }
                if let Some(f) = finally {
                    self.block(f, s);
                }
            }
            StmtKind::With {
                context,
                target,
                body,
            } => {
                self.expr(context, s);
                if let Some(t) = target {
                    self.expr(t, s);
                }
                self.block(body, s);
            }
            StmtKind::FunctionDef(def) => {
                self.use_name(s, &def.name.name);
                self.defaults(&def.params, s);
                let id = self.new_scope(CodeKind::Function, s, key(&**def));
                self.set_info(id, analyze(&def.params, &def.body));
                self.block(&def.body, id);
            }
            StmtKind::ClassDef { name, base, body } => {
                self.use_name(s, &name.name);
                if let Some(b) = base {
                    self.expr(b, s);
                }
                let id = self.new_scope(CodeKind::Class, s, key(body));
                self.set_info(id, analyze(&[], body));
                self.block(body, id);
            }
        }
    }

    fn expr(&mut self, e: &Expr, s: usize) {
        match &e.kind {
            ExprKind::Name(n) => self.use_name(s, n),
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Str(_)
            | ExprKind::True
            | ExprKind::False
            | ExprKind::None => {}
            ExprKind::Tuple(items) | ExprKind::List(items) | ExprKind::Set(items) => {
                for i in items {
                    self.expr(i, s);
                }
            }
            ExprKind::Dict(pairs) => {
                for (k, v) in pairs {
                    self.expr(k, s);
                    self.expr(v, s);
                }
            }
            ExprKind::Attribute { value, .. } => self.expr(value, s),
            ExprKind::Subscript { value, index } => {
                self.expr(value, s);
                self.expr(index, s);
            }
            ExprKind::Slice { lower, upper, step } => {
                for x in [lower, upper, step].into_iter().flatten() {
                    self.expr(x, s);
                }
            }
            ExprKind::Call { func, args, kwargs } => {
                self.expr(func, s);
                for a in args {
                    self.expr(a, s);
                }
                for (_, v) in kwargs {
                    self.expr(v, s);
                }
            }
            ExprKind::Unary { operand, .. } => self.expr(operand, s),
            ExprKind::Binary { left, right, .. } | ExprKind::Bool { left, right, .. } => {
                self.expr(left, s);
                self.expr(right, s);
            }
            ExprKind::Compare { left, rest } => {
                self.expr(left, s);
                for (_, r) in rest {
                    self.expr(r, s);
                }
            }
            ExprKind::IfExp { test, body, orelse } => {
                self.expr(test, s);
                self.expr(body, s);
                self.expr(orelse, s);
            }
            ExprKind::Lambda(l) => {
                self.defaults(&l.params, s);
                let id = self.new_scope(CodeKind::Function, s, key(&**l));
                self.set_info(id, analyze_lambda(&l.params));
                self.expr(&l.body, id);
            }
        }
    }

    /// Decides cells and free variables (SPEC §5.6, LEGB).
    fn resolve(&mut self) {
        for id in 0..self.scopes.len() {
            let Some(s) = self.scopes.get(id) else {
                continue;
            };
            let (kind, names) = {
                let mut names = s.used.clone();
                for n in &s.nonlocals {
                    if !s.used_set.contains(n) {
                        names.push(n.clone());
                    }
                }
                (s.kind, names)
            };
            if kind == CodeKind::Module {
                continue;
            }
            for name in names {
                let skip = self.scopes.get(id).is_none_or(|s| {
                    s.globals.contains(&name)
                        || (kind != CodeKind::Class && s.locals.contains(&name))
                });
                if !skip {
                    self.resolve_free(id, &name);
                }
            }
        }
    }

    fn resolve_free(&mut self, id: usize, name: &str) {
        let mut path = vec![id];
        let mut cur = self.scopes.get(id).and_then(|s| s.parent);
        while let Some(a) = cur {
            let Some(s) = self.scopes.get(a) else {
                return;
            };
            match s.kind {
                CodeKind::Module => return,
                CodeKind::Function | CodeKind::Default => {
                    if s.locals.contains(name) {
                        if let Some(owner) = self.scopes.get_mut(a) {
                            push_unique(&mut owner.cells, name);
                        }
                        for &p in &path {
                            if let Some(x) = self.scopes.get_mut(p) {
                                push_unique(&mut x.frees, name);
                            }
                        }
                        return;
                    }
                    if s.globals.contains(name) {
                        return;
                    }
                }
                CodeKind::Class => {}
            }
            path.push(a);
            cur = s.parent;
        }
    }
}

// ------------------------------------------------------------------ code generation

enum FBlock<'a> {
    Loop {
        continue_to: usize,
        breaks: Vec<usize>,
        is_for: bool,
    },
    Except,
    Finally(&'a [Stmt]),
    FinallyHandler,
    Handler {
        name: Option<String>,
    },
    With {
        offset: usize,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Exit {
    Break,
    Continue,
    Return,
}

struct Unit<'a> {
    id: usize,
    kind: CodeKind,
    name: String,
    instrs: Vec<Instr>,
    offsets: Vec<usize>,
    consts: Vec<Value>,
    names: Vec<String>,
    name_index: HashMap<String, u32>,
    locals: Vec<String>,
    local_index: HashMap<String, u32>,
    cells: Vec<String>,
    frees: Vec<String>,
    globals: HashSet<String>,
    nonlocals: HashSet<String>,
    params: Vec<String>,
    defaults: Vec<Option<u32>>,
    children: Vec<Rc<CodeObj>>,
    child_closures: Vec<Vec<u32>>,
    fblocks: Vec<FBlock<'a>>,
    offset: usize,
}

/// Compiles a module.
pub fn compile_module(module: &Module, file: Rc<SourceFile>) -> Rc<CodeObj> {
    let symtab = Symtab::build(module);
    let c = Compiler { symtab, file };
    let mut u = c.unit(0, "<module>".to_owned(), &[]);
    c.block(&mut u, &module.body);
    let none = u.constant(Value::None);
    u.emit(Instr::Const(none));
    u.emit(Instr::Return);
    c.finish(u)
}

struct Compiler {
    symtab: Symtab,
    file: Rc<SourceFile>,
}

impl<'a> Unit<'a> {
    fn emit(&mut self, i: Instr) -> usize {
        self.instrs.push(i);
        self.offsets.push(self.offset);
        self.instrs.len() - 1
    }

    fn here(&self) -> u32 {
        self.instrs.len() as u32
    }

    fn patch(&mut self, at: usize) {
        let target = self.here();
        if let Some(i) = self.instrs.get_mut(at) {
            *i = match *i {
                Instr::Jump(_) => Instr::Jump(target),
                Instr::JumpIfFalse(_) => Instr::JumpIfFalse(target),
                Instr::JumpIfTrue(_) => Instr::JumpIfTrue(target),
                Instr::JumpIfFalseOrPop(_) => Instr::JumpIfFalseOrPop(target),
                Instr::JumpIfTrueOrPop(_) => Instr::JumpIfTrueOrPop(target),
                Instr::ForIter(_) => Instr::ForIter(target),
                Instr::SetupExcept(_) => Instr::SetupExcept(target),
                Instr::SetupFinally(_) => Instr::SetupFinally(target),
                other => other,
            };
        }
    }

    fn constant(&mut self, v: Value) -> u32 {
        self.consts.push(v);
        (self.consts.len() - 1) as u32
    }

    fn name(&mut self, n: &str) -> u32 {
        if let Some(&i) = self.name_index.get(n) {
            return i;
        }
        let i = self.names.len() as u32;
        self.names.push(n.to_owned());
        self.name_index.insert(n.to_owned(), i);
        i
    }

    fn cell(&self, n: &str) -> Option<u32> {
        if let Some(i) = self.cells.iter().position(|c| c == n) {
            return Some(i as u32);
        }
        self.frees
            .iter()
            .position(|c| c == n)
            .map(|i| (self.cells.len() + i) as u32)
    }

    fn load(&mut self, n: &str) {
        let i = match self.kind {
            CodeKind::Module => Instr::LoadGlobal(self.name(n)),
            CodeKind::Class => {
                if self.globals.contains(n) {
                    Instr::LoadGlobal(self.name(n))
                } else if let Some(c) = self.cell(n) {
                    Instr::LoadClassDeref(self.name(n), c)
                } else {
                    Instr::LoadName(self.name(n))
                }
            }
            CodeKind::Function | CodeKind::Default => {
                if self.globals.contains(n) {
                    Instr::LoadGlobal(self.name(n))
                } else if let Some(c) = self.cell(n) {
                    Instr::LoadDeref(c)
                } else if let Some(&slot) = self.local_index.get(n) {
                    Instr::LoadFast(slot)
                } else if self.nonlocals.contains(n) {
                    Instr::NameError(self.name(n))
                } else {
                    Instr::LoadGlobal(self.name(n))
                }
            }
        };
        self.emit(i);
    }

    fn name_ref(&mut self, n: &str) -> Option<NameRef> {
        Some(match self.kind {
            CodeKind::Module => NameRef::Global(self.name(n)),
            CodeKind::Class => {
                if self.globals.contains(n) {
                    NameRef::Global(self.name(n))
                } else {
                    NameRef::Name(self.name(n))
                }
            }
            CodeKind::Function | CodeKind::Default => {
                if self.globals.contains(n) {
                    NameRef::Global(self.name(n))
                } else if let Some(c) = self.cell(n) {
                    NameRef::Deref(c)
                } else if let Some(&slot) = self.local_index.get(n) {
                    NameRef::Fast(slot)
                } else if self.nonlocals.contains(n) {
                    return None;
                } else {
                    NameRef::Global(self.name(n))
                }
            }
        })
    }

    fn store(&mut self, n: &str) {
        let i = match self.name_ref(n) {
            Some(NameRef::Fast(s)) => Instr::StoreFast(s),
            Some(NameRef::Deref(c)) => Instr::StoreDeref(c),
            Some(NameRef::Global(g)) => Instr::StoreGlobal(g),
            Some(NameRef::Name(x)) => Instr::StoreName(x),
            None => Instr::NameError(self.name(n)),
        };
        self.emit(i);
    }

    fn delete(&mut self, n: &str) {
        let i = match self.name_ref(n) {
            Some(NameRef::Fast(s)) => Instr::DeleteFast(s),
            Some(NameRef::Deref(c)) => Instr::DeleteDeref(c),
            Some(NameRef::Global(g)) => Instr::DeleteGlobal(g),
            Some(NameRef::Name(x)) => Instr::DeleteName(x),
            None => Instr::NameError(self.name(n)),
        };
        self.emit(i);
    }

    fn delete_quiet(&mut self, n: &str) {
        if let Some(r) = self.name_ref(n) {
            self.emit(Instr::DeleteQuiet(r));
        }
    }
}

impl Compiler {
    fn unit<'a>(&self, id: usize, name: String, params: &[Param]) -> Unit<'a> {
        let fallback = Sym::new(CodeKind::Module, None);
        let s = self.symtab.scopes.get(id).unwrap_or(&fallback);
        let mut locals: Vec<String> = params.iter().map(|p| p.name.name.clone()).collect();
        if matches!(s.kind, CodeKind::Function | CodeKind::Default) {
            let mut rest: Vec<String> = s
                .locals
                .iter()
                .filter(|n| !locals.contains(n))
                .cloned()
                .collect();
            rest.sort();
            locals.extend(rest);
        }
        let local_index = locals
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i as u32))
            .collect();
        Unit {
            id,
            kind: s.kind,
            name,
            instrs: Vec::new(),
            offsets: Vec::new(),
            consts: Vec::new(),
            names: Vec::new(),
            name_index: HashMap::new(),
            locals,
            local_index,
            cells: s.cells.clone(),
            frees: s.frees.clone(),
            globals: s.globals.clone(),
            nonlocals: s.nonlocals.clone(),
            params: params.iter().map(|p| p.name.name.clone()).collect(),
            defaults: Vec::new(),
            children: Vec::new(),
            child_closures: Vec::new(),
            fblocks: Vec::new(),
            offset: 0,
        }
    }

    fn finish(&self, u: Unit) -> Rc<CodeObj> {
        let cell_params = u
            .cells
            .iter()
            .map(|c| u.params.iter().position(|p| p == c).map(|i| i as u32))
            .collect();
        let _ = u.id;
        Rc::new(CodeObj {
            name: u.name,
            kind: u.kind,
            instrs: u.instrs,
            offsets: u.offsets,
            consts: u.consts,
            names: u.names,
            locals: u.locals,
            cells: u.cells,
            frees: u.frees,
            cell_params,
            params: u.params,
            defaults: u.defaults,
            children: u.children,
            child_closures: u.child_closures,
            file: self.file.clone(),
        })
    }

    /// Adds a compiled child scope; returns its index.
    fn add_child(&self, u: &mut Unit, child: Rc<CodeObj>) -> u32 {
        let closure = child
            .frees
            .iter()
            .map(|n| u.cell(n).unwrap_or(u32::MAX))
            .collect();
        u.children.push(child);
        u.child_closures.push(closure);
        (u.children.len() - 1) as u32
    }

    fn child_id(&self, node: usize) -> usize {
        self.symtab.by_node.get(&node).copied().unwrap_or(0)
    }

    /// Compiles default-argument thunks and the function body.
    fn function<'a>(
        &self,
        u: &mut Unit<'a>,
        node: usize,
        name: String,
        params: &[Param],
        body: FnBody<'a>,
        span_start: usize,
    ) -> u32 {
        let mut defaults = Vec::with_capacity(params.len());
        for p in params {
            match &p.default {
                Some(d) => {
                    let id = self.child_id(key(d));
                    let mut du = self.unit(id, name.clone(), &[]);
                    du.offset = d.span.start;
                    self.expr(&mut du, d);
                    du.emit(Instr::Return);
                    let code = self.finish(du);
                    defaults.push(Some(self.add_child(u, code)));
                }
                None => defaults.push(None),
            }
        }
        let id = self.child_id(node);
        let mut fu = self.unit(id, name, params);
        fu.defaults = defaults;
        fu.offset = span_start;
        match body {
            FnBody::Block(stmts) => {
                self.block(&mut fu, stmts);
                let none = fu.constant(Value::None);
                fu.emit(Instr::Const(none));
                fu.emit(Instr::Return);
            }
            FnBody::Expr(e) => {
                self.expr(&mut fu, e);
                fu.emit(Instr::Return);
            }
        }
        let code = self.finish(fu);
        self.add_child(u, code)
    }

    fn block<'a>(&self, u: &mut Unit<'a>, body: &'a [Stmt]) {
        for s in body {
            self.stmt(u, s);
        }
    }

    fn unwind<'a>(&self, u: &mut Unit<'a>, exit: Exit) -> Option<usize> {
        let mut i = u.fblocks.len();
        while i > 0 {
            i -= 1;
            match u.fblocks.get(i) {
                Some(FBlock::Loop { is_for, .. }) => {
                    let is_for = *is_for;
                    if exit != Exit::Return {
                        if exit == Exit::Break && is_for {
                            u.emit(Instr::PopIter);
                        }
                        return Some(i);
                    }
                    if is_for {
                        u.emit(Instr::PopIter);
                    }
                }
                Some(FBlock::Except) => {
                    u.emit(Instr::PopBlock);
                }
                Some(FBlock::Finally(body)) => {
                    let body: &'a [Stmt] = body;
                    u.emit(Instr::PopBlock);
                    // The finally body runs outside its own protected region.
                    let saved = u.fblocks.split_off(i);
                    self.block(u, body);
                    u.fblocks.extend(saved);
                }
                Some(FBlock::FinallyHandler) => {
                    u.emit(Instr::PopPending);
                }
                Some(FBlock::With { offset }) => {
                    let saved = u.offset;
                    u.offset = *offset;
                    u.emit(Instr::PopBlock);
                    if exit == Exit::Return {
                        u.emit(Instr::Rot(2));
                    }
                    u.emit(Instr::WithExit);
                    u.offset = saved;
                }
                Some(FBlock::Handler { name }) => {
                    let name = name.clone();
                    if name.is_some() {
                        u.emit(Instr::PopBlock);
                    }
                    u.emit(Instr::EndHandler);
                    if let Some(n) = name {
                        u.delete_quiet(&n);
                    }
                }
                None => {}
            }
        }
        None
    }
}

enum FnBody<'a> {
    Block(&'a [Stmt]),
    Expr(&'a Expr),
}

impl Compiler {
    fn stmt<'a>(&self, u: &mut Unit<'a>, s: &'a Stmt) {
        u.offset = s.span.start;
        match &s.kind {
            StmtKind::Expr(e) => {
                self.expr(u, e);
                u.emit(Instr::Pop);
            }
            StmtKind::Assign { target, value } => {
                self.expr(u, value);
                self.assign(u, target);
            }
            StmtKind::AugAssign { target, op, value } => self.aug_assign(u, target, *op, value),
            StmtKind::AnnAssign { target, value, .. } => {
                if let Some(v) = value {
                    self.expr(u, v);
                    u.store(&target.name);
                }
            }
            StmtKind::Return(v) => {
                match v {
                    Some(e) => self.expr(u, e),
                    None => {
                        let c = u.constant(Value::None);
                        u.emit(Instr::Const(c));
                    }
                }
                self.unwind(u, Exit::Return);
                u.offset = s.span.start;
                u.emit(Instr::Return);
            }
            StmtKind::Raise(v) => match v {
                Some(e) => {
                    self.expr(u, e);
                    u.emit(Instr::Raise(1));
                }
                None => {
                    u.emit(Instr::Raise(0));
                }
            },
            StmtKind::Pass | StmtKind::Global(_) | StmtKind::Nonlocal(_) => {}
            StmtKind::Break | StmtKind::Continue => {
                let exit = if matches!(s.kind, StmtKind::Break) {
                    Exit::Break
                } else {
                    Exit::Continue
                };
                if let Some(i) = self.unwind(u, exit) {
                    u.offset = s.span.start;
                    let j = u.emit(Instr::Jump(0));
                    if let Some(FBlock::Loop {
                        continue_to,
                        breaks,
                        ..
                    }) = u.fblocks.get_mut(i)
                    {
                        if exit == Exit::Break {
                            breaks.push(j);
                        } else if let Some(Instr::Jump(t)) = u.instrs.get_mut(j) {
                            *t = *continue_to as u32;
                        }
                    }
                }
            }
            StmtKind::Import(aliases) => {
                for a in aliases {
                    let path: Vec<Value> =
                        a.path.iter().map(|i| Value::str(i.name.as_str())).collect();
                    let c = u.constant(Value::tuple(path));
                    match (&a.alias, a.path.first()) {
                        (Some(alias), _) => {
                            u.emit(Instr::Import(c));
                            u.store(&alias.name);
                        }
                        (None, Some(first)) if a.path.len() == 1 => {
                            u.emit(Instr::Import(c));
                            u.store(&first.name);
                        }
                        (None, Some(first)) => {
                            u.emit(Instr::ImportTop(c));
                            u.store(&first.name);
                        }
                        (None, None) => {}
                    }
                }
            }
            StmtKind::FromImport { module, names } => {
                let path: Vec<Value> = module.iter().map(|i| Value::str(i.name.as_str())).collect();
                let c = u.constant(Value::tuple(path));
                u.emit(Instr::Import(c));
                for (n, alias) in names {
                    let i = u.name(&n.name);
                    u.emit(Instr::ImportFrom(i));
                    u.store(&alias.as_ref().unwrap_or(n).name);
                }
                u.emit(Instr::Pop);
            }
            StmtKind::Del(targets) => {
                for t in targets {
                    self.del(u, t);
                }
            }
            StmtKind::Assert { test, msg } => {
                self.expr(u, test);
                let ok = u.emit(Instr::JumpIfTrue(0));
                match msg {
                    Some(m) => {
                        self.expr(u, m);
                        u.emit(Instr::AssertFail(1));
                    }
                    None => {
                        u.emit(Instr::AssertFail(0));
                    }
                }
                u.patch(ok);
            }
            StmtKind::If { branches, orelse } => {
                let mut ends = Vec::new();
                for (test, body) in branches {
                    u.offset = s.span.start;
                    self.expr(u, test);
                    let next = u.emit(Instr::JumpIfFalse(0));
                    self.block(u, body);
                    ends.push(u.emit(Instr::Jump(0)));
                    u.patch(next);
                }
                if let Some(body) = orelse {
                    self.block(u, body);
                }
                for e in ends {
                    u.patch(e);
                }
            }
            StmtKind::While { test, body } => {
                let top = u.here() as usize;
                u.offset = s.span.start;
                self.expr(u, test);
                let exit = u.emit(Instr::JumpIfFalse(0));
                u.fblocks.push(FBlock::Loop {
                    continue_to: top,
                    breaks: Vec::new(),
                    is_for: false,
                });
                self.block(u, body);
                u.offset = s.span.start;
                u.emit(Instr::Jump(top as u32));
                u.patch(exit);
                if let Some(FBlock::Loop { breaks, .. }) = u.fblocks.pop() {
                    for b in breaks {
                        u.patch(b);
                    }
                }
            }
            StmtKind::For { target, iter, body } => {
                self.expr(u, iter);
                u.emit(Instr::GetIter);
                let top = u.here() as usize;
                u.offset = s.span.start;
                let next = u.emit(Instr::ForIter(0));
                self.assign(u, target);
                u.fblocks.push(FBlock::Loop {
                    continue_to: top,
                    breaks: Vec::new(),
                    is_for: true,
                });
                self.block(u, body);
                u.offset = s.span.start;
                u.emit(Instr::Jump(top as u32));
                u.patch(next);
                if let Some(FBlock::Loop { breaks, .. }) = u.fblocks.pop() {
                    for b in breaks {
                        u.patch(b);
                    }
                }
            }
            StmtKind::Try {
                body,
                handlers,
                finally,
            } => self.try_stmt(u, body, handlers, finally.as_deref()),
            StmtKind::With {
                context,
                target,
                body,
            } => {
                self.expr(u, context);
                u.emit(Instr::WithEnter);
                match target {
                    Some(t) => self.assign(u, t),
                    None => {
                        u.emit(Instr::Pop);
                    }
                }
                let setup = u.emit(Instr::SetupFinally(0));
                u.fblocks.push(FBlock::With {
                    offset: s.span.start,
                });
                self.block(u, body);
                u.fblocks.pop();
                u.offset = s.span.start;
                u.emit(Instr::PopBlock);
                u.emit(Instr::WithExit);
                let end = u.emit(Instr::Jump(0));
                u.patch(setup);
                u.emit(Instr::WithExitExc);
                u.patch(end);
            }
            StmtKind::FunctionDef(def) => {
                let child = self.function(
                    u,
                    key(&**def),
                    def.name.name.clone(),
                    &def.params,
                    FnBody::Block(&def.body),
                    s.span.start,
                );
                u.offset = s.span.start;
                u.emit(Instr::MakeFunction(child));
                u.store(&def.name.name);
            }
            StmtKind::ClassDef { name, base, body } => {
                if let Some(b) = base {
                    self.expr(u, b);
                }
                let id = self.child_id(key(body));
                let mut cu = self.unit(id, name.name.clone(), &[]);
                cu.offset = s.span.start;
                self.block(&mut cu, body);
                let none = cu.constant(Value::None);
                cu.emit(Instr::Const(none));
                cu.emit(Instr::Return);
                let code = self.finish(cu);
                let child = self.add_child(u, code);
                u.offset = s.span.start;
                u.emit(Instr::MakeClass(child, u32::from(base.is_some())));
                u.store(&name.name);
            }
        }
    }

    fn try_stmt<'a>(
        &self,
        u: &mut Unit<'a>,
        body: &'a [Stmt],
        handlers: &'a [Handler],
        finally: Option<&'a [Stmt]>,
    ) {
        let f_setup = finally.map(|f| {
            let at = u.emit(Instr::SetupFinally(0));
            u.fblocks.push(FBlock::Finally(f));
            at
        });
        if handlers.is_empty() {
            self.block(u, body);
        } else {
            let e_setup = u.emit(Instr::SetupExcept(0));
            u.fblocks.push(FBlock::Except);
            self.block(u, body);
            u.fblocks.pop();
            u.emit(Instr::PopBlock);
            let mut ends = vec![u.emit(Instr::Jump(0))];
            u.patch(e_setup);
            for h in handlers {
                u.offset = h.span.start;
                let next = h.ty.as_ref().map(|t| {
                    u.emit(Instr::LoadPending);
                    self.expr(u, t);
                    u.emit(Instr::ExceptionMatch);
                    u.emit(Instr::JumpIfFalse(0))
                });
                if let Some(n) = &h.name {
                    u.emit(Instr::LoadPending);
                    u.store(&n.name);
                }
                u.emit(Instr::BeginHandler);
                let cleanup = h.name.as_ref().map(|_| u.emit(Instr::SetupExcept(0)));
                u.fblocks.push(FBlock::Handler {
                    name: h.name.as_ref().map(|n| n.name.clone()),
                });
                self.block(u, &h.body);
                u.fblocks.pop();
                if cleanup.is_some() {
                    u.emit(Instr::PopBlock);
                }
                u.emit(Instr::EndHandler);
                if let Some(n) = &h.name {
                    u.delete_quiet(&n.name);
                }
                ends.push(u.emit(Instr::Jump(0)));
                if let (Some(at), Some(n)) = (cleanup, &h.name) {
                    u.patch(at);
                    u.delete_quiet(&n.name);
                    u.emit(Instr::Reraise);
                }
                if let Some(at) = next {
                    u.patch(at);
                }
            }
            u.emit(Instr::Reraise);
            for e in ends {
                u.patch(e);
            }
        }
        if let (Some(at), Some(f)) = (f_setup, finally) {
            u.fblocks.pop();
            u.emit(Instr::PopBlock);
            self.block(u, f);
            let after = u.emit(Instr::Jump(0));
            u.patch(at);
            u.fblocks.push(FBlock::FinallyHandler);
            self.block(u, f);
            u.fblocks.pop();
            u.emit(Instr::EndFinally);
            u.patch(after);
        }
    }

    fn assign<'a>(&self, u: &mut Unit<'a>, target: &'a Expr) {
        match &target.kind {
            ExprKind::Name(n) => u.store(n),
            ExprKind::Attribute { value, attr } => {
                self.expr(u, value);
                let i = u.name(&attr.name);
                u.emit(Instr::StoreAttr(i));
            }
            ExprKind::Subscript { value, index } => {
                self.expr(u, value);
                if let ExprKind::Slice { lower, upper, step } = &index.kind {
                    self.slice_parts(u, lower, upper, step);
                    u.emit(Instr::SetSlice);
                } else {
                    self.expr(u, index);
                    u.emit(Instr::SetItem);
                }
            }
            ExprKind::Tuple(items) | ExprKind::List(items) => {
                u.emit(Instr::Unpack(items.len() as u32));
                for i in items {
                    self.assign(u, i);
                }
            }
            _ => {
                // The parser rejects other targets (E0108).
                u.emit(Instr::Pop);
            }
        }
    }

    fn aug_assign<'a>(&self, u: &mut Unit<'a>, target: &'a Expr, op: BinOp, value: &'a Expr) {
        match &target.kind {
            ExprKind::Name(n) => {
                u.load(n);
                self.expr(u, value);
                u.emit(Instr::Inplace(op));
                u.store(n);
            }
            ExprKind::Attribute { value: obj, attr } => {
                self.expr(u, obj);
                u.emit(Instr::Dup);
                let i = u.name(&attr.name);
                u.emit(Instr::LoadAttr(i));
                self.expr(u, value);
                u.emit(Instr::Inplace(op));
                u.emit(Instr::Rot(2));
                u.emit(Instr::StoreAttr(i));
            }
            ExprKind::Subscript { value: obj, index } => {
                self.expr(u, obj);
                if let ExprKind::Slice { lower, upper, step } = &index.kind {
                    self.slice_parts(u, lower, upper, step);
                    u.emit(Instr::DupN(4));
                    u.emit(Instr::GetSlice);
                    self.expr(u, value);
                    u.emit(Instr::Inplace(op));
                    u.emit(Instr::Rot(5));
                    u.emit(Instr::SetSlice);
                } else {
                    self.expr(u, index);
                    u.emit(Instr::DupN(2));
                    u.emit(Instr::GetItem);
                    self.expr(u, value);
                    u.emit(Instr::Inplace(op));
                    u.emit(Instr::Rot(3));
                    u.emit(Instr::SetItem);
                }
            }
            _ => {}
        }
    }

    fn del<'a>(&self, u: &mut Unit<'a>, target: &'a Expr) {
        match &target.kind {
            ExprKind::Name(n) => u.delete(n),
            ExprKind::Attribute { value, attr } => {
                self.expr(u, value);
                let i = u.name(&attr.name);
                u.emit(Instr::DeleteAttr(i));
            }
            ExprKind::Subscript { value, index } => {
                self.expr(u, value);
                if let ExprKind::Slice { lower, upper, step } = &index.kind {
                    self.slice_parts(u, lower, upper, step);
                    u.emit(Instr::DelSlice);
                } else {
                    self.expr(u, index);
                    u.emit(Instr::DelItem);
                }
            }
            ExprKind::Tuple(items) | ExprKind::List(items) => {
                for i in items {
                    self.del(u, i);
                }
            }
            _ => {}
        }
    }

    fn slice_parts<'a>(
        &self,
        u: &mut Unit<'a>,
        lower: &'a Option<Box<Expr>>,
        upper: &'a Option<Box<Expr>>,
        step: &'a Option<Box<Expr>>,
    ) {
        for part in [lower, upper, step] {
            match part {
                Some(e) => self.expr(u, e),
                None => {
                    let c = u.constant(Value::None);
                    u.emit(Instr::Const(c));
                }
            }
        }
    }

    fn expr<'a>(&self, u: &mut Unit<'a>, e: &'a Expr) {
        match &e.kind {
            ExprKind::Name(n) => u.load(n),
            ExprKind::Int(i) => {
                let c = u.constant(Value::Int(Int::parse(i).unwrap_or(Int::Small(0))));
                u.emit(Instr::Const(c));
            }
            ExprKind::Float(f) => {
                let c = u.constant(Value::Float(f.parse().unwrap_or(0.0)));
                u.emit(Instr::Const(c));
            }
            ExprKind::Str(s) => {
                let c = u.constant(Value::str(s.as_str()));
                u.emit(Instr::Const(c));
            }
            ExprKind::True | ExprKind::False | ExprKind::None => {
                let v = match e.kind {
                    ExprKind::True => Value::Bool(true),
                    ExprKind::False => Value::Bool(false),
                    _ => Value::None,
                };
                let c = u.constant(v);
                u.emit(Instr::Const(c));
            }
            ExprKind::Tuple(items) => {
                self.exprs(u, items);
                u.emit(Instr::BuildTuple(items.len() as u32));
            }
            ExprKind::List(items) => {
                self.exprs(u, items);
                u.emit(Instr::BuildList(items.len() as u32));
            }
            ExprKind::Set(items) => {
                self.exprs(u, items);
                u.emit(Instr::BuildSet(items.len() as u32));
            }
            ExprKind::Dict(pairs) => {
                for (k, v) in pairs {
                    self.expr(u, k);
                    self.expr(u, v);
                }
                u.emit(Instr::BuildDict(pairs.len() as u32));
            }
            ExprKind::Attribute { value, attr } => {
                self.expr(u, value);
                let i = u.name(&attr.name);
                u.emit(Instr::LoadAttr(i));
            }
            ExprKind::Subscript { value, index } => {
                self.expr(u, value);
                if let ExprKind::Slice { lower, upper, step } = &index.kind {
                    self.slice_parts(u, lower, upper, step);
                    u.emit(Instr::GetSlice);
                } else {
                    self.expr(u, index);
                    u.emit(Instr::GetItem);
                }
            }
            ExprKind::Slice { .. } => {
                let c = u.constant(Value::None);
                u.emit(Instr::Const(c));
            }
            ExprKind::Call { func, args, kwargs } => {
                self.expr(u, func);
                self.exprs(u, args);
                let kw = if kwargs.is_empty() {
                    u32::MAX
                } else {
                    for (_, v) in kwargs {
                        self.expr(u, v);
                    }
                    let names = kwargs
                        .iter()
                        .map(|(n, _)| Value::str(n.name.as_str()))
                        .collect();
                    u.constant(Value::tuple(names))
                };
                u.emit(Instr::Call(args.len() as u32, kw));
            }
            ExprKind::Unary { op, operand } => {
                self.expr(u, operand);
                u.emit(Instr::Unary(*op));
            }
            ExprKind::Binary { op, left, right } => {
                self.expr(u, left);
                self.expr(u, right);
                u.emit(Instr::Binary(*op));
            }
            ExprKind::Bool { op, left, right } => {
                self.expr(u, left);
                let j = match op {
                    BoolOp::And => u.emit(Instr::JumpIfFalseOrPop(0)),
                    BoolOp::Or => u.emit(Instr::JumpIfTrueOrPop(0)),
                };
                self.expr(u, right);
                u.patch(j);
            }
            ExprKind::Compare { left, rest } => {
                self.expr(u, left);
                let mut fails = Vec::new();
                let n = rest.len();
                for (i, (op, right)) in rest.iter().enumerate() {
                    self.expr(u, right);
                    if i + 1 < n {
                        u.emit(Instr::Dup);
                        u.emit(Instr::Rot(3));
                        u.emit(Instr::Compare(*op));
                        fails.push(u.emit(Instr::JumpIfFalseOrPop(0)));
                    } else {
                        u.emit(Instr::Compare(*op));
                    }
                }
                if !fails.is_empty() {
                    let end = u.emit(Instr::Jump(0));
                    for f in fails {
                        u.patch(f);
                    }
                    u.emit(Instr::Rot(2));
                    u.emit(Instr::Pop);
                    u.patch(end);
                }
            }
            ExprKind::IfExp { test, body, orelse } => {
                self.expr(u, test);
                let else_ = u.emit(Instr::JumpIfFalse(0));
                self.expr(u, body);
                let end = u.emit(Instr::Jump(0));
                u.patch(else_);
                self.expr(u, orelse);
                u.patch(end);
            }
            ExprKind::Lambda(l) => {
                let saved = u.offset;
                let child = self.function(
                    u,
                    key(&**l),
                    format!("<{}>", Keyword::Lambda.canonical()),
                    &l.params,
                    FnBody::Expr(&l.body),
                    l.body.span.start,
                );
                u.offset = saved;
                u.emit(Instr::MakeFunction(child));
            }
        }
    }

    fn exprs<'a>(&self, u: &mut Unit<'a>, items: &'a [Expr]) {
        for i in items {
            self.expr(u, i);
        }
    }
}

/// Names bound by a target (re-exported for tests).
pub fn bound_names(e: &Expr) -> HashSet<String> {
    let mut out = HashSet::new();
    target_names(e, &mut out);
    out
}
