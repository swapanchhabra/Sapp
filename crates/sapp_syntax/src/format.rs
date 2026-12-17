//! The formatter (`sapp fmt`): rewrites keywords in their canonical
//! spelling, indents with 4 spaces, normalizes spacing, and keeps comments,
//! blank lines (at most two) and line breaks inside brackets.
//!
//! It works on the token stream, not the syntax tree, so nothing the tree
//! does not keep (comments, digit systems, quote style) is lost.

use crate::lexer::lex_with_comments;
use crate::source::SourceFile;
use crate::token::{Op, Token, TokenKind};
use sapp_diag::Diagnostic;

const INDENT: &str = "    ";

/// Formats a file. Fails only if the file does not lex.
pub fn format_source(source: &SourceFile) -> Result<String, Diagnostic> {
    let tokens = lex_with_comments(source)?;
    let mut f = Formatter {
        source,
        out: String::new(),
        level: 0,
        line: Vec::new(),
        pending_comments: Vec::new(),
        last_line_end: None,
    };
    for t in &tokens {
        f.token(t);
    }
    f.flush_comments();
    let mut out = f.out;
    while out.ends_with("\n\n") {
        out.pop();
    }
    if out == "\n" {
        out.clear();
    }
    Ok(out)
}

struct Formatter<'a> {
    source: &'a SourceFile,
    out: String,
    level: usize,
    /// Tokens of the current logical line (comments included).
    line: Vec<&'a Token>,
    /// Comment lines waiting for the indentation of the next statement.
    pending_comments: Vec<&'a Token>,
    /// Original line number where the last emitted line ended.
    last_line_end: Option<usize>,
}

impl<'a> Formatter<'a> {
    fn line_of(&self, t: &Token) -> usize {
        self.source.line_of(t.span.start)
    }

    fn end_line_of(&self, t: &Token) -> usize {
        self.source
            .line_of(t.span.end.saturating_sub(1).max(t.span.start))
    }

    fn token(&mut self, t: &'a Token) {
        match &t.kind {
            TokenKind::Indent => self.level += 1,
            TokenKind::Dedent => self.level = self.level.saturating_sub(1),
            TokenKind::Newline => self.emit_line(),
            TokenKind::Eof => {}
            TokenKind::Comment(_) if self.line.is_empty() => self.pending_comments.push(t),
            _ => self.line.push(t),
        }
    }

    /// Blank lines to keep before something starting on `line`.
    fn blank_lines(&mut self, line: usize) {
        if let Some(prev) = self.last_line_end {
            let gap = line.saturating_sub(prev + 1).min(2);
            for _ in 0..gap {
                self.out.push('\n');
            }
        }
    }

    fn flush_comments(&mut self) {
        let comments = std::mem::take(&mut self.pending_comments);
        for c in comments {
            let line = self.line_of(c);
            self.blank_lines(line);
            self.out.push_str(&INDENT.repeat(self.level));
            self.out.push_str(&comment_text(c));
            self.out.push('\n');
            self.last_line_end = Some(line);
        }
    }

    fn emit_line(&mut self) {
        let tokens = std::mem::take(&mut self.line);
        let Some(first) = tokens.first() else {
            return;
        };
        self.flush_comments();
        let first_line = self.line_of(first);
        self.blank_lines(first_line);
        let base = self.level;
        self.out.push_str(&INDENT.repeat(base));
        let mut brackets: Vec<Bracket> = Vec::new();
        let mut prev: Option<&Token> = None;
        let mut prev_line = first_line;
        let mut force_break = false;
        let mut prev_unary = false;
        for &t in &tokens {
            let unary = matches!(t.kind, TokenKind::Op(Op::Minus | Op::Plus | Op::Tilde))
                && prev.is_none_or(|p| is_unary_context(&p.kind));
            let t_line = self.line_of(t);
            let closing = matches!(
                t.kind,
                TokenKind::Op(Op::RParen | Op::RBracket | Op::RBrace)
            );
            if !brackets.is_empty() && (t_line > prev_line || force_break) {
                let depth = if closing {
                    brackets.len() - 1
                } else {
                    brackets.len()
                };
                trim_end(&mut self.out);
                self.out.push('\n');
                self.out.push_str(&INDENT.repeat(base + depth));
            } else if let Some(p) = prev {
                if space_between(p, t, &brackets, prev_unary) {
                    self.out.push(' ');
                }
            }
            force_break = false;
            match &t.kind {
                TokenKind::Op(Op::LParen | Op::LBracket | Op::LBrace) => {
                    let kind = match (&t.kind, prev.map(|p| &p.kind)) {
                        (TokenKind::Op(Op::LBracket), Some(k)) if ends_operand(k) => {
                            Bracket::Subscript
                        }
                        (TokenKind::Op(Op::LParen), Some(k)) if ends_operand(k) => Bracket::Call,
                        (TokenKind::Op(Op::LParen), _) => Bracket::Paren,
                        _ => Bracket::Display,
                    };
                    brackets.push(kind);
                }
                TokenKind::Op(Op::RParen | Op::RBracket | Op::RBrace) => {
                    brackets.pop();
                }
                _ => {}
            }
            self.out.push_str(&self.text(t));
            if matches!(t.kind, TokenKind::Comment(_)) {
                force_break = true;
            }
            prev_line = self.end_line_of(t);
            prev = Some(t);
            prev_unary = unary;
        }
        trim_end(&mut self.out);
        self.out.push('\n');
        self.last_line_end = Some(prev_line);
    }

