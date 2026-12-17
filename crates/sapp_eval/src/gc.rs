//! Cycle collector (roadmap phase 3: mark-and-sweep GC).
//!
//! Values are reference counted, which frees everything except cycles
//! (a module's functions and its globals, closures, a list that contains
//! itself). Every object that can be part of a cycle is registered here
//! when it is created. A collection works like CPython's:
//!
//! 1. For each live object, start from its strong count and subtract every
//!    reference held by another registered object. What remains are
//!    references from outside the heap — the engines' stacks and frames.
//! 2. **Mark** everything reachable from objects with outside references.
//! 3. **Sweep**: unmarked objects are garbage; clearing their contents
//!    breaks the cycles, and reference counting frees the memory.
//!
//! Reporting fewer references than an object really holds only makes the
//! collector keep garbage, never free live data, so every edge below is
//! one real strong reference. Values reached through shared tuples are not
//! followed for the same reason.

use crate::value::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

/// A registered object.
enum Node {
    List(Weak<RefCell<Vec<Value>>>),
    Dict(Weak<RefCell<Dict>>),
    Vars(Weak<RefCell<HashMap<String, Value>>>),
    Instance(Weak<Instance>),
    Class(Weak<Class>),
    Function(Weak<Function>),
    Scope(Weak<dyn Scope>),
    Cell(Weak<RefCell<Option<Value>>>),
    Bound(Weak<(Value, Rc<Function>)>),
    Module(Weak<ModuleObj>),
}

enum Live {
    List(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<Dict>>),
    Vars(Rc<RefCell<HashMap<String, Value>>>),
    Instance(Rc<Instance>),
    Class(Rc<Class>),
    Function(Rc<Function>),
    Scope(Rc<dyn Scope>),
    Cell(Rc<RefCell<Option<Value>>>),
    Bound(Rc<(Value, Rc<Function>)>),
    Module(Rc<ModuleObj>),
}

struct Heap {
    nodes: Vec<Node>,
    since_collect: usize,
    threshold: usize,
    /// Fixed threshold for stress tests (`None` = adaptive).
    fixed: Option<usize>,
}

const MIN_THRESHOLD: usize = 10_000;

thread_local! {
    static HEAP: RefCell<Heap> = const { RefCell::new(Heap {
        nodes: Vec::new(),
        since_collect: 0,
        threshold: MIN_THRESHOLD,
        fixed: None,
    }) };
}

fn register(n: Node) {
    HEAP.with(|h| {
        if let Ok(mut h) = h.try_borrow_mut() {
            h.nodes.push(n);
            h.since_collect += 1;
        }
    });
}

fn addr<T: ?Sized>(rc: &Rc<T>) -> usize {
    Rc::as_ptr(rc) as *const () as usize
}

// ------------------------------------------------------------------ constructors

/// A new tracked list.
pub fn list(items: Vec<Value>) -> Rc<RefCell<Vec<Value>>> {
    let rc = Rc::new(RefCell::new(items));
    register(Node::List(Rc::downgrade(&rc)));
    rc
}

/// A new tracked dict or set.
pub fn dict(d: Dict) -> Rc<RefCell<Dict>> {
    let rc = Rc::new(RefCell::new(d));
    register(Node::Dict(Rc::downgrade(&rc)));
    rc
}

/// A new tracked variable table.
pub fn vars(map: HashMap<String, Value>) -> Vars {
    let rc = Rc::new(RefCell::new(map));
    register(Node::Vars(Rc::downgrade(&rc)));
    rc
}

/// A new tracked instance.
pub fn instance(i: Instance) -> Rc<Instance> {
    let rc = Rc::new(i);
    register(Node::Instance(Rc::downgrade(&rc)));
    rc
}

/// A new tracked class.
pub fn class(c: Class) -> Rc<Class> {
    let rc = Rc::new(c);
    register(Node::Class(Rc::downgrade(&rc)));
    rc
}

/// A new tracked function.
pub fn function(f: Function) -> Rc<Function> {
    let rc = Rc::new(f);
    register(Node::Function(Rc::downgrade(&rc)));
    rc
}

