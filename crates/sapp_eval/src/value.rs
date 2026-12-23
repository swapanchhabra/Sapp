//! Run-time values and objects shared by both engines.

use crate::int::Int;
use crate::text::Text;
use sapp_syntax::keywords::{Builtin, BuiltinException, BuiltinType, Method, ModuleMember};
use sapp_syntax::SourceFile;
use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::{Rc, Weak};

/// A shared, mutable variable table.
pub type Vars = Rc<RefCell<HashMap<String, Value>>>;

/// A Sapp value.
#[derive(Clone)]
pub enum Value {
    /// ਖਾਲੀ
    None,
    /// ਤਰਕ
    Bool(bool),
    /// ਪੂਰਨ
    Int(Int),
    /// ਦਸ਼ਮਲਵ
    Float(f64),
    /// ਲਿਖਤ
    Str(Text),
    /// ਸੂਚੀ
    List(Rc<RefCell<Vec<Value>>>),
    /// ਜੁੱਟ
    Tuple(Rc<[Value]>),
    /// ਕੋਸ਼
    Dict(Rc<RefCell<Dict>>),
    /// ਸਮੂਹ (a dict whose values are unused)
    Set(Rc<RefCell<Dict>>),
    /// `ਲੜੀ(…)`
    Range(Rc<Range>),
    /// A user function.
    Function(Rc<Function>),
    /// A user function bound to an instance.
    BoundMethod(Rc<(Value, Rc<Function>)>),
    /// A built-in function.
    Builtin(Builtin),
    /// A built-in type (callable as conversion).
    Type(BuiltinType),
    /// The type of values that have no constructor.
    TypeTag(TypeTag),
    /// A method of a built-in value, bound to it.
    NativeMethod(Rc<(Value, Method)>),
    /// A function or constant of a standard-library module.
    Native(ModuleMember),
    /// A class (user-defined or built-in exception).
    Class(Rc<Class>),
    /// An instance of a class.
    Instance(Rc<Instance>),
    /// A module.
    Module(Rc<ModuleObj>),
    /// `ਮੂਲ()` proxy: (class whose parent to search, instance).
    Super(Rc<(Rc<Class>, Value)>),
    /// A file opened by `ਖੋਲ੍ਹੋ`.
    File(Rc<RefCell<FileObj>>),
}

/// Types reported by `ਕਿਸਮ` for values without a constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeTag {
    /// Type of ਖਾਲੀ.
    NoneType,
    /// User functions and bound methods.
    Function,
    /// Built-in functions and methods.
    BuiltinFunction,
    /// The type of classes.
    Class,
    /// Modules.
    Module,
    /// Files.
    File,
}

/// `ਲੜੀ(start, stop, step)`.
#[derive(Debug, Clone)]
pub struct Range {
    /// First value.
    pub start: i64,
    /// End (exclusive).
    pub stop: i64,
    /// Step (never zero).
    pub step: i64,
}

impl Range {
    // Equal sequences must also hash alike. Empty ranges have no first
    // element, and a single element does not determine a step.
    fn sequence_key(&self) -> (u64, i64, i64) {
        match self.len() {
            0 => (0, 0, 0),
            1 => (1, self.start, 0),
            n => (n, self.start, self.step),
        }
    }

    /// Number of values.
    pub fn len(&self) -> u64 {
        let (start, stop, step) = (self.start as i128, self.stop as i128, self.step as i128);
        let n = if step > 0 {
            (stop - start + step - 1) / step
        } else {
            (start - stop - step - 1) / (-step)
        };
        n.max(0) as u64
    }

    /// Whether empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The `i`-th value.
    pub fn get(&self, i: u64) -> Option<i64> {
        if i >= self.len() {
            return None;
        }
        Some((self.start as i128 + i as i128 * self.step as i128) as i64)
    }
}

/// Engine-specific data kept alive by a function (its closure scope).
pub trait Scope: Any {
    /// For the cycle collector: calls `values` on every value the scope holds
    /// and `refs` with the address of every other shared object it holds a
    /// strong reference to (variable tables, parent scopes, cells), once per
    /// reference. Sets `ok` to false if the scope is busy.
    fn trace(&self, values: &mut dyn FnMut(&Value), refs: &mut dyn FnMut(usize), ok: &mut bool);
    /// Drops every value the scope holds (to break a garbage cycle).
    fn clear(&self);
    /// For downcasting.
    fn as_any(&self) -> &dyn Any;
}

