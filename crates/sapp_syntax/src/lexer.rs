//! The lexer (SPEC §2–3): identifiers, keywords with nukta folding and
//! phrase keywords, numbers in both digit systems, text literals, operators,
//! comments, INDENT/DEDENT and implicit line joining inside brackets.
//!
//! The lexer stops at the first error (error recovery comes later).

use crate::keywords::{self, Reserved};
use crate::source::SourceFile;
use crate::token::{Op, Token, TokenKind};
use sapp_diag::{Code, Diagnostic, Hint, Span};

const ZWNJ: char = '\u{200C}';
const ZWJ: char = '\u{200D}';

/// Lexes a whole file.
pub fn lex(source: &SourceFile) -> Result<Vec<Token>, Diagnostic> {
    Lexer::new(source.text()).run()
}

/// Lexes text directly (used by tests and fuzzing).
pub fn lex_str(text: &str) -> Result<Vec<Token>, Diagnostic> {
    Lexer::new(text).run()
}

/// Lexes a file keeping comments as [`TokenKind::Comment`] tokens (for the
/// formatter). The parser does not accept comment tokens.
pub fn lex_with_comments(source: &SourceFile) -> Result<Vec<Token>, Diagnostic> {
    let mut l = Lexer::new(source.text());
    l.keep_comments = true;
    l.run()
}

/// Value of an ASCII or Gurmukhi digit, with whether it is Gurmukhi.
fn digit(c: char) -> Option<(u32, bool)> {
    match c {
        '0'..='9' => Some((c as u32 - '0' as u32, false)),
        '\u{0A66}'..='\u{0A6F}' => Some((c as u32 - 0x0A66, true)),
        _ => None,
    }
}

fn is_word_start(c: char) -> bool {
    c == '_' || unicode_ident::is_xid_start(c)
}

fn is_word_continue(c: char) -> bool {
    unicode_ident::is_xid_continue(c) && !matches!(c, ZWJ | ZWNJ)
}

/// How a character is shown inside a message: itself if visible, else `u{XXXX}`.
pub fn show_char(c: char) -> String {
    if c.is_control() || c.is_whitespace() || matches!(c, ZWJ | ZWNJ | '\u{FEFF}') {
        format!("u{{{:X}}}", c as u32)
    } else {
        c.to_string()
    }
}

struct Lexer<'a> {
    text: &'a str,
    pos: usize,
    tokens: Vec<Token>,
    indents: Vec<usize>,
    brackets: Vec<(Op, Span)>,
    at_line_start: bool,
    keep_comments: bool,
}

impl<'a> Lexer<'a> {
    fn new(text: &'a str) -> Lexer<'a> {
        Lexer {
            text,
            pos: 0,
            tokens: Vec::new(),
            indents: vec![0],
            brackets: Vec::new(),
            at_line_start: true,
            keep_comments: false,
        }
    }

    fn rest(&self) -> &'a str {
        self.text.get(self.pos..).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.rest().chars().nth(n)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn push(&mut self, kind: TokenKind, start: usize) {
        self.tokens.push(Token {
            kind,
            span: Span::new(start, self.pos),
        });
    }

    /// Whether the current logical line already produced a token.
    fn line_has_tokens(&self) -> bool {
        self.tokens
            .iter()
            .rev()
            .find(|t| !matches!(t.kind, TokenKind::Comment(_)))
            .is_some_and(|t| {
                !matches!(
                    t.kind,
                    TokenKind::Newline | TokenKind::Indent | TokenKind::Dedent
                )
            })
    }

    fn run(mut self) -> Result<Vec<Token>, Diagnostic> {
        loop {
            if self.at_line_start && self.brackets.is_empty() {
                self.indentation()?;
            }
            let Some(c) = self.peek() else { break };
            let start = self.pos;
            match c {
                ' ' | '\t' | '\u{000C}' => {
                    self.bump();
                }
                '\n' => {
                    self.bump();
                    self.end_line(start);
                }
                '\r' if self.peek_at(1) == Some('\n') => {
                    self.pos += 2;
                    self.end_line(start);
                }
                '#' => self.skip_comment(),
                '"' | '\'' => self.string(c)?,
                _ if digit(c).is_some() => self.number()?,
                _ if is_word_start(c) => self.word()?,
                _ => self.operator(c)?,
            }
        }
        self.finish()
    }

    fn end_line(&mut self, start: usize) {
        if self.brackets.is_empty() {
            if self.line_has_tokens() {
                self.tokens.push(Token {
                    kind: TokenKind::Newline,
                    span: Span::new(start, start + 1),
                });
            }
            self.at_line_start = true;
        }
    }

    fn skip_comment(&mut self) {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c == '\n' || (c == '\r' && self.peek_at(1) == Some('\n')) {
                break;
            }
            self.bump();
        }
        if self.keep_comments {
            let text = self.text.get(start..self.pos).unwrap_or_default();
            let text = text.strip_prefix('#').unwrap_or(text).trim_end().to_owned();
            self.tokens.push(Token {
                kind: TokenKind::Comment(text),
                span: Span::new(start, self.pos),
            });
        }
    }