/// A new tracked engine scope.
pub fn scope<S: Scope>(s: S) -> Rc<S> {
    let rc = Rc::new(s);
    let dynamic: Rc<dyn Scope> = rc.clone();
    register(Node::Scope(Rc::downgrade(&dynamic)));
    rc
}

/// A new tracked closure cell.
pub fn cell(v: Option<Value>) -> Rc<RefCell<Option<Value>>> {
    let rc = Rc::new(RefCell::new(v));
    register(Node::Cell(Rc::downgrade(&rc)));
    rc
}

/// A new tracked bound method.
pub fn bound(this: Value, f: Rc<Function>) -> Rc<(Value, Rc<Function>)> {
    let rc = Rc::new((this, f));
    register(Node::Bound(Rc::downgrade(&rc)));
    rc
}

/// A new tracked module.
pub fn module(m: ModuleObj) -> Rc<ModuleObj> {
    let rc = Rc::new(m);
    register(Node::Module(Rc::downgrade(&rc)));
    rc
}

// ------------------------------------------------------------------ collection

/// Collects after every `n` new objects on this thread (stress testing);
/// `None` restores the adaptive threshold.
pub fn set_fixed_threshold(n: Option<usize>) {
    HEAP.with(|h| {
        if let Ok(mut h) = h.try_borrow_mut() {
            h.fixed = n;
            h.threshold = n.unwrap_or(MIN_THRESHOLD);
        }
    });
}

/// Collects if enough objects were created since the last collection.
pub fn maybe_collect() {
    let due = HEAP.with(|h| {
        h.try_borrow()
            .map(|h| h.since_collect >= h.threshold)
            .unwrap_or(false)
    });
    if due {
        collect();
    }
}

/// Number of registered objects still alive (for tests and benchmarks).
pub fn live_objects() -> usize {
    HEAP.with(|h| {
        h.try_borrow()
            .map(|h| h.nodes.iter().filter(|n| upgrade(n).is_some()).count())
            .unwrap_or(0)
    })
}

fn upgrade(n: &Node) -> Option<Live> {
    Some(match n {
        Node::List(w) => Live::List(w.upgrade()?),
        Node::Dict(w) => Live::Dict(w.upgrade()?),
        Node::Vars(w) => Live::Vars(w.upgrade()?),
        Node::Instance(w) => Live::Instance(w.upgrade()?),
        Node::Class(w) => Live::Class(w.upgrade()?),
        Node::Function(w) => Live::Function(w.upgrade()?),
        Node::Scope(w) => Live::Scope(w.upgrade()?),
        Node::Cell(w) => Live::Cell(w.upgrade()?),
        Node::Bound(w) => Live::Bound(w.upgrade()?),
        Node::Module(w) => Live::Module(w.upgrade()?),
    })
}

fn downgrade(l: &Live) -> Node {
    match l {
        Live::List(r) => Node::List(Rc::downgrade(r)),
        Live::Dict(r) => Node::Dict(Rc::downgrade(r)),
        Live::Vars(r) => Node::Vars(Rc::downgrade(r)),
        Live::Instance(r) => Node::Instance(Rc::downgrade(r)),
        Live::Class(r) => Node::Class(Rc::downgrade(r)),
        Live::Function(r) => Node::Function(Rc::downgrade(r)),
        Live::Scope(r) => Node::Scope(Rc::downgrade(r)),
        Live::Cell(r) => Node::Cell(Rc::downgrade(r)),
        Live::Bound(r) => Node::Bound(Rc::downgrade(r)),
        Live::Module(r) => Node::Module(Rc::downgrade(r)),
    }
}

impl Live {
    fn addr(&self) -> usize {
        match self {
            Live::List(r) => addr(r),
            Live::Dict(r) => addr(r),
            Live::Vars(r) => addr(r),
            Live::Instance(r) => addr(r),
            Live::Class(r) => addr(r),
            Live::Function(r) => addr(r),
            Live::Scope(r) => addr(r),
            Live::Cell(r) => addr(r),
            Live::Bound(r) => addr(r),
            Live::Module(r) => addr(r),
        }
    }

