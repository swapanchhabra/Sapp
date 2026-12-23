//! Generates the keyword and built-in name tables from `keywords.toml`.
//!
//! `keywords.toml` (at the repository root) is the single source of truth for
//! every Gurmukhi word the implementation knows about. This script reads it,
//! validates it and writes `$OUT_DIR/keywords_generated.rs`, which
//! `src/keywords.rs` includes. Any problem in the file fails the build with a
//! list of every error found.

// A build script is not reachable from user input (golden rule 4): it runs at
// compile time on a file we control, and reporting errors on stderr and exiting
// is how a build script fails.
#![allow(clippy::print_stderr, clippy::indexing_slicing, missing_docs)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;

use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;

const NUKTA: char = '\u{0A3C}';

// ---------------------------------------------------------------- file format

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    meta: Meta,
    keyword: Vec<KeywordEntry>,
    phrase_components: PhraseComponents,
    builtin: Vec<NameEntry>,
    #[serde(rename = "type")]
    type_: Vec<NameEntry>,
    exception: Vec<ExceptionEntry>,
    special_method: Vec<NameEntry>,
    #[serde(default)]
    parameter: Vec<ParameterEntry>,
    #[serde(default)]
    method: Vec<MethodEntry>,
    #[serde(default)]
    module: Vec<NameEntry>,
    #[serde(default)]
    module_member: Vec<MemberEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ParameterEntry {
    id: String,
    builtin: String,
    canonical: String,
    roman: String,
    #[serde(default)]
    review: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MethodEntry {
    #[serde(rename = "type")]
    type_: String,
    id: String,
    canonical: String,
    roman: String,
    #[serde(default)]
    review: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemberEntry {
    module: String,
    id: String,
    canonical: String,
    roman: String,
    #[serde(default)]
    review: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Meta {
    // Read so that `deny_unknown_fields` accepts them; not used in code yet.
    #[allow(dead_code)]
    language: String,
    #[allow(dead_code)]
    language_gurmukhi: String,
    spec_version: String,
    source_normalization: String,
    keyword_nukta_folding: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeywordEntry {
    id: String,
    canonical: String,
    roman: String,
    meaning: String,
    status: String,
    #[serde(default)]
    review: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhraseComponents {
    words: Vec<String>,
}

/// Built-in functions, built-in types and special method names share a shape.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NameEntry {
    id: String,
    canonical: String,
    roman: String,
    #[serde(default)]
    #[allow(dead_code)]
    note: Option<String>,
    #[serde(default)]
    review: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExceptionEntry {
    id: String,
    canonical: String,
    python: String,
    #[serde(default)]
    parent: Option<String>,
    #[serde(default)]
    review: bool,
}

// ---------------------------------------------------------------- validation

/// Collects every problem so one build reports all of them.
#[derive(Default)]
struct Errors(Vec<String>);

impl Errors {
    fn push(&mut self, msg: impl Into<String>) {
        self.0.push(msg.into());
    }
}

fn nfc(s: &str) -> String {
    s.nfc().collect()
}

fn fold(s: &str, folding: bool) -> String {
    if folding {
        s.chars().filter(|&c| c != NUKTA).collect()
    } else {
        s.to_owned()
    }
}

/// `snake_case` id → `UpperCamel` Rust variant name.
fn variant_name(id: &str) -> String {
    id.split('_')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn check_id(id: &str, what: &str, errors: &mut Errors) {
    let ok = id.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !id.contains("__")
        && !id.ends_with('_');
    if !ok {
        errors.push(format!("{what} id {id:?} must be lower snake_case ASCII"));
    }
}

/// A word must lex as one identifier-shaped token (UAX #31).
fn is_identifier_word(word: &str) -> bool {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) if first == '_' || unicode_ident::is_xid_start(first) => {
            chars.all(unicode_ident::is_xid_continue)
        }
        _ => false,
    }
}

fn check_unique_ids<'a>(ids: impl Iterator<Item = &'a str>, what: &str, errors: &mut Errors) {
    let mut seen = BTreeSet::new();
    for id in ids {
        check_id(id, what, errors);
        if !seen.insert(id) {
            errors.push(format!("duplicate {what} id {id:?}"));
        }
    }
}

// ---------------------------------------------------------------- model

struct Keyword {
    variant: String,
    id: String,
    canonical: String,
    /// Folded words: one for a single-word keyword, two for a phrase keyword.
    folded_words: Vec<String>,
    roman: String,
    meaning: String,
    reserved: bool,
    review: bool,
}

struct Name {
    variant: String,
    id: String,
    canonical: String,
    review: bool,
    /// `roman` for built-ins/types/special methods, `python` for exceptions.
    gloss: String,
    parent: Option<String>,
}

// ---------------------------------------------------------------- main

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let path = manifest_dir.join("../../keywords.toml");
    println!("cargo:rerun-if-changed={}", path.display());
    println!("cargo:rerun-if-changed=build.rs");

    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => fail(&[format!("cannot read {}: {e}", path.display())]),
    };
    let file: File = match toml::from_str(&text) {
        Ok(f) => f,
        Err(e) => fail(&[format!("keywords.toml: {e}")]),
    };

    let mut errors = Errors::default();
    let code = generate(&file, &mut errors);
    if !errors.0.is_empty() {
        fail(&errors.0);
    }

    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default())
        .join("keywords_generated.rs");
    if let Err(e) = std::fs::write(&out, code) {
        fail(&[format!("cannot write {}: {e}", out.display())]);
    }
}

