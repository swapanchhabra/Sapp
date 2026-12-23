//! The diagnostic catalogue: every stable code with its Punjabi message
//! template and English gloss (SPEC §7.3).
//!
//! Templates use `{name}` placeholders filled from [`crate::Diagnostic`]
//! arguments. Keywords are never written into a template: where a message
//! names a keyword, it is passed in as an argument (golden rule 2).

/// A stable diagnostic code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Code {
    /// Unknown character.
    E0001,
    /// Unterminated string.
    E0002,
    /// Tab in indentation.
    E0003,
    /// Inconsistent dedent.
    E0004,
    /// Mixed digit systems.
    E0005,
    /// Lone phrase component.
    E0006,
    /// Invalid UTF-8.
    E0007,
    /// ZWJ/ZWNJ in identifier.
    E0008,
    /// Leading zero.
    E0009,
    /// Unknown escape.
    E0010,
    /// Unexpected token.
    E0101,
    /// Expected X.
    E0102,
    /// Expected indented block.
    E0104,
    /// Return outside function.
    E0105,
    /// Break/continue outside loop.
    E0106,
    /// Keyword used as a name.
    E0107,
    /// Invalid assignment target.
    E0108,
    /// Unclosed bracket.
    E0109,
    /// Feature not available yet.
    E0110,
    /// Nesting too deep.
    E0111,
    /// Cannot read a file (command line).
    E0301,
    /// Unknown command (command line).
    E0302,
    /// Name not found.
    R0201,
    /// Division by zero.
    R0202,
    /// Unsupported operand types.
    R0203,
    /// Index out of range.
    R0204,
    /// Key not found.
    R0205,
    /// Missing attribute.
    R0206,
    /// Wrong argument count.
    R0207,
    /// Recursion too deep.
    R0208,
    /// Not iterable.
    R0209,
    /// Invalid number conversion.
    R0210,
    /// Unhashable type.
    R0211,
    /// Not callable.
    R0212,
    /// Unsupported unary operand.
    R0213,
    /// Index of wrong type.
    R0214,
    /// Unpacking count mismatch.
    R0215,
    /// Assertion failed.
    R0216,
    /// Unexpected keyword argument.
    R0217,
    /// Argument given twice.
    R0218,
    /// Raised value is not an exception.
    R0219,
    /// Bare raise with no active exception.
    R0220,
    /// Step is zero.
    R0221,
    /// Empty sequence.
    R0222,
    /// Base is not a class.
    R0223,
    /// super() outside a method.
    R0224,
    /// Cannot convert.
    R0225,
    /// Number too large.
    R0226,
    /// Attribute cannot be set.
    R0227,
    /// Item assignment on immutable value.
    R0228,
    /// Value not found.
    R0229,
    /// Pop from empty container.
    R0230,
    /// Negative shift count.
    R0231,
    /// Math domain error.
    R0232,
    /// Wrong argument type.
    R0233,
    /// Module not found.
    R0234,
    /// Name not in module.
    R0235,
    /// File error.
    R0236,
    /// Input ended.
    R0237,
    /// Closed file.
    R0238,
    /// Unknown file mode.
    R0239,
    /// Circular import used before definition.
    R0240,
}

/// One catalogue entry.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    /// The code.
    pub code: Code,
    /// Punjabi message template.
    pub punjabi: &'static str,
    /// English gloss (documentation only).
    pub english: &'static str,
    /// Placeholder names used by the template, in order of appearance.
    pub params: &'static [&'static str],
}

macro_rules! entries {
    ($( $code:ident, $pa:literal, $en:literal, [$($p:literal),*] ;)*) => {
        /// Every catalogue entry, in code order.
        pub const ENTRIES: &[Entry] = &[
            $( Entry { code: Code::$code, punjabi: $pa, english: $en, params: &[$($p),*] }, )*
        ];
        impl Code {
            /// Every code, in order.
            pub const ALL: &'static [Code] = &[$(Code::$code),*];
            /// The code as written in messages, e.g. `"E0101"`.
            pub const fn as_str(self) -> &'static str {
                match self { $(Code::$code => stringify!($code),)* }
            }
            /// The catalogue entry.
            pub const fn entry(self) -> Entry {
                match self {
                    $(Code::$code => Entry { code: Code::$code, punjabi: $pa, english: $en, params: &[$($p),*] },)*
                }
            }
        }
    };
}