    fn strong(&self) -> usize {
        match self {
            Live::List(r) => Rc::strong_count(r),
            Live::Dict(r) => Rc::strong_count(r),
            Live::Vars(r) => Rc::strong_count(r),
            Live::Instance(r) => Rc::strong_count(r),
            Live::Class(r) => Rc::strong_count(r),
            Live::Function(r) => Rc::strong_count(r),
            Live::Scope(r) => Rc::strong_count(r),
            Live::Cell(r) => Rc::strong_count(r),
            Live::Bound(r) => Rc::strong_count(r),
            Live::Module(r) => Rc::strong_count(r),
        }
    }

    /// Calls `edge` once for every strong reference this object holds to
    /// another (possibly registered) object. Returns false if the object
    /// was busy (borrowed), in which case it must be treated as a root.
    fn edges(&self, edge: &mut dyn FnMut(usize)) -> bool {
        let mut values = |v: &Value| value_edges(v, edge);
        match self {
            Live::List(r) => match r.try_borrow() {
                Ok(items) => items.iter().for_each(&mut values),
                Err(_) => return false,
            },
            Live::Dict(r) => match r.try_borrow() {
                Ok(d) => d.iter().for_each(|(k, v)| {
                    values(k);
                    values(v);
                }),
                Err(_) => return false,
            },
            Live::Vars(r) => match r.try_borrow() {
                Ok(m) => m.values().for_each(&mut values),
                Err(_) => return false,
            },
            Live::Instance(i) => {
                match (i.attrs.try_borrow(), i.exc_args.try_borrow()) {
                    (Ok(a), Ok(e)) => {
                        a.values().for_each(&mut values);
                        e.iter().for_each(&mut values);
                    }
                    _ => return false,
                }
                edge(addr(&i.class));
            }
            Live::Class(c) => {
                match c.attrs.try_borrow() {
                    Ok(a) => a.values().for_each(&mut values),
                    Err(_) => return false,
                }
                if let Some(b) = &c.base {
                    edge(addr(b));
                }
            }
            Live::Function(f) => {
                if let Some(s) = &f.scope {
                    edge(addr(s));
                }
                edge(addr(&f.globals));
            }
            Live::Scope(s) => {
                let mut ok = true;
                let mut held: Vec<Value> = Vec::new();
                let mut refs: Vec<usize> = Vec::new();
                s.trace(
                    &mut |v| held.push(v.clone()),
                    &mut |a| refs.push(a),
                    &mut ok,
                );
                if !ok {
                    return false;
                }
                for v in &held {
                    value_edges_owned(v, edge);
                }
                refs.into_iter().for_each(&mut *edge);
            }
            Live::Cell(c) => match c.try_borrow() {
                Ok(v) => {
                    if let Some(v) = &*v {
                        value_edges(v, edge);
                    }
                }
                Err(_) => return false,
            },
            Live::Bound(b) => {
                value_edges(&b.0, edge);
                edge(addr(&b.1));
            }
            Live::Module(m) => edge(addr(&m.globals)),
        }
        true
    }

    /// Drops the object's contents (it is garbage).
    fn clear(&self) {
        match self {
            Live::List(r) => {
                if let Ok(mut v) = r.try_borrow_mut() {
                    v.clear();
                }
            }
            Live::Dict(r) => {
                if let Ok(mut d) = r.try_borrow_mut() {
                    d.clear();
                }
            }
            Live::Vars(r) => {
                if let Ok(mut m) = r.try_borrow_mut() {
                    m.clear();
                }
            }
            Live::Instance(i) => {
                if let Ok(mut a) = i.attrs.try_borrow_mut() {
                    a.clear();
                }
                if let Ok(mut e) = i.exc_args.try_borrow_mut() {
                    e.clear();
                }
            }
            Live::Class(c) => {
                if let Ok(mut a) = c.attrs.try_borrow_mut() {
                    a.clear();
                }
            }
            Live::Scope(s) => s.clear(),
            Live::Cell(c) => {
                if let Ok(mut v) = c.try_borrow_mut() {
                    *v = None;
                }
            }
            Live::Function(_) | Live::Bound(_) | Live::Module(_) => {}
        }
    }
}

