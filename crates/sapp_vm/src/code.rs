//! Bytecode: instructions and code objects.

use sapp_eval::value::Value;
use sapp_syntax::ast::{BinOp, CmpOp, UnaryOp};
use sapp_syntax::SourceFile;
use std::rc::Rc;

/// One instruction. Operands index into the code object's tables.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Instr {
    /// Push `consts[i]`.
    Const(u32),
    /// Push local slot `i` (NameError if unbound).
    LoadFast(u32),
    /// Pop into local slot `i`.
    StoreFast(u32),
    /// Unbind local slot `i`.
    DeleteFast(u32),
    /// Push cell `i` (cells, then free variables).
    LoadDeref(u32),
    /// Pop into cell `i`.
    StoreDeref(u32),
    /// Unbind cell `i`.
    DeleteDeref(u32),
    /// Push global `names[i]` (then built-ins).
    LoadGlobal(u32),
    /// Pop into global `names[i]`.
    StoreGlobal(u32),
    /// Unbind global `names[i]`.
    DeleteGlobal(u32),
    /// Class body: namespace, then globals, then built-ins.
    LoadName(u32),
    /// Class body: pop into the namespace.
    StoreName(u32),
    /// Class body: unbind from the namespace.
    DeleteName(u32),
    /// Class body: namespace, then cell `cell`.
    LoadClassDeref(u32, u32),
    /// Unbind a name, ignoring a missing one (after `ਫੜੋ … ਵਜੋਂ`): (kind, index).
    DeleteQuiet(NameRef),
    /// Raise ਨਾਮ_ਗਲਤੀ for `names[i]`.
    NameError(u32),
    /// `TOS.names[i]`.
    LoadAttr(u32),
    /// `TOS.names[i] = TOS1` (pops both).
    StoreAttr(u32),
    /// `ਮਿਟਾਓ TOS.names[i]`.
    DeleteAttr(u32),
    /// `TOS1[TOS]`.
    GetItem,
    /// `TOS1[TOS] = TOS2`.
    SetItem,
    /// `ਮਿਟਾਓ TOS1[TOS]`.
    DelItem,
    /// `TOS3[TOS2:TOS1:TOS]`.
    GetSlice,
    /// `TOS3[TOS2:TOS1:TOS] = TOS4`.
    SetSlice,
    /// `ਮਿਟਾਓ TOS3[TOS2:TOS1:TOS]`.
    DelSlice,
    /// Binary operator.
    Binary(BinOp),
    /// Augmented assignment operator (`+=` extends lists in place).
    Inplace(BinOp),
    /// Unary operator.
    Unary(UnaryOp),
    /// Comparison.
    Compare(CmpOp),
    /// Jump.
    Jump(u32),
    /// Pop; jump if false.
    JumpIfFalse(u32),
    /// Pop; jump if true.
    JumpIfTrue(u32),
    /// Jump if false (keeping TOS), else pop.
    JumpIfFalseOrPop(u32),
    /// Jump if true (keeping TOS), else pop.
    JumpIfTrueOrPop(u32),
    /// Build a list of the top `n` values.
    BuildList(u32),
    /// Build a tuple.
    BuildTuple(u32),
    /// Build a set.
    BuildSet(u32),
    /// Build a dict from `n` key/value pairs.
    BuildDict(u32),
    /// Call with `n` positional arguments; `kw` is a const tuple of keyword
    /// names (or `u32::MAX`), whose values follow the positional ones.
    Call(u32, u32),
    /// Return TOS.
    Return,
    /// Discard TOS.
    Pop,
    /// Duplicate TOS.
    Dup,
    /// Duplicate the top `n` values.
    DupN(u32),
    /// Move TOS down to position `n` (1 = no-op).
    Rot(u32),
    /// Pop an iterable, push an iterator on the iterator stack.
    GetIter,
    /// Push the next value, or drop the iterator and jump.
    ForIter(u32),
    /// Drop the top iterator (`ਰੁਕੋ` out of a `ਹਰ` loop).
    PopIter,
    /// Unpack TOS into `n` values (first on top).
    Unpack(u32),
    /// Protect a region: on an exception, jump to the handler.
    SetupExcept(u32),
    /// Protect a region: on an exception, jump to the `ਅਖੀਰ` code.
    SetupFinally(u32),
    /// Leave a protected region.
    PopBlock,
    /// Push the exception being handled.
    LoadPending,
    /// Pop a pattern; push whether the pending exception matches it.
    ExceptionMatch,
    /// Start running a handler body (for bare `ਸੁੱਟੋ`).
    BeginHandler,
    /// Finish a handler body: drop the pending exception.
    EndHandler,
    /// Drop the pending exception without re-raising (an `ਅਖੀਰ` that left early).
    PopPending,
    /// Re-raise the pending exception with its original traceback.
    Reraise,
    /// End of `ਅਖੀਰ` code on the exception path: re-raise the pending exception.
    EndFinally,
    /// `ਸੁੱਟੋ` with 0 or 1 operands.
    Raise(u32),
    /// Failed `ਯਕੀਨੀ`, with a message on the stack if 1.
    AssertFail(u32),
    /// Make a function from `children[i]`.
    MakeFunction(u32),
    /// Make a class from body `children[i]`; base on the stack if 1.
    MakeClass(u32, u32),
    /// Import the dotted path in const `i` (a tuple of names); push the leaf.
    Import(u32),
    /// Like `Import`, but push the top-level namespace (`ਲਿਆਓ a.b` binds `a`).
    ImportTop(u32),
    /// Push `names[i]` of the module on TOS (keeping it).
    ImportFrom(u32),
    /// `ਨਾਲ`: pop the manager, push it back and the value of `__ਦਾਖਲ__`.
    WithEnter,
    /// Leave a `ਨਾਲ` block normally: pop the manager, call `__ਨਿਕਾਸ__(ਖਾਲੀ)`.
    WithExit,
    /// Leave a `ਨਾਲ` block on an exception: pop the manager, call
    /// `__ਨਿਕਾਸ__(exception)`; suppress it if that returns true.
    WithExitExc,
}