fn fail(errors: &[String]) -> ! {
    for e in errors {
        eprintln!("error: keywords.toml: {e}");
    }
    std::process::exit(1);
}

fn generate(file: &File, errors: &mut Errors) -> String {
    let folding = file.meta.keyword_nukta_folding;
    if file.meta.source_normalization != "NFC" {
        errors.push(format!(
            "meta.source_normalization must be \"NFC\", found {:?}",
            file.meta.source_normalization
        ));
    }

    // -------- keywords
    check_unique_ids(
        file.keyword.iter().map(|k| k.id.as_str()),
        "keyword",
        errors,
    );
    let mut keywords = Vec::new();
    for k in &file.keyword {
        let canonical = nfc(&k.canonical);
        let words: Vec<&str> = canonical.split(' ').collect();
        if words.iter().any(|w| w.is_empty()) {
            errors.push(format!(
                "keyword {:?}: words must be separated by exactly one space, with none around them",
                k.id
            ));
        }
        if words.len() > 2 {
            errors.push(format!(
                "keyword {:?}: at most two words are supported",
                k.id
            ));
        }
        for w in &words {
            if !is_identifier_word(w) {
                errors.push(format!(
                    "keyword {:?}: {w:?} is not a valid identifier-shaped word",
                    k.id
                ));
            }
        }
        let reserved = match k.status.as_str() {
            "active" => false,
            "reserved" => true,
            other => {
                errors.push(format!(
                    "keyword {:?}: status must be \"active\" or \"reserved\", found {other:?}",
                    k.id
                ));
                false
            }
        };
        keywords.push(Keyword {
            variant: variant_name(&k.id),
            id: k.id.clone(),
            folded_words: words.iter().map(|w| fold(w, folding)).collect(),
            canonical,
            roman: k.roman.clone(),
            meaning: k.meaning.clone(),
            reserved,
            review: k.review,
        });
    }

    // -------- phrase components
    let components: Vec<(String, String)> = file
        .phrase_components
        .words
        .iter()
        .map(|w| {
            let c = nfc(w);
            if !is_identifier_word(&c) {
                errors.push(format!("phrase component {w:?} is not identifier-shaped"));
            }
            let f = fold(&c, folding);
            (c, f)
        })
        .collect();

    // Every reserved single word, folded → description (for collision checks).
    let mut words: BTreeMap<String, String> = BTreeMap::new();
    let mut insert_word = |folded: &str, what: String, errors: &mut Errors| {
        if let Some(prev) = words.insert(folded.to_owned(), what.clone()) {
            errors.push(format!(
                "{what} and {prev} are the same word after nukta folding ({folded:?})"
            ));
        }
    };
    for k in keywords.iter().filter(|k| k.folded_words.len() == 1) {
        insert_word(&k.folded_words[0], format!("keyword {:?}", k.id), errors);
    }
    for (c, f) in &components {
        insert_word(f, format!("phrase component {c:?}"), errors);
    }

    // Phrase keywords: distinct, made of reserved words; every component used.
    let mut phrases = BTreeSet::new();
    let mut used_components = BTreeSet::new();
    for k in keywords.iter().filter(|k| k.folded_words.len() == 2) {
        if !phrases.insert(k.folded_words.clone()) {
            errors.push(format!(
                "phrase keyword {:?} duplicates another phrase after nukta folding",
                k.id
            ));
        }
        for w in &k.folded_words {
            if !words.contains_key(w) {
                errors.push(format!(
                    "phrase keyword {:?}: word {w:?} is neither a keyword nor a phrase component",
                    k.id
                ));
            }
            if components.iter().any(|(_, f)| f == w) {
                used_components.insert(w.clone());
            }
        }
    }
    for (c, f) in &components {
        if !used_components.contains(f) {
            errors.push(format!(
                "phrase component {c:?} is not used by any phrase keyword"
            ));
        }
    }

    // -------- names (built-ins, types, exceptions, special methods)
    let builtins = names(&file.builtin, "builtin", errors);
    let types = names(&file.type_, "type", errors);
    let special = names(&file.special_method, "special_method", errors);
    check_unique_ids(
        file.exception.iter().map(|e| e.id.as_str()),
        "exception",
        errors,
    );
    let exceptions: Vec<Name> = file
        .exception
        .iter()
        .map(|e| Name {
            variant: variant_name(&e.id),
            id: e.id.clone(),
            canonical: nfc(&e.canonical),
            review: e.review,
            gloss: e.python.clone(),
            parent: e.parent.clone(),
        })
        .collect();
    check_exception_tree(&exceptions, errors);

    // Names must be identifiers, distinct after nukta folding (they are
    // looked up folded, see DECISIONS D007), and not swallowed by a keyword.
    let mut all_names: BTreeMap<String, String> = BTreeMap::new();
    for (what, list) in [
        ("builtin", &builtins),
        ("type", &types),
        ("exception", &exceptions),
        ("special_method", &special),
    ] {
        if what == "special_method" {
            for n in list.iter() {
                let folded = fold(&n.canonical, folding);
                if let Some(prev) = all_names.insert(folded, format!("{what} {:?}", n.id)) {
                    errors.push(format!(
                        "{what} {:?} and {prev} are the same name after nukta folding",
                        n.id
                    ));
                }
            }
            continue;
        }
        for n in list.iter() {
            if !is_identifier_word(&n.canonical) {
                errors.push(format!(
                    "{what} {:?}: {:?} is not an identifier",
                    n.id, n.canonical
                ));
            }
            if let Some(prev) =
                all_names.insert(fold(&n.canonical, folding), format!("{what} {:?}", n.id))
            {
                errors.push(format!(
                    "{what} {:?} and {prev} are the same name after nukta folding",
                    n.id
                ));
            }
            if let Some(kw) = words.get(&fold(&n.canonical, folding)) {
                errors.push(format!(
                    "{what} {:?} would be read as {kw}; it could never be used",
                    n.id
                ));
            }
        }
    }
    for n in &special {
        let inner = n
            .canonical
            .strip_prefix("__")
            .and_then(|s| s.strip_suffix("__"));
        match inner {
            Some(inner) if is_identifier_word(inner) => {}
            _ => errors.push(format!(
                "special_method {:?}: {:?} must look like __name__",
                n.id, n.canonical
            )),
        }
    }

    let extra = emit_extra(file, folding, &builtins, &types, errors);
    let mut code = emit(
        &file.meta,
        folding,
        &keywords,
        &components,
        &builtins,
        &types,
        &exceptions,
        &special,
    );
    code.push_str(&extra);
    emit_words(&mut code, file);
    code
}

