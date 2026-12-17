//! Recursive-descent parser with precedence climbing for expressions
//! (SPEC §4). Stops at the first error.

use crate::ast::*;
use crate::keywords::Keyword;
use crate::token::{Op, Token, TokenKind};
use sapp_diag::{Code, Diagnostic, Hint, Span};
use std::rc::Rc;

/// Deepest nesting of expressions and blocks before E0111.
const MAX_DEPTH: usize = 100;

/// Parses a token stream (from [`crate::lex`]) into a module. `text` is the
/// normalized source the tokens were lexed from (used in messages).
pub fn parse(text: &str, tokens: &[Token]) -> Result<Module, Diagnostic> {
    let mut p = Parser {
        text,
        tokens,
        pos: 0,
        depth: 0,
    };
    let mut body = Vec::new();
    loop {
        match p.kind() {
            TokenKind::Eof => break,
            TokenKind::Newline => {
                p.pos += 1;
            }
            _ => p.statement(&mut body)?,
        }
    }
    Ok(Module { body })
}

type PResult<T> = Result<T, Diagnostic>;

/// Positional and keyword arguments of a call.
type Arguments = (Vec<Expr>, Vec<(Ident, Expr)>);

struct Parser<'t> {
    text: &'t str,
    tokens: &'t [Token],
    pos: usize,
    depth: usize,
}

const EOF_TOKEN: Token = Token {
    kind: TokenKind::Eof,
    span: Span { start: 0, end: 0 },
};

fn bin_op(op: Op) -> Option<BinOp> {
    Some(match op {
        Op::Plus | Op::PlusEq => BinOp::Add,
        Op::Minus | Op::MinusEq => BinOp::Sub,
        Op::Star | Op::StarEq => BinOp::Mul,
        Op::Slash | Op::SlashEq => BinOp::Div,
        Op::DoubleSlash | Op::DoubleSlashEq => BinOp::FloorDiv,
        Op::Percent | Op::PercentEq => BinOp::Mod,
        Op::DoubleStar | Op::DoubleStarEq => BinOp::Pow,
        Op::Amp => BinOp::BitAnd,
        Op::Pipe => BinOp::BitOr,
        Op::Caret => BinOp::BitXor,
        Op::Shl => BinOp::Shl,
        Op::Shr => BinOp::Shr,
        _ => return None,
    })
}

fn is_aug(op: Op) -> bool {
    matches!(
        op,
        Op::PlusEq
            | Op::MinusEq
            | Op::StarEq
            | Op::SlashEq
            | Op::DoubleSlashEq
            | Op::PercentEq
            | Op::DoubleStarEq
    )
}

/// Binding power of binary operators between `bit_or` and `term`
/// (higher binds tighter).
fn binary_power(op: Op) -> Option<u8> {
    Some(match op {
        Op::Pipe => 1,
        Op::Caret => 2,
        Op::Amp => 3,
        Op::Shl | Op::Shr => 4,
        Op::Plus | Op::Minus => 5,
        Op::Star | Op::Slash | Op::DoubleSlash | Op::Percent => 6,
        _ => return None,
    })
}

impl<'t> Parser<'t> {
    // ------------------------------------------------------------ helpers

