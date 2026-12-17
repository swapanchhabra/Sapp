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
