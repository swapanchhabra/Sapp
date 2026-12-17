//! The bytecode virtual machine.

use crate::code::{CodeKind, CodeObj, Instr, NameRef};
use sapp_diag::Code;
use sapp_eval::int::Int;
use sapp_eval::modules;
use sapp_eval::runtime::*;
use sapp_eval::value::*;
use sapp_syntax::ast::{BinOp, CmpOp};
use sapp_syntax::keywords::{BuiltinException, StdModule};
use sapp_syntax::SourceFile;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// A captured variable.
pub type CellBox = Rc<RefCell<Option<Value>>>;

/// The closure of a VM function: captured cells and default thunks.
pub struct Closure {
    cells: Vec<CellBox>,
    defaults: Vec<Option<Value>>,
}

impl Scope for Closure {
    fn trace(&self, values: &mut dyn FnMut(&Value), refs: &mut dyn FnMut(usize), _ok: &mut bool) {
        for c in &self.cells {
            refs(Rc::as_ptr(c) as *const () as usize);
        }
        for v in self.defaults.iter().flatten() {
            values(v);
        }
    }
    fn clear(&self) {
        for c in &self.cells {
            *c.borrow_mut() = None;
        }
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Traceback information for one running frame.
struct FrameInfo {
    code: Rc<CodeObj>,
    pc: Cell<usize>,
    function: Option<Rc<Function>>,
    first_arg: Option<Value>,
    /// Class bodies and default thunks: their line is shown in the parent frame.
    hidden: bool,
}

#[derive(Clone, Copy)]
struct Block {
    handler: usize,
    stack: usize,
    iters: usize,
    pending: usize,
    handling: usize,
}

/// The virtual machine.
pub struct Vm {
    rt: Runtime,
    frames: Vec<FrameInfo>,
    handling: Vec<Value>,
    modules: modules::Cache<Value>,
    file: Rc<SourceFile>,
}

enum Flow {
    Continue,
    Return(Value),
}

impl Vm {
    /// A VM for the program in `file`.
    pub fn new(file: Rc<SourceFile>, rt: Runtime) -> Vm {
        Vm {
            rt,
            frames: Vec::new(),
            handling: Vec::new(),
            modules: modules::Cache::default(),
            file,
        }
    }

    /// Runs a module's code with `globals`.
    pub fn run_module(&mut self, code: Rc<CodeObj>, globals: Vars) -> RResult<()> {
        if self.depth() >= MAX_CALL_DEPTH {
            return fail(self, Code::R0208, &[]);
        }
        self.frames.push(FrameInfo {
            code: code.clone(),
            pc: Cell::new(0),
            function: None,
            first_arg: None,
            hidden: false,
        });
        let r = self.run_frame(code, Vec::new(), Vec::new(), globals, None);
        self.frames.pop();
        r.map(|_| ())
    }

    fn depth(&self) -> usize {
        self.frames.iter().filter(|f| !f.hidden).count()
    }

    fn make_function(
        &mut self,
        parent: &CodeObj,
        child: u32,
        cells: &[CellBox],
        globals: &Vars,
    ) -> Value {
        let Some(code) = parent.children.get(child as usize).cloned() else {
            return Value::None;
        };
        let capture = |idx: &[u32]| -> Vec<CellBox> {
            idx.iter()
                .map(|&i| {
                    cells
                        .get(i as usize)
                        .cloned()
                        .unwrap_or_else(|| sapp_eval::gc::cell(None))
                })
                .collect()
        };
        let closure_idx = parent
            .child_closures
            .get(child as usize)
            .cloned()
            .unwrap_or_default();
        let defaults: Vec<Option<Value>> = code
            .defaults
            .iter()
            .map(|d| d.map(|thunk| self.make_function(parent, thunk, cells, globals)))
            .collect();
        let closure = sapp_eval::gc::scope(Closure {
            cells: capture(&closure_idx),
            defaults,
        });
        let scope: Rc<dyn Scope> = closure;
        let code_any: Rc<dyn Any> = code.clone();
        Value::Function(sapp_eval::gc::function(Function {
            name: code.name.clone(),
            params: code.params.clone(),
            has_default: code.defaults.iter().map(Option::is_some).collect(),
            code: code_any,
            scope: Some(scope),
            globals: globals.clone(),
            file: code.file.clone(),
            owner: RefCell::new(Weak::new()),
        }))
    }

    fn call_code(
        &mut self,
        f: &Rc<Function>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> RResult<Value> {
        let Ok(code) = f.code.clone().downcast::<CodeObj>() else {
            return fail(
                self,
                Code::R0212,
                &[("type", type_name(&Value::Function(f.clone())))],
            );
        };
        let closure: Option<Rc<Closure>> = f.scope.clone().and_then(|s| {
            let any: Rc<dyn Any> = s;
            any.downcast::<Closure>().ok()
        });
        let hidden = code.kind == CodeKind::Default;
        if !hidden && self.depth() >= MAX_CALL_DEPTH {
            return fail(self, Code::R0208, &[]);
        }
        sapp_eval::gc::maybe_collect();
        let first_arg = args.first().cloned();
        let slots = bind_args(self, f, args, kwargs)?;
        self.frames.push(FrameInfo {
            code: code.clone(),
            pc: Cell::new(0),
            function: if hidden { None } else { Some(f.clone()) },
            first_arg,
            hidden,
        });
        let r = self.enter(f, &code, closure, slots);
        self.frames.pop();
        r
    }

    fn enter(
        &mut self,
        f: &Rc<Function>,
        code: &Rc<CodeObj>,
        closure: Option<Rc<Closure>>,
        slots: Vec<Option<Value>>,
    ) -> RResult<Value> {
        let mut locals: Vec<Option<Value>> = vec![None; code.locals.len()];
        for (i, slot) in slots.into_iter().enumerate() {
            let v = match slot {
                Some(v) => v,
                None => {
                    let thunk = closure
                        .as_ref()
                        .and_then(|c| c.defaults.get(i).cloned().flatten());
                    match thunk {
                        Some(t) => call_value(self, &t, Vec::new(), Vec::new())?,
                        None => Value::None,
                    }
                }
            };
            if let Some(l) = locals.get_mut(i) {
                *l = Some(v);
            }
        }
        let mut cells: Vec<CellBox> = code
            .cell_params
            .iter()
            .map(|p| {
                let init = p.and_then(|i| locals.get(i as usize).cloned().flatten());
                sapp_eval::gc::cell(init)
            })
            .collect();
        if let Some(c) = &closure {
            cells.extend(c.cells.iter().cloned());
        }
        self.run_frame(code.clone(), locals, cells, f.globals.clone(), None)
    }

    fn load_global(&self, globals: &Vars, name: &str) -> RResult<Value> {
        if let Some(v) = globals.borrow().get(name) {
            return Ok(v.clone());
        }
        builtin_value(self, name).ok_or_else(|| self.name_error(name))
    }

    fn name_error(&self, name: &str) -> Box<Exception> {
        error(self, Code::R0201, &[("name", name.to_owned())])
    }

    fn name(code: &CodeObj, i: u32) -> &str {
        code.names
            .get(i as usize)
            .map(String::as_str)
            .unwrap_or_default()
    }

    #[allow(clippy::too_many_lines)]
    fn run_frame(
        &mut self,
        code: Rc<CodeObj>,
        mut locals: Vec<Option<Value>>,
        cells: Vec<CellBox>,
        globals: Vars,
        ns: Option<Vars>,
    ) -> RResult<Value> {
        let mut stack: Vec<Value> = Vec::with_capacity(16);
        let mut iters: Vec<Iter> = Vec::new();
        let mut blocks: Vec<Block> = Vec::new();
        let mut pending: Vec<Box<Exception>> = Vec::new();
        let handling_base = self.handling.len();
        let mut pc = 0usize;
        let frame_index = self.frames.len().saturating_sub(1);
        loop {
            let Some(&instr) = code.instrs.get(pc) else {
                return Ok(Value::None);
            };
            if let Some(f) = self.frames.get(frame_index) {
                f.pc.set(pc);
            }
            pc += 1;
            let step = self.step(
                instr,
                &code,
                &mut stack,
                &mut locals,
                &cells,
                &globals,
                ns.as_ref(),
                &mut iters,
                &mut blocks,
                &mut pending,
                &mut pc,
            );
            match step {
                Ok(Flow::Continue) => {}
                Ok(Flow::Return(v)) => {
                    self.handling.truncate(handling_base);
                    return Ok(v);
                }
                Err(exc) => match blocks.pop() {
                    Some(b) => {
                        stack.truncate(b.stack);
                        iters.truncate(b.iters);
                        pending.truncate(b.pending);
                        self.handling.truncate(b.handling.max(handling_base));
                        pending.push(exc);
                        pc = b.handler;
                    }
                    None => {
                        self.handling.truncate(handling_base);
                        return Err(exc);
                    }
                },
            }
        }
    }

    // `pending` holds boxed exceptions because `RResult` boxes them.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines, clippy::vec_box)]
    #[inline(always)]
    fn step(
        &mut self,
        instr: Instr,
        code: &Rc<CodeObj>,
        stack: &mut Vec<Value>,
        locals: &mut [Option<Value>],
        cells: &[CellBox],
        globals: &Vars,
        ns: Option<&Vars>,
        iters: &mut Vec<Iter>,
        blocks: &mut Vec<Block>,
        pending: &mut Vec<Box<Exception>>,
        pc: &mut usize,
    ) -> RResult<Flow> {
        macro_rules! pop {
            () => {
                stack.pop().unwrap_or(Value::None)
            };
        }
        macro_rules! top {
            () => {
                stack.last().cloned().unwrap_or(Value::None)
            };
        }
        match instr {
            Instr::Const(i) => {
                stack.push(code.consts.get(i as usize).cloned().unwrap_or(Value::None))
            }
            Instr::LoadFast(i) => {
                let v = locals.get(i as usize).cloned().flatten();
                match v {
                    Some(v) => stack.push(v),
                    None => {
                        let n = code.locals.get(i as usize).cloned().unwrap_or_default();
                        return Err(self.name_error(&n));
                    }
                }
            }
            Instr::StoreFast(i) => {
                let v = pop!();
                if let Some(l) = locals.get_mut(i as usize) {
                    *l = Some(v);
                }
            }
            Instr::DeleteFast(i) => {
                let old = locals.get_mut(i as usize).and_then(Option::take);
                if old.is_none() {
                    let n = code.locals.get(i as usize).cloned().unwrap_or_default();
                    return Err(self.name_error(&n));
                }
            }
            Instr::LoadDeref(i) => {
                let v = cells.get(i as usize).and_then(|c| c.borrow().clone());
                match v {
                    Some(v) => stack.push(v),
                    None => return Err(self.name_error(&deref_name(code, i))),
                }
            }
            Instr::StoreDeref(i) => {
                let v = pop!();
                if let Some(c) = cells.get(i as usize) {
                    *c.borrow_mut() = Some(v);
                }
            }
            Instr::DeleteDeref(i) => {
                let old = cells.get(i as usize).and_then(|c| c.borrow_mut().take());
                if old.is_none() {
                    return Err(self.name_error(&deref_name(code, i)));
                }
            }
            Instr::LoadGlobal(i) => {
                let v = self.load_global(globals, Self::name(code, i))?;
                stack.push(v);
            }
            Instr::StoreGlobal(i) => {
                let v = pop!();
                globals
                    .borrow_mut()
                    .insert(Self::name(code, i).to_owned(), v);
            }
            Instr::DeleteGlobal(i) => {
                let n = Self::name(code, i);
                if globals.borrow_mut().remove(n).is_none() {
                    return Err(self.name_error(n));
                }
            }
            Instr::LoadName(i) => {
                let n = Self::name(code, i);
                let found = ns.and_then(|ns| ns.borrow().get(n).cloned());
                let v = match found {
                    Some(v) => v,
                    None => self.load_global(globals, n)?,
                };
                stack.push(v);
            }
            Instr::StoreName(i) => {
                let v = pop!();
                if let Some(ns) = ns {
                    ns.borrow_mut().insert(Self::name(code, i).to_owned(), v);
                }
            }
            Instr::DeleteName(i) => {
                let n = Self::name(code, i);
                let removed = ns.and_then(|ns| ns.borrow_mut().remove(n));
                if removed.is_none() {
                    return Err(self.name_error(n));
                }
            }
            Instr::LoadClassDeref(i, c) => {
                let n = Self::name(code, i);
                let found = ns.and_then(|ns| ns.borrow().get(n).cloned());
                let v = match found {
                    Some(v) => v,
                    None => cells
                        .get(c as usize)
                        .and_then(|c| c.borrow().clone())
                        .ok_or_else(|| self.name_error(n))?,
                };
                stack.push(v);
            }
            Instr::DeleteQuiet(r) => match r {
                NameRef::Fast(i) => {
                    if let Some(l) = locals.get_mut(i as usize) {
                        *l = None;
                    }
                }
                NameRef::Deref(i) => {
                    if let Some(c) = cells.get(i as usize) {
                        *c.borrow_mut() = None;
                    }
                }
                NameRef::Global(i) => {
                    globals.borrow_mut().remove(Self::name(code, i));
                }
                NameRef::Name(i) => {
                    if let Some(ns) = ns {
                        ns.borrow_mut().remove(Self::name(code, i));
                    }
                }
            },
            Instr::NameError(i) => return Err(self.name_error(Self::name(code, i))),
            Instr::LoadAttr(i) => {
                let o = pop!();
                let v = get_attr(self, &o, Self::name(code, i))?;
                stack.push(v);
            }
            Instr::StoreAttr(i) => {
                let o = pop!();
                let v = pop!();
                set_attr(self, &o, Self::name(code, i), v)?;
            }
            Instr::DeleteAttr(i) => {
                let o = pop!();
                del_attr(self, &o, Self::name(code, i))?;
            }
            Instr::GetItem => {
                let i = pop!();
                let o = pop!();
                let v = get_item(self, &o, &i)?;
                stack.push(v);
            }
            Instr::SetItem => {
                let i = pop!();
                let o = pop!();
                let v = pop!();
                set_item(self, &o, &i, v)?;
            }
            Instr::DelItem => {
                let i = pop!();
                let o = pop!();
                del_item(self, &o, &i)?;
            }
            Instr::GetSlice => {
                let (s, up, lo, o) = (pop!(), pop!(), pop!(), pop!());
                let v = get_slice(self, &o, &lo, &up, &s)?;
                stack.push(v);
            }
            Instr::SetSlice => {
                let (s, up, lo, o, v) = (pop!(), pop!(), pop!(), pop!(), pop!());
                set_slice(self, &o, &lo, &up, &s, &v)?;
            }
            Instr::DelSlice => {
                let (s, up, lo, o) = (pop!(), pop!(), pop!(), pop!());
                del_slice(self, &o, &lo, &up, &s)?;
            }
            Instr::Binary(op) | Instr::Inplace(op) if small_int_pair(stack) => {
                let b = pop!();
                let a = pop!();
                if let (Value::Int(Int::Small(x)), Value::Int(Int::Small(y))) = (&a, &b) {
                    if let Some(r) = fast_int(op, *x, *y) {
                        stack.push(Value::Int(Int::Small(r)));
                        return Ok(Flow::Continue);
                    }
                }
                let v = binary(self, op, &a, &b)?;
                stack.push(v);
            }
            Instr::Binary(op) => {
                let b = pop!();
                let a = pop!();
                let v = binary(self, op, &a, &b)?;
                stack.push(v);
            }
            Instr::Inplace(op) => {
                let b = pop!();
                let a = pop!();
                if let (sapp_syntax::ast::BinOp::Add, Value::List(l)) = (op, &a) {
                    let items = collect(self, &b)?;
                    l.borrow_mut().extend(items);
                    stack.push(a);
                } else {
                    let v = binary(self, op, &a, &b)?;
                    stack.push(v);
                }
            }
            Instr::Unary(op) => {
                let a = pop!();
                let v = unary(self, op, &a)?;
                stack.push(v);
            }
            Instr::Compare(op) => {
                let b = pop!();
                let a = pop!();
                if let (Value::Int(Int::Small(x)), Value::Int(Int::Small(y))) = (&a, &b) {
                    let r = match op {
                        CmpOp::Lt => Some(x < y),
                        CmpOp::LtEq => Some(x <= y),
                        CmpOp::Gt => Some(x > y),
                        CmpOp::GtEq => Some(x >= y),
                        CmpOp::Eq => Some(x == y),
                        CmpOp::NotEq => Some(x != y),
                        _ => None,
                    };
                    if let Some(r) = r {
                        stack.push(Value::Bool(r));
                        return Ok(Flow::Continue);
                    }
                }
                let r = compare(self, op, &a, &b)?;
                stack.push(Value::Bool(r));
            }
            Instr::Jump(t) => {
                if (t as usize) < *pc {
                    sapp_eval::gc::maybe_collect();
                }
                *pc = t as usize;
            }
            Instr::JumpIfFalse(t) => {
                if !pop!().truthy() {
                    *pc = t as usize;
                }
            }
            Instr::JumpIfTrue(t) => {
                if pop!().truthy() {
                    *pc = t as usize;
                }
            }
            Instr::JumpIfFalseOrPop(t) => {
                if top!().truthy() {
                    stack.pop();
                } else {
                    *pc = t as usize;
                }
            }
            Instr::JumpIfTrueOrPop(t) => {
                if top!().truthy() {
                    *pc = t as usize;
                } else {
                    stack.pop();
                }
            }
            Instr::BuildList(n) => {
                let items = take(stack, n);
                stack.push(Value::list(items));
            }
            Instr::BuildTuple(n) => {
                let items = take(stack, n);
                stack.push(Value::tuple(items));
            }
            Instr::BuildSet(n) => {
                let items = take(stack, n);
                let mut d = Dict::new();
                for v in items {
                    if d.insert(v.clone(), Value::None).is_err() {
                        return fail(self, Code::R0211, &[("type", type_name(&v))]);
                    }
                }
                stack.push(Value::Set(sapp_eval::gc::dict(d)));
            }
            Instr::BuildDict(n) => {
                let items = take(stack, n * 2);
                let mut d = Dict::new();
                let mut it = items.into_iter();
                while let (Some(k), Some(v)) = (it.next(), it.next()) {
                    if d.insert(k.clone(), v).is_err() {
                        return fail(self, Code::R0211, &[("type", type_name(&k))]);
                    }
                }
                stack.push(Value::Dict(sapp_eval::gc::dict(d)));
            }
            Instr::Call(n, kw) => {
                let kw_names: Vec<String> = match code.consts.get(kw as usize) {
                    Some(Value::Tuple(t)) => t
                        .iter()
                        .map(|v| match v {
                            Value::Str(s) => s.as_str().to_owned(),
                            _ => String::new(),
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let kw_values = take(stack, kw_names.len() as u32);
                let args = take(stack, n);
                let f = pop!();
                let kwargs = kw_names.into_iter().zip(kw_values).collect();
                let v = call_value(self, &f, args, kwargs)?;
                stack.push(v);
            }
            Instr::Return => return Ok(Flow::Return(pop!())),
            Instr::Pop => {
                stack.pop();
            }
            Instr::Dup => stack.push(top!()),
            Instr::DupN(n) => {
                let len = stack.len();
                let from = len.saturating_sub(n as usize);
                let copy: Vec<Value> = stack.get(from..).map(<[Value]>::to_vec).unwrap_or_default();
                stack.extend(copy);
            }
            Instr::Rot(n) => {
                let v = pop!();
                let at = stack.len().saturating_sub(n as usize - 1);
                stack.insert(at, v);
            }
            Instr::GetIter => {
                let v = pop!();
                iters.push(iterate(self, &v)?);
            }
            Instr::ForIter(t) => match iters.last_mut().and_then(Iter::next_value) {
                Some(v) => stack.push(v),
                None => {
                    iters.pop();
                    *pc = t as usize;
                }
            },
            Instr::PopIter => {
                iters.pop();
            }
            Instr::Unpack(n) => {
                let v = pop!();
                let items = unpack(self, &v, n as usize)?;
                stack.extend(items.into_iter().rev());
            }
            Instr::SetupExcept(t) | Instr::SetupFinally(t) => blocks.push(Block {
                handler: t as usize,
                stack: stack.len(),
                iters: iters.len(),
                pending: pending.len(),
                handling: self.handling.len(),
            }),
            Instr::PopBlock => {
                blocks.pop();
            }
            Instr::LoadPending => {
                let v = pending
                    .last()
                    .map(|e| e.value.clone())
                    .unwrap_or(Value::None);
                stack.push(v);
            }
            Instr::ExceptionMatch => {
                let pattern = pop!();
                let exc = pop!();
                let m = exception_matches(self, &exc, &pattern)?;
                stack.push(Value::Bool(m));
            }
            Instr::BeginHandler => {
                if let Some(e) = pending.last() {
                    self.handling.push(e.value.clone());
                }
            }
            Instr::EndHandler => {
                self.handling.pop();
                pending.pop();
            }
            Instr::PopPending => {
                pending.pop();
            }
            Instr::Reraise | Instr::EndFinally => {
                if let Some(e) = pending.pop() {
                    return Err(e);
                }
            }
            Instr::Raise(n) => {
                let value = if n == 1 {
                    let v = pop!();
                    make_exception(self, v)?
                } else {
                    match self.handling.last() {
                        Some(v) => v.clone(),
                        None => return fail(self, Code::R0220, &[]),
                    }
                };
                return Err(Box::new(Exception {
                    value,
                    traceback: self.frames(),
                }));
            }
            Instr::AssertFail(n) => {
                if n == 1 {
                    let m = pop!();
                    if let Some(c) = self.rt.exception_class(BuiltinException::AssertionError) {
                        let value = instantiate(self, &c, vec![m], Vec::new())?;
                        return Err(Box::new(Exception {
                            value,
                            traceback: self.frames(),
                        }));
                    }
                }
                return fail(self, Code::R0216, &[]);
            }
            Instr::MakeFunction(i) => {
                let f = self.make_function(code, i, cells, globals);
                stack.push(f);
            }
            Instr::MakeClass(i, has_base) => {
                let base = if has_base == 1 {
                    match pop!() {
                        Value::Class(c) => Some(c),
                        other => return fail(self, Code::R0223, &[("type", type_name(&other))]),
                    }
                } else {
                    None
                };
                let class = self.make_class(code, i, cells, globals, base)?;
                stack.push(class);
            }
            Instr::Import(c) | Instr::ImportTop(c) => {
                let path: Vec<String> = match code.consts.get(c as usize) {
                    Some(Value::Tuple(t)) => t
                        .iter()
                        .map(|v| match v {
                            Value::Str(s) => s.as_str().to_owned(),
                            _ => String::new(),
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let leaf = self.import(&path)?;
                if matches!(instr, Instr::ImportTop(_)) {
                    stack.push(namespace_chain(&path, leaf));
                } else {
                    stack.push(leaf);
                }
            }
            Instr::ImportFrom(i) => {
                let m = top!();
                let n = Self::name(code, i);
                let v = match &m {
                    Value::Module(mo) => mo.globals.borrow().get(n).cloned(),
                    _ => None,
                };
                match v {
                    Some(v) => stack.push(v),
                    None => {
                        let module = match &m {
                            Value::Module(mo) => mo.name.clone(),
                            _ => String::new(),
                        };
                        return fail(
                            self,
                            Code::R0235,
                            &[("module", module), ("name", n.to_owned())],
                        );
                    }
                }
            }
            Instr::WithEnter => {
                let mgr = pop!();
                let v = with_enter(self, &mgr)?;
                stack.push(mgr);
                stack.push(v);
            }
            Instr::WithExit => {
                let mgr = pop!();
                with_exit(self, &mgr, None)?;
            }
            Instr::WithExitExc => {
                let mgr = pop!();
                let exc = pending.last().map(|e| e.value.clone());
                if with_exit(self, &mgr, exc.as_ref())? {
                    pending.pop();
                } else if let Some(e) = pending.pop() {
                    return Err(e);
                }
            }
        }
        Ok(Flow::Continue)
    }

    fn make_class(
        &mut self,
        code: &Rc<CodeObj>,
        i: u32,
        cells: &[CellBox],
        globals: &Vars,
        base: Option<Rc<Class>>,
    ) -> RResult<Value> {
        let Some(body) = code.children.get(i as usize).cloned() else {
            return Ok(Value::None);
        };
        let closure_idx = code
            .child_closures
            .get(i as usize)
            .cloned()
            .unwrap_or_default();
        let body_cells: Vec<CellBox> = closure_idx
            .iter()
            .map(|&c| {
                cells
                    .get(c as usize)
                    .cloned()
                    .unwrap_or_else(|| sapp_eval::gc::cell(None))
            })
            .collect();
        let ns: Vars = sapp_eval::gc::vars(HashMap::new());
        self.frames.push(FrameInfo {
            code: body.clone(),
            pc: Cell::new(0),
            function: None,
            first_arg: None,
            hidden: true,
        });
        let r = self.run_frame(
            body.clone(),
            Vec::new(),
            body_cells,
            globals.clone(),
            Some(ns.clone()),
        );
        self.frames.pop();
        r?;
        let attrs = std::mem::take(&mut *ns.borrow_mut());
        let class = sapp_eval::gc::class(Class {
            name: body.name.clone(),
            base,
            attrs: RefCell::new(attrs),
            builtin: None,
        });
        for v in class.attrs.borrow().values() {
            if let Value::Function(f) = v {
                *f.owner.borrow_mut() = Rc::downgrade(&class);
            }
        }
        Ok(Value::Class(class))
    }

    fn importer_dir(&self) -> std::path::PathBuf {
        let file = self
            .frames
            .last()
            .map(|f| f.code.file.clone())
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
                return Err(raise_builtin(self, BuiltinException::ImportError, msg));
            }
        };
        let module = match sapp_syntax::compile(&src) {
            Ok(m) => m,
            Err(d) => {
                let msg = d.short(&*src);
                return Err(raise_builtin(self, BuiltinException::ImportError, msg));
            }
        };
        let code = crate::compiler::compile_module(&module, src);
        let globals: Vars = sapp_eval::gc::vars(HashMap::new());
        let value = Value::Module(sapp_eval::gc::module(ModuleObj {
            name: name.to_owned(),
            globals: globals.clone(),
        }));
        self.modules.loaded.insert(key.clone(), value.clone());
        if let Err(e) = self.run_module(code, globals) {
            self.modules.loaded.remove(&key);
            return Err(e);
        }
        Ok(value)
    }
}

/// Whether the top two stack values are small integers.
#[inline(always)]
fn small_int_pair(stack: &[Value]) -> bool {
    matches!(
        stack.get(stack.len().wrapping_sub(2)..),
        Some([Value::Int(Int::Small(_)), Value::Int(Int::Small(_))])
    )
}

/// Small-integer arithmetic without overflow; `None` defers to the runtime.
#[inline(always)]
fn fast_int(op: BinOp, x: i64, y: i64) -> Option<i64> {
    match op {
        BinOp::Add => x.checked_add(y),
        BinOp::Sub => x.checked_sub(y),
        BinOp::Mul => x.checked_mul(y),
        BinOp::Mod if y > 0 && x >= 0 => Some(x % y),
        BinOp::FloorDiv if y > 0 && x >= 0 => Some(x / y),
        BinOp::BitAnd => Some(x & y),
        BinOp::BitOr => Some(x | y),
        BinOp::BitXor => Some(x ^ y),
        _ => None,
    }
}

/// Name of cell `i` (cells, then frees) for messages.
fn deref_name(code: &CodeObj, i: u32) -> String {
    let i = i as usize;
    code.cells
        .get(i)
        .or_else(|| code.frees.get(i.saturating_sub(code.cells.len())))
        .cloned()
        .unwrap_or_default()
}

/// Pops the top `n` values, in push order.
fn take(stack: &mut Vec<Value>, n: u32) -> Vec<Value> {
    let at = stack.len().saturating_sub(n as usize);
    stack.split_off(at)
}

/// `ਲਿਆਓ a.b` binds `a`: a namespace module holding `b` (DECISIONS D021).
fn namespace_chain(path: &[String], leaf: Value) -> Value {
    let mut value = leaf;
    for (i, name) in path.iter().enumerate().rev().skip(1) {
        let child = path.get(i + 1).cloned().unwrap_or_default();
        let mut globals = HashMap::new();
        globals.insert(child, value);
        value = Value::Module(sapp_eval::gc::module(ModuleObj {
            name: name.clone(),
            globals: sapp_eval::gc::vars(globals),
        }));
    }
    value
}

impl Engine for Vm {
    fn rt(&self) -> &Runtime {
        &self.rt
    }

    fn call_function(
        &mut self,
        f: &Rc<Function>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> RResult<Value> {
        self.call_code(f, args, kwargs)
    }

    fn frames(&self) -> Vec<TraceFrame> {
        let mut out: Vec<TraceFrame> = Vec::with_capacity(self.frames.len());
        for f in &self.frames {
            let offset = f.code.offsets.get(f.pc.get()).copied().unwrap_or(0);
            if f.hidden {
                if let Some(last) = out.last_mut() {
                    last.offset = offset;
                }
                continue;
            }
            out.push(TraceFrame {
                file: f.code.file.clone(),
                offset,
                function: f.function.as_ref().map(|func| func.name.clone()),
            });
        }
        out
    }

    fn current_method(&self) -> Option<(Rc<Class>, Value)> {
        let frame = self.frames.iter().rev().find(|f| !f.hidden)?;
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
                let v = Value::Module(sapp_eval::stdlib::module(m));
                self.modules.loaded.insert(key, v.clone());
                return Ok(v);
            }
        }
        fail(self, Code::R0234, &[("name", name)])
    }
}
