//! Front end of the Sapp language.
//!
//! Source map and NFC normalizer, lexer, tokens, syntax tree and parser.
//! Keyword tables are generated from `keywords.toml` by `build.rs`;
//! no Gurmukhi keyword is written by hand here.

#![forbid(unsafe_code)]

pub mod keywords;
pub mod source;

pub use sapp_diag::{Diagnostic, Location, Span};
pub use source::{InvalidUtf8, SourceFile};
pub mod lexer;
pub mod token;

pub use format::format_source;
pub use lexer::{lex, lex_str, lex_with_comments};
pub use token::{Op, Token, TokenKind};

/// Formats tokens one per line as `line:column Kind payload`, the format of
/// `.tokens` conformance files and `sapp tokens`.
pub fn dump_tokens(source: &SourceFile, tokens: &[Token]) -> String {
    let mut out = String::new();
    for t in tokens {
        let loc = source.location(t.span.start);
        out.push_str(&format!(
            "{}:{} {}\n",
            loc.line,
            loc.column,
            t.kind.describe()
        ));
    }
    out
}
pub mod ast;
pub mod check;
pub mod dump;
pub mod format;
pub mod grammar;
pub mod parser;
pub mod playground;

pub use dump::dump_module;
pub use parser::parse;

/// Lexes, parses and checks a file: everything before running it.
pub fn compile(source: &SourceFile) -> Result<ast::Module, Diagnostic> {
    let tokens = lex(source)?;
    let module = parse(source.text(), &tokens)?;
    check::check(&module)?;
    Ok(module)
}