/// A user-defined function.
pub struct Function {
    /// Name (`<ਝੱਟ>` for lambdas).
    pub name: String,
    /// Parameter names, in order.
    pub params: Vec<String>,
    /// Which parameters have defaults.
    pub has_default: Vec<bool>,
    /// Engine-specific code.
    pub code: Rc<dyn Any>,
    /// Engine-specific closure scope.
    pub scope: Option<Rc<dyn Scope>>,
    /// Module globals the function was defined in.
    pub globals: Vars,
    /// Source file (for tracebacks).
    pub file: Rc<SourceFile>,
    /// The class whose body defined this function (for `ਮੂਲ()`).
    pub owner: RefCell<Weak<Class>>,
}

/// A class.
pub struct Class {
    /// Name.
    pub name: String,
    /// Parent class.
    pub base: Option<Rc<Class>>,
    /// Class attributes, methods included.
    pub attrs: RefCell<HashMap<String, Value>>,
    /// For built-in exception classes.
    pub builtin: Option<BuiltinException>,
}

impl Class {
    /// Looks up an attribute along the inheritance chain.
    pub fn lookup(self: &Rc<Class>, name: &str) -> Option<Value> {
        let mut c = Some(self.clone());
        while let Some(class) = c {
            if let Some(v) = class.attrs.borrow().get(name) {
                return Some(v.clone());
            }
            c = class.base.clone();
        }
        None
    }

    /// Whether `self` is `other` or inherits from it.
    pub fn is_subclass(self: &Rc<Class>, other: &Rc<Class>) -> bool {
        let mut c = Some(self.clone());
        while let Some(class) = c {
            if Rc::ptr_eq(&class, other) {
                return true;
            }
            c = class.base.clone();
        }
        false
    }

    /// Whether this class is (or inherits from) a built-in exception class.
    pub fn is_exception(self: &Rc<Class>) -> bool {
        let mut c = Some(self.clone());
        while let Some(class) = c {
            if class.builtin.is_some() {
                return true;
            }
            c = class.base.clone();
        }
        false
    }
}

/// An instance of a class.
pub struct Instance {
    /// Its class.
    pub class: Rc<Class>,
    /// Instance attributes.
    pub attrs: RefCell<HashMap<String, Value>>,
    /// Constructor arguments of exception instances (their message).
    pub exc_args: RefCell<Vec<Value>>,
}

/// A loaded module.
pub struct ModuleObj {
    /// Name as imported.
    pub name: String,
    /// Its global variables.
    pub globals: Vars,
}

/// A file opened by `ਖੋਲ੍ਹੋ`.
pub struct FileObj {
    /// Path as given.
    pub path: String,
    /// Whether writing (`'ਲ'`/`'w'`) or reading.
    pub writing: bool,
    /// Underlying file (`None` once closed).
    pub handle: Option<std::fs::File>,
}

impl Value {
    /// A text value.
    pub fn str(s: impl Into<String>) -> Value {
        Value::Str(Text::new(s))
    }

    /// An integer value.
    pub fn int(i: i64) -> Value {
        Value::Int(Int::Small(i))
    }

    /// A new list.
    pub fn list(items: Vec<Value>) -> Value {
        Value::List(crate::gc::list(items))
    }

    /// A new tuple.
    pub fn tuple(items: Vec<Value>) -> Value {
        Value::Tuple(items.into())
    }