/// One flat table of every name, for tools that need the romanized spelling
/// (the playground's typing help).
fn emit_words(w: &mut String, file: &File) {
    let _ = writeln!(w, "\n/// Every name in `keywords.toml`.");
    let _ = writeln!(w, "pub const WORDS: &[Word] = &[");
    let mut row = |kind: &str, owner: &str, id: &str, canonical: &str, roman: &str| {
        let canonical = nfc(canonical);
        let _ = writeln!(
            w,
            "    Word {{ kind: WordKind::{kind}, owner: {owner:?}, id: {id:?}, \
             canonical: {canonical:?}, roman: {roman:?} }},"
        );
    };
    for k in &file.keyword {
        row("Keyword", "", &k.id, &k.canonical, &k.roman);
    }
    for (kind, names) in [
        ("Builtin", &file.builtin),
        ("Type", &file.type_),
        ("SpecialMethod", &file.special_method),
        ("Module", &file.module),
    ] {
        for n in names {
            row(kind, "", &n.id, &n.canonical, &n.roman);
        }
    }
    for e in &file.exception {
        // Exceptions have a Python name instead of a romanized spelling.
        row("Exception", "", &e.python, &e.canonical, "");
    }
    for p in &file.parameter {
        row("Parameter", &p.builtin, &p.id, &p.canonical, &p.roman);
    }
    for m in &file.method {
        row("Method", &m.type_, &m.id, &m.canonical, &m.roman);
    }
    for m in &file.module_member {
        row("ModuleMember", &m.module, &m.id, &m.canonical, &m.roman);
    }
    let _ = writeln!(w, "];");
}