entries! {
    E0001, "ਅਣਪਛਾਤਾ ਅੱਖਰ '{c}'", "unknown character '{c}'", ["c"];
    E0002, "ਲਿਖਤ ਬੰਦ ਨਹੀਂ ਹੋਈ — ਆਖਰੀ {q} ਗਾਇਬ ਹੈ", "unterminated string — the closing {q} is missing", ["q"];
    E0003, "ਹਾਸ਼ੀਏ ਵਿੱਚ ਟੈਬ ਦੀ ਇਜਾਜ਼ਤ ਨਹੀਂ, ਖਾਲੀ ਥਾਂਵਾਂ ਵਰਤੋ", "tab in indentation; use spaces", [];
    E0004, "ਹਾਸ਼ੀਆ ਕਿਸੇ ਪਿਛਲੇ ਪੱਧਰ ਨਾਲ ਮੇਲ ਨਹੀਂ ਖਾਂਦਾ", "dedent does not match any outer indentation level", [];
    E0005, "ਇੱਕ ਗਿਣਤੀ ਵਿੱਚ ਗੁਰਮੁਖੀ ਅਤੇ ਅੰਗਰੇਜ਼ੀ ਅੰਕ ਨਹੀਂ ਮਿਲਾ ਸਕਦੇ", "a number cannot mix Gurmukhi and ASCII digits", [];
    E0006, "'{w}' ਇਕੱਲਾ ਨਹੀਂ ਵਰਤਿਆ ਜਾ ਸਕਦਾ; ਕੀ ਤੁਹਾਡਾ ਮਤਲਬ '{phrase}' ਸੀ?", "'{w}' cannot be used alone; did you mean '{phrase}'?", ["w", "phrase"];
    E0007, "ਫ਼ਾਈਲ ਸਹੀ UTF-8 ਨਹੀਂ ਹੈ", "the file is not valid UTF-8", [];
    E0008, "ਨਾਮ ਵਿੱਚ ਅਦਿੱਖ ਜੋੜਨ ਵਾਲਾ ਅੱਖਰ ਹੈ", "invisible joiner (ZWJ/ZWNJ) in a name", [];
    E0009, "ਗਿਣਤੀ ਸਿਫ਼ਰ ਨਾਲ ਸ਼ੁਰੂ ਨਹੀਂ ਹੋ ਸਕਦੀ", "a number cannot start with zero", [];
    E0010, "ਅਣਜਾਣ ਬਚਾਓ-ਕ੍ਰਮ '\\{c}'", "unknown escape sequence '\\{c}'", ["c"];
    E0101, "ਇੱਥੇ '{tok}' ਦੀ ਉਮੀਦ ਨਹੀਂ ਸੀ", "unexpected '{tok}' here", ["tok"];
    E0102, "ਇੱਥੇ '{x}' ਦੀ ਉਮੀਦ ਸੀ", "expected '{x}' here", ["x"];
    E0104, "ਇੱਥੇ ਅੰਦਰ ਵੱਲ ਹਾਸ਼ੀਏ ਵਾਲਾ ਬਲਾਕ ਚਾਹੀਦਾ ਹੈ", "expected an indented block here", [];
    E0105, "'{kw}' ਸਿਰਫ਼ ਕਾਰਜ ਦੇ ਅੰਦਰ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ", "'{kw}' (return) can only be used inside a function", ["kw"];
    E0106, "'{kw}' ਸਿਰਫ਼ ਚੱਕਰ ਦੇ ਅੰਦਰ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ", "'{kw}' (break/continue) can only be used inside a loop", ["kw"];
    E0107, "'{w}' ਰਾਖਵਾਂ ਸ਼ਬਦ ਹੈ, ਇਸਨੂੰ ਨਾਮ ਵਜੋਂ ਨਹੀਂ ਵਰਤ ਸਕਦੇ", "'{w}' is a reserved word and cannot be used as a name", ["w"];
    E0108, "ਇਸ ਨੂੰ ਮੁੱਲ ਨਹੀਂ ਦਿੱਤਾ ਜਾ ਸਕਦਾ", "cannot assign to this", [];
    E0109, "ਬੰਦ ਕਰਨ ਵਾਲੀ '{b}' ਗਾਇਬ ਹੈ", "the closing '{b}' is missing", ["b"];
    E0110, "'{feature}' ਹਾਲੇ ਉਪਲਬਧ ਨਹੀਂ ਹੈ", "'{feature}' is not available yet", ["feature"];
    E0111, "ਬਣਤਰ ਬਹੁਤ ਡੂੰਘੀ ਹੈ", "code is nested too deeply", [];
    E0301, "'{file}' ਫ਼ਾਈਲ ਪੜ੍ਹੀ ਨਹੀਂ ਜਾ ਸਕੀ", "cannot read file '{file}'", ["file"];
    E0302, "ਅਣਜਾਣ ਹੁਕਮ '{cmd}'; 'sapp ਮਦਦ' ਵੇਖੋ", "unknown command '{cmd}'; see 'sapp help'", ["cmd"];
    R0201, "'{name}' ਨਾਮ ਨਹੀਂ ਮਿਲਿਆ", "name '{name}' not found", ["name"];
    R0202, "ਸਿਫ਼ਰ ਨਾਲ ਭਾਗ ਨਹੀਂ ਦਿੱਤਾ ਜਾ ਸਕਦਾ", "division by zero", [];
    R0203, "'{op}' {a} ਅਤੇ {b} ਵਿਚਕਾਰ ਨਹੀਂ ਚੱਲ ਸਕਦਾ", "'{op}' is not supported between {a} and {b}", ["op", "a", "b"];
    R0204, "ਸੂਚਕ {i} ਸੀਮਾ ਤੋਂ ਬਾਹਰ ਹੈ", "index {i} out of range", ["i"];
    R0205, "ਕੁੰਜੀ {k} ਨਹੀਂ ਮਿਲੀ", "key {k} not found", ["k"];
    R0206, "{type} ਕੋਲ '{attr}' ਗੁਣ ਨਹੀਂ ਹੈ", "{type} has no attribute '{attr}'", ["type", "attr"];
    R0207, "'{f}' ਨੂੰ {n} ਮੁੱਲ ਚਾਹੀਦੇ ਸਨ, {m} ਮਿਲੇ", "'{f}' takes {n} arguments, got {m}", ["f", "n", "m"];
    R0208, "ਕਾਰਜ ਬਹੁਤ ਡੂੰਘਾਈ ਤੱਕ ਆਪਣੇ ਆਪ ਨੂੰ ਬੁਲਾ ਰਿਹਾ ਹੈ", "recursion too deep", [];
    R0209, "{type} ਉੱਤੇ ਚੱਕਰ ਨਹੀਂ ਚਲਾਇਆ ਜਾ ਸਕਦਾ", "{type} is not iterable", ["type"];
    R0210, "'{text}' ਨੂੰ ਗਿਣਤੀ ਵਿੱਚ ਨਹੀਂ ਬਦਲਿਆ ਜਾ ਸਕਦਾ", "'{text}' cannot be converted to a number", ["text"];
    R0211, "{type} ਨੂੰ ਕੁੰਜੀ ਵਜੋਂ ਨਹੀਂ ਵਰਤਿਆ ਜਾ ਸਕਦਾ", "{type} cannot be used as a key (unhashable)", ["type"];
    R0212, "{type} ਨੂੰ ਬੁਲਾਇਆ ਨਹੀਂ ਜਾ ਸਕਦਾ", "{type} is not callable", ["type"];
    R0213, "'{op}' {a} ਉੱਤੇ ਨਹੀਂ ਚੱਲ ਸਕਦਾ", "'{op}' is not supported for {a}", ["op", "a"];
    R0214, "{type} ਦਾ ਸੂਚਕ {i} ਨਹੀਂ ਹੋ ਸਕਦਾ", "{i} cannot index a {type}", ["type", "i"];
    R0215, "{n} ਮੁੱਲ ਚਾਹੀਦੇ ਸਨ, {m} ਮਿਲੇ", "expected {n} values to unpack, got {m}", ["n", "m"];
    R0216, "ਯਕੀਨੀ ਬਣਾਈ ਸ਼ਰਤ ਸੱਚ ਨਹੀਂ ਨਿਕਲੀ", "assertion failed", [];
    R0217, "'{f}' ਨੂੰ '{name}' ਨਾਮ ਦਾ ਮੁੱਲ ਨਹੀਂ ਚਾਹੀਦਾ", "'{f}' got an unexpected keyword argument '{name}'", ["f", "name"];
    R0218, "'{f}' ਨੂੰ '{name}' ਦੋ ਵਾਰ ਮਿਲਿਆ", "'{f}' got multiple values for '{name}'", ["f", "name"];
    R0219, "ਸਿਰਫ਼ ਗਲਤੀਆਂ ਸੁੱਟੀਆਂ ਜਾਂ ਫੜੀਆਂ ਜਾ ਸਕਦੀਆਂ ਹਨ, {type} ਨਹੀਂ", "only exceptions can be raised or caught, not {type}", ["type"];
    R0220, "ਦੁਬਾਰਾ ਸੁੱਟਣ ਲਈ ਕੋਈ ਗਲਤੀ ਨਹੀਂ ਹੈ", "no active exception to re-raise", [];
    R0221, "ਕਦਮ ਸਿਫ਼ਰ ਨਹੀਂ ਹੋ ਸਕਦਾ", "step cannot be zero", [];
    R0222, "'{f}' ਨੂੰ ਖਾਲੀ ਲੜੀ ਮਿਲੀ", "'{f}' got an empty sequence", ["f"];
    R0223, "ਮਾਪੇ ਵਜੋਂ ਸ਼੍ਰੇਣੀ ਚਾਹੀਦੀ ਹੈ, {type} ਮਿਲਿਆ", "the parent must be a class, not {type}", ["type"];
    R0224, "'{f}' ਸਿਰਫ਼ ਸ਼੍ਰੇਣੀ ਦੇ ਢੰਗ ਅੰਦਰ ਵਰਤਿਆ ਜਾ ਸਕਦਾ ਹੈ", "'{f}' can only be used inside a method", ["f"];
    R0225, "{type} ਨੂੰ {target} ਵਿੱਚ ਨਹੀਂ ਬਦਲਿਆ ਜਾ ਸਕਦਾ", "{type} cannot be converted to {target}", ["type", "target"];
    R0226, "ਗਿਣਤੀ ਬਹੁਤ ਵੱਡੀ ਹੈ", "number too large", [];
    R0227, "{type} ਦੇ ਗੁਣ ਬਦਲੇ ਨਹੀਂ ਜਾ ਸਕਦੇ", "attributes of {type} cannot be set", ["type"];
    R0228, "{type} ਵਿੱਚ ਮੁੱਲ ਬਦਲੇ ਨਹੀਂ ਜਾ ਸਕਦੇ", "{type} does not support item assignment", ["type"];
    R0229, "{v} ਨਹੀਂ ਮਿਲਿਆ", "{v} not found", ["v"];
    R0230, "ਖਾਲੀ {type} ਵਿੱਚੋਂ ਕੁਝ ਨਹੀਂ ਕੱਢਿਆ ਜਾ ਸਕਦਾ", "cannot pop from an empty {type}", ["type"];
    R0231, "ਨਕਾਰਾਤਮਕ ਖਿਸਕਾਅ", "negative shift count", [];
    R0232, "'{f}' ਲਈ ਇਹ ਮੁੱਲ ਸੀਮਾ ਤੋਂ ਬਾਹਰ ਹੈ", "math domain error in '{f}'", ["f"];
    R0233, "'{f}' ਨੂੰ {expected} ਚਾਹੀਦਾ ਸੀ, {type} ਮਿਲਿਆ", "'{f}' expected {expected}, got {type}", ["f", "expected", "type"];
    R0234, "'{name}' ਮੋਡੀਊਲ ਨਹੀਂ ਮਿਲਿਆ", "module '{name}' not found", ["name"];
    R0235, "'{module}' ਵਿੱਚ '{name}' ਨਹੀਂ ਹੈ", "cannot import '{name}' from '{module}'", ["module", "name"];
    R0236, "'{path}' ਫ਼ਾਈਲ ਨਾਲ ਕੰਮ ਨਹੀਂ ਹੋ ਸਕਿਆ: {reason}", "file operation on '{path}' failed: {reason}", ["path", "reason"];
    R0237, "ਹੋਰ ਇਨਪੁੱਟ ਨਹੀਂ ਹੈ", "no more input (end of file)", [];
    R0238, "ਬੰਦ ਫ਼ਾਈਲ ਨਾਲ ਕੰਮ ਨਹੀਂ ਹੋ ਸਕਦਾ", "operation on a closed file", [];
    R0239, "ਅਣਜਾਣ ਫ਼ਾਈਲ ਢੰਗ '{mode}'", "unknown file mode '{mode}'", ["mode"];
    R0240, "'{name}' ਹਾਲੇ ਲੋਡ ਹੋ ਰਿਹਾ ਹੈ", "module '{name}' is still being loaded", ["name"];
}