    /// Identity (`ਹੈ`).
    pub fn is(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::None, Value::None) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Int(a), Value::Int(b)) => a == b && matches!(a, Int::Small(_)),
            (Value::Float(a), Value::Float(b)) => a.to_bits() == b.to_bits(),
            (Value::Str(a), Value::Str(b)) => a.ptr_eq(b) || (a.is_empty() && b.is_empty()),
            (Value::List(a), Value::List(b)) => Rc::ptr_eq(a, b),
            (Value::Tuple(a), Value::Tuple(b)) => {
                Rc::ptr_eq(a, b) || (a.is_empty() && b.is_empty())
            }
            (Value::Dict(a), Value::Dict(b)) | (Value::Set(a), Value::Set(b)) => Rc::ptr_eq(a, b),
            (Value::Range(a), Value::Range(b)) => Rc::ptr_eq(a, b),
            (Value::Function(a), Value::Function(b)) => Rc::ptr_eq(a, b),
            (Value::BoundMethod(a), Value::BoundMethod(b)) => Rc::ptr_eq(a, b),
            (Value::Builtin(a), Value::Builtin(b)) => a == b,
            (Value::Type(a), Value::Type(b)) => a == b,
            (Value::TypeTag(a), Value::TypeTag(b)) => a == b,
            (Value::NativeMethod(a), Value::NativeMethod(b)) => Rc::ptr_eq(a, b),
            (Value::Native(a), Value::Native(b)) => a == b,
            (Value::Class(a), Value::Class(b)) => Rc::ptr_eq(a, b),
            (Value::Instance(a), Value::Instance(b)) => Rc::ptr_eq(a, b),
            (Value::Module(a), Value::Module(b)) => Rc::ptr_eq(a, b),
            (Value::Super(a), Value::Super(b)) => Rc::ptr_eq(a, b),
            (Value::File(a), Value::File(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// Truthiness (SPEC §5.2).
    pub fn truthy(&self) -> bool {
        match self {
            Value::None => false,
            Value::Bool(b) => *b,
            Value::Int(i) => !i.is_zero(),
            Value::Float(f) => *f != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.borrow().is_empty(),
            Value::Tuple(t) => !t.is_empty(),
            Value::Dict(d) | Value::Set(d) => !d.borrow().is_empty(),
            Value::Range(r) => !r.is_empty(),
            _ => true,
        }
    }
}

// ------------------------------------------------------------------ equality

/// Deepest container nesting compared structurally; deeper (or cyclic)
/// structures fall back to identity.
pub(crate) const EQ_DEPTH: usize = 400;

/// Value equality (`==`) for built-in types; identity for everything else.
pub fn equal(a: &Value, b: &Value) -> bool {
    eq_depth(a, b, 0)
}

fn eq_depth(a: &Value, b: &Value, depth: usize) -> bool {
    if depth > EQ_DEPTH {
        return a.is(b);
    }
    let seq = |x: &[Value], y: &[Value]| {
        x.len() == y.len() && x.iter().zip(y).all(|(p, q)| eq_depth(p, q, depth + 1))
    };
    match (a, b) {
        (Value::None, Value::None) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Int(i), Value::Float(f)) | (Value::Float(f), Value::Int(i)) => int_float_eq(i, *f),
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y) || seq(&x.borrow(), &y.borrow()),
        (Value::Tuple(x), Value::Tuple(y)) => seq(x, y),
        (Value::Dict(x), Value::Dict(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let (x, y) = (x.borrow(), y.borrow());
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| eq_depth(v, &w, depth + 1)))
        }
        (Value::Set(x), Value::Set(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let (x, y) = (x.borrow(), y.borrow());
            x.len() == y.len() && x.iter().all(|(k, _)| y.get(k).is_some())
        }
        (Value::Range(x), Value::Range(y)) => x.sequence_key() == y.sequence_key(),
        _ => a.is(b),
    }
}

fn int_float_eq(i: &Int, f: f64) -> bool {
    f.fract() == 0.0 && Int::from_f64(f).is_some_and(|fi| &fi == i)
}

// ------------------------------------------------------------------ hashing

/// The value cannot be a dict key or set member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unhashable;

/// Hash of a hashable value; `Err` holds the value back for the error message.
pub fn hash(v: &Value) -> Result<u64, Unhashable> {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    hash_into(v, &mut h, 0)?;
    Ok(h.finish())
}

fn hash_into(v: &Value, h: &mut impl Hasher, depth: usize) -> Result<(), Unhashable> {
    if depth > EQ_DEPTH {
        return Err(Unhashable);
    }
    match v {
        Value::None => 0u8.hash(h),
        Value::Bool(b) => (1u8, b).hash(h),
        Value::Int(i) => hash_int(i, h),
        Value::Float(f) => {
            if f.fract() == 0.0 {
                match Int::from_f64(*f) {
                    Some(i) => hash_int(&i, h),
                    None => (3u8, f.to_bits()).hash(h),
                }
            } else {
                (3u8, f.to_bits()).hash(h)
            }
        }
        Value::Str(s) => (4u8, s.as_str()).hash(h),
        Value::Tuple(t) => {
            (5u8, t.len()).hash(h);
            for x in t.iter() {
                hash_into(x, h, depth + 1)?;
            }
        }
        Value::Range(r) => (6u8, r.sequence_key()).hash(h),
        Value::List(_) | Value::Dict(_) | Value::Set(_) => return Err(Unhashable),
        other => (7u8, identity(other)).hash(h),
    }
    Ok(())
}

