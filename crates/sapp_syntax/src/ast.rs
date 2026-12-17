//! Syntax tree for every grammar rule of SPEC §4. Every node carries a span.

use sapp_diag::Span;
use std::rc::Rc;

/// A name with its location.
#[derive(Debug, Clone, PartialEq)]
pub struct Ident {
    /// NFC text, not folded.
    pub name: String,
    /// Location.
    pub span: Span,
}

/// A whole file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Module {
    /// Top-level statements.
    pub body: Vec<Stmt>,
}

/// A statement.
#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    /// What it is.
    pub kind: StmtKind,
    /// Location (the whole statement header).
    pub span: Span,
}

/// `import` alias.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportAlias {
    /// Dotted module path.
    pub path: Vec<Ident>,
    /// `ਵਜੋਂ` name.
    pub alias: Option<Ident>,
}

/// One `ਫੜੋ` clause.
#[derive(Debug, Clone, PartialEq)]
pub struct Handler {
    /// Exception class expression (none = catch everything).
    pub ty: Option<Expr>,
    /// Name bound to the exception.
    pub name: Option<Ident>,
    /// Handler body.
    pub body: Vec<Stmt>,
    /// Location of the clause header.
    pub span: Span,
}

/// A parameter of a function or lambda.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    /// Name.
    pub name: Ident,
    /// Type annotation (ignored at run time).
    pub annotation: Option<Expr>,
    /// Default value, evaluated at every call (SPEC §5.7).
    pub default: Option<Expr>,
}

/// `ਕਾਰਜ` definition.
#[derive(Debug, Clone, PartialEq)]
pub struct FunctionDef {
    /// Name.
    pub name: Ident,
    /// Parameters.
    pub params: Vec<Param>,
    /// Return annotation.
    pub returns: Option<Expr>,
    /// Body.
    pub body: Vec<Stmt>,
}

/// `ਝੱਟ` expression.
#[derive(Debug, Clone, PartialEq)]
pub struct LambdaDef {
    /// Parameters.
    pub params: Vec<Param>,
    /// Body expression.
    pub body: Expr,
}

/// Statement kinds.
#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    /// Expression statement.
    Expr(Expr),
    /// `target = value`.
    Assign {
        /// Target (may be a tuple/list of targets).
        target: Expr,
        /// Value.
        value: Expr,
    },
    /// `target op= value`.
    AugAssign {
        /// Target.
        target: Expr,
        /// Operator.
        op: BinOp,
        /// Value.
        value: Expr,
    },
    /// `name: type [= value]`.
    AnnAssign {
        /// Name.
        target: Ident,
        /// Annotation.
        annotation: Expr,
        /// Value.
        value: Option<Expr>,
    },
    /// `ਮੋੜੋ`.
    Return(Option<Expr>),
    /// `ਸੁੱਟੋ`.
    Raise(Option<Expr>),
    /// `ਛੱਡੋ`.
    Pass,
    /// `ਰੁਕੋ`.
    Break,
    /// `ਅੱਗੇ`.
    Continue,
    /// `ਲਿਆਓ a.b ਵਜੋਂ c`.
    Import(Vec<ImportAlias>),
    /// `a.b ਤੋਂ ਲਿਆਓ x ਵਜੋਂ y`.
    FromImport {
        /// Module path.
        module: Vec<Ident>,
        /// Imported names with aliases.
        names: Vec<(Ident, Option<Ident>)>,
    },
    /// `ਮਿਟਾਓ`.
    Del(Vec<Expr>),
    /// `ਯਕੀਨੀ test, msg`.
    Assert {
        /// Condition.
        test: Expr,
        /// Message.
        msg: Option<Expr>,
    },
    /// `ਸਾਂਝਾ`.
    Global(Vec<Ident>),
    /// `ਬਾਹਰਲਾ`.
    Nonlocal(Vec<Ident>),
    /// `ਜੇ … ਨਹੀਂ ਤਾਂ ਜੇ … ਨਹੀਂ ਤਾਂ`.
    If {
        /// (condition, body) for `ਜੇ` and each `ਨਹੀਂ ਤਾਂ ਜੇ`.
        branches: Vec<(Expr, Vec<Stmt>)>,
        /// `ਨਹੀਂ ਤਾਂ` body.
        orelse: Option<Vec<Stmt>>,
    },
    /// `ਜਦੋਂ ਤੱਕ`.
    While {
        /// Condition.
        test: Expr,
        /// Body.
        body: Vec<Stmt>,
    },
    /// `ਹਰ target ਵਿੱਚ iter`.
    For {
        /// Target.
        target: Expr,
        /// Iterable.
        iter: Expr,
        /// Body.
        body: Vec<Stmt>,
    },
    /// `ਕੋਸ਼ਿਸ਼`.
    Try {
        /// Body.
        body: Vec<Stmt>,
        /// `ਫੜੋ` clauses.
        handlers: Vec<Handler>,
        /// `ਅਖੀਰ` body.
        finally: Option<Vec<Stmt>>,
    },
    /// `ਨਾਲ`.
    With {
        /// Context expression.
        context: Expr,
        /// `ਵਜੋਂ` target.
        target: Option<Expr>,
        /// Body.
        body: Vec<Stmt>,
    },
    /// `ਕਾਰਜ`.
    FunctionDef(Rc<FunctionDef>),
    /// `ਸ਼੍ਰੇਣੀ`.
    ClassDef {
        /// Name.
        name: Ident,
        /// Parent class.
        base: Option<Expr>,
        /// Body.
        body: Vec<Stmt>,
    },
}