    /// Handles leading whitespace of a line: skips blank and comment-only
    /// lines, then emits INDENT/DEDENT.
    fn indentation(&mut self) -> Result<(), Diagnostic> {
        loop {
            let line_start = self.pos;
            let mut width = 0;
            let mut tab = None;
            while let Some(c) = self.peek() {
                match c {
                    ' ' => width += 1,
                    '\t' => {
                        tab.get_or_insert(self.pos);
                    }
                    '\u{000C}' => {}
                    _ => break,
                }
                self.bump();
            }
            match self.peek() {
                None => return Ok(()),
                Some('\n') => {
                    self.bump();
                    continue;
                }
                Some('\r') if self.peek_at(1) == Some('\n') => {
                    self.pos += 2;
                    continue;
                }
                Some('#') => {
                    self.skip_comment();
                    continue;
                }
                Some(_) => {}
            }
            if let Some(t) = tab {
                return Err(Diagnostic::new(Code::E0003).at(Span::new(t, t + 1)));
            }
            self.at_line_start = false;
            let top = self.indents.last().copied().unwrap_or(0);
            if width > top {
                self.indents.push(width);
                self.tokens.push(Token {
                    kind: TokenKind::Indent,
                    span: Span::new(line_start, self.pos),
                });
            } else if width < top {
                while self.indents.last().is_some_and(|&w| w > width) {
                    self.indents.pop();
                    self.tokens.push(Token {
                        kind: TokenKind::Dedent,
                        span: Span::point(self.pos),
                    });
                }
                if self.indents.last().copied().unwrap_or(0) != width {
                    return Err(Diagnostic::new(Code::E0004).at(Span::new(line_start, self.pos)));
                }
            }
            return Ok(());
        }
    }

