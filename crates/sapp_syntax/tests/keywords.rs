//! Keyword tables generated from `keywords.toml`.
//!
//! The expected spellings are written out by hand on purpose: a change to
//! `keywords.toml` must show up as a visible change to this test.

// Test code may panic; clippy.toml only covers `#[test]` functions themselves.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use sapp_syntax::keywords::{
    can_start_phrase, fold_nukta, is_reserved, lookup, lookup_canonical, match_phrase, Builtin,
    BuiltinException, BuiltinType, Keyword, KeywordStatus, PhraseComponent, Reserved,
    SpecialMethod, NUKTA,
};

/// (keyword, canonical spelling, reserved for later?)
const KEYWORDS: &[(Keyword, &str, bool)] = &[
    (Keyword::If, "ਜੇ", false),
    (Keyword::Else, "ਨਹੀਂ ਤਾਂ", false),
    (Keyword::While, "ਜਦੋਂ ਤੱਕ", false),
    (Keyword::For, "ਹਰ", false),
    (Keyword::In, "ਵਿੱਚ", false),
    (Keyword::NotIn, "ਵਿੱਚ ਨਹੀਂ", false),
    (Keyword::Break, "ਰੁਕੋ", false),
    (Keyword::Continue, "ਅੱਗੇ", false),
    (Keyword::Pass, "ਛੱਡੋ", false),
    (Keyword::Def, "ਕਾਰਜ", false),
    (Keyword::Return, "ਮੋੜੋ", false),
    (Keyword::Lambda, "ਝੱਟ", false),
    (Keyword::Class, "ਸ਼੍ਰੇਣੀ", false),
    (Keyword::Import, "ਲਿਆਓ", false),
    (Keyword::From, "ਤੋਂ", false),
    (Keyword::As, "ਵਜੋਂ", false),
    (Keyword::Global, "ਸਾਂਝਾ", false),
    (Keyword::Nonlocal, "ਬਾਹਰਲਾ", false),
    (Keyword::Del, "ਮਿਟਾਓ", false),
    (Keyword::Try, "ਕੋਸ਼ਿਸ਼", false),
    (Keyword::Except, "ਫੜੋ", false),
    (Keyword::Finally, "ਅਖੀਰ", false),
    (Keyword::Raise, "ਸੁੱਟੋ", false),
    (Keyword::Assert, "ਯਕੀਨੀ", false),
    (Keyword::With, "ਨਾਲ", false),
    (Keyword::True, "ਸੱਚ", false),
    (Keyword::False, "ਝੂਠ", false),
    (Keyword::None, "ਖਾਲੀ", false),
    (Keyword::And, "ਅਤੇ", false),
    (Keyword::Or, "ਜਾਂ", false),
    (Keyword::Not, "ਨਹੀਂ", false),
    (Keyword::Is, "ਹੈ", false),
    (Keyword::IsNot, "ਹੈ ਨਹੀਂ", false),
    (Keyword::Yield, "ਦਿਓ", true),
    (Keyword::Match, "ਮਿਲਾਓ", true),
    (Keyword::Case, "ਹਾਲਤ", true),
    (Keyword::Await, "ਉਡੀਕੋ", true),
    (Keyword::Async, "ਅਸਮਕਾਲੀ", true),
];

/// Looks up a keyword the way the lexer will: one word, or two words as a phrase.
fn lex_keyword(text: &str) -> Option<Keyword> {
    match text.split_once(' ') {
        Some((a, b)) => match_phrase(a, b),
        None => match lookup(text) {
            Some(Reserved::Keyword(k)) => Some(k),
            _ => None,
        },
    }
}

