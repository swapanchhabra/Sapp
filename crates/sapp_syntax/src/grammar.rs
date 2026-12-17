//! Generates the TextMate grammar used by the VS Code extension
//! (`editors/vscode/syntaxes/sapp.tmLanguage.json`) from `keywords.toml`.

use crate::keywords::{Builtin, BuiltinException, BuiltinType, Keyword, KeywordStatus, NUKTA};

/// Regex for one word, tolerating a nukta after any character (keywords
/// and built-in names are matched nukta-folded, DECISIONS D007).
fn word_pattern(word: &str) -> String {
    let mut p = String::new();
    for c in word.chars().filter(|&c| c != NUKTA) {
        if c == ' ' {
            p.push_str(" +");
            continue;
        }
        if ".^$*+?()[]{}|\\".contains(c) {
            p.push('\\');
        }
        p.push(c);
        p.push_str("\\x{0A3C}?");
    }
    p
}

fn alternatives<'a>(words: impl Iterator<Item = &'a str>) -> String {
    let mut words: Vec<&str> = words.collect();
    // Longest first so phrase keywords win over their first word.
    words.sort_by_key(|w| std::cmp::Reverse(w.chars().count()));
    let alts: Vec<String> = words.into_iter().map(word_pattern).collect();
    format!(
        "(?<![\\\\p{{L}}\\\\p{{M}}\\\\p{{N}}_])(?:{})(?![\\\\p{{L}}\\\\p{{M}}\\\\p{{N}}_])",
        alts.join("|").replace('\\', "\\\\")
    )
}

fn rule(name: &str, pattern: &str) -> String {
    format!("    {{ \"name\": \"{name}\", \"match\": \"{pattern}\" }}")
}

/// The grammar as JSON text.
pub fn textmate_grammar() -> String {
    use Keyword as K;
    let pick = |ks: &[Keyword]| alternatives(ks.iter().map(|k| k.canonical()));
    let control = [
        K::If,
        K::Else,
        K::While,
        K::For,
        K::Break,
        K::Continue,
        K::Pass,
        K::Return,
        K::Try,
        K::Except,
        K::Finally,
        K::Raise,
        K::With,
        K::Assert,
        K::Import,
        K::From,
        K::As,
        K::Del,
        K::Global,
        K::Nonlocal,
    ];
    let operators = [K::And, K::Or, K::Not, K::In, K::NotIn, K::Is, K::IsNot];
    let constants = [K::True, K::False, K::None];
    let storage = [K::Def, K::Class, K::Lambda];
    let reserved: Vec<Keyword> = Keyword::ALL
        .iter()
        .copied()
        .filter(|k| k.status() == KeywordStatus::Reserved)
        .collect();
    let rules = [
        rule("comment.line.number-sign.sapp", "#.*$"),
        rule("constant.language.sapp", &pick(&constants)),
        rule("keyword.operator.logical.sapp", &pick(&operators)),
        rule("keyword.control.sapp", &pick(&control)),
        rule("storage.type.sapp", &pick(&storage)),
        rule("invalid.deprecated.reserved.sapp", &pick(&reserved)),
        rule(
            "support.function.builtin.sapp",
            &alternatives(Builtin::ALL.iter().map(|b| b.canonical())),
        ),
        rule(
            "support.type.sapp",
            &alternatives(BuiltinType::ALL.iter().map(|t| t.canonical())),
        ),
        rule(
            "support.class.exception.sapp",
            &alternatives(BuiltinException::ALL.iter().map(|e| e.canonical())),
        ),
        rule(
            "constant.numeric.sapp",
            "(?<![\\\\p{L}\\\\p{M}\\\\p{N}_])(?:[0-9][0-9_]*(?:\\\\.[0-9][0-9_]*)?|[੦-੯][੦-੯_]*(?:\\\\.[੦-੯][੦-੯_]*)?)",
        ),
        rule("keyword.operator.sapp", "->|\\\\*\\\\*=?|//=?|[-+*/%=<>!&|^~]=?"),
    ];
    let strings = r##"    { "name": "string.quoted.triple.sapp", "begin": "\"\"\"|'''", "end": "\"\"\"|'''", "patterns": [{ "include": "#escape" }] },
    { "name": "string.quoted.double.sapp", "begin": "\"", "end": "\"|$", "patterns": [{ "include": "#escape" }] },
    { "name": "string.quoted.single.sapp", "begin": "'", "end": "'|$", "patterns": [{ "include": "#escape" }] }"##;
    format!(
        "{{\n  \"$schema\": \"https://raw.githubusercontent.com/martinring/tmlanguage/master/tmlanguage.json\",\n  \
         \"name\": \"Sapp\",\n  \"scopeName\": \"source.sapp\",\n  \
         \"comment\": \"Generated from keywords.toml by sapp_syntax::grammar. Do not edit by hand.\",\n  \
         \"patterns\": [\n{strings},\n{}\n  ],\n  \"repository\": {{\n    \"escape\": {{ \"name\": \"constant.character.escape.sapp\", \
         \"match\": \"\\\\\\\\(?:[nt\\\\\\\\\\\"']|u\\\\{{[0-9A-Fa-f]{{1,6}}\\\\}})\" }}\n  }}\n}}\n",
        rules.join(",\n")
    )
}