fn names(entries: &[NameEntry], what: &str, errors: &mut Errors) -> Vec<Name> {
    check_unique_ids(entries.iter().map(|e| e.id.as_str()), what, errors);
    entries
        .iter()
        .map(|e| Name {
            variant: variant_name(&e.id),
            id: e.id.clone(),
            canonical: nfc(&e.canonical),
            review: e.review,
            gloss: e.roman.clone(),
            parent: None,
        })
        .collect()
}

/// Exactly one root, every parent exists, no cycles.
fn check_exception_tree(exceptions: &[Name], errors: &mut Errors) {
    let ids: BTreeSet<&str> = exceptions.iter().map(|e| e.id.as_str()).collect();
    let roots = exceptions.iter().filter(|e| e.parent.is_none()).count();
    if roots != 1 {
        errors.push(format!(
            "exceptions must have exactly one root, found {roots}"
        ));
    }
    for e in exceptions {
        if let Some(p) = &e.parent {
            if !ids.contains(p.as_str()) {
                errors.push(format!("exception {:?}: unknown parent {p:?}", e.id));
            }
        }
        // Walk up; more steps than entries means a cycle.
        let mut current = e.parent.as_deref();
        let mut steps = 0;
        while let Some(p) = current {
            steps += 1;
            if steps > exceptions.len() {
                errors.push(format!("exception {:?}: parent chain has a cycle", e.id));
                break;
            }
            current = exceptions
                .iter()
                .find(|x| x.id == p)
                .and_then(|x| x.parent.as_deref());
        }
    }
}

// ---------------------------------------------------------------- code generation

