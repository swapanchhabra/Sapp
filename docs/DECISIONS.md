# Design decisions

Short, ADR-style records of choices that `SPEC.md` does not make.
Newest last. Each entry: context, decision, alternatives.

---

## D001 — Panic-prone code is a lint error

- **Context.** Golden rule 4: no panics on user input. Review alone will miss
  an `unwrap()` or `v[i]` sooner or later.
- **Decision.** The workspace enables clippy's `unwrap_used`, `expect_used`,
  `panic`, `indexing_slicing`, `todo` and `unimplemented`, and CI runs clippy
  with `-D warnings`. `clippy.toml` allows them in tests. Where a use is
  provably safe and not reachable from user input (e.g. `build.rs`), allow it
  locally with `#[allow(...)]` and a comment saying why.
- **Alternatives.** Code review only (too easy to miss); `forbid` (can't be
  relaxed locally for justified cases).

## D002 — `print_stdout` / `print_stderr` are lint warnings

- **Context.** Golden rule 5: messages go through `sapp_diag`, no ad-hoc
  `println!` errors.
- **Decision.** Both lints are on for the workspace. The few places that must
  write to the terminal (CLI output, `ਲਿਖੋ` in the interpreter) write through
  an explicit writer or allow the lint locally.
- **Alternatives.** Convention only.

## D003 — Git never rewrites line endings of `.sapp` and expectation files

- **Context.** SPEC §2.2 accepts `\n` and `\r\n`; conformance tests must pin
  both, and Windows CI with `core.autocrlf` would silently change them.
- **Decision.** `.gitattributes` marks `*.sapp`, `*.tokens`, `*.ast`, `*.out`,
  `*.err` as `-text`. Everything else is normalized to LF.
- **Alternatives.** Generating CRLF inputs at test time (hides the real input).

## D004 — Fuzz targets live outside the main workspace

- **Context.** `cargo-fuzz` needs nightly and `libfuzzer-sys`; the main
  workspace is pinned to stable.
- **Decision.** `fuzz/` is its own Cargo workspace, excluded from the root one.
- **Alternatives.** A feature flag in the main workspace (pulls nightly-only
  dependencies into ordinary builds).

## D005 — No license field yet

- **Context.** SPEC §9.5 leaves the license open (proposal: MIT OR Apache-2.0).
- **Decision.** No `LICENSE` file or `license` field until the maintainer decides.
- **Alternatives.** Adopt the proposal now (would pre-empt the decision).

## D006 — Names from `keywords.toml` are NFC-normalized at build time

- **Context.** Source text is NFC before lexing (SPEC §2.1). In NFC, the
  Gurmukhi nukta letters (ਸ਼ ਖ਼ ਗ਼ ਜ਼ ਫ਼ ਲ਼) are *decomposed* — letter + U+0A3C —
  because their precomposed forms are composition exclusions.
- **Decision.** `build.rs` NFC-normalizes every name before generating tables,
  so a precomposed spelling typed into `keywords.toml` still matches source.
  Lookup functions take NFC input; nukta folding is then a plain removal of
  U+0A3C.
- **Alternatives.** Reject non-NFC entries (unhelpful: an editor may insert
  precomposed letters that look identical).

## D007 — Built-in names are nukta-folded too (maintainer's decision)

- **Context.** SPEC §3.2 said folding applied to keywords "and only keywords",
  but the comment in `keywords.toml` gave `ਗਲਤੀ` / `ਗ਼ਲਤੀ` (an exception name,
  not a keyword) as an example. Asked the maintainer.
- **Decision.** Built-in functions, types, exceptions and special method names
  are matched nukta-folded (`from_name`). Folding happens only when a name falls
  through to the built-in scope; user-defined names are never folded. The build
  fails if two built-in names collide after folding. SPEC §3.1–3.2 updated.
- **Alternatives.** Keywords only (rejected: users writing `ਗ਼ਲਤੀ` with a nukta,
  as is common, would get a ਨਾਮ_ਗਲਤੀ for a built-in they spelled "right").
  Folding all identifiers (rejected: `ਸ਼ਹਿਰ` and `ਸਹਿਰ` are different words).

## D008 — Extra build-time checks on `keywords.toml`

- **Context.** CLAUDE.md asks for a build failure when two keywords collide
  after folding. Other mistakes in the file would also only show up much later.
- **Decision.** The build also fails when: an id is not lower snake_case or is
  duplicated; a status is not `active`/`reserved`; a word is not
  identifier-shaped (UAX #31); a phrase has more than two words or a word that
  is neither a keyword nor a phrase component; a phrase component is unused;
  a built-in name duplicates another or folds to a keyword (it could never be
  used); a special method is not `__name__`; the exception tree does not have
  exactly one root, has an unknown parent or a cycle; unknown fields appear.
  All errors are reported at once.
- **Alternatives.** Check only keyword collisions.