fn hash_int(i: &Int, h: &mut impl Hasher) {
    match i {
        Int::Small(s) => (2u8, *s).hash(h),
        Int::Big(b) => (2u8, b.to_signed_bytes_le()).hash(h),
    }
}

/// An address-like number identifying a reference value.
fn identity(v: &Value) -> usize {
    match v {
        Value::Function(f) => Rc::as_ptr(f) as *const u8 as usize,
        Value::BoundMethod(b) => Rc::as_ptr(b) as *const u8 as usize,
        Value::Class(c) => Rc::as_ptr(c) as *const u8 as usize,
        Value::Instance(i) => Rc::as_ptr(i) as *const u8 as usize,
        Value::Module(m) => Rc::as_ptr(m) as *const u8 as usize,
        Value::NativeMethod(m) => Rc::as_ptr(m) as *const u8 as usize,
        Value::Super(s) => Rc::as_ptr(s) as *const u8 as usize,
        Value::File(f) => Rc::as_ptr(f) as *const u8 as usize,
        Value::Builtin(b) => *b as usize,
        Value::Type(t) => 1000 + *t as usize,
        Value::TypeTag(t) => 2000 + *t as usize,
        Value::Native(n) => 3000 + *n as usize,
        _ => 0,
    }
}

// ------------------------------------------------------------------ dict

/// An insertion-ordered hash map from values to values.
#[derive(Default, Clone)]
pub struct Dict {
    entries: Vec<Option<(Value, Value)>>,
    index: HashMap<u64, Vec<usize>>,
    len: usize,
}

impl Dict {
    /// An empty dict.
    pub fn new() -> Dict {
        Dict::default()
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether empty.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    fn find(&self, key: &Value, h: u64) -> Option<usize> {
        self.index.get(&h)?.iter().copied().find(|&i| {
            self.entries
                .get(i)
                .and_then(|e| e.as_ref())
                .is_some_and(|(k, _)| equal(k, key))
        })
    }

    /// Value for `key`; `Err` if the key is unhashable.
    pub fn get(&self, key: &Value) -> Option<Value> {
        let h = hash(key).ok()?;
        let i = self.find(key, h)?;
        self.entries.get(i)?.as_ref().map(|(_, v)| v.clone())
    }

    /// Whether `key` is present (`Err` if unhashable).
    pub fn contains(&self, key: &Value) -> Result<bool, Unhashable> {
        let h = hash(key)?;
        Ok(self.find(key, h).is_some())
    }

    /// Inserts or replaces (`Err` if unhashable).
    pub fn insert(&mut self, key: Value, value: Value) -> Result<(), Unhashable> {
        let h = hash(&key)?;
        if let Some(i) = self.find(&key, h) {
            if let Some(Some((_, v))) = self.entries.get_mut(i) {
                *v = value;
            }
            return Ok(());
        }
        self.index.entry(h).or_default().push(self.entries.len());
        self.entries.push(Some((key, value)));
        self.len += 1;
        Ok(())
    }

    /// Removes `key`, returning its value (`Err` if unhashable).
    pub fn remove(&mut self, key: &Value) -> Result<Option<Value>, Unhashable> {
        let h = hash(key)?;
        let Some(i) = self.find(key, h) else {
            return Ok(None);
        };
        if let Some(list) = self.index.get_mut(&h) {
            list.retain(|&j| j != i);
            if list.is_empty() {
                self.index.remove(&h);
            }
        }
        let old = self.entries.get_mut(i).and_then(Option::take);
        self.len -= 1;
        if self.entries.len() > 32 && self.len * 2 < self.entries.len() {
            self.compact();
        }
        Ok(old.map(|(_, v)| v))
    }

    fn compact(&mut self) {
        let entries: Vec<(Value, Value)> = std::mem::take(&mut self.entries)
            .into_iter()
            .flatten()
            .collect();
        self.index.clear();
        self.len = 0;
        for (k, v) in entries {
            let _ = self.insert(k, v);
        }
    }

    /// Removes everything.
    pub fn clear(&mut self) {
        *self = Dict::new();
    }

    /// Entries in insertion order.
    pub fn iter(&self) -> impl Iterator<Item = (&Value, &Value)> {
        self.entries.iter().flatten().map(|(k, v)| (k, v))
    }

    /// Keys in insertion order.
    pub fn keys(&self) -> Vec<Value> {
        self.iter().map(|(k, _)| k.clone()).collect()
    }
}
