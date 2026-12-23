//! The VS Code grammar and the playground's word list are generated from
//! keywords.toml and kept in sync.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[test]
fn vscode_grammar_is_up_to_date() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../editors/vscode/syntaxes/sapp.tmLanguage.json"
    );
    let expected = sapp_syntax::grammar::textmate_grammar();
    if std::env::var_os("SAPP_BLESS").is_some() {
        std::fs::write(path, &expected).unwrap();
    }
    let actual = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        actual == expected,
        "editors/vscode/syntaxes/sapp.tmLanguage.json is out of date; run `SAPP_BLESS=1 cargo test -p sapp_syntax`"
    );
}

#[test]
fn playground_words_are_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../playground/words.js");
    let expected = sapp_syntax::playground::words_js();
    if std::env::var_os("SAPP_BLESS").is_some() {
        std::fs::write(path, &expected).unwrap();
    }
    let actual = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        actual == expected,
        "playground/words.js is out of date; run `SAPP_BLESS=1 cargo test -p sapp_syntax`"
    );
}