    fn tok(&self) -> &'t Token {
        self.tokens
            .get(self.pos)
            .or_else(|| self.tokens.last())
            .unwrap_or(&EOF_TOKEN)
    }

    fn kind(&self) -> &'t TokenKind {
        &self.tok().kind
    }

    fn peek_kind(&self, n: usize) -> &'t TokenKind {
        self.tokens
            .get(self.pos + n)
            .map(|t| &t.kind)
            .unwrap_or(&TokenKind::Eof)
    }

    fn span(&self) -> Span {
        self.tok().span
    }

    /// End of the previous token (where a missing token would go).
    fn prev_end(&self) -> Span {
        match self.pos.checked_sub(1).and_then(|i| self.tokens.get(i)) {
            Some(t) => Span::point(t.span.end),
            None => Span::point(0),
        }
    }

    fn advance(&mut self) -> &'t Token {
        let t = self.tok();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        t
    }

    fn at_op(&self, op: Op) -> bool {
        self.kind() == &TokenKind::Op(op)
    }

    fn at_kw(&self, kw: Keyword) -> bool {
        self.kind() == &TokenKind::Keyword(kw)
    }

    fn eat_op(&mut self, op: Op) -> bool {
        if self.at_op(op) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_kw(&mut self, kw: Keyword) -> bool {
        if self.at_kw(kw) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn unexpected(&self) -> Diagnostic {
        let t = self.tok();
        if let TokenKind::Keyword(kw) = t.kind {
            if kw.status() == crate::keywords::KeywordStatus::Reserved {
                return Diagnostic::new(Code::E0107)
                    .arg("w", kw.canonical())
                    .at(t.span);
            }
        }
        let written = self
            .text
            .get(t.span.start..t.span.end)
            .filter(|s| !s.is_empty() && !matches!(t.kind, TokenKind::Newline | TokenKind::Indent))
            .map(str::to_owned)
            .unwrap_or_else(|| t.kind.source_text());
        Diagnostic::new(Code::E0101).arg("tok", written).at(t.span)
    }

    fn expected(&self, what: &str) -> Diagnostic {
        Diagnostic::new(Code::E0102)
            .arg("x", what)
            .at(self.prev_end())
            .hint(Hint::InsertHere, vec![("x", what.to_owned())])
    }

    fn expect_op(&mut self, op: Op) -> PResult<Span> {
        if self.at_op(op) {
            Ok(self.advance().span)
        } else if matches!(self.kind(), TokenKind::Newline | TokenKind::Eof)
            || matches!(op, Op::Colon | Op::RParen | Op::RBracket | Op::RBrace)
        {
            Err(self.expected(op.as_str()))
        } else {
            Err(self.unexpected())
        }
    }

    fn expect_kw(&mut self, kw: Keyword) -> PResult<Span> {
        if self.at_kw(kw) {
            Ok(self.advance().span)
        } else {
            Err(self.expected(kw.canonical()))
        }
    }

    fn ident(&mut self) -> PResult<Ident> {
        match self.kind() {
            TokenKind::Name(n) => {
                let span = self.advance().span;
                Ok(Ident {
                    name: n.clone(),
                    span,
                })
            }
            TokenKind::Keyword(kw) => Err(Diagnostic::new(Code::E0107)
                .arg("w", kw.canonical())
                .at(self.span())),
            _ => Err(self.unexpected()),
        }
    }

    fn enter(&mut self) -> PResult<()> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(Diagnostic::new(Code::E0111).at(self.span()));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    // ------------------------------------------------------------ statements

    fn statement(&mut self, out: &mut Vec<Stmt>) -> PResult<()> {
        self.enter()?;
        let r = self.statement_inner(out);
        self.leave();
        r
    }

    fn statement_inner(&mut self, out: &mut Vec<Stmt>) -> PResult<()> {
        let start = self.span();
        let compound = match self.kind() {
            TokenKind::Keyword(Keyword::If) => Some(self.if_stmt()?),
            TokenKind::Keyword(Keyword::While) => Some(self.while_stmt()?),
            TokenKind::Keyword(Keyword::For) => Some(self.for_stmt()?),
            TokenKind::Keyword(Keyword::Try) => Some(self.try_stmt()?),
            TokenKind::Keyword(Keyword::With) => Some(self.with_stmt()?),
            TokenKind::Keyword(Keyword::Def) => Some(self.funcdef()?),
            TokenKind::Keyword(Keyword::Class) => Some(self.classdef()?),
            TokenKind::Indent => return Err(self.unexpected()),
            _ => None,
        };
        match compound {
            Some(kind) => {
                out.push(Stmt { kind, span: start });
                Ok(())
            }
            None => self.simple_stmts(out),
        }
    }

    fn simple_stmts(&mut self, out: &mut Vec<Stmt>) -> PResult<()> {
        loop {
            let start = self.span().start;
            let kind = self.simple_stmt()?;
            let end = self.prev_end().end;
            out.push(Stmt {
                kind,
                span: Span::new(start, end),
            });
            if self.eat_op(Op::Semicolon) {
                if matches!(self.kind(), TokenKind::Newline | TokenKind::Eof) {
                    break;
                }
                continue;
            }
            break;
        }
        match self.kind() {
            TokenKind::Newline => {
                self.pos += 1;
                Ok(())
            }
            TokenKind::Eof => Ok(()),
            _ => Err(self.unexpected()),
        }
    }

    fn simple_stmt(&mut self) -> PResult<StmtKind> {
        match self.kind() {
            TokenKind::Keyword(Keyword::Pass) => {
                self.pos += 1;
                Ok(StmtKind::Pass)
            }
            TokenKind::Keyword(Keyword::Break) => {
                self.pos += 1;
                Ok(StmtKind::Break)
            }
            TokenKind::Keyword(Keyword::Continue) => {
                self.pos += 1;
                Ok(StmtKind::Continue)
            }
            TokenKind::Keyword(Keyword::Return) => {
                self.pos += 1;
                let value = if self.at_stmt_end() {
                    None
                } else {
                    Some(self.expression_list()?)
                };
                Ok(StmtKind::Return(value))
            }
            TokenKind::Keyword(Keyword::Raise) => {
                self.pos += 1;
                let value = if self.at_stmt_end() {
                    None
                } else {
                    Some(self.expression()?)
                };
                Ok(StmtKind::Raise(value))
            }
            TokenKind::Keyword(Keyword::Del) => {
                self.pos += 1;
                let mut targets = Vec::new();
                loop {
                    let t = self.primary()?;
                    check_target(&t, true)?;
                    targets.push(t);
                    if !self.eat_op(Op::Comma) || self.at_stmt_end() {
                        break;
                    }
                }
                Ok(StmtKind::Del(targets))
            }
            TokenKind::Keyword(Keyword::Assert) => {
                self.pos += 1;
                let test = self.expression()?;
                let msg = if self.eat_op(Op::Comma) {
                    Some(self.expression()?)
                } else {
                    None
                };
                Ok(StmtKind::Assert { test, msg })
            }
            TokenKind::Keyword(kw @ (Keyword::Global | Keyword::Nonlocal)) => {
                let kw = *kw;
                self.pos += 1;
                let mut names = vec![self.ident()?];
                while self.eat_op(Op::Comma) {
                    names.push(self.ident()?);
                }
                Ok(if kw == Keyword::Global {
                    StmtKind::Global(names)
                } else {
                    StmtKind::Nonlocal(names)
                })
            }
            TokenKind::Keyword(Keyword::Import) => {
                self.pos += 1;
                let mut aliases = Vec::new();
                loop {
                    let path = self.dotted_name()?;
                    let alias = if self.eat_kw(Keyword::As) {
                        Some(self.ident()?)
                    } else {
                        None
                    };
                    aliases.push(ImportAlias { path, alias });
                    if !self.eat_op(Op::Comma) {
                        break;
                    }
                }
                Ok(StmtKind::Import(aliases))
            }
            TokenKind::Name(_) if self.is_from_import() => self.parse_from_import(),
            _ => self.expr_or_assign(),
        }
    }

    fn at_stmt_end(&self) -> bool {
        matches!(
            self.kind(),
            TokenKind::Newline | TokenKind::Eof | TokenKind::Op(Op::Semicolon)
        )
    }

    /// `a.b ਤੋਂ ਲਿਆਓ …`: a dotted name followed by `ਤੋਂ`.
    fn is_from_import(&self) -> bool {
        let mut i = 0;
        loop {
            if !matches!(self.peek_kind(i), TokenKind::Name(_)) {
                return false;
            }
            match self.peek_kind(i + 1) {
                TokenKind::Op(Op::Dot) => i += 2,
                TokenKind::Keyword(Keyword::From) => return true,
                _ => return false,
            }
        }
    }

    fn dotted_name(&mut self) -> PResult<Vec<Ident>> {
        let mut path = vec![self.ident()?];
        while self.eat_op(Op::Dot) {
            path.push(self.ident()?);
        }
        Ok(path)
    }

    fn parse_from_import(&mut self) -> PResult<StmtKind> {
        let module = self.dotted_name()?;
        self.expect_kw(Keyword::From)?;
        self.expect_kw(Keyword::Import)?;
        let paren = self.eat_op(Op::LParen);
        let mut names = Vec::new();
        loop {
            let name = self.ident()?;
            let alias = if self.eat_kw(Keyword::As) {
                Some(self.ident()?)
            } else {
                None
            };
            names.push((name, alias));
            if !self.eat_op(Op::Comma) {
                break;
            }
            if paren && self.at_op(Op::RParen) {
                break;
            }
        }
        if paren {
            self.expect_op(Op::RParen)?;
        }
        Ok(StmtKind::FromImport { module, names })
    }

    fn expr_or_assign(&mut self) -> PResult<StmtKind> {
        let first = self.expression_list()?;
        match self.kind() {
            TokenKind::Op(Op::Assign) => {
                check_target(&first, true)?;
                self.pos += 1;
                let value = self.expression_list()?;
                Ok(StmtKind::Assign {
                    target: first,
                    value,
                })
            }
            TokenKind::Op(op) if is_aug(*op) => {
                let op = bin_op(*op).unwrap_or(BinOp::Add);
                check_target(&first, false)?;
                if matches!(first.kind, ExprKind::Tuple(_) | ExprKind::List(_)) {
                    return Err(Diagnostic::new(Code::E0108).at(first.span));
                }
                self.pos += 1;
                let value = self.expression()?;
                Ok(StmtKind::AugAssign {
                    target: first,
                    op,
                    value,
                })
            }
            TokenKind::Op(Op::Colon) => {
                let ExprKind::Name(name) = &first.kind else {
                    return Err(self.unexpected());
                };
                let target = Ident {
                    name: name.clone(),
                    span: first.span,
                };
                self.pos += 1;
                let annotation = self.expression()?;
                let value = if self.eat_op(Op::Assign) {
                    Some(self.expression()?)
                } else {
                    None
                };
                Ok(StmtKind::AnnAssign {
                    target,
                    annotation,
                    value,
                })
            }
            _ => Ok(StmtKind::Expr(first)),
        }
    }

    fn block(&mut self) -> PResult<Vec<Stmt>> {
        self.expect_op(Op::Colon)?;
        let mut body = Vec::new();
        if matches!(self.kind(), TokenKind::Newline) {
            self.pos += 1;
            if !matches!(self.kind(), TokenKind::Indent) {
                return Err(Diagnostic::new(Code::E0104).at(self.span()));
            }
            self.pos += 1;
            while !matches!(self.kind(), TokenKind::Dedent | TokenKind::Eof) {
                self.statement(&mut body)?;
            }
            if matches!(self.kind(), TokenKind::Dedent) {
                self.pos += 1;
            }
        } else if matches!(self.kind(), TokenKind::Eof) {
            return Err(Diagnostic::new(Code::E0104).at(self.span()));
        } else {
            self.enter()?;
            let r = self.simple_stmts(&mut body);
            self.leave();
            r?;
        }
        Ok(body)
    }

    fn if_stmt(&mut self) -> PResult<StmtKind> {
        self.pos += 1;
        let test = self.expression()?;
        let body = self.block()?;
        let mut branches = vec![(test, body)];
        let mut orelse = None;
        while self.at_kw(Keyword::Else) {
            self.pos += 1;
            if self.eat_kw(Keyword::If) {
                let test = self.expression()?;
                let body = self.block()?;
                branches.push((test, body));
            } else {
                orelse = Some(self.block()?);
                break;
            }
        }
        Ok(StmtKind::If { branches, orelse })
    }

    fn while_stmt(&mut self) -> PResult<StmtKind> {
        self.pos += 1;
        let test = self.expression()?;
        let body = self.block()?;
        Ok(StmtKind::While { test, body })
    }

    fn for_stmt(&mut self) -> PResult<StmtKind> {
        self.pos += 1;
        let target = self.target_list()?;
        self.expect_kw(Keyword::In)?;
        let iter = self.expression_list()?;
        let body = self.block()?;
        Ok(StmtKind::For { target, iter, body })
    }

    /// `target {"," target}` for `ਹਰ`, stopping before `ਵਿੱਚ`.
    fn target_list(&mut self) -> PResult<Expr> {
        let first = self.primary()?;
        check_target(&first, true)?;
        if !self.at_op(Op::Comma) {
            return Ok(first);
        }
        let start = first.span;
        let mut items = vec![first];
        while self.eat_op(Op::Comma) {
            if self.at_kw(Keyword::In) {
                break;
            }
            let t = self.primary()?;
            check_target(&t, true)?;
            items.push(t);
        }
        let end = self.prev_end();
        Ok(Expr {
            kind: ExprKind::Tuple(items),
            span: start.to(end),
        })
    }

    fn try_stmt(&mut self) -> PResult<StmtKind> {
        self.pos += 1;
        let body = self.block()?;
        let mut handlers = Vec::new();
        while self.at_kw(Keyword::Except) {
            let span = self.advance().span;
            let (ty, name) = if self.at_op(Op::Colon) {
                (None, None)
            } else {
                let ty = self.expression()?;
                let name = if self.eat_kw(Keyword::As) {
                    Some(self.ident()?)
                } else {
                    None
                };
                (Some(ty), name)
            };
            let body = self.block()?;
            handlers.push(Handler {
                ty,
                name,
                body,
                span,
            });
        }
        let finally = if self.eat_kw(Keyword::Finally) {
            Some(self.block()?)
        } else {
            None
        };
        if handlers.is_empty() && finally.is_none() {
            return Err(self.expected(Keyword::Except.canonical()));
        }
        Ok(StmtKind::Try {
            body,
            handlers,
            finally,
        })
    }

    fn with_stmt(&mut self) -> PResult<StmtKind> {
        self.pos += 1;
        let context = self.expression()?;
        let target = if self.eat_kw(Keyword::As) {
            let t = self.primary()?;
            check_target(&t, true)?;
            Some(t)
        } else {
            None
        };
        let body = self.block()?;
        Ok(StmtKind::With {
            context,
            target,
            body,
        })
    }

    fn funcdef(&mut self) -> PResult<StmtKind> {
        self.pos += 1;
        let name = self.ident()?;
        self.expect_op(Op::LParen)?;
        let params = self.params(Op::RParen, true)?;
        self.expect_op(Op::RParen)?;
        let returns = if self.eat_op(Op::Arrow) {
            Some(self.expression()?)
        } else {
            None
        };
        let body = self.block()?;
        Ok(StmtKind::FunctionDef(Rc::new(FunctionDef {
            name,
            params,
            returns,
            body,
        })))
    }

    /// Parameters up to (not including) `end`. Lambdas take no annotations,
    /// because `:` ends their parameter list (DECISIONS D016).
    fn params(&mut self, end: Op, annotations: bool) -> PResult<Vec<Param>> {
        let mut params: Vec<Param> = Vec::new();
        while !self.at_op(end) {
            let name = self.ident()?;
            let annotation = if annotations && self.eat_op(Op::Colon) {
                Some(self.expression()?)
            } else {
                None
            };
            let default = if self.eat_op(Op::Assign) {
                Some(self.expression()?)
            } else {
                None
            };
            params.push(Param {
                name,
                annotation,
                default,
            });
            if !self.eat_op(Op::Comma) {
                break;
            }
        }
        Ok(params)
    }

    fn classdef(&mut self) -> PResult<StmtKind> {
        self.pos += 1;
        let name = self.ident()?;
        let base = if self.eat_op(Op::LParen) {
            let b = self.expression()?;
            self.expect_op(Op::RParen)?;
            Some(b)
        } else {
            None
        };
        let body = self.block()?;
        Ok(StmtKind::ClassDef { name, base, body })
    }

    // ------------------------------------------------------------ expressions

    /// `expression { "," expression } [","]`: a tuple if there is a comma.
    fn expression_list(&mut self) -> PResult<Expr> {
        let first = self.expression()?;
        if !self.at_op(Op::Comma) {
            return Ok(first);
        }
        let start = first.span;
        let mut items = vec![first];
        while self.eat_op(Op::Comma) {
            if !self.starts_expression() {
                break;
            }
            items.push(self.expression()?);
        }
        Ok(Expr {
            kind: ExprKind::Tuple(items),
            span: start.to(self.prev_end()),
        })
    }

    fn starts_expression(&self) -> bool {
        match self.kind() {
            TokenKind::Name(_) | TokenKind::Int(_) | TokenKind::Float(_) | TokenKind::Str(_) => {
                true
            }
            TokenKind::Keyword(k) => matches!(
                k,
                Keyword::True | Keyword::False | Keyword::None | Keyword::Not | Keyword::Lambda
            ),
            TokenKind::Op(op) => matches!(
                op,
                Op::LParen | Op::LBracket | Op::LBrace | Op::Minus | Op::Plus | Op::Tilde
            ),
            _ => false,
        }
    }

    fn expression(&mut self) -> PResult<Expr> {
        self.enter()?;
        let r = self.expression_inner();
        self.leave();
        r
    }

    fn expression_inner(&mut self) -> PResult<Expr> {
        if self.at_kw(Keyword::Lambda) {
            let start = self.advance().span;
            let params = self.params(Op::Colon, false)?;
            self.expect_op(Op::Colon)?;
            let body = self.expression()?;
            let span = start.to(body.span);
            return Ok(Expr {
                kind: ExprKind::Lambda(Rc::new(LambdaDef { params, body })),
                span,
            });
        }
        let body = self.or_expr()?;
        if self.at_kw(Keyword::If) {
            self.pos += 1;
            let test = self.or_expr()?;
            self.expect_kw(Keyword::Else)?;
            let orelse = self.expression()?;
            let span = body.span.to(orelse.span);
            return Ok(Expr {
                kind: ExprKind::IfExp {
                    test: Box::new(test),
                    body: Box::new(body),
                    orelse: Box::new(orelse),
                },
                span,
            });
        }
        Ok(body)
    }

    fn or_expr(&mut self) -> PResult<Expr> {
        let mut left = self.and_expr()?;
        while self.eat_kw(Keyword::Or) {
            let right = self.and_expr()?;
            left = bool_expr(BoolOp::Or, left, right);
        }
        Ok(left)
    }

    fn and_expr(&mut self) -> PResult<Expr> {
        let mut left = self.not_expr()?;
        while self.eat_kw(Keyword::And) {
            let right = self.not_expr()?;
            left = bool_expr(BoolOp::And, left, right);
        }
        Ok(left)
    }

    fn not_expr(&mut self) -> PResult<Expr> {
        if self.at_kw(Keyword::Not) {
            let start = self.advance().span;
            self.enter()?;
            let operand = self.not_expr();
            self.leave();
            let operand = operand?;
            let span = start.to(operand.span);
            return Ok(Expr {
                kind: ExprKind::Unary {
                    op: UnaryOp::Not,
                    operand: Box::new(operand),
                },
                span,
            });
        }
        self.comparison()
    }

    fn comp_op(&self) -> Option<CmpOp> {
        Some(match self.kind() {
            TokenKind::Op(Op::EqEq) => CmpOp::Eq,
            TokenKind::Op(Op::NotEq) => CmpOp::NotEq,
            TokenKind::Op(Op::Lt) => CmpOp::Lt,
            TokenKind::Op(Op::Gt) => CmpOp::Gt,
            TokenKind::Op(Op::LtEq) => CmpOp::LtEq,
            TokenKind::Op(Op::GtEq) => CmpOp::GtEq,
            TokenKind::Keyword(Keyword::In) => CmpOp::In,
            TokenKind::Keyword(Keyword::NotIn) => CmpOp::NotIn,
            TokenKind::Keyword(Keyword::Is) => CmpOp::Is,
            TokenKind::Keyword(Keyword::IsNot) => CmpOp::IsNot,
            _ => return None,
        })
    }

    fn comparison(&mut self) -> PResult<Expr> {
        let left = self.binary(1)?;
        let mut rest = Vec::new();
        while let Some(op) = self.comp_op() {
            self.pos += 1;
            rest.push((op, self.binary(1)?));
        }
        if rest.is_empty() {
            return Ok(left);
        }
        let end = rest.last().map(|(_, e)| e.span).unwrap_or(left.span);
        let span = left.span.to(end);
        Ok(Expr {
            kind: ExprKind::Compare {
                left: Box::new(left),
                rest,
            },
            span,
        })
    }

    /// Precedence climbing for `bit_or` … `term` (all left-associative).
    fn binary(&mut self, min: u8) -> PResult<Expr> {
        let mut left = self.factor()?;
        while let TokenKind::Op(op) = self.kind() {
            let Some(power) = binary_power(*op) else {
                break;
            };
            if power < min {
                break;
            }
            let op = bin_op(*op).unwrap_or(BinOp::Add);
            self.pos += 1;
            self.enter()?;
            let right = self.binary(power + 1);
            self.leave();
            let right = right?;
            let span = left.span.to(right.span);
            left = Expr {
                kind: ExprKind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                span,
            };
        }
        Ok(left)
    }

    fn factor(&mut self) -> PResult<Expr> {
        let op = match self.kind() {
            TokenKind::Op(Op::Minus) => UnaryOp::Neg,
            TokenKind::Op(Op::Plus) => UnaryOp::Pos,
            TokenKind::Op(Op::Tilde) => UnaryOp::Invert,
            _ => return self.power(),
        };
        let start = self.advance().span;
        self.enter()?;
        let operand = self.factor();
        self.leave();
        let operand = operand?;
        let span = start.to(operand.span);
        Ok(Expr {
            kind: ExprKind::Unary {
                op,
                operand: Box::new(operand),
            },
            span,
        })
    }

    fn power(&mut self) -> PResult<Expr> {
        let base = self.primary()?;
        if self.eat_op(Op::DoubleStar) {
            self.enter()?;
            let exp = self.factor();
            self.leave();
            let exp = exp?;
            let span = base.span.to(exp.span);
            return Ok(Expr {
                kind: ExprKind::Binary {
                    op: BinOp::Pow,
                    left: Box::new(base),
                    right: Box::new(exp),
                },
                span,
            });
        }
        Ok(base)
    }

    fn primary(&mut self) -> PResult<Expr> {
        let mut e = self.atom()?;
        loop {
            match self.kind() {
                TokenKind::Op(Op::Dot) => {
                    self.pos += 1;
                    let attr = self.ident()?;
                    let span = e.span.to(attr.span);
                    e = Expr {
                        kind: ExprKind::Attribute {
                            value: Box::new(e),
                            attr,
                        },
                        span,
                    };
                }
                TokenKind::Op(Op::LParen) => {
                    self.pos += 1;
                    let (args, kwargs) = self.arguments()?;
                    let end = self.expect_op(Op::RParen)?;
                    let span = e.span.to(end);
                    e = Expr {
                        kind: ExprKind::Call {
                            func: Box::new(e),
                            args,
                            kwargs,
                        },
                        span,
                    };
                }
                TokenKind::Op(Op::LBracket) => {
                    self.pos += 1;
                    let index = self.subscript()?;
                    let end = self.expect_op(Op::RBracket)?;
                    let span = e.span.to(end);
                    e = Expr {
                        kind: ExprKind::Subscript {
                            value: Box::new(e),
                            index: Box::new(index),
                        },
                        span,
                    };
                }
                _ => return Ok(e),
            }
        }
    }

    fn arguments(&mut self) -> PResult<Arguments> {
        let mut args = Vec::new();
        let mut kwargs: Vec<(Ident, Expr)> = Vec::new();
        while !self.at_op(Op::RParen) {
            let is_kw = matches!(self.kind(), TokenKind::Name(_))
                && self.peek_kind(1) == &TokenKind::Op(Op::Assign);
            if is_kw {
                let name = self.ident()?;
                self.pos += 1;
                let value = self.expression()?;
                kwargs.push((name, value));
            } else {
                if !kwargs.is_empty() {
                    return Err(self.unexpected());
                }
                args.push(self.expression()?);
            }
            if !self.eat_op(Op::Comma) {
                break;
            }
        }
        Ok((args, kwargs))
    }

    fn subscript(&mut self) -> PResult<Expr> {
        let start = self.span();
        let lower = if self.at_op(Op::Colon) {
            None
        } else {
            let e = self.expression()?;
            if !self.at_op(Op::Colon) {
                return Ok(e);
            }
            Some(Box::new(e))
        };
        self.expect_op(Op::Colon)?;
        let upper = if self.at_op(Op::Colon) || self.at_op(Op::RBracket) {
            None
        } else {
            Some(Box::new(self.expression()?))
        };
        let step = if self.eat_op(Op::Colon) && !self.at_op(Op::RBracket) {
            Some(Box::new(self.expression()?))
        } else {
            None
        };
        Ok(Expr {
            kind: ExprKind::Slice { lower, upper, step },
            span: start.to(self.prev_end()),
        })
    }

    fn atom(&mut self) -> PResult<Expr> {
        let t = self.tok();
        let span = t.span;
        let simple = |kind| Ok(Expr { kind, span });
        match &t.kind {
            TokenKind::Name(n) => {
                self.pos += 1;
                simple(ExprKind::Name(n.clone()))
            }
            TokenKind::Int(i) => {
                self.pos += 1;
                simple(ExprKind::Int(i.clone()))
            }
            TokenKind::Float(f) => {
                self.pos += 1;
                simple(ExprKind::Float(f.clone()))
            }
            TokenKind::Str(_) => {
                let mut text = String::new();
                let mut end = span;
                while let TokenKind::Str(s) = self.kind() {
                    text.push_str(s);
                    end = self.advance().span;
                }
                Ok(Expr {
                    kind: ExprKind::Str(text),
                    span: span.to(end),
                })
            }
            TokenKind::Keyword(Keyword::True) => {
                self.pos += 1;
                simple(ExprKind::True)
            }
            TokenKind::Keyword(Keyword::False) => {
                self.pos += 1;
                simple(ExprKind::False)
            }
            TokenKind::Keyword(Keyword::None) => {
                self.pos += 1;
                simple(ExprKind::None)
            }
            TokenKind::Op(Op::LParen) => {
                self.pos += 1;
                if self.at_op(Op::RParen) {
                    let end = self.advance().span;
                    return Ok(Expr {
                        kind: ExprKind::Tuple(Vec::new()),
                        span: span.to(end),
                    });
                }
                self.enter()?;
                let inner = self.expression_list();
                self.leave();
                let mut inner = inner?;
                let end = self.expect_op(Op::RParen)?;
                // A parenthesized tuple's span includes the parentheses.
                if matches!(inner.kind, ExprKind::Tuple(_)) {
                    inner.span = span.to(end);
                }
                Ok(inner)
            }
            TokenKind::Op(Op::LBracket) => {
                self.pos += 1;
                self.enter()?;
                let items = self.items(Op::RBracket);
                self.leave();
                let items = items?;
                let end = self.expect_op(Op::RBracket)?;
                Ok(Expr {
                    kind: ExprKind::List(items),
                    span: span.to(end),
                })
            }
            TokenKind::Op(Op::LBrace) => {
                self.pos += 1;
                self.enter()?;
                let r = self.dict_or_set(span);
                self.leave();
                r
            }
            TokenKind::Keyword(kw)
                if !matches!(kw, Keyword::Not | Keyword::Lambda) && !self.keyword_can_follow() =>
            {
                Err(Diagnostic::new(Code::E0107)
                    .arg("w", kw.canonical())
                    .at(span))
            }
            _ => Err(self.unexpected()),
        }
    }

    /// Whether the keyword at the current position is a statement keyword
    /// that simply cannot start an expression (reported as E0101) rather
    /// than a word used as a name (E0107).
    fn keyword_can_follow(&self) -> bool {
        matches!(
            self.kind(),
            TokenKind::Keyword(
                Keyword::Else
                    | Keyword::In
                    | Keyword::NotIn
                    | Keyword::Is
                    | Keyword::IsNot
                    | Keyword::And
                    | Keyword::Or
                    | Keyword::If
                    | Keyword::As
                    | Keyword::From
            )
        )
    }

    /// Comma-separated expressions up to `end`.
    fn items(&mut self, end: Op) -> PResult<Vec<Expr>> {
        let mut items = Vec::new();
        while !self.at_op(end) {
            items.push(self.expression()?);
            if !self.eat_op(Op::Comma) {
                break;
            }
        }
        Ok(items)
    }

    fn dict_or_set(&mut self, start: Span) -> PResult<Expr> {
        if self.at_op(Op::RBrace) {
            let end = self.advance().span;
            return Ok(Expr {
                kind: ExprKind::Dict(Vec::new()),
                span: start.to(end),
            });
        }
        let first = self.expression()?;
        if self.eat_op(Op::Colon) {
            let value = self.expression()?;
            let mut pairs = vec![(first, value)];
            while self.eat_op(Op::Comma) {
                if self.at_op(Op::RBrace) {
                    break;
                }
                let k = self.expression()?;
                self.expect_op(Op::Colon)?;
                let v = self.expression()?;
                pairs.push((k, v));
            }
            let end = self.expect_op(Op::RBrace)?;
            return Ok(Expr {
                kind: ExprKind::Dict(pairs),
                span: start.to(end),
            });
        }
        let mut items = vec![first];
        while self.eat_op(Op::Comma) {
            if self.at_op(Op::RBrace) {
                break;
            }
            items.push(self.expression()?);
        }
        let end = self.expect_op(Op::RBrace)?;
        Ok(Expr {
            kind: ExprKind::Set(items),
            span: start.to(end),
        })
    }
}

fn bool_expr(op: BoolOp, left: Expr, right: Expr) -> Expr {
    let span = left.span.to(right.span);
    Expr {
        kind: ExprKind::Bool {
            op,
            left: Box::new(left),
            right: Box::new(right),
        },
        span,
    }
}

/// E0108 unless `e` can be assigned to. Tuples and lists of targets are
/// allowed when `allow_unpack`.
fn check_target(e: &Expr, allow_unpack: bool) -> PResult<()> {
    match &e.kind {
        ExprKind::Name(_) | ExprKind::Attribute { .. } | ExprKind::Subscript { .. } => Ok(()),
        ExprKind::Tuple(items) | ExprKind::List(items) if allow_unpack && !items.is_empty() => {
            items.iter().try_for_each(|i| check_target(i, true))
        }
        _ => Err(Diagnostic::new(Code::E0108).at(e.span)),
    }
}