#[allow(clippy::too_many_arguments)]
fn emit(
    meta: &Meta,
    folding: bool,
    keywords: &[Keyword],
    components: &[(String, String)],
    builtins: &[Name],
    types: &[Name],
    exceptions: &[Name],
    special: &[Name],
) -> String {
    let mut o = String::new();
    let w = &mut o;
    let _ = writeln!(
        w,
        "// @generated by sapp_syntax/build.rs from keywords.toml. Do not edit.\n"
    );
    let _ = writeln!(w, "/// `spec_version` from `keywords.toml`.");
    let _ = writeln!(w, "pub const SPEC_VERSION: &str = {:?};", meta.spec_version);
    let _ = writeln!(
        w,
        "/// Whether keywords are matched with the nukta (U+0A3C) removed."
    );
    let _ = writeln!(w, "pub const NUKTA_FOLDING: bool = {folding};\n");

    // ---- Keyword enum
    let _ = writeln!(w, "/// A keyword of the language (active or reserved).");
    let _ = writeln!(
        w,
        "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]"
    );
    let _ = writeln!(w, "pub enum Keyword {{");
    for k in keywords {
        let _ = writeln!(
            w,
            "    /// `{}` ({}): {}",
            k.canonical,
            k.roman,
            k.meaning.replace('`', "'")
        );
        let _ = writeln!(w, "    {},", k.variant);
    }
    let _ = writeln!(w, "}}\n");

    let _ = writeln!(w, "impl Keyword {{");
    let _ = writeln!(w, "    /// Every keyword, in `keywords.toml` order.");
    let _ = writeln!(w, "    pub const ALL: &'static [Keyword] = &[");
    for k in keywords {
        let _ = writeln!(w, "        Keyword::{},", k.variant);
    }
    let _ = writeln!(w, "    ];\n");
    accessor(
        w,
        "The `id` from `keywords.toml`.",
        "id",
        "&'static str",
        keywords
            .iter()
            .map(|k| (k.variant.as_str(), format!("{:?}", k.id))),
        "Keyword",
    );
    accessor(
        w,
        "Canonical spelling (NFC). Phrase keywords contain one space.",
        "canonical",
        "&'static str",
        keywords
            .iter()
            .map(|k| (k.variant.as_str(), format!("{:?}", k.canonical))),
        "Keyword",
    );
    accessor(
        w,
        "Romanized spelling, for documentation.",
        "roman",
        "&'static str",
        keywords
            .iter()
            .map(|k| (k.variant.as_str(), format!("{:?}", k.roman))),
        "Keyword",
    );
    accessor(
        w,
        "Whether the keyword is part of the language now or only reserved.",
        "status",
        "KeywordStatus",
        keywords.iter().map(|k| {
            (
                k.variant.as_str(),
                if k.reserved {
                    "KeywordStatus::Reserved".to_owned()
                } else {
                    "KeywordStatus::Active".to_owned()
                },
            )
        }),
        "Keyword",
    );
    accessor(
        w,
        "Whether the entry still awaits the maintainer's review.",
        "under_review",
        "bool",
        keywords
            .iter()
            .map(|k| (k.variant.as_str(), k.review.to_string())),
        "Keyword",
    );
    accessor(
        w,
        "Whether this keyword is written as two words.",
        "is_phrase",
        "bool",
        keywords
            .iter()
            .map(|k| (k.variant.as_str(), (k.folded_words.len() == 2).to_string())),
        "Keyword",
    );
    let _ = writeln!(w, "}}\n");

    // ---- word lookup
    let _ = writeln!(w, "/// Index into [`PHRASE_COMPONENTS`].");
    let _ = writeln!(
        w,
        "const fn component(i: usize) -> PhraseComponent {{ PhraseComponent(i) }}\n"
    );
    let _ = writeln!(
        w,
        "/// Canonical spellings of the phrase components, in `keywords.toml` order."
    );
    let _ = writeln!(w, "const PHRASE_COMPONENTS: &[&str] = &[");
    for (c, _) in components {
        let _ = writeln!(w, "    {c:?},");
    }
    let _ = writeln!(w, "];\n");

    let word_entries = || {
        keywords
            .iter()
            .filter(|k| k.folded_words.len() == 1)
            .map(|k| {
                (
                    k.canonical.clone(),
                    k.folded_words[0].clone(),
                    format!("Reserved::Keyword(Keyword::{})", k.variant),
                )
            })
            .chain(components.iter().enumerate().map(|(i, (c, f))| {
                (
                    c.clone(),
                    f.clone(),
                    format!("Reserved::PhraseComponent(component({i}))"),
                )
            }))
    };
    let _ = writeln!(
        w,
        "/// Exact match on the canonical spelling of a single reserved word."
    );
    let _ = writeln!(
        w,
        "fn lookup_canonical_generated(word: &str) -> Option<Reserved> {{"
    );
    let _ = writeln!(w, "    match word {{");
    for (c, _, r) in word_entries() {
        let _ = writeln!(w, "        {c:?} => Some({r}),");
    }
    let _ = writeln!(w, "        _ => None,\n    }}\n}}\n");
    let _ = writeln!(w, "/// Match on an already nukta-folded single word.");
    let _ = writeln!(
        w,
        "fn lookup_folded_generated(folded: &str) -> Option<Reserved> {{"
    );
    let _ = writeln!(w, "    match folded {{");
    for (_, f, r) in word_entries() {
        let _ = writeln!(w, "        {f:?} => Some({r}),");
    }
    let _ = writeln!(w, "        _ => None,\n    }}\n}}\n");

    // ---- phrases
    let _ = writeln!(
        w,
        "/// Phrase keywords as (first word, second word, keyword), both words nukta-folded."
    );
    let _ = writeln!(w, "const PHRASES_FOLDED: &[(&str, &str, Keyword)] = &[");
    for k in keywords.iter().filter(|k| k.folded_words.len() == 2) {
        let _ = writeln!(
            w,
            "    ({:?}, {:?}, Keyword::{}),",
            k.folded_words[0], k.folded_words[1], k.variant
        );
    }
    let _ = writeln!(w, "];\n");

    // ---- names
    name_enum(w, "Builtin", "A built-in function.", builtins, folding);
    name_enum(
        w,
        "BuiltinType",
        "A built-in type (also callable as a conversion).",
        types,
        folding,
    );
    name_enum(
        w,
        "BuiltinException",
        "A built-in exception class.",
        exceptions,
        folding,
    );
    name_enum(
        w,
        "SpecialMethod",
        "A special (dunder) method name.",
        special,
        folding,
    );

    let _ = writeln!(w, "impl BuiltinException {{");
    accessor(
        w,
        "The parent class, or `None` for the root of the hierarchy.",
        "parent",
        "Option<BuiltinException>",
        exceptions.iter().map(|e| {
            let p = match &e.parent {
                Some(p) => format!("Some(BuiltinException::{})", variant_name(p)),
                None => "None".to_owned(),
            };
            (e.variant.as_str(), p)
        }),
        "BuiltinException",
    );
    let _ = writeln!(w, "}}");
    o
}