/// An expression.
#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    /// What it is.
    pub kind: ExprKind,
    /// Location.
    pub span: Span,
}

/// Binary arithmetic and bitwise operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

impl BinOp {
    /// Source spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::FloorDiv => "//",
            BinOp::Mod => "%",
            BinOp::Pow => "**",
            BinOp::BitAnd => "&",
            BinOp::BitOr => "|",
            BinOp::BitXor => "^",
            BinOp::Shl => "<<",
            BinOp::Shr => ">>",
        }
    }
}

/// Unary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnaryOp {
    /// `-x`
    Neg,
    /// `+x`
    Pos,
    /// `~x`
    Invert,
    /// `ਨਹੀਂ x`
    Not,
}

/// `ਅਤੇ` / `ਜਾਂ`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoolOp {
    /// `ਅਤੇ`
    And,
    /// `ਜਾਂ`
    Or,
}

/// Comparison operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum CmpOp {
    Eq,
    NotEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    In,
    NotIn,
    Is,
    IsNot,
}

impl CmpOp {
    /// Spelling in the AST dump (keyword operators by keyword id).
    pub const fn as_str(self) -> &'static str {
        match self {
            CmpOp::Eq => "==",
            CmpOp::NotEq => "!=",
            CmpOp::Lt => "<",
            CmpOp::Gt => ">",
            CmpOp::LtEq => "<=",
            CmpOp::GtEq => ">=",
            CmpOp::In => "in",
            CmpOp::NotIn => "not_in",
            CmpOp::Is => "is",
            CmpOp::IsNot => "is_not",
        }
    }
}

/// Expression kinds.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// Variable.
    Name(String),
    /// Integer literal (ASCII digits).
    Int(String),
    /// Float literal.
    Float(String),
    /// Text literal (adjacent literals already joined).
    Str(String),
    /// `ਸੱਚ`
    True,
    /// `ਝੂਠ`
    False,
    /// `ਖਾਲੀ`
    None,
    /// `(a, b)` or `a, b`.
    Tuple(Vec<Expr>),
    /// `[a, b]`
    List(Vec<Expr>),
    /// `{k: v}`
    Dict(Vec<(Expr, Expr)>),
    /// `{a, b}`
    Set(Vec<Expr>),
    /// `value.attr`
    Attribute {
        /// Object.
        value: Box<Expr>,
        /// Attribute name.
        attr: Ident,
    },
    /// `value[index]`
    Subscript {
        /// Object.
        value: Box<Expr>,
        /// Index or [`ExprKind::Slice`].
        index: Box<Expr>,
    },
    /// `lower:upper:step` (only inside a subscript).
    Slice {
        /// Start.
        lower: Option<Box<Expr>>,
        /// End.
        upper: Option<Box<Expr>>,
        /// Step.
        step: Option<Box<Expr>>,
    },
    /// `func(args, name=value)`
    Call {
        /// Callee.
        func: Box<Expr>,
        /// Positional arguments.
        args: Vec<Expr>,
        /// Keyword arguments.
        kwargs: Vec<(Ident, Expr)>,
    },
    /// `-x`, `ਨਹੀਂ x`, …
    Unary {
        /// Operator.
        op: UnaryOp,
        /// Operand.
        operand: Box<Expr>,
    },
    /// `a + b`, …
    Binary {
        /// Operator.
        op: BinOp,
        /// Left.
        left: Box<Expr>,
        /// Right.
        right: Box<Expr>,
    },
    /// `a ਅਤੇ b`, `a ਜਾਂ b`
    Bool {
        /// Operator.
        op: BoolOp,
        /// Left.
        left: Box<Expr>,
        /// Right.
        right: Box<Expr>,
    },
    /// Chained comparison `a < b <= c`.
    Compare {
        /// First operand.
        left: Box<Expr>,
        /// Following (operator, operand) pairs.
        rest: Vec<(CmpOp, Expr)>,
    },
    /// `body ਜੇ test ਨਹੀਂ ਤਾਂ orelse`
    IfExp {
        /// Condition.
        test: Box<Expr>,
        /// Value when true.
        body: Box<Expr>,
        /// Value when false.
        orelse: Box<Expr>,
    },
    /// `ਝੱਟ params: body`
    Lambda(Rc<LambdaDef>),
}
