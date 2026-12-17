//! Property tests: the lexer never panics, whatever the input.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use proptest::prelude::*;
use sapp_syntax::{lex, lex_str, SourceFile, TokenKind};

fn source_like() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        "[\\u{0A00}-\\u{0A7F}]{1,4}",
        Just("ਨਹੀਂ ਤਾਂ".to_owned()),
        Just("ਜਦੋਂ".to_owned()),
        Just("ਤੱਕ".to_owned()),
        Just("ਵਿੱਚ ਨਹੀਂ".to_owned()),
        Just("\u{0A3C}".to_owned()),
        Just("\u{200D}".to_owned()),
        Just("\n".to_owned()),
        Just("\r\n".to_owned()),
        Just("\r".to_owned()),
        Just("\t".to_owned()),
        Just("    ".to_owned()),
        Just("\"".to_owned()),
        Just("'''".to_owned()),
        Just("\\".to_owned()),
        Just("\\u{".to_owned()),
        Just("#".to_owned()),
        "[0-9_.]{1,4}",
        "[\\u{0A66}-\\u{0A6F}_.]{1,4}",
        "[-+*/%=<>!&|^~()\\[\\]{},:.;]{1,3}",
        "[a-z_]{1,3}",
        any::<char>().prop_map(String::from),
    ];
    prop::collection::vec(piece, 0..60).prop_map(|v| v.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn lexer_never_panics(s in source_like()) {
        let _ = lex_str(&s);
    }

    #[test]
    fn lexer_never_panics_on_any_string(s in any::<String>()) {
        let _ = lex_str(&s);
    }

    #[test]
    fn successful_lex_is_well_formed(s in source_like()) {
        let file = SourceFile::new("p", &s);
        if let Ok(tokens) = lex(&file) {
            prop_assert_eq!(tokens.last().map(|t| &t.kind), Some(&TokenKind::Eof));
            let indents = tokens.iter().filter(|t| t.kind == TokenKind::Indent).count();
            let dedents = tokens.iter().filter(|t| t.kind == TokenKind::Dedent).count();
            prop_assert_eq!(indents, dedents);
            for t in &tokens {
                prop_assert!(t.span.start <= t.span.end && t.span.end <= file.text().len());
            }
        }
    }
}

fn program_like() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just("ਜੇ ".to_owned()),
        Just("ਨਹੀਂ ਤਾਂ".to_owned()),
        Just("ਹਰ ਕ ਵਿੱਚ ".to_owned()),
        Just("ਕਾਰਜ f(".to_owned()),
        Just("ਸ਼੍ਰੇਣੀ ਕ".to_owned()),
        Just("ਕੋਸ਼ਿਸ਼:".to_owned()),
        Just("ਫੜੋ ".to_owned()),
        Just("ਮੋੜੋ ".to_owned()),
        Just("ਝੱਟ ਕ: ".to_owned()),
        Just("ਲਿਆਓ ".to_owned()),
        Just("ਤੋਂ ".to_owned()),
        Just(":\n    ".to_owned()),
        Just("\n".to_owned()),
        Just("    ".to_owned()),
        "[-+*/%=<>()\\[\\]{},:.;]{1,2}",
        "[ਕਖਗ]",
        "[੦-੯]{1,2}",
        Just("'ਲ'".to_owned()),
        Just(" ".to_owned()),
    ];
    prop::collection::vec(piece, 0..40).prop_map(|v| v.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(3000))]

    #[test]
    fn parser_never_panics(s in program_like()) {
        let file = SourceFile::new("p", &s);
        match sapp_syntax::compile(&file) {
            Ok(m) => { let _ = sapp_syntax::dump_module(&file, &m); }
            Err(d) => { let _ = d.render(&file); }
        }
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_crash(depth in 0usize..400, open in prop_oneof![Just("("), Just("["), Just("-"), Just("ਨਹੀਂ ")]) {
        let close = match open { "(" => ")", "[" => "]", _ => "" };
        let s = format!("x = {}੧{}\n", open.repeat(depth), close.repeat(depth));
        let _ = sapp_syntax::compile(&SourceFile::new("p", &s));
    }
}
