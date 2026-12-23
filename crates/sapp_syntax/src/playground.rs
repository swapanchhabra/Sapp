//! Generates `playground/words.js`: every name from `keywords.toml` with its
//! romanized spelling, and every diagnostic with its English gloss. The
//! playground uses them for typing help, highlighting and translations.

use crate::keywords::{Keyword, KeywordStatus, WORDS};
use sapp_diag::catalogue::{Hint, ENTRIES};

fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The module as JavaScript text.
pub fn words_js() -> String {
    let mut out = String::from(
        "// Generated from keywords.toml and the diagnostic catalogue. Do not edit by hand.\n\
         // Regenerate with: SAPP_BLESS=1 cargo test -p sapp_syntax\n\n\
         // [kind, owner, id, Gurmukhi, romanized]\nexport const WORDS = [\n",
    );
    let reserved = |id: &str| {
        Keyword::ALL
            .iter()
            .any(|k| k.id() == id && k.status() == KeywordStatus::Reserved)
    };
    for w in WORDS {
        let mut kind = format!("{:?}", w.kind);
        if kind == "Keyword" && reserved(w.id) {
            kind = "Reserved".to_owned();
        }
        let row = [&kind, w.owner, w.id, w.canonical, w.roman].map(json);
        out.push_str(&format!("  [{}],\n", row.join(", ")));
    }
    out.push_str("];\n\n// [Punjabi template, English template]\nexport const MESSAGES = [\n");
    let hints = Hint::ALL.iter().map(|h| h.entry()).map(|(p, e, _)| (p, e));
    for (punjabi, english) in ENTRIES.iter().map(|e| (e.punjabi, e.english)).chain(hints) {
        out.push_str(&format!("  [{}, {}],\n", json(punjabi), json(english)));
    }
    out.push_str("];\n");
    out
}