/// A short note attached under the caret of a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hint {
    /// Put the missing token here.
    InsertHere,
    /// The bracket that was opened here.
    OpenedHere,
}

impl Hint {
    /// Every hint.
    pub const ALL: &'static [Hint] = &[Hint::InsertHere, Hint::OpenedHere];

    /// Punjabi template, English gloss and placeholders.
    pub const fn entry(self) -> (&'static str, &'static str, &'static [&'static str]) {
        match self {
            Hint::InsertHere => ("ਇੱਥੇ '{x}' ਲਗਾਓ", "put '{x}' here", &["x"]),
            Hint::OpenedHere => ("'{b}' ਇੱਥੇ ਖੁੱਲ੍ਹੀ ਸੀ", "'{b}' was opened here", &["b"]),
        }
    }

    /// Stable name used in documentation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Hint::InsertHere => "insert_here",
            Hint::OpenedHere => "opened_here",
        }
    }
}

/// First line of a traceback (SPEC §7.2).
pub const TRACE_HEADER: &str = "ਪਿੱਛਾ (ਸਭ ਤੋਂ ਤਾਜ਼ਾ ਆਖਰ ਵਿੱਚ):";
/// A traceback line for a frame inside a function.
pub const TRACE_FRAME_FUNCTION: &str = "  ਫ਼ਾਈਲ {file}, ਲਾਈਨ {line}, ਕਾਰਜ {name} ਵਿੱਚ";
/// Replaces runs of identical traceback lines after the first three (🔎 REVIEW).
pub const TRACE_REPEATED: &str = "  [ਪਿਛਲੀ ਲਾਈਨ {n} ਵਾਰ ਹੋਰ ਦੁਹਰਾਈ ਗਈ]";
/// A traceback line for module-level code (🔎 REVIEW).
pub const TRACE_FRAME_MODULE: &str = "  ਫ਼ਾਈਲ {file}, ਲਾਈਨ {line}";

