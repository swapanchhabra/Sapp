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

## D009 — Source map works per grapheme cluster

- **Context.** Diagnostics must point into the original file (SPEC §2.1), but
  the lexer reads NFC text, and NFC can change byte lengths.
- **Decision.** The normalizer NFC-normalizes each grapheme cluster on its own
  and records only clusters that changed. Offsets outside changed regions map
  exactly; an offset inside a changed cluster maps to the cluster's start (its
  column is the same anyway). The result is checked against whole-file NFC;
  if they ever differ the map falls back to whole lines, which is always exact.
  Pure-NFC files (the common case) pay one quick-check pass and nothing else.
- **Alternatives.** A per-byte offset table (large); normalizing whole lines
  only (an error inside a changed line would point at the line start).

## D010 — Diagnostic templates never contain keywords

- **Context.** SPEC §7.3 writes E0105 as `'ਮੋੜੋ' ਸਿਰਫ਼ …`, which would hard-code
  a keyword in the catalogue (golden rule 2).
- **Decision.** E0105 takes a `{kw}` argument like E0106; the caller passes
  `Keyword::Return.canonical()`. The rendered text is identical to the spec.
- **Alternatives.** Keep the literal (would break silently if the keyword is renamed).

## D011 — Hints are catalogued too

- **Context.** SPEC §7.1 shows a note under the caret (`ਇੱਥੇ ':' ਲਗਾਓ`), but the
  catalogue in §7.3 lists only main messages. Golden rule 5 wants every
  user-facing string in the catalogue.
- **Decision.** `sapp_diag::Hint` holds catalogued notes with stable names
  (`insert_here`, `opened_here`); `docs/errors.md` lists them.
- **Alternatives.** Free-text labels.

## D012 — The §7.1 example uses E0102

- **Context.** The example in SPEC §7.1 is headed `E0101` but shows E0102's
  message ("expected ':' here").
- **Decision.** Treat it as a typo: a missing token is E0102. The snapshot test
  for the renderer uses E0102 with the same text and layout.
- **Alternatives.** None sensible.

## D013 — `.err` conformance files use a one-line form

- **Context.** The full §7.1 rendering is tested by snapshot tests; conformance
  files should be short and stable.
- **Decision.** A `.err` file holds one line per diagnostic:
  `<file>:<line>:<column>: <code>: <Punjabi message>`
  (`Diagnostic::short`). The file name is the test's own file name.
- **Alternatives.** Full renderings in `.err` (noisy, duplicates snapshot tests).

## D014 — Lexer details the spec leaves open

- **Context.** SPEC §2–3 leave some lexical corners unspecified.
- **Decision.**
  - A tab *inside* a line (not in leading whitespace) is ordinary whitespace.
    A tab in the leading whitespace of a blank or comment-only line is ignored,
    because such lines do not affect indentation (§2.3).
  - A lone `\r` (not followed by `\n`) is E0001.
  - `_` separators are allowed between digits in both parts of a float, like
    in integers. E0009 (leading zero) applies to integers only and, as in
    Python, not to all-zero literals such as `000`.
  - `\r\n` inside a triple-quoted literal becomes `\n` in the value.
  - A backslash before a line break inside a single-quoted literal is E0002;
    inside a triple-quoted literal it is E0010.
  - `\u{…}` must hold 1–6 hex digits naming a Unicode scalar value, else E0010.
  - Unicode 15.1 put ZWJ/ZWNJ into XID_Continue; the lexer still treats them
    as E0008 inside a name, as the spec requires.
  - A closing bracket with nothing open is E0101; a closing bracket of the
    wrong kind is E0109 naming the expected one. An unclosed bracket at end of
    file is E0109 at the opening bracket.
  - Invisible characters in messages are shown as `u{XXXX}`.
- **Alternatives.** Python's exact choices where they differ (Python allows
  `\` line continuation, which v0.1 does not have).

## D015 — Token dump format

- **Context.** `.tokens` files and `sapp tokens` need a stable text format.
- **Decision.** One token per line: `line:column Kind payload`. Keywords print
  their `id` and canonical spelling (`Keyword else ਨਹੀਂ ਤਾਂ`), so a keyword
  rename shows up as a test change. Text payloads are quoted with only `"`,
  `\`, line breaks, tabs and control characters escaped. In "unexpected token"
  messages, end of line / indent / dedent / end of file are shown as
  `↵ ⇥ ⇤ ∎`. 🔎 REVIEW: Punjabi words for these may read better.
- **Alternatives.** Rust `Debug` output (escapes Gurmukhi vowel signs).

## D016 — Parser details the grammar leaves open

- **Context.** SPEC §4 is an EBNF; some combinations need a rule.
- **Decision.**
  - Lambda parameters take defaults but no annotations: in `ਝੱਟ x: x` the `:`
    ends the parameter list (Python does the same).
  - Assignment is single (`a = b`), as in the grammar; `a = b = c` is E0101.
  - A subscript is one expression or a slice; `ਸ[੦, ੧]` is E0102.
  - Targets of `ਹਰ`, `ਮਿਟਾਓ` and `ਨਾਲ … ਵਜੋਂ` are parsed at `primary` level
    (names, attributes, subscripts, parenthesized/bracketed target lists), so
    that `ਵਿੱਚ` is not read as the `in` operator.
  - A keyword where a name is expected (after `ਕਾਰਜ`, as a parameter, as an
    operand) is E0107. Keywords that can legitimately follow an expression
    (`ਨਹੀਂ ਤਾਂ`, `ਵਿੱਚ`, `ਅਤੇ` …) give E0101 instead. A reserved keyword in
    any position is E0107.
  - "Expected X" (E0102) points just after the previous token with an
    `insert_here` hint, like the SPEC §7.1 example.
  - In E0101 the token is quoted as the user wrote it (so `੨`, not `2`).
- **Alternatives.** Python's grammar (chained assignment, tuple subscripts) —
  left for a spec change.

## D017 — `sapp` parses its own arguments; new codes E0111, E0301, E0302

- **Context.** `clap` prints its own English errors, which breaks golden
  rule 5. Deep nesting can overflow the stack (golden rule 4).
- **Decision.** The CLI parses its few arguments by hand; usage text and
  errors come from `sapp_diag` (`USAGE`, E0301 cannot read file, E0302 unknown
  command). The parser limits nesting to 100 levels (E0111). Engines run on a
  thread with a 256 MiB stack. Usage errors exit with code 2. All three new
  codes are added to SPEC §7.3 marked 🔎 REVIEW.
- **Alternatives.** `clap` with English errors; growing the stack without a limit.
