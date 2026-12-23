//! The object model shared by both engines: exceptions, operators,
//! conversions to text, indexing, attributes, iteration and calls.
//!
//! An engine (the tree-walker in this crate, the VM in `sapp_vm`) implements
//! [`Engine`]; everything here works through that trait.

use crate::int::{Int, IntError};
use crate::text::Text;
use crate::value::*;
use sapp_diag::catalogue::{
    fill, TRACE_FRAME_FUNCTION, TRACE_FRAME_MODULE, TRACE_HEADER, TRACE_REPEATED,
};
use sapp_diag::Code;
use sapp_syntax::ast::{BinOp, CmpOp};
use sapp_syntax::keywords::{
    Builtin, BuiltinException, BuiltinType, Keyword, Method, MethodOwner, ModuleMember,
    SpecialMethod,
};
use sapp_syntax::SourceFile;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::rc::Rc;

/// Maximum call depth (SPEC §5.7). Leave room on the WebAssembly host
/// stack for default argument frames and for raising a catchable error.
pub const MAX_CALL_DEPTH: usize = if cfg!(target_arch = "wasm32") {
    256
} else {
    1000
};

/// One line of a traceback.
#[derive(Clone)]
pub struct TraceFrame {
    /// Source of the frame's code.
    pub file: Rc<SourceFile>,
    /// Byte offset of the statement being executed.
    pub offset: usize,
    /// Function name, or `None` at module level.
    pub function: Option<String>,
}

/// A raised exception travelling up the stack.
pub struct Exception {
    /// The exception instance.
    pub value: Value,
    /// Frames from outermost to innermost, captured when raised.
    pub traceback: Vec<TraceFrame>,
}

/// Result of anything that can raise.
pub type RResult<T> = Result<T, Box<Exception>>;

/// What every engine provides to the shared runtime.
pub trait Engine {
    /// Shared state.
    fn rt(&self) -> &Runtime;
    /// Calls a user function with bound arguments.
    fn call_function(
        &mut self,
        f: &Rc<Function>,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> RResult<Value>;
    /// The current call stack (for tracebacks).
    fn frames(&self) -> Vec<TraceFrame>;
    /// The innermost running method's class and first argument (for `ਮੂਲ()`).
    fn current_method(&self) -> Option<(Rc<Class>, Value)>;
    /// Imports a module by dotted name.
    fn import(&mut self, path: &[String]) -> RResult<Value>;
}

/// State shared by both engines: built-in exception classes and I/O.
pub struct Runtime {
    exceptions: HashMap<BuiltinException, Rc<Class>>,
    /// Standard output.
    pub out: RefCell<Box<dyn Write>>,
    /// Standard input.
    pub input: RefCell<Box<dyn BufRead>>,
}

impl Runtime {
    /// A runtime writing to `out` and reading from `input`.
    pub fn new(out: Box<dyn Write>, input: Box<dyn BufRead>) -> Runtime {
        let mut exceptions: HashMap<BuiltinException, Rc<Class>> = HashMap::new();
        // Parents come before children in keywords.toml order; loop until all
        // are built so the order does not matter.
        let mut pending: Vec<BuiltinException> = BuiltinException::ALL.to_vec();
        while !pending.is_empty() {
            let before = pending.len();
            pending.retain(|&e| {
                let base = match e.parent() {
                    None => None,
                    Some(p) => match exceptions.get(&p) {
                        Some(c) => Some(c.clone()),
                        None => return true,
                    },
                };
                exceptions.insert(
                    e,
                    crate::gc::class(Class {
                        name: e.canonical().to_owned(),
                        base,
                        attrs: RefCell::new(HashMap::new()),
                        builtin: Some(e),
                    }),
                );
                false
            });
            if pending.len() == before {
                break;
            }
        }
        Runtime {
            exceptions,
            out: RefCell::new(out),
            input: RefCell::new(input),
        }
    }