/// `sapp fmt --check`: a file is not formatted (🔎 REVIEW).
pub const FMT_NEEDED: &str = "{file}: ਫਾਰਮੈਟ ਕਰਨ ਦੀ ਲੋੜ ਹੈ";
/// `sapp fmt`: a file was rewritten (🔎 REVIEW).
pub const FMT_DONE: &str = "{file}: ਫਾਰਮੈਟ ਕੀਤੀ";

/// `sapp --version`.
pub const VERSION: &str = "ਸੱਪ (Sapp) {version}";

/// Help text of the `sapp` command (🔎 REVIEW wording).
pub const USAGE: &str = "ਸੱਪ (Sapp) — ਪੰਜਾਬੀ ਪ੍ਰੋਗਰਾਮਿੰਗ ਭਾਸ਼ਾ

ਵਰਤੋਂ:
  sapp run <ਫ਼ਾਈਲ.sapp>      ਪ੍ਰੋਗਰਾਮ ਚਲਾਓ
  sapp <ਫ਼ਾਈਲ.sapp>          ਪ੍ਰੋਗਰਾਮ ਚਲਾਓ
  sapp run --eval <ਫ਼ਾਈਲ>    ਰੁੱਖ-ਵਿਆਖਿਆਕਾਰ ਨਾਲ ਚਲਾਓ (ਹਵਾਲਾ ਇੰਜਣ)
  sapp tokens <ਫ਼ਾਈਲ.sapp>   ਸ਼ਬਦ-ਟੁਕੜੇ (tokens) ਵਿਖਾਓ
  sapp ast <ਫ਼ਾਈਲ.sapp>      ਵਾਕ-ਰੁੱਖ (syntax tree) ਵਿਖਾਓ
  sapp fmt [--check] <ਫ਼ਾਈਲਾਂ> ਕੋਡ ਨੂੰ ਮਿਆਰੀ ਰੂਪ ਵਿੱਚ ਲਿਖੋ (formatter)
  sapp lsp                  ਸੰਪਾਦਕਾਂ ਲਈ ਭਾਸ਼ਾ ਸਰਵਰ (language server)
  sapp repl                 ਗੱਲਬਾਤੀ ਢੰਗ
  sapp help                 ਇਹ ਮਦਦ
  sapp --version            ਸੰਸਕਰਣ ਵਿਖਾਓ