    fn finish(mut self) -> Result<Vec<Token>, Diagnostic> {
        if let Some(&(open, span)) = self.brackets.last() {
            let close = closer(open).as_str();
            return Err(Diagnostic::new(Code::E0109)
                .arg("b", close)
                .at(span)
                .hint(Hint::OpenedHere, vec![("b", open.as_str().to_owned())]));
        }
        let end = self.text.len();
        if self.line_has_tokens() {
            self.tokens.push(Token {
                kind: TokenKind::Newline,
                span: Span::point(end),
            });
        }
        while self.indents.len() > 1 {
            self.indents.pop();
            self.tokens.push(Token {
                kind: TokenKind::Dedent,
                span: Span::point(end),
            });
        }
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::point(end),
        });
        Ok(self.tokens)
    }

    /// Scans identifier characters; reports E0008 for a joiner inside a word.
    fn scan_word(&mut self) -> Result<(usize, usize), Diagnostic> {
        let start = self.pos;
        self.bump();
        loop {
            match self.peek() {
                // Checked first: Unicode 15.1 put ZWJ/ZWNJ in XID_Continue,
                // but SPEC §3.1 forbids them in names.
                Some(c @ (ZWJ | ZWNJ)) => {
                    let at = self.pos;
                    return Err(Diagnostic::new(Code::E0008).at(Span::new(at, at + c.len_utf8())));
                }
                Some(c) if is_word_continue(c) => {
                    self.bump();
                }
                _ => return Ok((start, self.pos)),
            }
        }
    }

    fn word(&mut self) -> Result<(), Diagnostic> {
        let (start, end) = self.scan_word()?;
        let word = self.text.get(start..end).unwrap_or_default();
        let found = keywords::lookup(word);
        if keywords::can_start_phrase(word) {
            if let Some(kw) = self.try_phrase(word) {
                self.push(TokenKind::Keyword(kw), start);
                return Ok(());
            }
        }
        match found {
            Some(Reserved::Keyword(kw)) => self.push(TokenKind::Keyword(kw), start),
            Some(Reserved::PhraseComponent(c)) => {
                let phrase = c.phrase().map(|k| k.canonical()).unwrap_or_default();
                return Err(Diagnostic::new(Code::E0006)
                    .arg("w", word)
                    .arg("phrase", phrase)
                    .at(Span::new(start, end)));
            }
            None => self.push(TokenKind::Name(word.to_owned()), start),
        }
        Ok(())
    }

    /// After `first`, looks for the second word of a phrase keyword on the
    /// same line, separated by spaces. Consumes it only on a match.
    fn try_phrase(&mut self, first: &str) -> Option<keywords::Keyword> {
        let save = self.pos;
        let mut p = self.pos;
        while self.text.get(p..)?.starts_with(' ') {
            p += 1;
        }
        if p == save {
            return None;
        }
        let rest = self.text.get(p..)?;
        let mut chars = rest.char_indices();
        let (_, c0) = chars.next()?;
        if !is_word_start(c0) {
            return None;
        }
        let len = chars
            .find(|&(_, c)| !is_word_continue(c))
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        let second = rest.get(..len)?;
        let kw = keywords::match_phrase(first, second)?;
        self.pos = p + len;
        Some(kw)
    }

    fn number(&mut self) -> Result<(), Diagnostic> {
        let start = self.pos;
        let mut ascii = String::new();
        let mut systems = (false, false); // (ascii seen, gurmukhi seen)
        let mut is_float = false;
        loop {
            match self.peek() {
                Some(c) if digit(c).is_some() => {
                    if let Some((v, g)) = digit(c) {
                        if g {
                            systems.1 = true;
                        } else {
                            systems.0 = true;
                        }
                        ascii.push(char::from_digit(v, 10).unwrap_or('0'));
                    }
                    self.bump();
                }
                Some('_') if self.peek_at(1).and_then(digit).is_some() && !ascii.is_empty() => {
                    self.bump();
                }
                Some('.') if !is_float && self.peek_at(1).and_then(digit).is_some() => {
                    is_float = true;
                    ascii.push('.');
                    self.bump();
                }
                _ => break,
            }
        }
        let span = Span::new(start, self.pos);
        if systems.0 && systems.1 {
            return Err(Diagnostic::new(Code::E0005).at(span));
        }
        if is_float {
            self.push(TokenKind::Float(ascii), start);
        } else {
            if ascii.len() > 1 && ascii.starts_with('0') && ascii.chars().any(|c| c != '0') {
                return Err(Diagnostic::new(Code::E0009).at(span));
            }
            self.push(TokenKind::Int(ascii), start);
        }
        Ok(())
    }

    fn string(&mut self, quote: char) -> Result<(), Diagnostic> {
        let start = self.pos;
        let triple = self.peek_at(1) == Some(quote) && self.peek_at(2) == Some(quote);
        let qlen = if triple { 3 } else { 1 };
        self.pos += qlen;
        let shown: String = std::iter::repeat_n(quote, qlen).collect();
        let unterminated = || {
            Diagnostic::new(Code::E0002)
                .arg("q", shown.clone())
                .at(Span::new(start, start + qlen))
        };
        let mut value = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(unterminated());
            };
            if c == quote
                && (!triple || (self.peek_at(1) == Some(quote) && self.peek_at(2) == Some(quote)))
            {
                self.pos += qlen;
                break;
            }
            match c {
                '\n' | '\r' if !triple => return Err(unterminated()),
                '\r' if self.peek_at(1) == Some('\n') => {
                    self.pos += 2;
                    value.push('\n');
                }
                '\\' => {
                    let esc_start = self.pos;
                    self.bump();
                    let Some(e) = self.bump() else {
                        return Err(unterminated());
                    };
                    let bad = |s: String, end: usize| {
                        Diagnostic::new(Code::E0010)
                            .arg("c", s)
                            .at(Span::new(esc_start, end))
                    };
                    match e {
                        'n' => value.push('\n'),
                        't' => value.push('\t'),
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        '\'' => value.push('\''),
                        'u' => {
                            let rest = self.rest();
                            let body = rest
                                .strip_prefix('{')
                                .and_then(|r| r.find('}').map(|i| (r, i)))
                                .and_then(|(r, i)| r.get(..i));
                            let ch = body
                                .filter(|h| (1..=6).contains(&h.len()))
                                .filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()))
                                .and_then(|h| u32::from_str_radix(h, 16).ok())
                                .and_then(char::from_u32);
                            match (body, ch) {
                                (Some(b), Some(ch)) => {
                                    self.pos += b.len() + 2;
                                    value.push(ch);
                                }
                                (Some(b), None) => {
                                    let end = self.pos + b.len() + 2;
                                    return Err(bad(format!("u{{{b}}}"), end));
                                }
                                (None, _) => return Err(bad("u".to_owned(), self.pos)),
                            }
                        }
                        other => {
                            if (other == '\n' || other == '\r') && !triple {
                                return Err(unterminated());
                            }
                            return Err(bad(show_char(other), self.pos));
                        }
                    }
                }
                _ => {
                    value.push(c);
                    self.bump();
                }
            }
        }
        self.push(TokenKind::Str(value), start);
        Ok(())
    }

    fn operator(&mut self, c: char) -> Result<(), Diagnostic> {
        let start = self.pos;
        let rest = self.rest();
        let Some(op) = Op::BY_LENGTH
            .iter()
            .copied()
            .find(|op| rest.starts_with(op.as_str()))
        else {
            let len = c.len_utf8();
            return Err(Diagnostic::new(Code::E0001)
                .arg("c", show_char(c))
                .at(Span::new(start, start + len)));
        };
        self.pos += op.as_str().len();
        let span = Span::new(start, self.pos);
        match op {
            Op::LParen | Op::LBracket | Op::LBrace => self.brackets.push((op, span)),
            Op::RParen | Op::RBracket | Op::RBrace => match self.brackets.pop() {
                Some((open, _)) if closer(open) == op => {}
                Some((open, _)) => {
                    return Err(Diagnostic::new(Code::E0109)
                        .arg("b", closer(open).as_str())
                        .at(span));
                }
                None => {
                    return Err(Diagnostic::new(Code::E0101)
                        .arg("tok", op.as_str())
                        .at(span));
                }
            },
            _ => {}
        }
        self.push(TokenKind::Op(op), start);
        Ok(())
    }
}

fn closer(open: Op) -> Op {
    match open {
        Op::LBracket => Op::RBracket,
        Op::LBrace => Op::RBrace,
        _ => Op::RParen,
    }
}
