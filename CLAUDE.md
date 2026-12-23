# CLAUDE.md — ਸੱਪ (Sapp)

Sapp is a Python-like programming language with Punjabi (Gurmukhi) keywords,
built **from scratch in Rust**. It does not translate to Python and does not
use Python at runtime. Treat it as a serious, long-lived language project.

Read these before any work:
- `SPEC.md` — the language specification. Behaviour comes from here.
- `keywords.toml` — the single source of truth for keywords, built-ins, types,
  exceptions and special method names.

## Golden rules

1. **The spec is the authority.** If code and `SPEC.md` disagree, the code is
   wrong. If the spec is unclear or silent, stop and ask; never invent behaviour.
   Items marked 🔎 REVIEW in the spec may change: implement them as written, but
   keep them easy to change.
2. **Never hard-code Gurmukhi keywords.** Keyword, built-in and exception names
   come from `keywords.toml` via `build.rs` code generation. Tests and example
   `.sapp` files are the only places where Gurmukhi keywords are written by hand.
3. **Tests first.** Every feature starts with conformance tests
   (`tests/conformance/`) that fail, then the implementation.
4. **No panics on user input.** Any input, including random bytes, must end in
   a diagnostic or a successful run. No `unwrap()` / `expect()` / indexing that
   can panic on paths reachable from user input.
5. **All user-facing messages are Punjabi** and go through the diagnostic
   catalogue (`crates/sapp_diag`) with a stable code. No ad-hoc `println!` errors.
6. **Unicode correctness:** normalize source to NFC; match keywords with
   nukta folding; measure columns and text length in grapheme clusters.
7. **Dependencies:** only those listed below. To add another, write the reason
   in `docs/DECISIONS.md` and ask first.

## Allowed dependencies

| Crate | Use |
|---|---|
| `unicode-normalization` | NFC |
| `unicode-ident` | XID_Start / XID_Continue |
| `unicode-segmentation` | grapheme clusters |
| `num-bigint` | arbitrary-precision ਪੂਰਨ (may be replaced by our own later) |
| `toml`, `serde` | reading `keywords.toml` in `build.rs` only |
| `clap` | CLI |
| dev: `insta`, `proptest`, `cargo-fuzz` (libfuzzer-sys) | snapshot tests, property tests, fuzzing |

## Repository layout

```
sapp/
├── Cargo.toml                 # workspace
├── keywords.toml              # source of truth (do not duplicate its contents)
├── SPEC.md
├── CLAUDE.md
├── crates/
│   ├── sapp_diag/             # diagnostics: codes, Punjabi messages, rendering
│   ├── sapp_syntax/           # source map, normalizer, lexer, tokens, AST, parser
│   │   └── build.rs           # generates keyword tables from keywords.toml
│   ├── sapp_eval/             # phase 2: tree-walking reference interpreter
│   ├── sapp_vm/               # phase 3: bytecode compiler + VM + GC
│   └── sapp_cli/              # `sapp` binary
├── tests/
│   ├── conformance/           # <area>/<name>.sapp + .out / .err / .tokens / .ast
│   └── runner/                # conformance test runner
├── fuzz/                      # cargo-fuzz targets
├── examples/                  # sample programs
├── playground/                # web page that runs Sapp as WebAssembly (words.js is generated)
└── docs/
    ├── DECISIONS.md           # design decisions log (ADR style, short)
    ├── errors.md              # generated: codes + Punjabi + English gloss
    └── builtins.md
```

## Commands

```bash
cargo build
cargo test                          # unit + conformance
cargo test -p sapp_syntax
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cargo run -p sapp_cli -- tokens examples/ਨਮਸਤੇ.sapp   # print tokens
cargo run -p sapp_cli -- ast    examples/ਨਮਸਤੇ.sapp   # print AST
cargo run -p sapp_cli -- run    examples/ਨਮਸਤੇ.sapp   # phase 2+
cargo +nightly fuzz run lexer -- -max_total_time=60
playground/build.sh && node --test playground/test.mjs         # WebAssembly playground
```

Before saying a task is done: build, all tests, clippy and fmt must pass.

## Conformance tests

- One feature per file: `tests/conformance/<area>/<name>.sapp`.
- Expected results sit next to it with the same name:
  - `.tokens`: lexer output (phase 1)
  - `.ast`: pretty-printed syntax tree (phase 1)
  - `.out`: expected stdout (phase 2+)
  - `.err`: expected diagnostic, including code and location (any phase)