    /// How a token is written: keywords canonically, everything else as in
    /// the (NFC) source.
    fn text(&self, t: &Token) -> String {
        match &t.kind {
            TokenKind::Keyword(k) => k.canonical().to_owned(),
            TokenKind::Op(o) => o.as_str().to_owned(),
            TokenKind::Comment(_) => comment_text(t),
            _ => self
                .source
                .text()
                .get(t.span.start..t.span.end)
                .unwrap_or_default()
                .to_owned(),
        }
    }
}

fn comment_text(t: &Token) -> String {
    match &t.kind {
        TokenKind::Comment(c) if c.is_empty() => "#".to_owned(),
        TokenKind::Comment(c) if c.starts_with(' ') || c.starts_with('!') => format!("#{c}"),
        TokenKind::Comment(c) => format!("# {c}"),
        _ => String::new(),
    }
}

fn trim_end(s: &mut String) {
    while s.ends_with(' ') {
        s.pop();
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bracket {
    /// `f(…)`
    Call,
    /// `(…)` grouping or tuple
    Paren,
    /// `x[…]`
    Subscript,
    /// `[…]` list or `{…}` dict/set
    Display,
}

/// Whether a token can end an operand (so `(`/`[` after it is a call or subscript).
fn ends_operand(k: &TokenKind) -> bool {
    matches!(
        k,
        TokenKind::Name(_)
            | TokenKind::Str(_)
            | TokenKind::Int(_)
            | TokenKind::Float(_)
            | TokenKind::Op(Op::RParen | Op::RBracket | Op::RBrace)
    ) || matches!(
        k,
        TokenKind::Keyword(kw) if matches!(
            kw,
            crate::keywords::Keyword::True | crate::keywords::Keyword::False | crate::keywords::Keyword::None
        )
    )
}

/// Whether `-`, `+`, `~` after `prev` is a unary operator.
fn is_unary_context(prev: &TokenKind) -> bool {
    !ends_operand(prev)
}

fn space_between(prev: &Token, cur: &Token, brackets: &[Bracket], prev_unary: bool) -> bool {
    use TokenKind::Op as O;
    let innermost = brackets.last().copied();
    match (&prev.kind, &cur.kind) {
        (_, TokenKind::Comment(_)) => true,
        (_, O(Op::Comma | Op::Semicolon | Op::RParen | Op::RBracket | Op::RBrace | Op::Dot)) => {
            false
        }
        (_, O(Op::Colon)) => false,
        (O(Op::LParen | Op::LBracket | Op::LBrace | Op::Dot), _) => false,
        (O(Op::Colon), _) => innermost != Some(Bracket::Subscript),
        (O(Op::Comma | Op::Semicolon), _) => true,
        (p, O(Op::LParen | Op::LBracket)) if ends_operand(p) => false,
        (_, O(Op::Assign)) | (O(Op::Assign), _) => {
            !matches!(innermost, Some(Bracket::Call | Bracket::Paren))
        }
        (O(Op::Minus | Op::Plus | Op::Tilde), _) => !prev_unary,
        _ => true,
    }
}

/// Formats and also reports whether the text changed.
pub fn needs_formatting(source: &SourceFile) -> Result<bool, Diagnostic> {
    Ok(format_source(source)? != source.original())
}
