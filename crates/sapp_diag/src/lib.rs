//! Diagnostics for the Sapp language.
//!
//! Every user-facing message has a stable code (`E0xxx` for compile-time,
//! `R0xxx` for run-time errors) and Punjabi text from the catalogue
//! ([`catalogue`], SPEC §7.3). [`Diagnostic::render`] produces the format of
//! SPEC §7.1.

#![forbid(unsafe_code)]

pub mod catalogue;

pub use catalogue::{Code, Hint};

use std::fmt::Write as _;

/// A byte range `start..end` in the **normalized** (NFC) source text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    /// First byte.
    pub start: usize,
    /// One past the last byte.
    pub end: usize,
}

impl Span {
    /// A span from `start` to `end` (swapped if given backwards).
    pub const fn new(start: usize, end: usize) -> Span {
        if start <= end {
            Span { start, end }
        } else {
            Span {
                start: end,
                end: start,
            }
        }
    }

    /// An empty span at `offset`.
    pub const fn point(offset: usize) -> Span {
        Span {
            start: offset,
            end: offset,
        }
    }

    /// The smallest span covering both.
    pub fn to(self, other: Span) -> Span {
        Span {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

/// A position in the **original** file, as shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Location {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column, counted in grapheme clusters.
    pub column: usize,
}

/// What a renderer needs from a source file. Implemented by
/// `sapp_syntax::SourceFile`.
pub trait SourceView {
    /// File name as given by the user.
    fn name(&self) -> &str;
    /// Location of the first grapheme covered by `span`, and the location just
    /// after the last grapheme it covers (exclusive end).
    fn resolve(&self, span: Span) -> (Location, Location);
    /// Text of a 1-based line in the original file, without its line ending.
    fn line_text(&self, line: usize) -> Option<&str>;
}

/// A compile-time or run-time diagnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// Stable code.
    pub code: Code,
    /// Placeholder values for the code's template.
    pub args: Vec<(&'static str, String)>,
    /// Where it happened, if known.
    pub span: Option<Span>,
    /// Optional note under the caret.
    pub hint: Option<(Hint, Vec<(&'static str, String)>)>,
}

impl Diagnostic {
    /// A diagnostic with no location yet.
    pub fn new(code: Code) -> Diagnostic {
        Diagnostic {
            code,
            args: Vec::new(),
            span: None,
            hint: None,
        }
    }

    /// Sets a placeholder value.
    pub fn arg(mut self, name: &'static str, value: impl Into<String>) -> Diagnostic {
        self.args.push((name, value.into()));
        self
    }

    /// Sets the location.
    pub fn at(mut self, span: Span) -> Diagnostic {
        self.span = Some(span);
        self
    }

    /// Adds a hint with its own placeholder values.
    pub fn hint(mut self, hint: Hint, args: Vec<(&'static str, String)>) -> Diagnostic {
        self.hint = Some((hint, args));
        self
    }

    /// The filled-in Punjabi message.
    pub fn message(&self) -> String {
        catalogue::fill(self.code.entry().punjabi, &self.args)
    }

    /// The filled-in English gloss (for tests and documentation only).
    pub fn english(&self) -> String {
        catalogue::fill(self.code.entry().english, &self.args)
    }

    /// One-line form `file:line:col: CODE` used by `.err` conformance files.
    pub fn short(&self, source: &dyn SourceView) -> String {
        match self.span {
            Some(span) => {
                let (start, _) = source.resolve(span);
                format!(
                    "{}:{}:{}: {}: {}",
                    source.name(),
                    start.line,
                    start.column,
                    self.code.as_str(),
                    self.message()
                )
            }
            None => format!(
                "{}: {}: {}",
                source.name(),
                self.code.as_str(),
                self.message()
            ),
        }
    }

    /// Renders the diagnostic in the format of SPEC §7.1.
    pub fn render(&self, source: &dyn SourceView) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "{}[{}]: {}",
            ERROR_WORD,
            self.code.as_str(),
            self.message()
        );
        let Some(span) = self.span else {
            let _ = writeln!(out, "  --> {}", source.name());
            return out;
        };
        let (start, end) = source.resolve(span);
        let gutter = digits(start.line);
        let pad = " ".repeat(gutter);
        let _ = writeln!(
            out,
            "{pad} --> {}:{}:{}",
            source.name(),
            start.line,
            start.column
        );
        let _ = writeln!(out, "{pad}  |");
        let text = source.line_text(start.line).unwrap_or_default();
        let shown: String = text
            .chars()
            .map(|c| if c == '\t' { ' ' } else { c })
            .collect();
        let _ = writeln!(out, " {} | {}", start.line, shown.trim_end());
        let width = if end.line == start.line {
            end.column.saturating_sub(start.column)
        } else {
            grapheme_count(text).saturating_sub(start.column - 1)
        }
        .max(1);
        let mut marker = format!(
            "{pad}  | {}{}",
            " ".repeat(start.column.saturating_sub(1)),
            "^".repeat(width)
        );
        if let Some((hint, args)) = &self.hint {
            marker.push(' ');
            marker.push_str(&catalogue::fill(hint.entry().0, args));
        }
        let _ = writeln!(out, "{marker}");
        out
    }
}

/// The word that opens every compile-time diagnostic header ("error").
const ERROR_WORD: &str = "ਗਲਤੀ";

fn digits(mut n: usize) -> usize {
    let mut d = 1;
    while n >= 10 {
        n /= 10;
        d += 1;
    }
    d
}

/// Number of extended grapheme clusters.
pub fn grapheme_count(text: &str) -> usize {
    use unicode_segmentation::UnicodeSegmentation;
    text.graphemes(true).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use catalogue::{fill, placeholders, ENTRIES};

    #[test]
    fn every_code_has_one_entry_in_order() {
        let codes: Vec<Code> = ENTRIES.iter().map(|e| e.code).collect();
        assert_eq!(codes, Code::ALL);
        for e in ENTRIES {
            assert_eq!(e.code.entry().punjabi, e.punjabi);
        }
    }

    #[test]
    fn templates_use_exactly_their_declared_placeholders() {
        for e in ENTRIES {
            let mut used = placeholders(e.punjabi);
            used.sort_unstable();
            used.dedup();
            let mut declared = e.params.to_vec();
            declared.sort_unstable();
            assert_eq!(used, declared, "{:?} (Punjabi)", e.code);
            let mut en = placeholders(e.english);
            en.sort_unstable();
            en.dedup();
            assert_eq!(en, declared, "{:?} (English)", e.code);
        }
        for h in Hint::ALL {
            let (pa, en, params) = h.entry();
            assert_eq!(placeholders(pa), params.to_vec());
            assert_eq!(placeholders(en), params.to_vec());
        }
    }

    #[test]
    fn fill_replaces_and_keeps_unknowns() {
        let args = vec![("x", "y".to_owned())];
        assert_eq!(fill("a {x} b", &args), "a y b");
        assert_eq!(fill("{missing}", &args), "{missing}");
        assert_eq!(fill("{ {x}} {", &args), "{ y} {");
        assert_eq!(fill("\\{x}", &args), "\\y");
        assert_eq!(fill("{X}", &args), "{X}");
    }

    #[test]
    fn errors_md_is_up_to_date() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/errors.md");
        let expected = catalogue::errors_markdown();
        if std::env::var_os("SAPP_BLESS").is_some() {
            std::fs::write(path, &expected).unwrap();
        }
        let actual = std::fs::read_to_string(path).unwrap_or_default();
        assert!(
            actual == expected,
            "docs/errors.md is out of date; run `SAPP_BLESS=1 cargo test -p sapp_diag`"
        );
    }
}
