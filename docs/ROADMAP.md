# Execution plan

`CLAUDE.md` defines six roadmap **phases** (what the language can do). This file
splits that work into ten **execution phases** (EP) of a size that fits one
focused working session each, so the project moves in reviewable steps.
Each EP ends with build, tests, clippy and fmt passing, and a commit.

| EP | Roadmap phase | Scope (CLAUDE.md task numbers) | Done when | Status |
|---|---|---|---|---|
| **1** | 1 | Workspace setup (task 1): crates, CI on Linux/macOS/Windows, toolchain, lints, `DECISIONS.md` | `cargo build/test/clippy/fmt` pass on an empty workspace | ✅ done |
| 2 | 1 | Keyword codegen (task 2): `build.rs` reads `keywords.toml`, generates keyword enum, canonical + nukta-folded tables, phrase table, reserved set; collision check | unit tests for every keyword and nukta variant | ✅ done |
| 3 | 1 | Source map + normalizer (task 3) and diagnostics crate (task 4): UTF-8/E0007, BOM, NFC, offset→line/grapheme column, full §7.3 catalogue, §7.1 renderer, generated `docs/errors.md` | renderer snapshot tests; errors.md in sync | ✅ done |
| 4 | 1 | Lexer (task 5) + conformance runner (`tests/runner`) with `.tokens` / `.err` | every lexical rule and E00xx has a conformance test | ✅ done |
| 5 | 1 | AST (task 6), parser (task 7), semantic pre-checks (task 8), CLI `tokens`/`ast` (task 9), fuzzing + property tests (task 10) | **Roadmap phase 1 complete**: SPEC §3–4 parse, every E0xxx tested, fuzzers 10 min clean | ✅ done |
| 6 | 2 | Interpreter core: values, ਪੂਰਨ (bigint), ਦਸ਼ਮਲਵ, ਲਿਖਤ (grapheme semantics), containers, operators, control flow, scopes, functions/closures, `sapp run` | `.out` tests for §5.1–5.7, §5.10 | ✅ done |
| 7 | 2 | Classes, exceptions + tracebacks (§7.2), built-ins (§6), `docs/builtins.md`, REPL | **Roadmap phase 2 complete**: §5–6 conformance passes, examples run | ✅ done |
| 8 | 3 | Bytecode compiler + VM + mark-and-sweep GC; differential runner (eval vs VM); benchmarks | **Roadmap phase 3 complete** | ✅ done |
| 9 | 4 | Modules and `SAPP_PATH`, standard library (`ਗਣਿਤ`, files, time), `ਖੋਲ੍ਹੋ`, `ਨਾਲ` semantics | **Roadmap phase 4 complete** | ✅ done |
| 10 | 5–6 | Formatter, language server, VS Code extension; installers, WebAssembly playground, docs site, v0.1.0 | **v0.1.0 released** | 🟡 partly: formatter, LSP, VS Code extension, release workflow, guide done; docs site ready but needs Pages enabled; playground and publishing need decisions |

EPs 9 and 10 are large and will likely be split again when we get there.
Open questions in SPEC §9 and 🔎 REVIEW items are raised with the maintainer
at the start of the EP that first depends on them.

## Open questions for the maintainer

- **WebAssembly playground** — possible without `wasm-bindgen` or `unsafe`: `sapp_cli` compiles to
  `wasm32-wasip1` and runs once `main` skips the worker thread on that target. Needs a page and a small
  WASI shim in JavaScript.
- **Docs site** — `.github/workflows/pages.yml` publishes it once Pages is enabled in the repository
  settings (Source: GitHub Actions).
- **Publishing** — pushing a `v0.1.0` tag creates a draft GitHub release; the VS Code extension is not published.

- Method, parameter and standard-library names (D019, `docs/builtins.md`, all 🔎).
- Gurmukhi conjuncts count as 2+ graphemes under UAX #29 (D020).
- `ਨਾਲ` (with): names `__ਦਾਖਲ__` / `__ਨਿਕਾਸ__` and one-argument exit (D023).
- Resolved: nukta folding for built-in names — yes (D007).
- Resolved: license — MIT OR Apache-2.0 (D005).