/// Edges for a value held directly by an object.
fn value_edges(v: &Value, edge: &mut dyn FnMut(usize)) {
    match v {
        Value::List(r) => edge(addr(r)),
        Value::Dict(r) | Value::Set(r) => edge(addr(r)),
        Value::Instance(r) => edge(addr(r)),
        Value::Class(r) => edge(addr(r)),
        Value::Function(r) => edge(addr(r)),
        Value::BoundMethod(r) => edge(addr(r)),
        Value::Module(r) => edge(addr(r)),
        // Not registered, but may hold registered objects. Follow only if
        // this is the sole reference, so no edge is counted twice.
        Value::Tuple(t) if Rc::strong_count(t) == 1 => {
            for x in t.iter() {
                value_edges(x, edge);
            }
        }
        Value::NativeMethod(m) if Rc::strong_count(m) == 1 => value_edges(&m.0, edge),
        Value::Super(s) if Rc::strong_count(s) == 1 => {
            edge(addr(&s.0));
            value_edges(&s.1, edge);
        }
        _ => {}
    }
}

/// Like [`value_edges`] for a value we cloned out of a scope: the clone
/// itself adds one reference to tuples, which must not hide them.
fn value_edges_owned(v: &Value, edge: &mut dyn FnMut(usize)) {
    match v {
        Value::Tuple(t) if Rc::strong_count(t) == 2 => {
            for x in t.iter() {
                value_edges(x, edge);
            }
        }
        Value::Tuple(_) | Value::NativeMethod(_) | Value::Super(_) => {}
        other => value_edges(other, edge),
    }
}

/// Runs a full collection. Returns the number of objects found to be garbage.
pub fn collect() -> usize {
    let nodes = HEAP.with(|h| {
        h.try_borrow_mut()
            .map(|mut h| std::mem::take(&mut h.nodes))
            .unwrap_or_default()
    });
    let live: Vec<Live> = nodes.iter().filter_map(upgrade).collect();
    drop(nodes);
    let index: HashMap<usize, usize> = live
        .iter()
        .enumerate()
        .map(|(i, l)| (l.addr(), i))
        .collect();

    // 1. External references = strong count − our own handle − internal edges.
    let mut refs: Vec<isize> = live.iter().map(|l| l.strong() as isize - 1).collect();
    let mut busy = vec![false; live.len()];
    for (i, l) in live.iter().enumerate() {
        let ok = l.edges(&mut |a| {
            if let Some(&j) = index.get(&a) {
                if let Some(r) = refs.get_mut(j) {
                    *r -= 1;
                }
            }
        });
        if !ok {
            if let Some(b) = busy.get_mut(i) {
                *b = true;
            }
        }
    }

    // 2. Mark from roots.
    let mut marked = vec![false; live.len()];
    let mut work: Vec<usize> = (0..live.len())
        .filter(|&i| refs.get(i).is_some_and(|&r| r > 0) || busy.get(i).copied().unwrap_or(true))
        .collect();
    while let Some(i) = work.pop() {
        match marked.get_mut(i) {
            Some(m) if !*m => *m = true,
            _ => continue,
        }
        if let Some(l) = live.get(i) {
            l.edges(&mut |a| {
                if let Some(&j) = index.get(&a) {
                    if !marked.get(j).copied().unwrap_or(true) {
                        work.push(j);
                    }
                }
            });
        }
    }

    // 3. Sweep.
    let mut garbage = 0;
    for (l, &m) in live.iter().zip(&marked) {
        if !m {
            l.clear();
            garbage += 1;
        }
    }
    let survivors: Vec<Node> = live
        .iter()
        .zip(&marked)
        .filter(|(_, &m)| m)
        .map(|(l, _)| downgrade(l))
        .collect();
    let count = survivors.len();
    drop(live);
    HEAP.with(|h| {
        if let Ok(mut h) = h.try_borrow_mut() {
            let mut fresh = std::mem::take(&mut h.nodes);
            h.nodes = survivors;
            h.nodes.append(&mut fresh);
            h.since_collect = 0;
            h.threshold = h.fixed.unwrap_or((count * 2).max(MIN_THRESHOLD));
        }
    });
    garbage
}