ਨਿਕਾਸ ਕੋਡ: 0 ਸਫਲ, 1 ਚੱਲਦੇ ਸਮੇਂ ਗਲਤੀ, 2 ਪ੍ਰੋਗਰਾਮ ਵਿੱਚ ਗਲਤੀ
";

/// Fills `{name}` placeholders. A placeholder without an argument is kept
/// as written, so a mistake shows up in output instead of panicking.
pub fn fill(template: &str, args: &[(&'static str, String)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let (before, after) = rest.split_at(open);
        out.push_str(before);
        let name_end = after
            .char_indices()
            .skip(1)
            .find(|&(_, c)| !(c.is_ascii_lowercase() || c == '_'));
        match name_end {
            Some((i, '}')) if i > 1 => {
                let name = after.get(1..i).unwrap_or_default();
                match args.iter().find(|(n, _)| *n == name) {
                    Some((_, value)) => out.push_str(value),
                    None => out.push_str(after.get(..=i).unwrap_or_default()),
                }
                rest = after.get(i + 1..).unwrap_or_default();
            }
            _ => {
                out.push('{');
                rest = after.get(1..).unwrap_or_default();
            }
        }
    }
    out.push_str(rest);
    out
}

/// Placeholder names that appear in a template, in order.
pub fn placeholders(template: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let after = rest.get(open + 1..).unwrap_or_default();
        let len = after
            .find(|c: char| !(c.is_ascii_lowercase() || c == '_'))
            .unwrap_or(after.len());
        if len > 0 && after.get(len..).is_some_and(|r| r.starts_with('}')) {
            found.push(after.get(..len).unwrap_or_default());
        }
        rest = after;
    }
    found
}

