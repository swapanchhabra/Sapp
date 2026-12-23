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

## D005 — License: MIT OR Apache-2.0

- **Context.** SPEC §9.5 left the license open (proposal: MIT OR Apache-2.0).
- **Decision.** The maintainer chose the proposal: dual MIT / Apache-2.0, the
  Rust convention (`LICENSE-MIT`, `LICENSE-APACHE`, `license` in every
  crate and in the VS Code extension). The copyright line names "The Sapp
  contributors".
- **Alternatives.** None pending (initially there was no license until decided).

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

## D018 — One object model, two engines

- **Context.** SPEC §0 requires a tree-walker and a bytecode VM that pass the
  same suite. Values, operators, built-ins and messages must not drift apart.
- **Decision.** `sapp_eval` holds the shared runtime (`value`, `runtime`,
  `builtins`, `methods`, `stdlib`, `modules`) behind an `Engine` trait, plus
  the tree-walker (`interp`). `sapp_vm` reuses the runtime and implements
  `Engine` with its own compiler, frames and calls. Differential tests then
  check evaluation order, scoping and control flow — where the engines differ.
- **Alternatives.** A third crate for the runtime (CLAUDE.md fixes the crate
  list); duplicating the runtime (would drift).

## D019 — Names for methods, parameters and the standard library