/// Which variable table a [`Instr::DeleteQuiet`] refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameRef {
    /// Local slot.
    Fast(u32),
    /// Cell.
    Deref(u32),
    /// Global name.
    Global(u32),
    /// Class namespace name.
    Name(u32),
}

/// What kind of scope a code object runs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeKind {
    /// Module body.
    Module,
    /// Function or lambda body.
    Function,
    /// Class body (runs with its own namespace).
    Class,
    /// A default-argument expression (evaluated at each call, SPEC §5.7).
    Default,
}

/// A compiled scope.
pub struct CodeObj {
    /// Function or class name.
    pub name: String,
    /// Scope kind.
    pub kind: CodeKind,
    /// Instructions.
    pub instrs: Vec<Instr>,
    /// Source offset of each instruction's statement (for tracebacks).
    pub offsets: Vec<usize>,
    /// Constants.
    pub consts: Vec<Value>,
    /// Names for global/attribute/class-namespace instructions.
    pub names: Vec<String>,
    /// Local slot names (parameters first).
    pub locals: Vec<String>,
    /// Locals captured by inner scopes.
    pub cells: Vec<String>,
    /// Variables captured from enclosing scopes.
    pub frees: Vec<String>,
    /// For each cell, the parameter slot it starts from, if it is a parameter.
    pub cell_params: Vec<Option<u32>>,
    /// Parameter names.
    pub params: Vec<String>,
    /// For each parameter, the child code of its default expression.
    pub defaults: Vec<Option<u32>>,
    /// Nested code objects.
    pub children: Vec<Rc<CodeObj>>,
    /// For each child, where each of its free variables comes from here:
    /// an index into this scope's cells followed by frees.
    pub child_closures: Vec<Vec<u32>>,
    /// Source file.
    pub file: Rc<SourceFile>,
}