/// Renders the catalogue as Markdown (`docs/errors.md`).
pub fn errors_markdown() -> String {
    let mut s = String::from(
        "# Sapp diagnostics\n\n\
         <!-- Generated from crates/sapp_diag/src/catalogue.rs. Do not edit by hand.\n     \
         Regenerate with: SAPP_BLESS=1 cargo test -p sapp_diag -->\n\n\
         Codes `E0xxx` are compile-time errors (exit code 2), `R0xxx` are run-time\n\
         errors (exit code 1). Placeholders in braces are filled in per message.\n\n\
         | Code | Punjabi | English |\n|---|---|---|\n",
    );
    for e in ENTRIES {
        s.push_str(&format!(
            "| {} | {} | {} |\n",
            e.code.as_str(),
            md_cell(e.punjabi),
            md_cell(e.english)
        ));
    }
    s.push_str("\n## Hints\n\nShort notes printed under the `^` marker.\n\n| Hint | Punjabi | English |\n|---|---|---|\n");
    for h in Hint::ALL {
        let (pa, en, _) = h.entry();
        s.push_str(&format!(
            "| `{}` | {} | {} |\n",
            h.as_str(),
            md_cell(pa),
            md_cell(en)
        ));
    }
    s
}

fn md_cell(text: &str) -> String {
    text.replace('\\', "\\\\").replace('|', "\\|")
}