/// Inserts a nukta after the first character of every word.
fn with_extra_nukta(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut chars = word.chars();
            let first = chars.next().unwrap();
            format!("{first}{NUKTA}{}", chars.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn table_covers_every_keyword_in_order() {
    let listed: Vec<Keyword> = KEYWORDS.iter().map(|&(k, _, _)| k).collect();
    assert_eq!(listed, Keyword::ALL);
}

#[test]
fn canonical_spellings() {
    for &(kw, text, _) in KEYWORDS {
        assert_eq!(kw.canonical(), text, "{kw:?}");
        assert_eq!(kw.to_string(), text);
        assert_eq!(kw.is_phrase(), text.contains(' '), "{kw:?}");
    }
}

#[test]
fn status() {
    for &(kw, _, reserved) in KEYWORDS {
        let expected = if reserved {
            KeywordStatus::Reserved
        } else {
            KeywordStatus::Active
        };
        assert_eq!(kw.status(), expected, "{kw:?}");
    }
}

#[test]
fn every_keyword_is_found_by_its_canonical_spelling() {
    for &(kw, text, _) in KEYWORDS {
        assert_eq!(lex_keyword(text), Some(kw), "{text}");
        if !kw.is_phrase() {
            assert_eq!(lookup_canonical(text), Some(Reserved::Keyword(kw)));
            assert!(is_reserved(text));
        }
    }
}

#[test]
fn every_keyword_is_found_with_an_extra_nukta() {
    for &(kw, text, _) in KEYWORDS {
        let variant = with_extra_nukta(text);
        assert_ne!(variant, text);
        assert_eq!(lex_keyword(&variant), Some(kw), "{variant}");
    }
}

#[test]
fn every_keyword_is_found_without_its_nuktas() {
    for &(kw, text, _) in KEYWORDS {
        let bare: String = text.chars().filter(|&c| c != NUKTA).collect();
        assert_eq!(lex_keyword(&bare), Some(kw), "{bare}");
    }
}

#[test]
fn real_nukta_spellings() {
    // ਸ਼ and ਖ਼ are written as letter + U+0A3C in NFC (the precomposed letters
    // are composition exclusions), so these are what the lexer will see.
    assert_eq!(
        lookup("ਖ\u{0A3C}ਾਲੀ"),
        Some(Reserved::Keyword(Keyword::None))
    );
    assert_eq!(lookup("ਸ੍ਰੇਣੀ"), Some(Reserved::Keyword(Keyword::Class)));
    assert_eq!(lookup("ਕੋਸਿਸ"), Some(Reserved::Keyword(Keyword::Try)));
    assert_eq!(
        lookup("ਕੋਸ\u{0A3C}ਿਸ"),
        Some(Reserved::Keyword(Keyword::Try))
    );
}

#[test]
fn canonical_lookup_does_not_fold() {
    assert_eq!(lookup_canonical("ਖ\u{0A3C}ਾਲੀ"), None);
    assert_eq!(lookup_canonical("ਕੋਸਿਸ"), None);
}

#[test]
fn phrase_words() {
    assert_eq!(Keyword::Else.phrase_words(), Some(("ਨਹੀਂ", "ਤਾਂ")));
    assert_eq!(Keyword::If.phrase_words(), None);
    for word in ["ਨਹੀਂ", "ਜਦੋਂ", "ਵਿੱਚ", "ਹੈ", "ਹ\u{0A3C}ੈ"] {
        assert!(can_start_phrase(word), "{word}");
    }
    for word in ["ਜੇ", "ਤਾਂ", "ਤੱਕ", "ਨਾਮ"] {
        assert!(!can_start_phrase(word), "{word}");
    }
    // Word order matters.
    assert_eq!(match_phrase("ਨਹੀਂ", "ਵਿੱਚ"), None);
    assert_eq!(match_phrase("ਨਹੀਂ", "ਹੈ"), None);
}

#[test]
fn phrase_components_are_reserved_and_suggest_their_phrase() {
    let expected = [
        ("ਤਾਂ", Keyword::Else),
        ("ਤੱਕ", Keyword::While),
        ("ਜਦੋਂ", Keyword::While),
    ];
    let all: Vec<PhraseComponent> = PhraseComponent::all().collect();
    assert_eq!(all.len(), expected.len());
    for (component, (text, phrase)) in all.into_iter().zip(expected) {
        assert_eq!(component.canonical(), text);
        assert_eq!(component.phrase(), Some(phrase));
        assert_eq!(lookup(text), Some(Reserved::PhraseComponent(component)));
        assert_eq!(
            lookup(&with_extra_nukta(text)),
            Some(Reserved::PhraseComponent(component))
        );
        assert!(is_reserved(text));
    }
}

#[test]
fn ordinary_words_are_not_reserved() {
    for word in [
        "",
        "x",
        "ਨਾਮ",
        "ਗਿਣਤੀ",
        "ਆਪ",
        "ਜੇਕਰ",
        "ਨਹੀਂ ਤਾਂ",
        "ਲਿਖੋ",
        "ਗਲਤੀ",
    ] {
        assert_eq!(lookup(word), None, "{word:?}");
        assert!(!is_reserved(word));
    }
}

#[test]
fn fold_nukta_borrows_when_there_is_nothing_to_fold() {
    assert!(matches!(fold_nukta("ਜੇ"), std::borrow::Cow::Borrowed(_)));
    assert_eq!(fold_nukta("ਖ\u{0A3C}ਾਲੀ"), "ਖਾਲੀ");
}

#[test]
fn builtins() {
    let expected = [
        (Builtin::Print, "ਲਿਖੋ"),
        (Builtin::Input, "ਪੁੱਛੋ"),
        (Builtin::Len, "ਲੰਬਾਈ"),
        (Builtin::Range, "ਲੜੀ"),
        (Builtin::Type, "ਕਿਸਮ"),
        (Builtin::Sum, "ਜੋੜ"),
        (Builtin::Min, "ਘੱਟੋ_ਘੱਟ"),
        (Builtin::Max, "ਵੱਧੋ_ਵੱਧ"),
        (Builtin::Sorted, "ਤਰਤੀਬ"),
        (Builtin::Open, "ਖੋਲ੍ਹੋ"),
        (Builtin::Super, "ਮੂਲ"),
        (Builtin::Isinstance, "ਕਿਸਮ_ਹੈ"),
        (Builtin::Enumerate, "ਨੰਬਰਵਾਰ"),
        (Builtin::Zip, "ਜੋੜੀਆਂ"),
        (Builtin::Round, "ਗੋਲ"),
    ];
    assert_eq!(Builtin::ALL.len(), expected.len());
    for (b, text) in expected {
        assert_eq!(b.canonical(), text);
        assert_eq!(Builtin::from_name(text), Some(b));
    }
    assert!(Builtin::Super.under_review());
    assert!(!Builtin::Print.under_review());
}

#[test]
fn types() {
    let expected = [
        (BuiltinType::Int, "ਪੂਰਨ"),
        (BuiltinType::Float, "ਦਸ਼ਮਲਵ"),
        (BuiltinType::Str, "ਲਿਖਤ"),
        (BuiltinType::Bool, "ਤਰਕ"),
        (BuiltinType::List, "ਸੂਚੀ"),
        (BuiltinType::Dict, "ਕੋਸ਼"),
        (BuiltinType::Set, "ਸਮੂਹ"),
        (BuiltinType::Tuple, "ਜੁੱਟ"),
    ];
    assert_eq!(BuiltinType::ALL.len(), expected.len());
    for (t, text) in expected {
        assert_eq!(t.canonical(), text);
        assert_eq!(BuiltinType::from_name(text), Some(t));
    }
    // Built-in names are nukta-folded like keywords (SPEC §3.2, DECISIONS D007).
    assert_eq!(BuiltinType::from_name("ਕੋਸ"), Some(BuiltinType::Dict));
    assert_eq!(BuiltinType::from_name("ਦਸਮਲਵ"), Some(BuiltinType::Float));
}

#[test]
fn exceptions() {
    use BuiltinException as E;
    let expected = [
        (E::Error, "ਗਲਤੀ", None),
        (E::ValueError, "ਮੁੱਲ_ਗਲਤੀ", Some(E::Error)),
        (E::TypeError, "ਕਿਸਮ_ਗਲਤੀ", Some(E::Error)),
        (E::NameError, "ਨਾਮ_ਗਲਤੀ", Some(E::Error)),
        (E::IndexError, "ਸੂਚਕ_ਗਲਤੀ", Some(E::Error)),
        (E::KeyError, "ਕੁੰਜੀ_ਗਲਤੀ", Some(E::Error)),
        (E::ZeroDivisionError, "ਸਿਫ਼ਰ_ਭਾਗ_ਗਲਤੀ", Some(E::Error)),
        (E::AttributeError, "ਗੁਣ_ਗਲਤੀ", Some(E::Error)),
        (E::AssertionError, "ਯਕੀਨੀ_ਗਲਤੀ", Some(E::Error)),
        (E::ImportError, "ਲਿਆਓ_ਗਲਤੀ", Some(E::Error)),
        (E::FileError, "ਫ਼ਾਈਲ_ਗਲਤੀ", Some(E::Error)),
        (E::RecursionError, "ਦੁਹਰਾਓ_ਗਲਤੀ", Some(E::Error)),
    ];
    assert_eq!(E::ALL.len(), expected.len());
    for (e, text, parent) in expected {
        assert_eq!(e.canonical(), text);
        assert_eq!(E::from_name(text), Some(e));
        assert_eq!(e.parent(), parent, "{e:?}");
    }
}

#[test]
fn special_methods() {
    assert_eq!(SpecialMethod::Init.canonical(), "__ਸ਼ੁਰੂ__");
    assert_eq!(SpecialMethod::Str.canonical(), "__ਲਿਖਤ__");
    assert_eq!(SpecialMethod::Enter.canonical(), "__ਦਾਖਲ__");
    assert_eq!(SpecialMethod::Exit.canonical(), "__ਨਿਕਾਸ__");
    assert_eq!(SpecialMethod::ALL.len(), 4);
    assert_eq!(
        SpecialMethod::from_name("__ਸ਼ੁਰੂ__"),
        Some(SpecialMethod::Init)
    );
}

#[test]
fn ids_round_trip() {
    for k in Keyword::ALL {
        assert!(!k.id().is_empty());
    }
    assert_eq!(Keyword::NotIn.id(), "not_in");
    assert_eq!(
        BuiltinException::ZeroDivisionError.id(),
        "zero_division_error"
    );
}

#[test]
fn built_in_names_are_nukta_folded() {
    use BuiltinException as E;
    // With a nukta added, and with nuktas removed.
    assert_eq!(E::from_name("ਗ\u{0A3C}ਲਤੀ"), Some(E::Error));
    assert_eq!(E::from_name("ਸਿਫਰ_ਭਾਗ_ਗਲਤੀ"), Some(E::ZeroDivisionError));
    assert_eq!(E::from_name("ਫਾਈਲ_ਗਲਤੀ"), Some(E::FileError));
    assert_eq!(
        SpecialMethod::from_name("__ਸੁਰੂ__"),
        Some(SpecialMethod::Init)
    );
    assert_eq!(Builtin::from_name("ਖ\u{0A3C}ੋਲ੍ਹੋ"), Some(Builtin::Open));
    // Folding never makes an unrelated name match.
    assert_eq!(E::from_name("ਗਲਤ"), None);
    // Every entry is found by its canonical spelling and with an extra nukta.
    for &b in Builtin::ALL {
        assert_eq!(
            Builtin::from_name(&with_extra_nukta(b.canonical())),
            Some(b)
        );
    }
    for &t in BuiltinType::ALL {
        assert_eq!(
            BuiltinType::from_name(&with_extra_nukta(t.canonical())),
            Some(t)
        );
    }
    for &e in E::ALL {
        assert_eq!(E::from_name(&with_extra_nukta(e.canonical())), Some(e));
    }
}
