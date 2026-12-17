//! Tokens produced by the lexer.

use crate::keywords::Keyword;
use sapp_diag::Span;

/// Operators and delimiters (SPEC §3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Op {
    Plus,
    Minus,
    Star,
    Slash,
    DoubleSlash,
    Percent,
    DoubleStar,
    EqEq,
    NotEq,
    Lt,
    Gt,
    LtEq,
    GtEq,
    Assign,
    PlusEq,
    MinusEq,
    StarEq,
    SlashEq,
    DoubleSlashEq,
    PercentEq,
    DoubleStarEq,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Shl,
    Shr,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Dot,
    Semicolon,
    Arrow,
}

impl Op {
    /// Every operator, longest spelling first (the lexer matches greedily).
    pub const BY_LENGTH: &'static [Op] = &[
        Op::DoubleSlashEq,
        Op::DoubleStarEq,
        Op::DoubleSlash,
        Op::DoubleStar,
        Op::EqEq,
        Op::NotEq,
        Op::LtEq,
        Op::GtEq,
        Op::PlusEq,
        Op::MinusEq,
        Op::StarEq,
        Op::SlashEq,
        Op::PercentEq,
        Op::Shl,
        Op::Shr,
        Op::Arrow,
        Op::Plus,
        Op::Minus,
        Op::Star,
        Op::Slash,
        Op::Percent,
        Op::Lt,
        Op::Gt,
        Op::Assign,
        Op::Amp,
        Op::Pipe,
        Op::Caret,
        Op::Tilde,
        Op::LParen,
        Op::RParen,
        Op::LBracket,
        Op::RBracket,
        Op::LBrace,
        Op::RBrace,
        Op::Comma,
        Op::Colon,
        Op::Dot,
        Op::Semicolon,
    ];

    /// Source spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Op::Plus => "+",
            Op::Minus => "-",
            Op::Star => "*",
            Op::Slash => "/",
            Op::DoubleSlash => "//",
            Op::Percent => "%",
            Op::DoubleStar => "**",
            Op::EqEq => "==",
            Op::NotEq => "!=",
            Op::Lt => "<",
            Op::Gt => ">",
            Op::LtEq => "<=",
            Op::GtEq => ">=",
            Op::Assign => "=",
            Op::PlusEq => "+=",
            Op::MinusEq => "-=",
            Op::StarEq => "*=",
            Op::SlashEq => "/=",
            Op::DoubleSlashEq => "//=",
            Op::PercentEq => "%=",
            Op::DoubleStarEq => "**=",
            Op::Amp => "&",
            Op::Pipe => "|",
            Op::Caret => "^",
            Op::Tilde => "~",
            Op::Shl => "<<",
            Op::Shr => ">>",
            Op::LParen => "(",
            Op::RParen => ")",
            Op::LBracket => "[",
            Op::RBracket => "]",
            Op::LBrace => "{",
            Op::RBrace => "}",
            Op::Comma => ",",
            Op::Colon => ":",
            Op::Dot => ".",
            Op::Semicolon => ";",
            Op::Arrow => "->",
        }
    }
}

/// What a token is.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// Identifier (NFC, not folded).
    Name(String),
    /// Keyword, including phrase keywords and reserved keywords.
    Keyword(Keyword),
    /// Integer literal: ASCII digits, no separators.
    Int(String),
    /// Float literal: ASCII digits and one `.`, no separators.
    Float(String),
    /// Text literal, escapes processed.
    Str(String),
    /// Operator or delimiter.
    Op(Op),
    /// End of a logical line.
    Newline,
    /// Indentation increased.
    Indent,
    /// Indentation decreased.
    Dedent,
    /// End of file.
    Eof,
    /// A comment, without `#` (only from `lex_with_comments`).
    Comment(String),
}

/// A token with its location in the normalized text.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    /// What it is.
    pub kind: TokenKind,
    /// Where it is.
    pub span: Span,
}

impl TokenKind {
    /// Short display used in `.tokens` files and `sapp tokens`.
    pub fn describe(&self) -> String {
        match self {
            TokenKind::Name(n) => format!("Name {n}"),
            TokenKind::Keyword(k) => format!("Keyword {} {}", k.id(), k.canonical()),
            TokenKind::Int(i) => format!("Int {i}"),
            TokenKind::Float(f) => format!("Float {f}"),
            TokenKind::Str(s) => format!("Str {}", quote_text(s)),
            TokenKind::Op(o) => format!("Op {}", o.as_str()),
            TokenKind::Newline => "Newline".to_owned(),
            TokenKind::Indent => "Indent".to_owned(),
            TokenKind::Dedent => "Dedent".to_owned(),
            TokenKind::Eof => "Eof".to_owned(),
            TokenKind::Comment(c) => format!("Comment {}", quote_text(c)),
        }
    }

    /// How the token is written in source, for "unexpected X" messages.
    pub fn source_text(&self) -> String {
        match self {
            TokenKind::Name(n) => n.clone(),
            TokenKind::Keyword(k) => k.canonical().to_owned(),
            TokenKind::Int(i) | TokenKind::Float(i) => i.clone(),
            TokenKind::Str(s) => quote_text(s),
            TokenKind::Op(o) => o.as_str().to_owned(),
            TokenKind::Newline => "↵".to_owned(),
            TokenKind::Indent => "⇥".to_owned(),
            TokenKind::Dedent => "⇤".to_owned(),
            TokenKind::Eof => "∎".to_owned(),
            TokenKind::Comment(c) => format!("#{c}"),
        }
    }
}

/// Quotes text for display: escapes `"`, `\\` and control characters only,
/// so Gurmukhi (including vowel signs) stays readable.
pub fn quote_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || matches!(c, '\u{200C}' | '\u{200D}' | '\u{FEFF}') => {
                out.push_str(&format!("\\u{{{:X}}}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
