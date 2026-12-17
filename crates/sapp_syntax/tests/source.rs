//! Source map, normalizer and diagnostic rendering.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use proptest::prelude::*;
use sapp_diag::{Code, Diagnostic, Hint, SourceView, Span};
use sapp_syntax::SourceFile;
use unicode_normalization::UnicodeNormalization;

#[test]
fn render_expected_token() {
    let f = SourceFile::new("ਉਦਾਹਰਨ.sapp", "ਲਿਖੋ(੧)\n\nਜੇ ਗਿਣਤੀ > ੫\n    ਲਿਖੋ(੨)\n");
    let at = f.text().find('੫').unwrap() + '੫'.len_utf8();
    let d = Diagnostic::new(Code::E0102)
        .arg("x", ":")
        .at(Span::point(at))
        .hint(Hint::InsertHere, vec![("x", ":".to_owned())]);
    insta::assert_snapshot!(d.render(&f));
}

#[test]
fn render_wide_span_on_line_ten() {
    let mut text = String::new();
    for _ in 0..9 {
        text.push('\n');
    }
    text.push_str("ਕ = ਸ਼ਹਿਰ + ੧੦");
    let f = SourceFile::new("a.sapp", &text);
    let start = f.text().find('ਸ').unwrap();
    let end = f.text().find(" +").unwrap();
    let d = Diagnostic::new(Code::R0201)
        .arg("name", "ਸ਼ਹਿਰ")
        .at(Span::new(start, end));
    insta::assert_snapshot!(d.render(&f));
}

#[test]
fn render_non_nfc_source_points_at_original() {
    // Precomposed U+0A36 in the original; columns still count what is seen.
    let f = SourceFile::new("a.sapp", "\u{0A36}ਹਿਰ ? x");
    let q = f.text().find('?').unwrap();
    let d = Diagnostic::new(Code::E0001)
        .arg("c", "?")
        .at(Span::new(q, q + 1));
    insta::assert_snapshot!(d.render(&f));
}

#[test]
fn render_invalid_utf8() {
    let e = SourceFile::from_bytes("a.sapp", b"x = 1\ny = \xff\n").unwrap_err();
    insta::assert_snapshot!(e.diagnostic.render(&e.file));
}

#[test]
fn render_without_span() {
    let f = SourceFile::new("a.sapp", "");
    insta::assert_snapshot!(Diagnostic::new(Code::E0007).render(&f));
}

fn gurmukhi_soup() -> impl Strategy<Value = String> {
    let pieces = prop::collection::vec(
        prop_oneof![
            "[\\u{0A00}-\\u{0A7F}]",
            Just("\u{0A36}".to_owned()),
            Just("\u{0A3C}".to_owned()),
            Just("\u{0301}".to_owned()),
            Just("\u{200D}".to_owned()),
            Just("e\u{0301}".to_owned()),
            Just("\u{1100}\u{1161}".to_owned()),
            Just("\r\n".to_owned()),
            Just("\n".to_owned()),
            Just(" ".to_owned()),
            "[a-z]",
            any::<char>().prop_map(String::from),
        ],
        0..40,
    );
    pieces.prop_map(|v| v.concat())
}

proptest! {
    #[test]
    fn normalized_text_is_whole_file_nfc(s in gurmukhi_soup()) {
        let f = SourceFile::new("p", &s);
        let expected: String = s.strip_prefix('\u{FEFF}').unwrap_or(&s).nfc().collect();
        prop_assert_eq!(f.text(), expected.as_str());
    }

    #[test]
    fn every_offset_resolves_without_panic(s in gurmukhi_soup()) {
        let f = SourceFile::new("p", &s);
        let mut last = None;
        for i in 0..=f.text().len() + 2 {
            let (a, b) = f.resolve(Span::new(i, i + 1));
            prop_assert!(a.line >= 1 && a.column >= 1);
            prop_assert!((b.line, b.column) >= (a.line, a.column));
            if let Some(prev) = last {
                prop_assert!((a.line, a.column) >= prev, "locations go backwards");
            }
            last = Some((a.line, a.column));
            let _ = Diagnostic::new(Code::E0001).arg("c", "x").at(Span::new(i, i + 3)).render(&f);
        }
    }

    #[test]
    fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..64)) {
        match SourceFile::from_bytes("p", &bytes) {
            Ok(f) => { let _ = f.text(); }
            Err(e) => { let _ = e.diagnostic.render(&e.file); }
        }
    }
}