fn accessor<'a>(
    w: &mut String,
    doc: &str,
    name: &str,
    ty: &str,
    arms: impl Iterator<Item = (&'a str, String)>,
    enum_name: &str,
) {
    let _ = writeln!(w, "    /// {doc}");
    let _ = writeln!(w, "    pub const fn {name}(self) -> {ty} {{");
    let _ = writeln!(w, "        match self {{");
    for (variant, value) in arms {
        let _ = writeln!(w, "            {enum_name}::{variant} => {value},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
}

fn name_enum(w: &mut String, enum_name: &str, doc: &str, names: &[Name], folding: bool) {
    let _ = writeln!(w, "/// {doc}");
    let _ = writeln!(
        w,
        "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]"
    );
    let _ = writeln!(w, "pub enum {enum_name} {{");
    for n in names {
        let _ = writeln!(w, "    /// `{}` ({})", n.canonical, n.gloss);
        let _ = writeln!(w, "    {},", n.variant);
    }
    let _ = writeln!(w, "}}\n");
    let _ = writeln!(w, "impl {enum_name} {{");
    let _ = writeln!(w, "    /// Every entry, in `keywords.toml` order.");
    let _ = writeln!(w, "    pub const ALL: &'static [{enum_name}] = &[");
    for n in names {
        let _ = writeln!(w, "        {enum_name}::{},", n.variant);
    }
    let _ = writeln!(w, "    ];\n");
    accessor(
        w,
        "The `id` from `keywords.toml`.",
        "id",
        "&'static str",
        names
            .iter()
            .map(|n| (n.variant.as_str(), format!("{:?}", n.id))),
        enum_name,
    );
    accessor(
        w,
        "Canonical spelling (NFC).",
        "canonical",
        "&'static str",
        names
            .iter()
            .map(|n| (n.variant.as_str(), format!("{:?}", n.canonical))),
        enum_name,
    );
    accessor(
        w,
        "Whether the entry still awaits the maintainer's review.",
        "under_review",
        "bool",
        names
            .iter()
            .map(|n| (n.variant.as_str(), n.review.to_string())),
        enum_name,
    );
    let _ = writeln!(
        w,
        "    /// Look up by NFC spelling, nukta-folded like keywords, so `ਗ਼ਲਤੀ` and\n    /// `ਗਲਤੀ` find the same entry (DECISIONS D007)."
    );
    let _ = writeln!(
        w,
        "    pub fn from_name(name: &str) -> Option<{enum_name}> {{"
    );
    let _ = writeln!(w, "        match &*fold_nukta(name) {{");
    for n in names {
        let _ = writeln!(
            w,
            "            {:?} => Some({enum_name}::{}),",
            fold(&n.canonical, folding),
            n.variant
        );
    }
    let _ = writeln!(w, "            _ => None,\n        }}\n    }}");
    let _ = writeln!(w, "}}\n");
}

/// Built-in parameters, methods of built-in types, standard-library modules
/// and their members. Names are folded like other built-in names (D007).
fn emit_extra(
    file: &File,
    folding: bool,
    builtins: &[Name],
    types: &[Name],
    errors: &mut Errors,
) -> String {
    let mut w = String::new();
    let fold_key = |s: &str| fold(&nfc(s), folding);

    // ---- parameters
    let mut seen = BTreeSet::new();
    let mut params = Vec::new();
    for p in &file.parameter {
        check_id(&p.id, "parameter", errors);
        let Some(b) = builtins.iter().find(|b| b.id == p.builtin) else {
            errors.push(format!(
                "parameter {:?}: unknown builtin {:?}",
                p.id, p.builtin
            ));
            continue;
        };
        if !seen.insert((p.builtin.clone(), p.id.clone())) {
            errors.push(format!("duplicate parameter {:?} of {:?}", p.id, p.builtin));
        }
        if !is_identifier_word(&nfc(&p.canonical)) {
            errors.push(format!("parameter {:?}: not an identifier", p.id));
        }
        params.push((
            format!("{}{}", b.variant, variant_name(&p.id)),
            b.variant.clone(),
            nfc(&p.canonical),
            p.review,
        ));
    }
    let _ = writeln!(w, "/// A keyword-argument name of a built-in function.");
    let _ = writeln!(w, "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]");
    let _ = writeln!(w, "pub enum Parameter {{");
    for (v, _, c, _) in &params {
        let _ = writeln!(w, "    /// `{c}`\n    {v},");
    }
    let _ = writeln!(w, "}}\n\nimpl Parameter {{");
    let _ = writeln!(
        w,
        "    /// Every parameter.\n    pub const ALL: &'static [Parameter] = &["
    );
    for (v, ..) in &params {
        let _ = writeln!(w, "        Parameter::{v},");
    }
    let _ = writeln!(w, "    ];\n");
    let _ = writeln!(w, "    /// Canonical spelling (NFC).\n    pub const fn canonical(self) -> &'static str {{\n        match self {{");
    for (v, _, c, _) in &params {
        let _ = writeln!(w, "            Parameter::{v} => {c:?},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// The built-in function this parameter belongs to.\n    pub const fn builtin(self) -> Builtin {{\n        match self {{");
    for (v, b, _, _) in &params {
        let _ = writeln!(w, "            Parameter::{v} => Builtin::{b},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// Whether the name awaits review.\n    pub const fn under_review(self) -> bool {{\n        match self {{");
    for (v, _, _, r) in &params {
        let _ = writeln!(w, "            Parameter::{v} => {r},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// Whether `name` (nukta-folded) is this parameter.\n    pub fn matches(self, name: &str) -> bool {{\n        fold_nukta(name) == fold_nukta(self.canonical())\n    }}\n}}\n");

    // ---- methods
    let mut owners: Vec<(String, String)> = types
        .iter()
        .map(|t| {
            (
                t.id.clone(),
                format!("MethodOwner::Type(BuiltinType::{})", t.variant),
            )
        })
        .collect();
    owners.push(("file".to_owned(), "MethodOwner::File".to_owned()));
    let mut seen = BTreeSet::new();
    let mut methods = Vec::new();
    for m in &file.method {
        check_id(&m.id, "method", errors);
        let Some((_, owner)) = owners.iter().find(|(id, _)| *id == m.type_) else {
            errors.push(format!("method {:?}: unknown type {:?}", m.id, m.type_));
            continue;
        };
        if !seen.insert((m.type_.clone(), m.id.clone())) {
            errors.push(format!("duplicate method {:?} of {:?}", m.id, m.type_));
        }
        if !seen.insert((m.type_.clone(), format!("name:{}", fold_key(&m.canonical)))) {
            errors.push(format!(
                "method {:?} of {:?}: name collides with another method after nukta folding",
                m.id, m.type_
            ));
        }
        if !is_identifier_word(&nfc(&m.canonical)) {
            errors.push(format!("method {:?}: not an identifier", m.id));
        }
        methods.push((
            format!("{}{}", variant_name(&m.type_), variant_name(&m.id)),
            owner.clone(),
            nfc(&m.canonical),
            fold_key(&m.canonical),
            m.review,
            m.id.clone(),
        ));
    }
    let _ = writeln!(w, "/// A method of a built-in type.");
    let _ = writeln!(w, "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]");
    let _ = writeln!(w, "pub enum Method {{");
    for (v, _, c, ..) in &methods {
        let _ = writeln!(w, "    /// `{c}`\n    {v},");
    }
    let _ = writeln!(w, "}}\n\nimpl Method {{");
    let _ = writeln!(w, "    /// Canonical spelling (NFC).\n    pub const fn canonical(self) -> &'static str {{\n        match self {{");
    for (v, _, c, ..) in &methods {
        let _ = writeln!(w, "            Method::{v} => {c:?},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// The `id` from `keywords.toml`.\n    pub const fn id(self) -> &'static str {{\n        match self {{");
    for (v, _, _, _, _, id) in &methods {
        let _ = writeln!(w, "            Method::{v} => {id:?},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// Whether the name awaits review.\n    pub const fn under_review(self) -> bool {{\n        match self {{");
    for (v, _, _, _, r, _) in &methods {
        let _ = writeln!(w, "            Method::{v} => {r},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// The type the method belongs to.\n    pub const fn owner(self) -> MethodOwner {{\n        match self {{");
    for (v, o, ..) in &methods {
        let _ = writeln!(w, "            Method::{v} => {o},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(
        w,
        "    /// Every method.\n    pub const ALL: &'static [Method] = &["
    );
    for (v, ..) in &methods {
        let _ = writeln!(w, "        Method::{v},");
    }
    let _ = writeln!(w, "    ];\n");
    let _ = writeln!(w, "    /// Finds a method of `owner` by name (nukta-folded).\n    pub fn lookup(owner: MethodOwner, name: &str) -> Option<Method> {{\n        let folded = fold_nukta(name);\n        match (owner, &*folded) {{");
    for (v, o, _, f, ..) in &methods {
        let _ = writeln!(w, "            ({o}, {f:?}) => Some(Method::{v}),");
    }
    let _ = writeln!(w, "            _ => None,\n        }}\n    }}\n}}\n");

    // ---- modules and members
    check_unique_ids(file.module.iter().map(|m| m.id.as_str()), "module", errors);
    let modules: Vec<(String, String, String, bool, String)> = file
        .module
        .iter()
        .map(|m| {
            (
                variant_name(&m.id),
                nfc(&m.canonical),
                fold_key(&m.canonical),
                m.review,
                m.id.clone(),
            )
        })
        .collect();
    let _ = writeln!(w, "/// A module of the standard library.");
    let _ = writeln!(w, "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]");
    let _ = writeln!(w, "pub enum StdModule {{");
    for (v, c, ..) in &modules {
        let _ = writeln!(w, "    /// `{c}`\n    {v},");
    }
    let _ = writeln!(w, "}}\n\nimpl StdModule {{");
    let _ = writeln!(w, "    /// Canonical spelling (NFC).\n    pub const fn canonical(self) -> &'static str {{\n        match self {{");
    for (v, c, ..) in &modules {
        let _ = writeln!(w, "            StdModule::{v} => {c:?},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// Finds a module by name (nukta-folded).\n    pub fn from_name(name: &str) -> Option<StdModule> {{\n        match &*fold_nukta(name) {{");
    for (v, _, f, ..) in &modules {
        let _ = writeln!(w, "            {f:?} => Some(StdModule::{v}),");
    }
    let _ = writeln!(w, "            _ => None,\n        }}\n    }}\n}}\n");

    let mut seen = BTreeSet::new();
    let mut members = Vec::new();
    for m in &file.module_member {
        check_id(&m.id, "module_member", errors);
        let Some(module) = modules.iter().find(|x| x.4 == m.module) else {
            errors.push(format!(
                "module_member {:?}: unknown module {:?}",
                m.id, m.module
            ));
            continue;
        };
        if !seen.insert((m.module.clone(), fold_key(&m.canonical))) {
            errors.push(format!(
                "module_member {:?}: duplicate name in {:?}",
                m.id, m.module
            ));
        }
        if !is_identifier_word(&nfc(&m.canonical)) {
            errors.push(format!("module_member {:?}: not an identifier", m.id));
        }
        members.push((
            format!("{}{}", module.0, variant_name(&m.id)),
            module.0.clone(),
            nfc(&m.canonical),
            m.review,
        ));
    }
    let _ = writeln!(w, "/// A member of a standard-library module.");
    let _ = writeln!(w, "#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]");
    let _ = writeln!(w, "pub enum ModuleMember {{");
    for (v, _, c, _) in &members {
        let _ = writeln!(w, "    /// `{c}`\n    {v},");
    }
    let _ = writeln!(w, "}}\n\nimpl ModuleMember {{");
    let _ = writeln!(
        w,
        "    /// Every member.\n    pub const ALL: &'static [ModuleMember] = &["
    );
    for (v, ..) in &members {
        let _ = writeln!(w, "        ModuleMember::{v},");
    }
    let _ = writeln!(w, "    ];\n");
    let _ = writeln!(w, "    /// Canonical spelling (NFC).\n    pub const fn canonical(self) -> &'static str {{\n        match self {{");
    for (v, _, c, _) in &members {
        let _ = writeln!(w, "            ModuleMember::{v} => {c:?},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// The module it belongs to.\n    pub const fn module(self) -> StdModule {{\n        match self {{");
    for (v, m, _, _) in &members {
        let _ = writeln!(w, "            ModuleMember::{v} => StdModule::{m},");
    }
    let _ = writeln!(w, "        }}\n    }}\n");
    let _ = writeln!(w, "    /// Whether the name awaits review.\n    pub const fn under_review(self) -> bool {{\n        match self {{");
    for (v, _, _, r) in &members {
        let _ = writeln!(w, "            ModuleMember::{v} => {r},");
    }
    let _ = writeln!(w, "        }}\n    }}\n}}\n");
    w
}
