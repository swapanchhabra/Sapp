//! Keywords, reserved words and built-in names.
//!
//! Everything here is generated from `keywords.toml` by `build.rs`; this module
//! only adds the lookup functions the lexer needs.
//!
//! All lookup functions expect their input to be **NFC-normalized** already
//! (the normalizer runs on the whole file before lexing, SPEC §2.1).
//! Keyword matching is nukta-folded (SPEC §3.2); built-in names are ordinary
//! identifiers and are matched exactly (SPEC §3.1).

use std::borrow::Cow;

include!(concat!(env!("OUT_DIR"), "/keywords_generated.rs"));

/// U+0A3C GURMUKHI SIGN NUKTA.
pub const NUKTA: char = '\u{0A3C}';

/// Whether a keyword is usable now or only reserved for a later version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeywordStatus {
    /// Part of the language in this version.
    Active,
    /// Cannot be used as a name; the feature comes later.
    Reserved,
}

/// A word that exists only inside phrase keywords (for example the second word
/// of `else`). Reserved on its own; using it alone is error E0006.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PhraseComponent(usize);

impl PhraseComponent {
    /// Every phrase component, in `keywords.toml` order.
    pub fn all() -> impl Iterator<Item = PhraseComponent> {
        (0..PHRASE_COMPONENTS.len()).map(PhraseComponent)
    }

    /// Canonical spelling (NFC).
    pub fn canonical(self) -> &'static str {
        PHRASE_COMPONENTS.get(self.0).copied().unwrap_or_default()
    }

    /// The first phrase keyword that contains this word, used for the
    /// "did you mean …?" suggestion of E0006.
    pub fn phrase(self) -> Option<Keyword> {
        let folded = fold_nukta(self.canonical());
        PHRASES_FOLDED
            .iter()
            .find(|(first, second, _)| *first == folded || *second == folded)
            .map(|&(_, _, kw)| kw)
    }
}

/// A single word that cannot be used as an identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reserved {
    /// A single-word keyword (active or reserved).
    Keyword(Keyword),
    /// A word that only exists inside a phrase keyword.
    PhraseComponent(PhraseComponent),
}

/// Removes every nukta (U+0A3C), if keyword folding is enabled.
/// Borrows when there is nothing to remove.
pub fn fold_nukta(word: &str) -> Cow<'_, str> {
    if NUKTA_FOLDING && word.contains(NUKTA) {
        Cow::Owned(word.chars().filter(|&c| c != NUKTA).collect())
    } else {
        Cow::Borrowed(word)
    }
}

/// Looks up one word as the lexer sees it: nukta-folded, so `ਖ਼ਾਲੀ` finds the
/// same keyword as `ਖਾਲੀ`. Phrase keywords are not found here; see
/// [`match_phrase`].
pub fn lookup(word: &str) -> Option<Reserved> {
    lookup_folded_generated(&fold_nukta(word))
}

/// Looks up one word by its exact canonical spelling (no folding).
/// The formatter uses this to tell whether a keyword is spelled canonically.
pub fn lookup_canonical(word: &str) -> Option<Reserved> {
    lookup_canonical_generated(word)
}

/// Whether `word` can never be an identifier (SPEC §3.2, error E0107).
pub fn is_reserved(word: &str) -> bool {
    lookup(word).is_some()
}

/// Whether some phrase keyword starts with `word` (nukta-folded), so the lexer
/// should look at the next word on the same line.
pub fn can_start_phrase(word: &str) -> bool {
    let folded = fold_nukta(word);
    PHRASES_FOLDED.iter().any(|(first, _, _)| *first == folded)
}

/// The phrase keyword made of `first` followed by `second`, nukta-folded.
pub fn match_phrase(first: &str, second: &str) -> Option<Keyword> {
    let (first, second) = (fold_nukta(first), fold_nukta(second));
    PHRASES_FOLDED
        .iter()
        .find(|(a, b, _)| *a == first && *b == second)
        .map(|&(_, _, kw)| kw)
}

impl Keyword {
    /// The two words of a phrase keyword, or `None` for a single-word keyword.
    pub fn phrase_words(self) -> Option<(&'static str, &'static str)> {
        self.canonical().split_once(' ')
    }
}

impl std::fmt::Display for Keyword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.canonical())
    }
}

/// Which built-in type (or file object) a [`Method`] belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MethodOwner {
    /// A built-in type such as ਸੂਚੀ.
    Type(BuiltinType),
    /// A file object returned by `ਖੋਲ੍ਹੋ`.
    File,
}

/// Which table of `keywords.toml` a [`Word`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WordKind {
    /// A keyword, active or reserved.
    Keyword,
    /// A built-in function.
    Builtin,
    /// A built-in type.
    Type,
    /// A special method such as the constructor.
    SpecialMethod,
    /// A standard-library module.
    Module,
    /// A built-in exception class.
    Exception,
    /// A keyword argument of a built-in function.
    Parameter,
    /// A method of a built-in type.
    Method,
    /// A member of a standard-library module.
    ModuleMember,
}

/// One entry of `keywords.toml`, for tools that need the romanized spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Word {
    /// The table it comes from.
    pub kind: WordKind,
    /// `id` of the function, type or module it belongs to, or empty.
    pub owner: &'static str,
    /// The `id`; for exceptions, the Python name.
    pub id: &'static str,
    /// Canonical spelling (NFC).
    pub canonical: &'static str,
    /// Romanized spelling; empty for exceptions.
    pub roman: &'static str,
}