    /// The class of a built-in exception.
    pub fn exception_class(&self, e: BuiltinException) -> Option<Rc<Class>> {
        self.exceptions.get(&e).cloned()
    }
}

// ------------------------------------------------------------------ errors

/// The built-in exception class a run-time code raises.
pub fn exception_for(code: Code) -> BuiltinException {
    use BuiltinException as E;
    match code {
        Code::R0201 => E::NameError,
        Code::R0202 => E::ZeroDivisionError,
        Code::R0204 => E::IndexError,
        Code::R0205 => E::KeyError,
        Code::R0206 | Code::R0227 => E::AttributeError,
        Code::R0208 => E::RecursionError,
        Code::R0210
        | Code::R0215
        | Code::R0221
        | Code::R0222
        | Code::R0226
        | Code::R0229
        | Code::R0231
        | Code::R0232
        | Code::R0239 => E::ValueError,
        Code::R0216 => E::AssertionError,
        Code::R0230 => E::IndexError,
        Code::R0234 | Code::R0235 | Code::R0240 => E::ImportError,
        Code::R0236 | Code::R0238 => E::FileError,
        Code::R0237 | Code::R0220 => E::Error,
        _ => E::TypeError,
    }
}

/// Builds an exception for a catalogue code with its arguments.
pub fn error(engine: &dyn Engine, code: Code, args: &[(&'static str, String)]) -> Box<Exception> {
    let message = fill(code.entry().punjabi, args);
    let class = exception_for(code);
    raise_builtin(engine, class, message)
}

/// Builds an exception of a built-in class with a message.
pub fn raise_builtin(
    engine: &dyn Engine,
    class: BuiltinException,
    message: String,
) -> Box<Exception> {
    let value = match engine.rt().exception_class(class) {
        Some(c) => Value::Instance(crate::gc::instance(Instance {
            class: c,
            attrs: RefCell::new(HashMap::new()),
            exc_args: RefCell::new(vec![Value::str(message)]),
        })),
        None => Value::str(message),
    };
    Box::new(Exception {
        value,
        traceback: engine.frames(),
    })
}

/// Shorthand: `Err(error(...))`.
pub fn fail<T>(engine: &dyn Engine, code: Code, args: &[(&'static str, String)]) -> RResult<T> {
    Err(error(engine, code, args))
}

fn int_error(engine: &dyn Engine, e: IntError) -> Box<Exception> {
    match e {
        IntError::DivisionByZero => error(engine, Code::R0202, &[]),
        IntError::TooLarge => error(engine, Code::R0226, &[]),
        IntError::NegativeShift => error(engine, Code::R0231, &[]),
    }
}

/// Renders an uncaught exception as in SPEC §7.2.
pub fn format_traceback(engine: &mut dyn Engine, exc: &Exception) -> String {
    let mut out = String::from(TRACE_HEADER);
    out.push('\n');
    let mut last: Option<String> = None;
    let mut repeats = 0usize;
    let flush = |out: &mut String, repeats: usize| {
        if repeats > 3 {
            out.push_str(&fill(TRACE_REPEATED, &[("n", (repeats - 3).to_string())]));
            out.push('\n');
        }
    };
    for f in &exc.traceback {
        let line = f.file.line_of(f.offset).to_string();
        let file = f.file.name().to_owned();
        let text = match &f.function {
            Some(name) => fill(
                TRACE_FRAME_FUNCTION,
                &[("file", file), ("line", line), ("name", name.clone())],
            ),
            None => fill(TRACE_FRAME_MODULE, &[("file", file), ("line", line)]),
        };
        if last.as_ref() == Some(&text) {
            repeats += 1;
            if repeats > 3 {
                continue;
            }
        } else {
            flush(&mut out, repeats);
            repeats = 1;
            last = Some(text.clone());
        }
        out.push_str(&text);
        out.push('\n');
    }
    flush(&mut out, repeats);
    out.push_str(&exception_line(engine, &exc.value));
    out.push('\n');
    out
}

/// `Class: message` (or just `Class` without a message).
pub fn exception_line(engine: &mut dyn Engine, v: &Value) -> String {
    let name = type_name(v);
    match to_str(engine, v) {
        Ok(msg) if !msg.is_empty() => format!("{name}: {msg}"),
        _ => name,
    }
}

// ------------------------------------------------------------------ type names

/// The name of a value's type, as shown in messages.
pub fn type_name(v: &Value) -> String {
    let t = |b: BuiltinType| b.canonical().to_owned();
    match v {
        Value::None => Keyword::None.canonical().to_owned(),
        Value::Bool(_) => t(BuiltinType::Bool),
        Value::Int(_) => t(BuiltinType::Int),
        Value::Float(_) => t(BuiltinType::Float),
        Value::Str(_) => t(BuiltinType::Str),
        Value::List(_) => t(BuiltinType::List),
        Value::Tuple(_) => t(BuiltinType::Tuple),
        Value::Dict(_) => t(BuiltinType::Dict),
        Value::Set(_) => t(BuiltinType::Set),
        Value::Range(_) => Builtin::Range.canonical().to_owned(),
        Value::Function(_) | Value::BoundMethod(_) => Keyword::Def.canonical().to_owned(),
        Value::Builtin(_) | Value::NativeMethod(_) | Value::Native(_) => {
            Keyword::Def.canonical().to_owned()
        }
        Value::Type(_) | Value::TypeTag(_) | Value::Class(_) => {
            Keyword::Class.canonical().to_owned()
        }
        Value::Instance(i) => i.class.name.clone(),
        Value::Module(_) => crate::words::MODULE.to_owned(),
        Value::Super(_) => Builtin::Super.canonical().to_owned(),
        Value::File(_) => crate::words::FILE.to_owned(),
    }
}

/// `ਕਿਸਮ(v)`.
pub fn type_of(v: &Value) -> Value {
    match v {
        Value::None => Value::TypeTag(TypeTag::NoneType),
        Value::Bool(_) => Value::Type(BuiltinType::Bool),
        Value::Int(_) => Value::Type(BuiltinType::Int),
        Value::Float(_) => Value::Type(BuiltinType::Float),
        Value::Str(_) => Value::Type(BuiltinType::Str),
        Value::List(_) => Value::Type(BuiltinType::List),
        Value::Tuple(_) => Value::Type(BuiltinType::Tuple),
        Value::Dict(_) => Value::Type(BuiltinType::Dict),
        Value::Set(_) => Value::Type(BuiltinType::Set),
        Value::Range(_) => Value::Builtin(Builtin::Range),
        Value::Function(_) | Value::BoundMethod(_) => Value::TypeTag(TypeTag::Function),
        Value::Builtin(_) | Value::NativeMethod(_) | Value::Native(_) => {
            Value::TypeTag(TypeTag::BuiltinFunction)
        }
        Value::Type(_) | Value::TypeTag(_) | Value::Class(_) => Value::TypeTag(TypeTag::Class),
        Value::Instance(i) => Value::Class(i.class.clone()),
        Value::Module(_) => Value::TypeTag(TypeTag::Module),
        Value::Super(_) => Value::Builtin(Builtin::Super),
        Value::File(_) => Value::TypeTag(TypeTag::File),
    }
}

/// `ਕਿਸਮ_ਹੈ(v, t)` for one type `t` (not a tuple).
pub fn is_instance(v: &Value, t: &Value) -> Option<bool> {
    Some(match t {
        Value::Class(c) => match v {
            Value::Instance(i) => i.class.is_subclass(c),
            _ => false,
        },
        Value::Type(_) | Value::TypeTag(_) | Value::Builtin(Builtin::Range) => type_of(v).is(t),
        _ => return None,
    })
}

// ------------------------------------------------------------------ text conversion

/// `ਲਿਖਤ(v)`: what `ਲਿਖੋ` prints.
pub fn to_str(engine: &mut dyn Engine, v: &Value) -> RResult<String> {
    match v {
        Value::Str(s) => Ok(s.as_str().to_owned()),
        _ => repr(engine, v),
    }
}

/// Representation inside containers (text is quoted).
pub fn repr(engine: &mut dyn Engine, v: &Value) -> RResult<String> {
    let mut seen = Vec::new();
    repr_inner(engine, v, &mut seen)
}

fn repr_inner(engine: &mut dyn Engine, v: &Value, seen: &mut Vec<usize>) -> RResult<String> {
    let id = match v {
        Value::List(l) => Rc::as_ptr(l) as *const u8 as usize,
        Value::Dict(d) | Value::Set(d) => Rc::as_ptr(d) as *const u8 as usize,
        _ => 0,
    };
    if id != 0 {
        if seen.contains(&id) || seen.len() > 400 {
            return Ok(match v {
                Value::List(_) => "[...]".to_owned(),
                _ => "{...}".to_owned(),
            });
        }
        seen.push(id);
    }
    let r = repr_value(engine, v, seen);
    if id != 0 {
        seen.pop();
    }
    r
}

fn join(engine: &mut dyn Engine, items: &[Value], seen: &mut Vec<usize>) -> RResult<String> {
    let mut parts = Vec::with_capacity(items.len());
    for i in items {
        parts.push(repr_inner(engine, i, seen)?);
    }
    Ok(parts.join(", "))
}

fn repr_value(engine: &mut dyn Engine, v: &Value, seen: &mut Vec<usize>) -> RResult<String> {
    Ok(match v {
        Value::None => Keyword::None.canonical().to_owned(),
        Value::Bool(true) => Keyword::True.canonical().to_owned(),
        Value::Bool(false) => Keyword::False.canonical().to_owned(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => float_repr(*f),
        Value::Str(s) => quote(s.as_str()),
        Value::List(l) => {
            let items = l.borrow().clone();
            format!("[{}]", join(engine, &items, seen)?)
        }
        Value::Tuple(t) => {
            if t.len() == 1 {
                format!("({},)", join(engine, t, seen)?)
            } else {
                format!("({})", join(engine, t, seen)?)
            }
        }
        Value::Dict(d) => {
            let entries: Vec<(Value, Value)> = d
                .borrow()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let mut parts = Vec::with_capacity(entries.len());
            for (k, v) in entries {
                parts.push(format!(
                    "{}: {}",
                    repr_inner(engine, &k, seen)?,
                    repr_inner(engine, &v, seen)?
                ));
            }
            format!("{{{}}}", parts.join(", "))
        }
        Value::Set(d) => {
            let keys = d.borrow().keys();
            if keys.is_empty() {
                format!("{}()", BuiltinType::Set.canonical())
            } else {
                format!("{{{}}}", join(engine, &keys, seen)?)
            }
        }
        Value::Range(r) => {
            if r.step == 1 {
                format!("{}({}, {})", Builtin::Range.canonical(), r.start, r.stop)
            } else {
                format!(
                    "{}({}, {}, {})",
                    Builtin::Range.canonical(),
                    r.start,
                    r.stop,
                    r.step
                )
            }
        }
        Value::Function(f) => format!("<{} {}>", Keyword::Def.canonical(), f.name),
        Value::BoundMethod(b) => format!("<{} {}>", Keyword::Def.canonical(), b.1.name),
        Value::Builtin(Builtin::Range) => {
            format!(
                "<{} {}>",
                Keyword::Class.canonical(),
                Builtin::Range.canonical()
            )
        }
        Value::Builtin(b) => format!("<{} {}>", Keyword::Def.canonical(), b.canonical()),
        Value::NativeMethod(m) => format!("<{} {}>", Keyword::Def.canonical(), m.1.canonical()),
        Value::Native(n) => format!("<{} {}>", Keyword::Def.canonical(), n.canonical()),
        Value::Type(t) => format!("<{} {}>", Keyword::Class.canonical(), t.canonical()),
        Value::TypeTag(t) => {
            let name = match t {
                TypeTag::NoneType => Keyword::None.canonical(),
                TypeTag::Function | TypeTag::BuiltinFunction => Keyword::Def.canonical(),
                TypeTag::Class => Keyword::Class.canonical(),
                TypeTag::Module => crate::words::MODULE,
                TypeTag::File => crate::words::FILE,
            };
            format!("<{} {}>", Keyword::Class.canonical(), name)
        }
        Value::Class(c) => format!("<{} {}>", Keyword::Class.canonical(), c.name),
        Value::Instance(inst) => {
            if let Some(m) = find_special(&inst.class, SpecialMethod::Str) {
                let r = call_value(engine, &m, vec![v.clone()], Vec::new())?;
                return match r {
                    Value::Str(s) => Ok(s.as_str().to_owned()),
                    other => fail(
                        engine,
                        Code::R0233,
                        &[
                            ("f", SpecialMethod::Str.canonical().to_owned()),
                            ("expected", BuiltinType::Str.canonical().to_owned()),
                            ("type", type_name(&other)),
                        ],
                    ),
                };
            }
            if inst.class.is_exception() {
                let args = inst.exc_args.borrow().clone();
                return match args.as_slice() {
                    [] => Ok(String::new()),
                    [one] => to_str(engine, one),
                    many => repr(engine, &Value::tuple(many.to_vec())),
                };
            }
            format!("<{} {}>", inst.class.name, crate::words::OBJECT)
        }
        Value::Module(m) => format!("<{} {}>", crate::words::MODULE, m.name),
        Value::Super(_) => format!("<{}>", Builtin::Super.canonical()),
        Value::File(f) => format!("<{} {}>", crate::words::FILE, f.borrow().path),
    })
}

/// Python-style quoting: single quotes unless the text contains one.
pub fn quote(s: &str) -> String {
    let q = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::with_capacity(s.len() + 2);
    out.push(q);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c == q => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push(q);
    out
}

/// Shortest text that reads back as the same float, written like Python.
pub fn float_repr(f: f64) -> String {
    if f.is_nan() {
        return "nan".to_owned();
    }
    if f.is_infinite() {
        return if f > 0.0 { "inf" } else { "-inf" }.to_owned();
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0.0" } else { "0.0" }.to_owned();
    }
    // `{:e}` gives the shortest round-trip digits: "1.2345e3".
    let e = format!("{f:e}");
    let (mantissa, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(|c| c.is_ascii_digit()).collect();
    let sign = if negative { "-" } else { "" };
    if (-4..16).contains(&exp) {
        let point = exp + 1; // position of the decimal point within digits
        let s = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if point as usize >= digits.len() {
            format!("{}{}.0", digits, "0".repeat(point as usize - digits.len()))
        } else {
            let (a, b) = digits.split_at(point as usize);
            format!("{a}.{b}")
        };
        format!("{sign}{s}")
    } else {
        let (first, rest) = digits.split_at(1.min(digits.len()));
        let m = if rest.is_empty() {
            first.to_owned()
        } else {
            format!("{first}.{rest}")
        };
        format!(
            "{sign}{m}e{}{:02}",
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        )
    }
}

// ------------------------------------------------------------------ special methods

/// Finds a special method on a class (names are nukta-folded, D007).
pub fn find_special(class: &Rc<Class>, which: SpecialMethod) -> Option<Value> {
    let mut c = Some(class.clone());
    while let Some(cl) = c {
        let found = cl
            .attrs
            .borrow()
            .iter()
            .find(|(k, _)| SpecialMethod::from_name(k) == Some(which))
            .map(|(_, v)| v.clone());
        if found.is_some() {
            return found;
        }
        c = cl.base.clone();
    }
    None
}

// ------------------------------------------------------------------ operators

fn op_error(engine: &dyn Engine, op: &str, a: &Value, b: &Value) -> Box<Exception> {
    error(
        engine,
        Code::R0203,
        &[
            ("op", op.to_owned()),
            ("a", type_name(a)),
            ("b", type_name(b)),
        ],
    )
}

fn to_float(engine: &dyn Engine, i: &Int) -> RResult<f64> {
    i.to_f64().ok_or_else(|| error(engine, Code::R0226, &[]))
}

/// Repetition count for `seq * n`, limited to keep memory bounded.
fn repeat_count(engine: &dyn Engine, n: &Int, item_len: usize) -> RResult<usize> {
    let n = match n.as_i64() {
        Some(n) if n <= 0 => return Ok(0),
        Some(n) => n as u64,
        None if n.signum() < 0 => return Ok(0),
        None => return fail(engine, Code::R0226, &[]),
    };
    if n.saturating_mul(item_len.max(1) as u64) > 1 << 28 {
        return fail(engine, Code::R0226, &[]);
    }
    Ok(n as usize)
}

/// Binary arithmetic and bitwise operators.
pub fn binary(engine: &mut dyn Engine, op: BinOp, a: &Value, b: &Value) -> RResult<Value> {
    use Value::*;
    let e = &*engine;
    match (a, b) {
        (Int(x), Int(y)) => int_binary(e, op, x, y, a, b),
        (Float(_), Float(_)) | (Int(_), Float(_)) | (Float(_), Int(_)) => {
            let x = match a {
                Int(i) => to_float(e, i)?,
                Float(f) => *f,
                _ => 0.0,
            };
            let y = match b {
                Int(i) => to_float(e, i)?,
                Float(f) => *f,
                _ => 0.0,
            };
            float_binary(e, op, x, y, a, b)
        }
        (Str(x), Str(y)) if op == BinOp::Add => {
            Ok(Value::str(format!("{}{}", x.as_str(), y.as_str())))
        }
        (Str(s), Int(n)) | (Int(n), Str(s)) if op == BinOp::Mul => {
            let count = repeat_count(e, n, s.as_str().len())?;
            Ok(Value::str(s.as_str().repeat(count)))
        }
        (List(x), List(y)) if op == BinOp::Add => {
            let mut v = x.borrow().clone();
            v.extend(y.borrow().iter().cloned());
            Ok(Value::list(v))
        }
        (Tuple(x), Tuple(y)) if op == BinOp::Add => {
            let mut v = x.to_vec();
            v.extend(y.iter().cloned());
            Ok(Value::tuple(v))
        }
        (List(l), Int(n)) | (Int(n), List(l)) if op == BinOp::Mul => {
            let items = l.borrow().clone();
            let count = repeat_count(e, n, items.len())?;
            Ok(Value::list(repeat_items(&items, count)))
        }
        (Tuple(t), Int(n)) | (Int(n), Tuple(t)) if op == BinOp::Mul => {
            let count = repeat_count(e, n, t.len())?;
            Ok(Value::tuple(repeat_items(t, count)))
        }
        (Set(x), Set(y))
            if matches!(
                op,
                BinOp::BitOr | BinOp::BitAnd | BinOp::Sub | BinOp::BitXor
            ) =>
        {
            let (x, y) = (x.borrow(), y.borrow());
            let mut out = crate::value::Dict::new();
            let keep = |in_other: bool| match op {
                BinOp::BitAnd => in_other,
                BinOp::Sub | BinOp::BitXor => !in_other,
                _ => true,
            };
            for (k, _) in x.iter() {
                if keep(y.contains(k).unwrap_or(false)) {
                    let _ = out.insert(k.clone(), Value::None);
                }
            }
            if matches!(op, BinOp::BitOr | BinOp::BitXor) {
                for (k, _) in y.iter() {
                    if op == BinOp::BitOr || !x.contains(k).unwrap_or(false) {
                        let _ = out.insert(k.clone(), Value::None);
                    }
                }
            }
            Ok(Value::Set(crate::gc::dict(out)))
        }
        _ => Err(op_error(e, op.as_str(), a, b)),
    }
}

fn repeat_items(items: &[Value], count: usize) -> Vec<Value> {
    let mut v = Vec::with_capacity(items.len() * count);
    for _ in 0..count {
        v.extend(items.iter().cloned());
    }
    v
}

fn int_binary(e: &dyn Engine, op: BinOp, x: &Int, y: &Int, a: &Value, b: &Value) -> RResult<Value> {
    let r = match op {
        BinOp::Add => x.add(y),
        BinOp::Sub => x.sub(y),
        BinOp::Mul => x.mul(y),
        BinOp::Div => {
            if y.is_zero() {
                return fail(e, Code::R0202, &[]);
            }
            return Ok(Value::Float(to_float(e, x)? / to_float(e, y)?));
        }
        BinOp::FloorDiv => x.divmod(y).map(|(q, _)| q),
        BinOp::Mod => x.divmod(y).map(|(_, r)| r),
        BinOp::Pow => {
            if y.signum() < 0 {
                let (fx, fy) = (to_float(e, x)?, to_float(e, y)?);
                if fx == 0.0 {
                    return fail(e, Code::R0202, &[]);
                }
                return Ok(Value::Float(fx.powf(fy)));
            }
            match y.as_i64() {
                Some(n) => x.pow(n as u64),
                None => match x.as_i64() {
                    Some(0 | 1) => Ok(x.clone()),
                    Some(-1) => Ok(if y.bitop(&Int::Small(1), '&').is_zero() {
                        Int::Small(1)
                    } else {
                        Int::Small(-1)
                    }),
                    _ => Err(IntError::TooLarge),
                },
            }
        }
        BinOp::BitAnd => Ok(x.bitop(y, '&')),
        BinOp::BitOr => Ok(x.bitop(y, '|')),
        BinOp::BitXor => Ok(x.bitop(y, '^')),
        BinOp::Shl => x.shl(y),
        BinOp::Shr => x.shr(y),
    };
    let _ = (a, b);
    r.map(Value::Int).map_err(|err| int_error(e, err))
}

fn float_binary(e: &dyn Engine, op: BinOp, x: f64, y: f64, a: &Value, b: &Value) -> RResult<Value> {
    let r = match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        BinOp::Div => {
            if y == 0.0 {
                return fail(e, Code::R0202, &[]);
            }
            x / y
        }
        BinOp::FloorDiv => {
            if y == 0.0 {
                return fail(e, Code::R0202, &[]);
            }
            (x / y).floor()
        }
        BinOp::Mod => {
            if y == 0.0 {
                return fail(e, Code::R0202, &[]);
            }
            let r = x % y;
            if r != 0.0 && ((r < 0.0) != (y < 0.0)) {
                r + y
            } else {
                r
            }
        }
        BinOp::Pow => {
            if x == 0.0 && y < 0.0 {
                return fail(e, Code::R0202, &[]);
            }
            let r = x.powf(y);
            if r.is_nan() && !x.is_nan() && !y.is_nan() {
                return fail(e, Code::R0232, &[("f", "**".to_owned())]);
            }
            r
        }
        _ => return Err(op_error(e, op.as_str(), a, b)),
    };
    Ok(Value::Float(r))
}

/// `-x`, `+x`, `~x`.
pub fn unary(engine: &mut dyn Engine, op: sapp_syntax::ast::UnaryOp, v: &Value) -> RResult<Value> {
    use sapp_syntax::ast::UnaryOp;
    let e = &*engine;
    match (op, v) {
        (UnaryOp::Not, _) => Ok(Value::Bool(!v.truthy())),
        (UnaryOp::Neg, Value::Int(i)) => i.neg().map(Value::Int).map_err(|x| int_error(e, x)),
        (UnaryOp::Neg, Value::Float(f)) => Ok(Value::Float(-f)),
        (UnaryOp::Pos, Value::Int(_) | Value::Float(_)) => Ok(v.clone()),
        (UnaryOp::Invert, Value::Int(i)) => Ok(Value::Int(i.invert())),
        _ => {
            let sym = match op {
                UnaryOp::Neg => "-",
                UnaryOp::Pos => "+",
                _ => "~",
            };
            fail(
                e,
                Code::R0213,
                &[("op", sym.to_owned()), ("a", type_name(v))],
            )
        }
    }
}

/// Ordering of two values for `<` and friends; `None` if not comparable.
pub fn compare_order(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    order_at_depth(a, b, 0).ok().flatten()
}

fn order_at_depth(a: &Value, b: &Value, depth: usize) -> Result<Option<std::cmp::Ordering>, Code> {
    use std::cmp::Ordering;
    // Two distinct cyclic lists can keep yielding another unequal pair.
    if depth > EQ_DEPTH {
        return Err(Code::R0208);
    }
    Ok(match (a, b) {
        (Value::Int(x), Value::Int(y)) => Some(x.cmp(y)),
        (Value::Float(x), Value::Float(y)) => x.partial_cmp(y),
        (Value::Int(x), Value::Float(y)) => x
            .to_f64()
            .unwrap_or(if x.signum() < 0 {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            })
            .partial_cmp(y),
        (Value::Float(x), Value::Int(y)) => {
            x.partial_cmp(&y.to_f64().unwrap_or(if y.signum() < 0 {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            }))
        }
        (Value::Str(x), Value::Str(y)) => Some(x.as_str().cmp(y.as_str())),
        (Value::Bool(x), Value::Bool(y)) => Some(x.cmp(y)),
        (Value::List(x), Value::List(y)) => seq_order(&x.borrow(), &y.borrow(), depth)?,
        (Value::Tuple(x), Value::Tuple(y)) => seq_order(x, y, depth)?,
        (Value::Set(x), Value::Set(y)) => {
            let (x, y) = (x.borrow(), y.borrow());
            let sub = x.iter().all(|(k, _)| y.contains(k).unwrap_or(false));
            let sup = y.iter().all(|(k, _)| x.contains(k).unwrap_or(false));
            match (sub, sup) {
                (true, true) => Some(Ordering::Equal),
                (true, false) => Some(Ordering::Less),
                (false, true) => Some(Ordering::Greater),
                _ => None,
            }
        }
        _ => None,
    })
}

fn seq_order(x: &[Value], y: &[Value], depth: usize) -> Result<Option<std::cmp::Ordering>, Code> {
    for (p, q) in x.iter().zip(y) {
        if !equal(p, q) {
            return order_at_depth(p, q, depth + 1);
        }
    }
    Ok(Some(x.len().cmp(&y.len())))
}

/// One comparison `a op b`.
pub fn compare(engine: &mut dyn Engine, op: CmpOp, a: &Value, b: &Value) -> RResult<bool> {
    use std::cmp::Ordering::*;
    Ok(match op {
        CmpOp::Eq => equal(a, b),
        CmpOp::NotEq => !equal(a, b),
        CmpOp::Is => a.is(b),
        CmpOp::IsNot => !a.is(b),
        CmpOp::In => contains(engine, b, a)?,
        CmpOp::NotIn => !contains(engine, b, a)?,
        CmpOp::Lt | CmpOp::Gt | CmpOp::LtEq | CmpOp::GtEq => {
            let sym = match op {
                CmpOp::Lt => "<",
                CmpOp::Gt => ">",
                CmpOp::LtEq => "<=",
                _ => ">=",
            };
            let is_set = matches!((a, b), (Value::Set(_), Value::Set(_)));
            let ord = order_at_depth(a, b, 0).map_err(|code| error(engine, code, &[]))?;
            if ord.is_none() && !is_set {
                if let (Value::Float(_) | Value::Int(_), Value::Float(_) | Value::Int(_)) = (a, b) {
                    return Ok(false); // NaN
                }
                return Err(op_error(engine, sym, a, b));
            }
            match (op, ord) {
                (_, None) => false,
                (CmpOp::Lt, Some(o)) => o == Less,
                (CmpOp::Gt, Some(o)) => o == Greater,
                (CmpOp::LtEq, Some(o)) => o != Greater,
                (_, Some(o)) => o != Less,
            }
        }
    })
}

/// `item ਵਿੱਚ container`.
pub fn contains(engine: &mut dyn Engine, container: &Value, item: &Value) -> RResult<bool> {
    match container {
        Value::List(l) => Ok(l.borrow().iter().any(|x| equal(x, item))),
        Value::Tuple(t) => Ok(t.iter().any(|x| equal(x, item))),
        Value::Str(s) => match item {
            Value::Str(n) => Ok(s.contains(n)),
            other => fail(
                engine,
                Code::R0233,
                &[
                    ("f", Keyword::In.canonical().to_owned()),
                    ("expected", BuiltinType::Str.canonical().to_owned()),
                    ("type", type_name(other)),
                ],
            ),
        },
        Value::Dict(d) | Value::Set(d) => match d.borrow().contains(item) {
            Ok(b) => Ok(b),
            Err(Unhashable) => fail(engine, Code::R0211, &[("type", type_name(item))]),
        },
        Value::Range(r) => Ok(match item {
            Value::Int(Int::Small(i)) => {
                let (i, start, step) = (*i as i128, r.start as i128, r.step as i128);
                let inside = if step > 0 {
                    i >= start && i < r.stop as i128
                } else {
                    i <= start && i > r.stop as i128
                };
                inside && (i - start) % step == 0
            }
            Value::Float(f) if f.fract() == 0.0 => {
                let i = Value::Int(Int::from_f64(*f).unwrap_or(Int::Small(0)));
                return contains(engine, container, &i);
            }
            _ => false,
        }),
        other => fail(engine, Code::R0209, &[("type", type_name(other))]),
    }
}

// ------------------------------------------------------------------ iteration

/// A position in an iterable value.
pub enum Iter {
    /// Over a list (sees later changes, like Python).
    List(Rc<RefCell<Vec<Value>>>, usize),
    /// Over a tuple.
    Tuple(Rc<[Value]>, usize),
    /// Over a fixed sequence of values.
    Values(std::vec::IntoIter<Value>),
    /// Over a range.
    Range(Rc<Range>, u64),
}

impl Iter {
    /// The next value.
    pub fn next_value(&mut self) -> Option<Value> {
        match self {
            Iter::List(l, i) => {
                let v = l.borrow().get(*i).cloned();
                *i += 1;
                v
            }
            Iter::Tuple(t, i) => {
                let v = t.get(*i).cloned();
                *i += 1;
                v
            }
            Iter::Values(it) => it.next(),
            Iter::Range(r, i) => {
                let v = r.get(*i).map(Value::int);
                *i += 1;
                v
            }
        }
    }
}

/// Starts iterating `v` (SPEC §5.10).
pub fn iterate(engine: &mut dyn Engine, v: &Value) -> RResult<Iter> {
    Ok(match v {
        Value::List(l) => Iter::List(l.clone(), 0),
        Value::Tuple(t) => Iter::Tuple(t.clone(), 0),
        Value::Str(s) => Iter::Values(
            s.graphemes()
                .map(Value::str)
                .collect::<Vec<_>>()
                .into_iter(),
        ),
        Value::Dict(d) | Value::Set(d) => Iter::Values(d.borrow().keys().into_iter()),
        Value::Range(r) => Iter::Range(r.clone(), 0),
        other => return fail(engine, Code::R0209, &[("type", type_name(other))]),
    })
}

/// Collects every value of an iterable.
pub fn collect(engine: &mut dyn Engine, v: &Value) -> RResult<Vec<Value>> {
    if let Value::Range(r) = v {
        if r.len() > 1 << 26 {
            return fail(engine, Code::R0226, &[]);
        }
    }
    let mut it = iterate(engine, v)?;
    let mut out = Vec::new();
    while let Some(x) = it.next_value() {
        out.push(x);
    }
    Ok(out)
}

// ------------------------------------------------------------------ indexing

/// Resolves a possibly negative index into `0..len`.
pub fn norm_index(
    engine: &dyn Engine,
    idx: &Value,
    len: usize,
    container: &Value,
) -> RResult<usize> {
    // The result is smaller than the original usize length.
    Ok(sequence_index(engine, idx, len as u64, container)? as usize)
}

// Lazy ranges can have up to u64::MAX elements, even on wasm32.
fn sequence_index(engine: &dyn Engine, idx: &Value, len: u64, container: &Value) -> RResult<u64> {
    let i = match idx {
        Value::Int(Int::Small(i)) => Some(i128::from(*i)),
        Value::Int(Int::Big(i)) => i128::try_from(i.as_ref()).ok(),
        other => {
            return fail(
                engine,
                Code::R0214,
                &[("type", type_name(container)), ("i", type_name(other))],
            )
        }
    };
    let out = || error(engine, Code::R0204, &[("i", index_text(idx))]);
    let i = i.ok_or_else(out)?;
    let len = i128::from(len);
    let real = if i < 0 { i + len } else { i };
    if real < 0 || real >= len {
        return Err(out());
    }
    Ok(real as u64)
}

fn index_text(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        _ => String::new(),
    }
}

/// Python slice indices for a sequence of length `len`.
pub fn slice_indices(
    engine: &dyn Engine,
    lower: &Value,
    upper: &Value,
    step: &Value,
    len: usize,
) -> RResult<Vec<usize>> {
    let as_int = |v: &Value| -> RResult<Option<i64>> {
        match v {
            Value::None => Ok(None),
            Value::Int(i) => Ok(Some(i.as_i64().unwrap_or(if i.signum() < 0 {
                i64::MIN / 2
            } else {
                i64::MAX / 2
            }))),
            other => fail(
                engine,
                Code::R0214,
                &[
                    ("type", Builtin::Range.canonical().to_owned()),
                    ("i", type_name(other)),
                ],
            ),
        }
    };
    let step = as_int(step)?.unwrap_or(1);
    if step == 0 {
        return fail(engine, Code::R0221, &[]);
    }
    let len = len as i64;
    let clamp = |v: Option<i64>, default: i64, lo: i64, hi: i64| match v {
        None => default,
        Some(x) => {
            let x = if x < 0 { x + len } else { x };
            x.clamp(lo, hi)
        }
    };
    let (start, stop) = if step > 0 {
        (
            clamp(as_int(lower)?, 0, 0, len),
            clamp(as_int(upper)?, len, 0, len),
        )
    } else {
        (
            clamp(as_int(lower)?, len - 1, -1, len - 1),
            clamp(as_int(upper)?, -1, -1, len - 1),
        )
    };
    let mut out = Vec::new();
    let mut i = start;
    while (step > 0 && i < stop) || (step < 0 && i > stop) {
        out.push(i as usize);
        // An overflowing step has already passed the end of the sequence.
        i = i.saturating_add(step);
    }
    Ok(out)
}

/// `container[index]`.
pub fn get_item(engine: &mut dyn Engine, container: &Value, index: &Value) -> RResult<Value> {
    match container {
        Value::List(l) => {
            let len = l.borrow().len();
            let i = norm_index(engine, index, len, container)?;
            Ok(l.borrow().get(i).cloned().unwrap_or(Value::None))
        }
        Value::Tuple(t) => {
            let i = norm_index(engine, index, t.len(), container)?;
            Ok(t.get(i).cloned().unwrap_or(Value::None))
        }
        Value::Str(s) => {
            let i = norm_index(engine, index, s.len(), container)?;
            Ok(Value::str(s.grapheme(i).unwrap_or_default()))
        }
        Value::Range(r) => {
            let i = sequence_index(engine, index, r.len(), container)?;
            Ok(r.get(i).map(Value::int).unwrap_or(Value::None))
        }
        Value::Dict(d) => {
            if hash(index).is_err() {
                return fail(engine, Code::R0211, &[("type", type_name(index))]);
            }
            let found = d.borrow().get(index);
            match found {
                Some(v) => Ok(v),
                None => {
                    let k = repr(engine, index)?;
                    fail(engine, Code::R0205, &[("k", k)])
                }
            }
        }
        other => fail(
            engine,
            Code::R0214,
            &[("type", type_name(other)), ("i", type_name(index))],
        ),
    }
}

/// `container[lower:upper:step]`.
pub fn get_slice(
    engine: &mut dyn Engine,
    container: &Value,
    lower: &Value,
    upper: &Value,
    step: &Value,
) -> RResult<Value> {
    match container {
        Value::List(l) => {
            let items = l.borrow();
            let idx = slice_indices(engine, lower, upper, step, items.len())?;
            Ok(Value::list(
                idx.iter().filter_map(|&i| items.get(i).cloned()).collect(),
            ))
        }
        Value::Tuple(t) => {
            let idx = slice_indices(engine, lower, upper, step, t.len())?;
            Ok(Value::tuple(
                idx.iter().filter_map(|&i| t.get(i).cloned()).collect(),
            ))
        }
        Value::Str(s) => {
            let idx = slice_indices(engine, lower, upper, step, s.len())?;
            let out: String = idx.iter().filter_map(|&i| s.grapheme(i)).collect();
            Ok(Value::str(out))
        }
        other => fail(
            engine,
            Code::R0214,
            &[
                ("type", type_name(other)),
                ("i", Builtin::Range.canonical().to_owned()),
            ],
        ),
    }
}

/// `container[index] = value`.
pub fn set_item(
    engine: &mut dyn Engine,
    container: &Value,
    index: &Value,
    value: Value,
) -> RResult<()> {
    match container {
        Value::List(l) => {
            let len = l.borrow().len();
            let i = norm_index(engine, index, len, container)?;
            if let Some(slot) = l.borrow_mut().get_mut(i) {
                *slot = value;
            }
            Ok(())
        }
        Value::Dict(d) => {
            let r = d.borrow_mut().insert(index.clone(), value);
            r.or_else(|Unhashable| fail(engine, Code::R0211, &[("type", type_name(index))]))
        }
        other => fail(engine, Code::R0228, &[("type", type_name(other))]),
    }
}

/// `container[lower:upper] = value` (lists only, step 1).
pub fn set_slice(
    engine: &mut dyn Engine,
    container: &Value,
    lower: &Value,
    upper: &Value,
    step: &Value,
    value: &Value,
) -> RResult<()> {
    let Value::List(l) = container else {
        return fail(engine, Code::R0228, &[("type", type_name(container))]);
    };
    let new_items = collect(engine, value)?;
    let len = l.borrow().len();
    let idx = slice_indices(engine, lower, upper, step, len)?;
    let step_is_one = matches!(step, Value::None) || matches!(step, Value::Int(Int::Small(1)));
    if step_is_one {
        let start = match lower {
            Value::None => 0,
            _ => idx.first().copied().unwrap_or_else(|| {
                slice_indices(engine, lower, &Value::None, step, len)
                    .ok()
                    .and_then(|v| v.first().copied())
                    .unwrap_or(len)
            }),
        };
        let end = start + idx.len();
        let mut items = l.borrow_mut();
        let end = end.min(items.len());
        let start = start.min(end);
        items.splice(start..end, new_items);
        return Ok(());
    }
    if idx.len() != new_items.len() {
        return fail(
            engine,
            Code::R0215,
            &[
                ("n", idx.len().to_string()),
                ("m", new_items.len().to_string()),
            ],
        );
    }
    let mut items = l.borrow_mut();
    for (i, v) in idx.into_iter().zip(new_items) {
        if let Some(slot) = items.get_mut(i) {
            *slot = v;
        }
    }
    Ok(())
}

/// `ਮਿਟਾਓ container[index]`.
pub fn del_item(engine: &mut dyn Engine, container: &Value, index: &Value) -> RResult<()> {
    match container {
        Value::List(l) => {
            let len = l.borrow().len();
            let i = norm_index(engine, index, len, container)?;
            l.borrow_mut().remove(i);
            Ok(())
        }
        Value::Dict(d) => {
            let r = d.borrow_mut().remove(index);
            match r {
                Ok(Some(_)) => Ok(()),
                Ok(None) => {
                    let k = repr(engine, index)?;
                    fail(engine, Code::R0205, &[("k", k)])
                }
                Err(Unhashable) => fail(engine, Code::R0211, &[("type", type_name(index))]),
            }
        }
        other => fail(engine, Code::R0228, &[("type", type_name(other))]),
    }
}

/// `ਮਿਟਾਓ container[a:b:c]` (lists only).
pub fn del_slice(
    engine: &mut dyn Engine,
    container: &Value,
    lower: &Value,
    upper: &Value,
    step: &Value,
) -> RResult<()> {
    let Value::List(l) = container else {
        return fail(engine, Code::R0228, &[("type", type_name(container))]);
    };
    let len = l.borrow().len();
    let mut idx = slice_indices(engine, lower, upper, step, len)?;
    idx.sort_unstable();
    let mut items = l.borrow_mut();
    for i in idx.into_iter().rev() {
        if i < items.len() {
            items.remove(i);
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ attributes

/// `obj.name`.
pub fn get_attr(engine: &mut dyn Engine, obj: &Value, name: &str) -> RResult<Value> {
    let missing = |engine: &dyn Engine| {
        fail(
            engine,
            Code::R0206,
            &[("type", type_name(obj)), ("attr", name.to_owned())],
        )
    };
    match obj {
        Value::Instance(inst) => {
            if let Some(v) = inst.attrs.borrow().get(name) {
                return Ok(v.clone());
            }
            match inst.class.lookup(name) {
                Some(Value::Function(f)) => {
                    Ok(Value::BoundMethod(crate::gc::bound(obj.clone(), f)))
                }
                Some(v) => Ok(v),
                None => missing(engine),
            }
        }
        Value::Class(c) => match c.lookup(name) {
            Some(v) => Ok(v),
            None => missing(engine),
        },
        Value::Super(s) => {
            let (class, this) = (&s.0, &s.1);
            let found = class.base.as_ref().and_then(|b| b.lookup(name));
            match found {
                Some(Value::Function(f)) => {
                    Ok(Value::BoundMethod(crate::gc::bound(this.clone(), f)))
                }
                Some(v) => Ok(v),
                None => missing(engine),
            }
        }
        Value::Module(m) => {
            let found = m.globals.borrow().get(name).cloned();
            match found {
                Some(v) => Ok(v),
                None => missing(engine),
            }
        }
        _ => {
            let owner = match obj {
                Value::List(_) => MethodOwner::Type(BuiltinType::List),
                Value::Tuple(_) => MethodOwner::Type(BuiltinType::Tuple),
                Value::Dict(_) => MethodOwner::Type(BuiltinType::Dict),
                Value::Set(_) => MethodOwner::Type(BuiltinType::Set),
                Value::Str(_) => MethodOwner::Type(BuiltinType::Str),
                Value::File(_) => MethodOwner::File,
                _ => return missing(engine),
            };
            match Method::lookup(owner, name) {
                Some(m) => Ok(Value::NativeMethod(Rc::new((obj.clone(), m)))),
                None => missing(engine),
            }
        }
    }
}

/// `obj.name = value`.
pub fn set_attr(engine: &mut dyn Engine, obj: &Value, name: &str, value: Value) -> RResult<()> {
    match obj {
        Value::Instance(inst) => {
            inst.attrs.borrow_mut().insert(name.to_owned(), value);
            Ok(())
        }
        Value::Class(c) if c.builtin.is_none() => {
            c.attrs.borrow_mut().insert(name.to_owned(), value);
            Ok(())
        }
        Value::Module(m) => {
            m.globals.borrow_mut().insert(name.to_owned(), value);
            Ok(())
        }
        other => fail(engine, Code::R0227, &[("type", type_name(other))]),
    }
}

/// `ਮਿਟਾਓ obj.name`.
pub fn del_attr(engine: &mut dyn Engine, obj: &Value, name: &str) -> RResult<()> {
    let removed = match obj {
        Value::Instance(inst) => inst.attrs.borrow_mut().remove(name).is_some(),
        Value::Class(c) if c.builtin.is_none() => c.attrs.borrow_mut().remove(name).is_some(),
        Value::Module(m) => m.globals.borrow_mut().remove(name).is_some(),
        other => return fail(engine, Code::R0227, &[("type", type_name(other))]),
    };
    if removed {
        Ok(())
    } else {
        fail(
            engine,
            Code::R0206,
            &[("type", type_name(obj)), ("attr", name.to_owned())],
        )
    }
}

// ------------------------------------------------------------------ calls

/// The name of a callable for messages.
pub fn callable_name(v: &Value) -> String {
    match v {
        Value::Function(f) => f.name.clone(),
        Value::BoundMethod(b) => b.1.name.clone(),
        Value::Builtin(b) => b.canonical().to_owned(),
        Value::Type(t) => t.canonical().to_owned(),
        Value::NativeMethod(m) => m.1.canonical().to_owned(),
        Value::Native(n) => n.canonical().to_owned(),
        Value::Class(c) => c.name.clone(),
        other => type_name(other),
    }
}

/// Calls any callable value.
pub fn call_value(
    engine: &mut dyn Engine,
    callee: &Value,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> RResult<Value> {
    match callee {
        Value::Function(f) => engine.call_function(f, args, kwargs),
        Value::BoundMethod(b) => {
            let mut all = Vec::with_capacity(args.len() + 1);
            all.push(b.0.clone());
            all.extend(args);
            engine.call_function(&b.1, all, kwargs)
        }
        Value::Builtin(b) => crate::builtins::call_builtin(engine, *b, args, kwargs),
        Value::Type(t) => crate::builtins::call_type(engine, *t, args, kwargs),
        Value::NativeMethod(m) => {
            no_kwargs(engine, callee, &kwargs)?;
            crate::methods::call_method(engine, &m.0, m.1, args)
        }
        Value::Native(n) => {
            no_kwargs(engine, callee, &kwargs)?;
            crate::stdlib::call_member(engine, *n, args)
        }
        Value::Class(c) => instantiate(engine, c, args, kwargs),
        other => fail(engine, Code::R0212, &[("type", type_name(other))]),
    }
}

/// Raises R0217 if any keyword arguments were given.
pub fn no_kwargs(engine: &dyn Engine, callee: &Value, kwargs: &[(String, Value)]) -> RResult<()> {
    match kwargs.first() {
        None => Ok(()),
        Some((name, _)) => fail(
            engine,
            Code::R0217,
            &[("f", callable_name(callee)), ("name", name.clone())],
        ),
    }
}

/// Creates an instance and runs `__ਸ਼ੁਰੂ__`.
pub fn instantiate(
    engine: &mut dyn Engine,
    class: &Rc<Class>,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> RResult<Value> {
    let is_exc = class.is_exception();
    let inst = crate::gc::instance(Instance {
        class: class.clone(),
        attrs: RefCell::new(HashMap::new()),
        exc_args: RefCell::new(if is_exc { args.clone() } else { Vec::new() }),
    });
    let value = Value::Instance(inst);
    match find_special(class, SpecialMethod::Init) {
        Some(init) => {
            let mut all = Vec::with_capacity(args.len() + 1);
            all.push(value.clone());
            all.extend(args);
            call_value(engine, &init, all, kwargs)?;
        }
        None => {
            if !is_exc && (!args.is_empty() || !kwargs.is_empty()) {
                return fail(
                    engine,
                    Code::R0207,
                    &[
                        ("f", class.name.clone()),
                        ("n", "0".to_owned()),
                        ("m", (args.len() + kwargs.len()).to_string()),
                    ],
                );
            }
            no_kwargs(engine, &Value::Class(class.clone()), &kwargs)?;
        }
    }
    Ok(value)
}

/// Binds call arguments to a user function's parameters. Returns one slot
/// per parameter; `None` means "use the default" (evaluated by the engine at
/// call time, SPEC §5.7).
pub fn bind_args(
    engine: &dyn Engine,
    f: &Function,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> RResult<Vec<Option<Value>>> {
    let n = f.params.len();
    let wrong_count = |given: usize| {
        let required = f.has_default.iter().filter(|d| !**d).count();
        let expected = if required == n {
            n.to_string()
        } else {
            format!("{required}-{n}")
        };
        error(
            engine,
            Code::R0207,
            &[
                ("f", f.name.clone()),
                ("n", expected),
                ("m", given.to_string()),
            ],
        )
    };
    let given = args.len() + kwargs.len();
    if args.len() > n {
        return Err(wrong_count(given));
    }
    let mut slots: Vec<Option<Value>> = vec![None; n];
    for (slot, a) in slots.iter_mut().zip(args) {
        *slot = Some(a);
    }
    for (name, v) in kwargs {
        let Some(i) = f.params.iter().position(|p| *p == name) else {
            return fail(
                engine,
                Code::R0217,
                &[("f", f.name.clone()), ("name", name)],
            );
        };
        match slots.get_mut(i) {
            Some(slot @ None) => *slot = Some(v),
            _ => {
                return fail(
                    engine,
                    Code::R0218,
                    &[("f", f.name.clone()), ("name", name)],
                )
            }
        }
    }
    for (slot, has_default) in slots.iter().zip(&f.has_default) {
        if slot.is_none() && !has_default {
            return Err(wrong_count(given));
        }
    }
    Ok(slots)
}

/// Turns the operand of `ਸੁੱਟੋ` into an exception instance.
pub fn make_exception(engine: &mut dyn Engine, v: Value) -> RResult<Value> {
    match &v {
        Value::Class(c) if c.is_exception() => instantiate(engine, c, Vec::new(), Vec::new()),
        Value::Instance(i) if i.class.is_exception() => Ok(v),
        other => fail(engine, Code::R0219, &[("type", type_name(other))]),
    }
}

/// Whether exception `exc` matches the `ਫੜੋ` operand `pattern`
/// (a class or a tuple of classes).
pub fn exception_matches(engine: &mut dyn Engine, exc: &Value, pattern: &Value) -> RResult<bool> {
    match pattern {
        Value::Class(c) if c.is_exception() => Ok(match exc {
            Value::Instance(i) => i.class.is_subclass(c),
            _ => false,
        }),
        Value::Tuple(items) => {
            for p in items.iter() {
                if exception_matches(engine, exc, p)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        other => fail(engine, Code::R0219, &[("type", type_name(other))]),
    }
}

/// Unpacks `value` into exactly `n` values.
pub fn unpack(engine: &mut dyn Engine, value: &Value, n: usize) -> RResult<Vec<Value>> {
    let items = collect(engine, value)?;
    if items.len() != n {
        return fail(
            engine,
            Code::R0215,
            &[("n", n.to_string()), ("m", items.len().to_string())],
        );
    }
    Ok(items)
}

/// The value of a built-in name (nukta-folded, D007), if any.
pub fn builtin_value(engine: &dyn Engine, name: &str) -> Option<Value> {
    if let Some(b) = Builtin::from_name(name) {
        return Some(Value::Builtin(b));
    }
    if let Some(t) = BuiltinType::from_name(name) {
        return Some(Value::Type(t));
    }
    if let Some(e) = BuiltinException::from_name(name) {
        return engine.rt().exception_class(e).map(Value::Class);
    }
    None
}

/// Value of a constant module member (`ਪਾਈ`), or the callable itself.
pub fn member_value(m: ModuleMember) -> Value {
    crate::stdlib::constant(m).unwrap_or(Value::Native(m))
}

/// Writes text to standard output.
pub fn write_out(engine: &dyn Engine, text: &str) {
    let mut out = engine.rt().out.borrow_mut();
    let _ = out.write_all(text.as_bytes());
}

/// Makes a [`Text`] value.
pub fn text_value(s: &str) -> Value {
    Value::Str(Text::new(s))
}

// ------------------------------------------------------------------ ਨਾਲ (with)

fn missing_special(engine: &dyn Engine, v: &Value, m: SpecialMethod) -> Box<Exception> {
    error(
        engine,
        Code::R0206,
        &[("type", type_name(v)), ("attr", m.canonical().to_owned())],
    )
}

/// Enters a `ਨਾਲ` block: files return themselves; instances call `__ਦਾਖਲ__`.
pub fn with_enter(engine: &mut dyn Engine, mgr: &Value) -> RResult<Value> {
    match mgr {
        Value::File(_) => Ok(mgr.clone()),
        Value::Instance(i) => match find_special(&i.class, SpecialMethod::Enter) {
            Some(m) => call_value(engine, &m, vec![mgr.clone()], Vec::new()),
            None => Err(missing_special(engine, mgr, SpecialMethod::Enter)),
        },
        other => Err(missing_special(engine, other, SpecialMethod::Enter)),
    }
}

/// Leaves a `ਨਾਲ` block. `exc` is the exception that ended it, if any.
/// Returns whether the exception is suppressed (`__ਨਿਕਾਸ__` returned true).
pub fn with_exit(engine: &mut dyn Engine, mgr: &Value, exc: Option<&Value>) -> RResult<bool> {
    match mgr {
        Value::File(f) => {
            f.borrow_mut().handle = None;
            Ok(false)
        }
        Value::Instance(i) => match find_special(&i.class, SpecialMethod::Exit) {
            Some(m) => {
                let arg = exc.cloned().unwrap_or(Value::None);
                let r = call_value(engine, &m, vec![mgr.clone(), arg], Vec::new())?;
                Ok(r.truthy())
            }
            None => Err(missing_special(engine, mgr, SpecialMethod::Exit)),
        },
        other => Err(missing_special(engine, other, SpecialMethod::Exit)),
    }
}