- The runner discovers files automatically; adding a test means adding files only.
- From phase 3 on, the runner runs every test against **both** `sapp_eval` and
  `sapp_vm` and fails on any difference (differential testing).
- Each 🔎 REVIEW decision in the spec gets at least one test that pins it, so a
  change of decision is a visible test change.

## Roadmap

| Phase | Deliverable | Done when |
|---|---|---|
| **1** ✅ | Normalizer, lexer, parser, AST, diagnostics, `sapp tokens` / `sapp ast` | every construct in SPEC §3–4 parses; every E0xxx has a test; fuzzers run 10 min without a panic |
| 2 ✅ | Tree-walking interpreter (`sapp run`, REPL) | SPEC §5–6 conformance passes; examples run |
| 3 ✅ | Bytecode compiler + VM + mark-and-sweep GC | full conformance passes on both engines; benchmarks recorded |
| 4 ✅ | Modules, standard library (`ਗਣਿਤ`, files, time), `ਨਾਲ` | |
| 5 ✅ | Formatter, language server, VS Code extension | |
| 6 🟡 | Installers, WebAssembly playground, docs site, v0.1.0 release | release workflow, guide, playground done; site needs Pages enabled; publishing pending |

The work is executed in ten smaller **execution phases** (EP1–EP10), tracked in
`docs/ROADMAP.md`. Update its status column when an EP is done.

## Phase 1 — task list (work in this order)

1. **Workspace setup.** Cargo workspace with the crates above (empty `sapp_eval` /
   `sapp_vm`), GitHub Actions CI (build, test, clippy, fmt on Linux, macOS and
   Windows), `rust-toolchain.toml` (stable), `docs/DECISIONS.md`.
2. **Keyword codegen.** `build.rs` in `sapp_syntax` reads `keywords.toml` and
   generates the keyword enum, lookup tables (canonical + nukta-folded),
   phrase-keyword table and reserved-word set. It fails the build if two entries
   collide after folding. Unit tests cover every keyword, including nukta variants.
3. **Source map and normalizer.** Read bytes, check UTF-8 (E0007), strip BOM,
   NFC-normalize, keep a mapping from normalized offsets to original line/column
   (column = grapheme clusters).
4. **Diagnostics crate.** Codes and Punjabi messages from SPEC §7.3, the rendering
   format from §7.1, and generation of `docs/errors.md`.
5. **Lexer.** Identifiers (UAX #31), keywords with nukta folding, greedy phrase
   keywords on the same line, both digit systems (E0005, E0009), strings and
   escapes (E0002, E0010), operators, comments, INDENT/DEDENT (E0003, E0004),
   implicit line joining inside brackets, E0001, E0006, E0008.
   Conformance tests via `.tokens` files.
6. **AST.** Types for every grammar rule in SPEC §4, with source spans on every node.
7. **Parser.** Hand-written recursive descent with Pratt parsing for expressions,
   following the precedence in SPEC §4. Handle `ਨਹੀਂ ਤਾਂ ਜੇ` → elif and
   `X ਤੋਂ ਲਿਆਓ Y` import order. Report the first error well (E01xx), with an
   expected-token hint. Error recovery to report several errors per file is a
   later improvement, not phase 1.
8. **Semantic pre-checks.** E0105 (return outside function), E0106 (break/continue
   outside loop), E0108 (invalid assignment target).
9. **CLI.** `sapp tokens <file>` and `sapp ast <file>`, with exit codes from SPEC §7.2.
10. **Fuzzing and property tests.** Fuzz targets for the lexer and parser.
    Property test: the lexer never panics on arbitrary strings, including random
    Gurmukhi sequences and combining marks.

Commit after each task with a clear message. Update this file's roadmap when a
phase is complete.

## Style

- Rust 2021 edition, stable toolchain, `#![forbid(unsafe_code)]` in all crates
  except `sapp_vm` (phase 3, and there only with a comment justifying each block).
- Rust code identifiers are in English (`TokenKind::If`, `parse_if_stmt`).
  Punjabi belongs in the language, not in the implementation.
- Doc comments on public items. Keep functions small; prefer explicit enums to
  boolean flags.
- When you make a design choice the spec doesn't cover, add a short entry to
  `docs/DECISIONS.md` (context, decision, alternatives) and mention it in your
  summary.