- **Context.** SPEC §6 and §9.1 leave method names open ("written during
  phase 2, 🔎 REVIEW each name"). Golden rule 2 forbids hard-coding them.
- **Decision.** New tables in `keywords.toml`: `[[parameter]]` (keyword
  arguments of built-ins: ਵਿਚਕਾਰ, ਅੰਤ, ਸਵਾਲ, ਸ਼ੁਰੂ, ਕਦਮ, …), `[[method]]` (list,
  tuple, dict, set, text and file methods), `[[module]]` and
  `[[module_member]]` (ਗਣਿਤ, ਸਮਾਂ). Every new name is `review = true`.
  `docs/builtins.md` is generated from them and checked by a test.
  Notable picks: text `join` is ਪਰੋਵੋ ("thread together") to avoid clashing with
  list `append` ਜੋੜੋ; reserved keywords are avoided (`update` is ਨਵਿਆਓ, not
  ਮਿਲਾਓ; `sleep` is ਠਹਿਰੋ, not ਉਡੀਕੋ). Words used only for display (ਮੋਡੀਊਲ, ਫ਼ਾਈਲ,
  ਵਸਤੂ) live in `sapp_eval::words`.
- **Alternatives.** English method names (breaks "Punjabi first").

## D020 — Run-time behaviour the spec leaves open

- **Context.** SPEC §5–6 describe the language; several details need a rule.
- **Decision.** (Python's behaviour unless stated.)
  - Grapheme clusters are UAX #29 *extended* clusters exactly. Unicode does not
    join Gurmukhi conjuncts (GB9c covers other Indic scripts only), so
    `ਲੰਬਾਈ("ਪ੍ਰ")` is 2 and `ਲੰਬਾਈ("ਸ਼੍ਰੇਣੀ")` is 3 — pinned by
    `run/string_graphemes_tricky`. 🔎 REVIEW: a reader may count ਪ੍ਰ as one.
  - Substring search (`ਵਿੱਚ`, ਲੱਭੋ, ਵੰਡੋ, ਬਦਲੋ, ਗਿਣੋ) matches only on grapheme
    boundaries: `"ਕ" ਵਿੱਚ "ਕਿਤਾਬ"` is ਝੂਠ.
  - `ਅਤੇ` / `ਜਾਂ` return one of their operands, like Python.
  - Default values are evaluated at each call in the function's *defining*
    scope (earlier parameters are not visible), per SPEC §5.7.
  - `ਨੰਬਰਵਾਰ` and `ਜੋੜੀਆਂ` return lists of tuples (no iterator protocol in
    v0.1). Iterating a dict or set iterates a snapshot of its keys.
  - Exception messages: an exception's text is its first constructor argument
    (empty without one); `ਲਿਖਤ(ਗ)` gives it. Constructor arguments are stored
    even when the class defines its own `__ਸ਼ੁਰੂ__`.
  - Module-level traceback lines omit the "in function" part. Runs of more
    than three identical lines are collapsed (`TRACE_REPEATED`).
  - Values print as: ਸੱਚ / ਝੂਠ / ਖਾਲੀ; floats like Python (`1e+16`, `inf`,
    `nan` 🔎 REVIEW); text inside containers in single quotes; empty set as
    `ਸਮੂਹ()`; functions `<ਕਾਰਜ name>`; classes and types `<ਸ਼੍ਰੇਣੀ name>`;
    instances without `__ਲਿਖਤ__` as `<Name ਵਸਤੂ>` (no addresses, so output is
    deterministic).
  - `__ਲਿਖਤ__` is used both by `ਲਿਖੋ` and inside containers.
  - `ਪੂਰਨ("…")`/`ਦਸ਼ਮਲਵ("…")` accept either digit system (not mixed),
    surrounding spaces and `_`.
  - Mixed int/float ordering compares through `f64`.
  - Results over 2²⁴ bits, sequence repetition over 2²⁸ items and `ਲੜੀ` over
    2²⁶ items when materialized raise ਮੁੱਲ_ਗਲਤੀ (R0226) instead of exhausting memory.
  - New run-time codes R0211–R0240 (see `docs/errors.md`), all 🔎 REVIEW.
- **Alternatives.** Copying Python output exactly (`<class 'int'>`, addresses).

## D021 — Modules and files

- **Context.** SPEC §5.11 defines the search order; packages and file modes
  are not specified.
- **Decision.** `ਲਿਆਓ a.b` loads `a/b.sapp` and binds `a` to a namespace
  module whose `b` is the loaded module (Python's binding); `ਵਜੋਂ` binds the
  leaf. A module is registered before it runs, so circular imports see a
  partly initialized module. File names are tried in NFC and then NFD (macOS).
  A compile error in an imported file raises ਲਿਆਓ_ਗਲਤੀ with the one-line
  diagnostic. `ਖੋਲ੍ਹੋ(path, ਢੰਗ)` accepts `"r"`/`"ਪ"`, `"w"`/`"ਲ"`,
  `"a"`/`"ਜ"` (🔎 REVIEW); files are used with ਪੜ੍ਹੋ / ਲਿਖੋ / ਬੰਦ_ਕਰੋ because
  `ਨਾਲ` stays E0110 until its enter/exit method names are in `keywords.toml`.
- **Alternatives.** Package `__init__` files (not in v0.1).

## D022 — The VM and the garbage collector

- **Context.** Roadmap phase 3 asks for a bytecode compiler, a VM and a
  mark-and-sweep GC, with both engines passing the same conformance suite.
- **Decision.**
  - **Compiler.** A symbol-table pass resolves every name to a local slot,
    a cell (captured by an inner function), a free variable, a global or a
    class-namespace name, following the same LEGB rules as the tree-walker.
    `ਅਖੀਰ` bodies are inlined on the normal path and on every `ਮੋੜੋ`/`ਰੁਕੋ`/
    `ਅੱਗੇ` that leaves them, and compiled once more for the exception path.
    Default argument expressions compile to small hidden functions run at
    each call in the defining scope (SPEC §5.7).
  - **Tracebacks.** Class bodies and default thunks run in hidden frames
    whose current line is reported in the parent frame, and loop headers are
    attributed to the loop statement, so both engines report identical lines.
  - **GC.** Values stay reference counted; a trial-deletion cycle collector
    (CPython's algorithm) runs every N allocations (adaptive, ≥ 10 000) at
    calls and loop back-edges. Lists, dicts, sets, variable tables,
    instances, classes, functions, scopes, cells, bound methods and modules
    are tracked. It only ever counts real strong references, so a mistake
    can leak but never free live data. The conformance suite also runs with
    a collection every 50 allocations.
  - **Default engine.** `sapp run` uses the VM; `sapp run --eval` uses the
    reference interpreter.
- **Alternatives.** A tracing GC with its own heap and handles (needs
  `unsafe` or a large rewrite of the value model); no cycle collection.

## D023 — `ਨਾਲ` (with) semantics

- **Context.** SPEC §5.12 left the enter/exit special methods for phase 4,
  and `keywords.toml` had no names for them.
- **Decision.** New special methods `__ਦਾਖਲ__` (enter) and `__ਨਿਕਾਸ__` (exit),
  both 🔎 review. `__ਨਿਕਾਸ__` takes one argument — the exception instance or
  `ਖਾਲੀ` — because Sapp has no traceback objects; a true return value
  suppresses the exception. Files are context managers that close on exit.
  SPEC §5.12 updated. E0110 is no longer raised by anything but stays in the
  catalogue for future "not available yet" features.
- **Alternatives.** Python's three-argument `__exit__` (type, value,
  traceback) — two of those values do not exist in Sapp.

## D024 — Tooling: formatter, language server, editor support, release

- **Context.** Roadmap phases 5–6 (EP10).
- **Decision.**
  - **Formatter** (`sapp fmt`) works on tokens, not the tree, so comments,
    digit systems, quote styles and line breaks inside brackets survive. It
    writes keywords in their canonical spelling (as `keywords.toml` says),
    indents by 4 spaces, keeps at most two blank lines, and uses PEP 8–like
    spacing (`f(x=1)`, `a = b`, `s[1:2]`, `-x`). Tests check it is idempotent
    and never changes the syntax tree, over every conformance file.
  - **Language server** (`sapp lsp`): full-document sync, diagnostics from
    the compiler (positions in UTF-16 as LSP requires), formatting, and hover
    on keywords/built-ins. JSON is hand-written in `sapp_cli::json` because
    `serde_json` is not an allowed dependency.
  - **VS Code extension** (`editors/vscode`): the TextMate grammar is
    generated from `keywords.toml` (keywords match with or without nukta)
    and checked by a test; the client starts `sapp lsp`. It is not published.
  - **Release**: version 0.1.0 in `Cargo.toml`; `.github/workflows/release.yml`
    builds Linux/macOS/Windows archives into a *draft* release when a `v*`
    tag is pushed. No tag has been pushed.
  - **Not done, needs the maintainer** (see `docs/ROADMAP.md`): the
    WebAssembly playground (needs `wasm-bindgen` or `unsafe` FFI outside
    `sapp_vm`), a hosted docs site, the license, and publishing the release.
- **Alternatives.** An AST-based formatter (loses comments); `tower-lsp` /
  `lsp-server` crates (new dependencies).

## D025 — Command-line output and incomplete commands

- **Context.** `print!` panics when the reader closes the pipe
  (`sapp help | head`), which breaks golden rule 4. The CLI also reported
  `sapp run` without a file as an unknown command, and had no `--version`.
- **Decision.** The CLI writes only through `commands::out` / `commands::err`,
  which ignore a closed pipe; the crate-wide exemption from the
  `print_stdout` / `print_stderr` lints (D002) is gone, so `print!` cannot come
  back. A known command with missing or extra arguments prints the help to
  stderr and exits with 2. `sapp --version` (`-V`, `version`) prints
  `ਸੱਪ (Sapp) 0.1.0`. 🔎 REVIEW the word ਸੰਸਕਰਣ (version) in the help text.
- **Alternatives.** Restoring the default SIGPIPE behaviour (needs `unsafe` and
  is Unix-only).

## D026 — Playground: the CLI as WebAssembly, no new dependencies

- **Context.** Roadmap phase 6 asks for a WebAssembly playground. `wasm-bindgen`
  is not an allowed dependency and `unsafe` FFI is not allowed outside `sapp_vm`.
- **Decision.**
  - The same `sapp_cli` is compiled for `wasm32-wasip1`, and a small WASI host
    in JavaScript (`playground/wasi.js`) gives it arguments, input, output and
    an in-memory folder. The only Rust change is that `main` does not start a
    thread on that target. The page uses no JavaScript packages.
  - **Input.** A page cannot block while a program waits for `ਪੁੱਛੋ`, so the
    program stops there, the page asks, and the program runs again from the
    start with the answers so far. Programs that read the clock may therefore
    see a new time after each answer. Answers typed in English letters are
    sent in Gurmukhi; the page shows the spelling first and can send them as
    typed.
  - **Typing help.** Words typed in English letters are matched against the
    `id` and `roman` fields of `keywords.toml`, then transliterated by rule.
    `playground/words.js` is generated from `keywords.toml` and the diagnostic
    catalogue (`sapp_syntax::playground`) and checked by a test.
  - The page itself is in English with Punjabi labels, because its visitors may
    not read Gurmukhi. Sapp's own messages stay Punjabi, followed by the
    catalogue's English gloss.
- **Alternatives.** `wasm-bindgen` (new dependency); blocking input with
  `SharedArrayBuffer` (needs HTTP headers GitHub Pages cannot send).

## D027 — WebAssembly recursion limit

- **Context.** On Apple Silicon with Node 20, the host stack ran out before
  Sapp reached 1000 calls. Evaluating default arguments adds hidden frames,
  so even shorter call chains can exhaust the host stack.
- **Decision.** Limit WebAssembly to 256 calls so programs can catch the
  usual Sapp recursion error. Native builds retain the 1000-call limit.
- **Alternatives.** Increasing Node's stack size only helps local tests.
  The linker stack size controls linear memory and leaves the host stack
  unchanged.
