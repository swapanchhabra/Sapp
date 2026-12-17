//! The tree-walking reference interpreter (roadmap phase 2).

use crate::int::Int;
use crate::modules;
use crate::runtime::*;
use crate::scope::{analyze, analyze_lambda, ScopeInfo};
use crate::value::*;
use sapp_diag::Code;
use sapp_syntax::ast::*;
use sapp_syntax::keywords::{Keyword, StdModule};
use sapp_syntax::SourceFile;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// What a statement did.
enum Flow {
    Normal,
    Return(Value),
    Break,
    Continue,
}

type Exec = RResult<Flow>;

#[derive(Clone)]
enum EnvKind {
    Module,
    Function(Rc<ScopeInfo>),
    Class,
}

/// A variable scope.
pub struct Env {
    vars: Vars,
    kind: EnvKind,
    parent: Option<Rc<Env>>,
    globals: Vars,
}

impl Scope for Env {
    fn trace(&self, _values: &mut dyn FnMut(&Value), refs: &mut dyn FnMut(usize), _ok: &mut bool) {
        // The variables live in the `vars` table, which the collector visits
        // as an object of its own.
        refs(Rc::as_ptr(&self.vars) as *const () as usize);
        refs(Rc::as_ptr(&self.globals) as *const () as usize);
        if let Some(p) = &self.parent {
            refs(Rc::as_ptr(p) as *const () as usize);
        }
    }
    fn clear(&self) {
        self.vars.borrow_mut().clear();
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Code of a user function for this engine.
enum Body {
    Def(Rc<FunctionDef>),
    Lambda(Rc<LambdaDef>),
}

struct Code_ {
    body: Body,
    info: Rc<ScopeInfo>,
}

impl Code_ {
    fn params(&self) -> &[Param] {
        match &self.body {
            Body::Def(d) => &d.params,
            Body::Lambda(l) => &l.params,
        }
    }
}

struct Frame {
    file: Rc<SourceFile>,
    offset: Cell<usize>,
    function: Option<Rc<Function>>,
    first_arg: Option<Value>,
}

/// The interpreter.
pub struct Interp {
    rt: Runtime,
    frames: Vec<Frame>,
    handling: Vec<Value>,
    modules: modules::Cache<Value>,
    file: Rc<SourceFile>,
}

impl Interp {
    /// An interpreter for the program in `file`.
    pub fn new(file: Rc<SourceFile>, rt: Runtime) -> Interp {
        Interp {
            rt,
            frames: Vec::new(),
            handling: Vec::new(),
            modules: modules::Cache::default(),
            file,
        }
    }

    /// A fresh module scope.
    pub fn module_env() -> Rc<Env> {
        let vars: Vars = crate::gc::vars(HashMap::new());
        crate::gc::scope(Env {
            vars: vars.clone(),
            kind: EnvKind::Module,
            parent: None,
            globals: vars,
        })
    }

    /// Runs a module body in `env`.
    pub fn run_module(
        &mut self,
        file: Rc<SourceFile>,
        module: &Module,
        env: &Rc<Env>,
    ) -> RResult<()> {
        self.frames.push(Frame {
            file,
            offset: Cell::new(0),
            function: None,
            first_arg: None,
        });
        let r = self.exec_block(&module.body, env);
        self.frames.pop();
        r.map(|_| ())
    }

    /// Evaluates one expression in `env` (used by the REPL).
    pub fn eval_in(&mut self, file: Rc<SourceFile>, e: &Expr, env: &Rc<Env>) -> RResult<Value> {
        self.frames.push(Frame {
            file,
            offset: Cell::new(e.span.start),
            function: None,
            first_arg: None,
        });
        let r = self.eval(e, env);
        self.frames.pop();
        r
    }

    // ------------------------------------------------------------ names

    fn load(&mut self, env: &Rc<Env>, name: &str) -> RResult<Value> {
        match &env.kind {
            EnvKind::Module => self.load_global(&env.globals, name),
            EnvKind::Class => {
                if let Some(v) = env.vars.borrow().get(name) {
                    return Ok(v.clone());
                }
                match &env.parent {
                    Some(p) => self.load(&p.clone(), name),
                    None => self.load_global(&env.globals, name),
                }
            }
            EnvKind::Function(info) => {
                if info.globals.contains(name) {
                    return self.load_global(&env.globals, name);
                }
                if info.locals.contains(name) {
                    let v = env.vars.borrow().get(name).cloned();
                    return v.ok_or_else(|| self.name_error(name));
                }
                self.load_free(env.parent.clone(), &env.globals, name)
            }
        }
    }

    fn load_free(
        &mut self,
        mut env: Option<Rc<Env>>,
        globals: &Vars,
        name: &str,
    ) -> RResult<Value> {
        while let Some(e) = env {
            match &e.kind {
                EnvKind::Function(info) => {
                    if info.locals.contains(name) {
                        let v = e.vars.borrow().get(name).cloned();
                        return v.ok_or_else(|| self.name_error(name));
                    }
                    if info.globals.contains(name) {
                        return self.load_global(&e.globals, name);
                    }
                }
                EnvKind::Module => return self.load_global(&e.globals, name),
                EnvKind::Class => {}
            }
            env = e.parent.clone();
        }
        self.load_global(globals, name)
    }

    fn load_global(&mut self, globals: &Vars, name: &str) -> RResult<Value> {
        if let Some(v) = globals.borrow().get(name) {
            return Ok(v.clone());
        }
        builtin_value(self, name).ok_or_else(|| self.name_error(name))
    }

    fn name_error(&self, name: &str) -> Box<Exception> {
        error(self, Code::R0201, &[("name", name.to_owned())])
    }

    /// The function scope that owns `name` for a `ਬਾਹਰਲਾ` declaration.
    fn nonlocal_owner(&self, env: &Rc<Env>, name: &str) -> RResult<Rc<Env>> {
        let mut e = env.parent.clone();
        while let Some(x) = e {
            if let EnvKind::Function(info) = &x.kind {
                if info.locals.contains(name) {
                    return Ok(x);
                }
            }
            e = x.parent.clone();
        }
        Err(self.name_error(name))
    }

    fn store(&mut self, env: &Rc<Env>, name: &str, value: Value) -> RResult<()> {
        match &env.kind {
            EnvKind::Function(info) if info.globals.contains(name) => {
                env.globals.borrow_mut().insert(name.to_owned(), value);
            }
            EnvKind::Function(info) if info.nonlocals.contains(name) => {
                let owner = self.nonlocal_owner(env, name)?;
                owner.vars.borrow_mut().insert(name.to_owned(), value);
            }
            _ => {
                env.vars.borrow_mut().insert(name.to_owned(), value);
            }
        }
        Ok(())
    }

    fn delete(&mut self, env: &Rc<Env>, name: &str) -> RResult<()> {
        let vars = match &env.kind {
            EnvKind::Function(info) if info.globals.contains(name) => env.globals.clone(),
            EnvKind::Function(info) if info.nonlocals.contains(name) => {
                self.nonlocal_owner(env, name)?.vars.clone()
            }
            _ => env.vars.clone(),
        };
        let removed = vars.borrow_mut().remove(name);
        match removed {
            Some(_) => Ok(()),
            None => Err(self.name_error(name)),
        }
    }

    // ------------------------------------------------------------ statements

    fn exec_block(&mut self, body: &[Stmt], env: &Rc<Env>) -> Exec {
        for s in body {
            match self.exec(s, env)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Normal)
    }

    fn set_offset(&self, offset: usize) {
        if let Some(f) = self.frames.last() {
            f.offset.set(offset);
        }
    }

    fn exec(&mut self, s: &Stmt, env: &Rc<Env>) -> Exec {
        self.set_offset(s.span.start);
        match &s.kind {
            StmtKind::Expr(e) => {
                self.eval(e, env)?;
            }
            StmtKind::Assign { target, value } => {
                let v = self.eval(value, env)?;
                self.assign(target, v, env)?;
            }
            StmtKind::AugAssign { target, op, value } => {
                self.aug_assign(target, *op, value, env)?
            }
            StmtKind::AnnAssign { target, value, .. } => {
                if let Some(value) = value {
                    let v = self.eval(value, env)?;
                    self.store(env, &target.name, v)?;
                }
            }
            StmtKind::Return(v) => {
                let v = match v {
                    Some(e) => self.eval(e, env)?,
                    None => Value::None,
                };
                return Ok(Flow::Return(v));
            }
            StmtKind::Raise(v) => {
                let exc = match v {
                    Some(e) => {
                        let v = self.eval(e, env)?;
                        make_exception(self, v)?
                    }
                    None => match self.handling.last() {
                        Some(v) => v.clone(),
                        None => return fail(self, Code::R0220, &[]),
                    },
                };
                return Err(Box::new(Exception {
                    value: exc,
                    traceback: self.frames(),
                }));
            }
            StmtKind::Pass | StmtKind::Global(_) | StmtKind::Nonlocal(_) => {}
            StmtKind::Break => return Ok(Flow::Break),
            StmtKind::Continue => return Ok(Flow::Continue),
            StmtKind::Import(aliases) => {
                for a in aliases {
                    let path: Vec<String> = a.path.iter().map(|i| i.name.clone()).collect();
                    let leaf = self.import(&path)?;
                    match (&a.alias, a.path.first()) {
                        (Some(alias), _) => self.store(env, &alias.name, leaf)?,
                        (None, Some(first)) if path.len() == 1 => {
                            self.store(env, &first.name, leaf)?
                        }
                        (None, Some(first)) => {
                            let top = self.namespace_chain(&path, leaf);
                            self.store(env, &first.name, top)?
                        }
                        (None, None) => {}
                    }
                }
            }
            StmtKind::FromImport { module, names } => {
                let path: Vec<String> = module.iter().map(|i| i.name.clone()).collect();
                let m = self.import(&path)?;
                for (n, alias) in names {
                    let v = match &m {
                        Value::Module(mo) => mo.globals.borrow().get(&n.name).cloned(),
                        _ => None,
                    };
                    let Some(v) = v else {
                        return fail(
                            self,
                            Code::R0235,
                            &[("module", path.join(".")), ("name", n.name.clone())],
                        );
                    };
                    self.store(env, &alias.as_ref().unwrap_or(n).name, v)?;
                }
            }
            StmtKind::Del(targets) => {
                for t in targets {
                    self.del(t, env)?;
                }
            }
            StmtKind::Assert { test, msg } => {
                if !self.eval(test, env)?.truthy() {
                    let e = match msg {
                        Some(m) => {
                            let m = self.eval(m, env)?;
                            let class = self.rt.exception_class(
                                sapp_syntax::keywords::BuiltinException::AssertionError,
                            );
                            match class {
                                Some(c) => Box::new(Exception {
                                    value: instantiate(self, &c, vec![m], Vec::new())?,
                                    traceback: self.frames(),
                                }),
                                None => error(self, Code::R0216, &[]),
                            }
                        }
                        None => error(self, Code::R0216, &[]),
                    };
                    return Err(e);
                }
            }
            StmtKind::If { branches, orelse } => {
                for (test, body) in branches {
                    if self.eval(test, env)?.truthy() {
                        return self.exec_block(body, env);
                    }
                }
                if let Some(body) = orelse {
                    return self.exec_block(body, env);
                }
            }
            StmtKind::While { test, body } => {
                while {
                    crate::gc::maybe_collect();
                    self.set_offset(s.span.start);
                    self.eval(test, env)?.truthy()
                } {
                    match self.exec_block(body, env)? {
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        Flow::Normal | Flow::Continue => {}
                    }
                }
            }
            StmtKind::For { target, iter, body } => {
                let it = self.eval(iter, env)?;
                let mut it = iterate(self, &it)?;
                while let Some(v) = it.next_value() {
                    crate::gc::maybe_collect();
                    self.set_offset(s.span.start);
                    self.assign(target, v, env)?;
                    match self.exec_block(body, env)? {
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        Flow::Normal | Flow::Continue => {}
                    }
                }
            }
            StmtKind::Try {
                body,
                handlers,
                finally,
            } => return self.exec_try(body, handlers, finally.as_deref(), env),
            StmtKind::With {
                context,
                target,
                body,
            } => {
                let mgr = self.eval(context, env)?;
                let value = with_enter(self, &mgr)?;
                if let Some(t) = target {
                    self.assign(t, value, env)?;
                }
                let result = self.exec_block(body, env);
                self.set_offset(s.span.start);
                return match result {
                    Ok(flow) => {
                        with_exit(self, &mgr, None)?;
                        Ok(flow)
                    }
                    Err(exc) => {
                        if with_exit(self, &mgr, Some(&exc.value))? {
                            Ok(Flow::Normal)
                        } else {
                            Err(exc)
                        }
                    }
                };
            }
            StmtKind::FunctionDef(def) => {
                let info = Rc::new(analyze(&def.params, &def.body));
                let f = self.make_function(
                    def.name.name.clone(),
                    Body::Def(def.clone()),
                    info,
                    &def.params,
                    env,
                );
                self.store(env, &def.name.name, f)?;
            }
            StmtKind::ClassDef { name, base, body } => {
                let base = match base {
                    None => None,
                    Some(b) => match self.eval(b, env)? {
                        Value::Class(c) => Some(c),
                        other => return fail(self, Code::R0223, &[("type", type_name(&other))]),
                    },
                };
                let class_env = crate::gc::scope(Env {
                    vars: crate::gc::vars(HashMap::new()),
                    kind: EnvKind::Class,
                    parent: Some(env.clone()),
                    globals: env.globals.clone(),
                });
                self.exec_block(body, &class_env)?;
                let attrs = std::mem::take(&mut *class_env.vars.borrow_mut());
                let class = crate::gc::class(Class {
                    name: name.name.clone(),
                    base,
                    attrs: RefCell::new(attrs),
                    builtin: None,
                });
                for v in class.attrs.borrow().values() {
                    if let Value::Function(f) = v {
                        *f.owner.borrow_mut() = Rc::downgrade(&class);
                    }
                }
                self.store(env, &name.name, Value::Class(class))?;
            }
        }
        Ok(Flow::Normal)
    }

    /// `ਲਿਆਓ a.b` binds `a`: a namespace module holding `b`.
    fn namespace_chain(&mut self, path: &[String], leaf: Value) -> Value {
        let mut value = leaf;
        for name in path.iter().rev().skip(1) {
            let child_name = path
                .iter()
                .skip_while(|p| *p != name)
                .nth(1)
                .cloned()
                .unwrap_or_default();
            let mut globals = HashMap::new();
            globals.insert(child_name, value);
            value = Value::Module(crate::gc::module(ModuleObj {
                name: name.clone(),
                globals: crate::gc::vars(globals),
            }));
        }
        value
    }

    fn exec_try(
        &mut self,
        body: &[Stmt],
        handlers: &[Handler],
        finally: Option<&[Stmt]>,
        env: &Rc<Env>,
    ) -> Exec {
        let mut result = self.exec_block(body, env);
        if let Err(exc) = result {
            result = Err(exc);
            let mut handled = None;
            if let Err(exc) = &result {
                for h in handlers {
                    if let Some(f) = self.frames.last() {
                        f.offset.set(h.span.start);
                    }
                    let matches = match &h.ty {
                        None => true,
                        Some(t) => {
                            let pattern = self.eval(t, env);
                            match pattern {
                                Ok(p) => match exception_matches(self, &exc.value, &p) {
                                    Ok(m) => m,
                                    Err(e) => {
                                        handled = Some(Err(e));
                                        break;
                                    }
                                },
                                Err(e) => {
                                    handled = Some(Err(e));
                                    break;
                                }
                            }
                        }
                    };
                    if matches {
                        let value = exc.value.clone();
                        if let Some(n) = &h.name {
                            if let Err(e) = self.store(env, &n.name, value.clone()) {
                                handled = Some(Err(e));
                                break;
                            }
                        }
                        self.handling.push(value);
                        let r = self.exec_block(&h.body, env);
                        self.handling.pop();
                        if let Some(n) = &h.name {
                            let _ = self.delete(env, &n.name);
                        }
                        handled = Some(r);
                        break;
                    }
                }
            }
            if let Some(h) = handled {
                result = h;
            }
        }
        if let Some(f) = finally {
            match self.exec_block(f, env)? {
                Flow::Normal => {}
                other => return Ok(other),
            }
        }
        result
    }

    fn make_function(
        &mut self,
        name: String,
        body: Body,
        info: Rc<ScopeInfo>,
        params: &[Param],
        env: &Rc<Env>,
    ) -> Value {
        // Functions defined in a class body close over the class's parent.
        let scope = match env.kind {
            EnvKind::Class => env.parent.clone().unwrap_or_else(|| env.clone()),
            _ => env.clone(),
        };
        let file = self
            .frames
            .last()
            .map(|f| f.file.clone())
            .unwrap_or_else(|| self.file.clone());
        let code: Rc<dyn Any> = Rc::new(Code_ { body, info });
        let scope: Rc<dyn Scope> = scope;
        Value::Function(crate::gc::function(Function {
            name,
            params: params.iter().map(|p| p.name.name.clone()).collect(),
            has_default: params.iter().map(|p| p.default.is_some()).collect(),
            code,
            scope: Some(scope),
            globals: env.globals.clone(),
            file,
            owner: RefCell::new(Weak::new()),
        }))
    }

    fn assign(&mut self, target: &Expr, value: Value, env: &Rc<Env>) -> RResult<()> {
        match &target.kind {
            ExprKind::Name(n) => self.store(env, n, value),
            ExprKind::Attribute { value: obj, attr } => {
                let o = self.eval(obj, env)?;
                set_attr(self, &o, &attr.name, value)
            }
            ExprKind::Subscript { value: obj, index } => {
                let o = self.eval(obj, env)?;
                if let ExprKind::Slice { lower, upper, step } = &index.kind {
                    let (l, u, s) = self.slice_parts(lower, upper, step, env)?;
                    return set_slice(self, &o, &l, &u, &s, &value);
                }
                let i = self.eval(index, env)?;
                set_item(self, &o, &i, value)
            }
            ExprKind::Tuple(items) | ExprKind::List(items) => {
                let values = unpack(self, &value, items.len())?;
                for (t, v) in items.iter().zip(values) {
                    self.assign(t, v, env)?;
                }
                Ok(())
            }
            _ => fail(self, Code::R0228, &[("type", type_name(&value))]),
        }
    }

    fn aug_assign(&mut self, target: &Expr, op: BinOp, value: &Expr, env: &Rc<Env>) -> RResult<()> {
        match &target.kind {
            ExprKind::Name(n) => {
                let old = self.load(env, n)?;
                let rhs = self.eval(value, env)?;
                let new = self.inplace(op, &old, &rhs)?;
                self.store(env, n, new)
            }
            ExprKind::Attribute { value: obj, attr } => {
                let o = self.eval(obj, env)?;
                let old = get_attr(self, &o, &attr.name)?;
                let rhs = self.eval(value, env)?;
                let new = self.inplace(op, &old, &rhs)?;
                set_attr(self, &o, &attr.name, new)
            }
            ExprKind::Subscript { value: obj, index } => {
                let o = self.eval(obj, env)?;
                if let ExprKind::Slice { lower, upper, step } = &index.kind {
                    let (l, u, s) = self.slice_parts(lower, upper, step, env)?;
                    let old = get_slice(self, &o, &l, &u, &s)?;
                    let rhs = self.eval(value, env)?;
                    let new = self.inplace(op, &old, &rhs)?;
                    return set_slice(self, &o, &l, &u, &s, &new);
                }
                let i = self.eval(index, env)?;
                let old = get_item(self, &o, &i)?;
                let rhs = self.eval(value, env)?;
                let new = self.inplace(op, &old, &rhs)?;
                set_item(self, &o, &i, new)
            }
            _ => fail(self, Code::R0228, &[("type", type_name(&Value::None))]),
        }
    }

    /// `+=` on a list extends it in place (Python behaviour).
    fn inplace(&mut self, op: BinOp, old: &Value, rhs: &Value) -> RResult<Value> {
        if let (BinOp::Add, Value::List(l)) = (op, old) {
            let items = collect(self, rhs)?;
            l.borrow_mut().extend(items);
            return Ok(old.clone());
        }
        binary(self, op, old, rhs)
    }

    fn del(&mut self, target: &Expr, env: &Rc<Env>) -> RResult<()> {
        match &target.kind {
            ExprKind::Name(n) => self.delete(env, n),
            ExprKind::Attribute { value, attr } => {
                let o = self.eval(value, env)?;
                del_attr(self, &o, &attr.name)
            }
            ExprKind::Subscript { value, index } => {
                let o = self.eval(value, env)?;
                if let ExprKind::Slice { lower, upper, step } = &index.kind {
                    let (l, u, s) = self.slice_parts(lower, upper, step, env)?;
                    return del_slice(self, &o, &l, &u, &s);
                }
                let i = self.eval(index, env)?;
                del_item(self, &o, &i)
            }
            ExprKind::Tuple(items) | ExprKind::List(items) => {
                for i in items {
                    self.del(i, env)?;
                }
                Ok(())
            }
            _ => fail(self, Code::R0228, &[("type", type_name(&Value::None))]),
        }
    }

    // ------------------------------------------------------------ expressions

    fn slice_parts(
        &mut self,
        lower: &Option<Box<Expr>>,
        upper: &Option<Box<Expr>>,
        step: &Option<Box<Expr>>,
        env: &Rc<Env>,
    ) -> RResult<(Value, Value, Value)> {
        let part = |e: &Option<Box<Expr>>, me: &mut Interp| match e {
            Some(e) => me.eval(e, env),
            None => Ok(Value::None),
        };
        Ok((part(lower, self)?, part(upper, self)?, part(step, self)?))
    }

    fn eval(&mut self, e: &Expr, env: &Rc<Env>) -> RResult<Value> {
        match &e.kind {
            ExprKind::Name(n) => self.load(env, n),
            ExprKind::Int(i) => Ok(Value::Int(Int::parse(i).unwrap_or(Int::Small(0)))),
            ExprKind::Float(f) => Ok(Value::Float(f.parse().unwrap_or(0.0))),
            ExprKind::Str(s) => Ok(Value::str(s.as_str())),
            ExprKind::True => Ok(Value::Bool(true)),
            ExprKind::False => Ok(Value::Bool(false)),
            ExprKind::None => Ok(Value::None),
            ExprKind::Tuple(items) => Ok(Value::tuple(self.eval_all(items, env)?)),
            ExprKind::List(items) => Ok(Value::list(self.eval_all(items, env)?)),
            ExprKind::Set(items) => {
                let mut d = Dict::new();
                for i in items {
                    let v = self.eval(i, env)?;
                    if d.insert(v.clone(), Value::None).is_err() {
                        return fail(self, Code::R0211, &[("type", type_name(&v))]);
                    }
                }
                Ok(Value::Set(crate::gc::dict(d)))
            }
            ExprKind::Dict(pairs) => {
                let mut d = Dict::new();
                for (k, v) in pairs {
                    let k = self.eval(k, env)?;
                    let v = self.eval(v, env)?;
                    if d.insert(k.clone(), v).is_err() {
                        return fail(self, Code::R0211, &[("type", type_name(&k))]);
                    }
                }
                Ok(Value::Dict(crate::gc::dict(d)))
            }
            ExprKind::Attribute { value, attr } => {
                let o = self.eval(value, env)?;
                get_attr(self, &o, &attr.name)
            }
            ExprKind::Subscript { value, index } => {
                let o = self.eval(value, env)?;
                if let ExprKind::Slice { lower, upper, step } = &index.kind {
                    let (l, u, s) = self.slice_parts(lower, upper, step, env)?;
                    return get_slice(self, &o, &l, &u, &s);
                }
                let i = self.eval(index, env)?;
                get_item(self, &o, &i)
            }
            ExprKind::Slice { .. } => Ok(Value::None),
            ExprKind::Call { func, args, kwargs } => {
                let f = self.eval(func, env)?;
                let args = self.eval_all(args, env)?;
                let mut kw = Vec::with_capacity(kwargs.len());
                for (n, v) in kwargs {
                    kw.push((n.name.clone(), self.eval(v, env)?));
                }
                call_value(self, &f, args, kw)
            }
            ExprKind::Unary { op, operand } => {
                let v = self.eval(operand, env)?;
                unary(self, *op, &v)
            }
            ExprKind::Binary { op, left, right } => {
                let a = self.eval(left, env)?;
                let b = self.eval(right, env)?;
                binary(self, *op, &a, &b)
            }
            ExprKind::Bool { op, left, right } => {
                let a = self.eval(left, env)?;
                match (op, a.truthy()) {
                    (BoolOp::And, false) | (BoolOp::Or, true) => Ok(a),
                    _ => self.eval(right, env),
                }
            }
            ExprKind::Compare { left, rest } => {
                let mut a = self.eval(left, env)?;
                for (op, right) in rest {
                    let b = self.eval(right, env)?;
                    if !compare(self, *op, &a, &b)? {
                        return Ok(Value::Bool(false));
                    }
                    a = b;
                }
                Ok(Value::Bool(true))
            }
            ExprKind::IfExp { test, body, orelse } => {
                if self.eval(test, env)?.truthy() {
                    self.eval(body, env)
                } else {
                    self.eval(orelse, env)
                }
            }
            ExprKind::Lambda(l) => {
                let info = Rc::new(analyze_lambda(&l.params));
                Ok(self.make_function(
                    format!("<{}>", Keyword::Lambda.canonical()),
                    Body::Lambda(l.clone()),
                    info,
                    &l.params,
                    env,
                ))
            }
        }
    }

    fn eval_all(&mut self, items: &[Expr], env: &Rc<Env>) -> RResult<Vec<Value>> {
        let mut out = Vec::with_capacity(items.len());
        for i in items {
            out.push(self.eval(i, env)?);
        }
        Ok(out)
    }

    // ------------------------------------------------------------ modules

    fn importer_dir(&self) -> std::path::PathBuf {
        let file = self
            .frames
            .last()
            .map(|f| f.file.clone())
            .unwrap_or_else(|| self.file.clone());
        file.dir()
    }

    fn load_module_file(&mut self, path: &std::path::Path, name: &str) -> RResult<Value> {
        let key = modules::canonical(path);
        if let Some(m) = self.modules.get(&key) {
            return Ok(m);
        }
        let bytes = std::fs::read(path)
            .map_err(|_| error(self, Code::R0234, &[("name", name.to_owned())]))?;
        let display = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let src = match SourceFile::from_bytes(display, &bytes) {
            Ok(s) => Rc::new(s.with_origin(path)),
            Err(e) => {
                let msg = e.diagnostic.short(&e.file);
                return Err(raise_builtin(
                    self,
                    sapp_syntax::keywords::BuiltinException::ImportError,
                    msg,
                ));
            }
        };
        let module = match sapp_syntax::compile(&src) {
            Ok(m) => m,
            Err(d) => {
                let msg = d.short(&*src);
                return Err(raise_builtin(
                    self,
                    sapp_syntax::keywords::BuiltinException::ImportError,
                    msg,
                ));
            }
        };
        let env = Interp::module_env();
        let value = Value::Module(crate::gc::module(ModuleObj {
            name: name.to_owned(),
            globals: env.globals.clone(),
        }));
        self.modules.loaded.insert(key.clone(), value.clone());
        if let Err(e) = self.run_module(src, &module, &env) {
            self.modules.loaded.remove(&key);
            return Err(e);
        }
        Ok(value)
    }

    // ------------------------------------------------------------ calls

    fn call_user(
        &mut self,
        f: &Rc<Function>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> RResult<Value> {
        let Some(code) = f.code.downcast_ref::<Code_>() else {
            return fail(
                self,
                Code::R0212,
                &[("type", type_name(&Value::Function(f.clone())))],
            );
        };
        if self.frames.len() >= MAX_CALL_DEPTH {
            return fail(self, Code::R0208, &[]);
        }
        crate::gc::maybe_collect();
        let first_arg = args.first().cloned();
        let slots = bind_args(self, f, args, kwargs)?;
        let parent_env = self.closure_env(f);
        let env = crate::gc::scope(Env {
            vars: crate::gc::vars(HashMap::new()),
            kind: EnvKind::Function(code.info.clone()),
            parent: parent_env.clone(),
            globals: f.globals.clone(),
        });
        self.frames.push(Frame {
            file: f.file.clone(),
            offset: Cell::new(0),
            function: Some(f.clone()),
            first_arg,
        });
        let result = self.bind_and_run(f, code, slots, &env, parent_env);
        self.frames.pop();
        result
    }

    fn closure_env(&self, f: &Rc<Function>) -> Option<Rc<Env>> {
        let scope = f.scope.clone()?;
        // `Rc<dyn Scope>` → `Rc<Env>`: every scope this engine creates is an Env.
        let any: Rc<dyn Any> = scope_as_any(scope);
        any.downcast::<Env>().ok()
    }

    fn bind_and_run(
        &mut self,
        f: &Rc<Function>,
        code: &Code_,
        slots: Vec<Option<Value>>,
        env: &Rc<Env>,
        parent: Option<Rc<Env>>,
    ) -> RResult<Value> {
        let defaults_env = parent.unwrap_or_else(|| env.clone());
        for ((name, slot), p) in f.params.iter().zip(slots).zip(code.params()) {
            let v = match slot {
                Some(v) => v,
                None => match &p.default {
                    Some(d) => {
                        self.set_offset(d.span.start);
                        self.eval(d, &defaults_env)?
                    }
                    None => Value::None,
                },
            };
            env.vars.borrow_mut().insert(name.clone(), v);
        }
        match &code.body {
            Body::Def(def) => match self.exec_block(&def.body, env)? {
                Flow::Return(v) => Ok(v),
                _ => Ok(Value::None),
            },
            Body::Lambda(l) => {
                if let Some(fr) = self.frames.last() {
                    fr.offset.set(l.body.span.start);
                }
                self.eval(&l.body, env)
            }
        }
    }
}

/// Upcasts a scope to `Rc<dyn Any>` for downcasting.
fn scope_as_any(s: Rc<dyn Scope>) -> Rc<dyn Any> {
    s
}

impl Engine for Interp {
    fn rt(&self) -> &Runtime {
        &self.rt
    }

    fn call_function(
        &mut self,
        f: &Rc<Function>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> RResult<Value> {
        self.call_user(f, args, kwargs)
    }

    fn frames(&self) -> Vec<TraceFrame> {
        self.frames
            .iter()
            .map(|f| TraceFrame {
                file: f.file.clone(),
                offset: f.offset.get(),
                function: f.function.as_ref().map(|func| func.name.clone()),
            })
            .collect()
    }

    fn current_method(&self) -> Option<(Rc<Class>, Value)> {
        let frame = self.frames.last()?;
        let class = frame.function.as_ref()?.owner.borrow().upgrade()?;
        Some((class, frame.first_arg.clone()?))
    }

    fn import(&mut self, path: &[String]) -> RResult<Value> {
        let name = path.join(".");
        let dir = self.importer_dir();
        if let Some(file) = modules::find(&dir, path) {
            return self.load_module_file(&file, &name);
        }
        if let [single] = path {
            if let Some(m) = StdModule::from_name(single) {
                let key = std::path::PathBuf::from(format!("<std>/{}", m.canonical()));
                if let Some(v) = self.modules.get(&key) {
                    return Ok(v);
                }
                let v = Value::Module(crate::stdlib::module(m));
                self.modules.loaded.insert(key, v.clone());
                return Ok(v);
            }
        }
        fail(self, Code::R0234, &[("name", name)])
    }
}
