# Contributing to ਸੱਪ (Sapp)

## Suggest a better word

Sapp's vocabulary should feel natural to Punjabi speakers. Names marked 🔎 in
[`docs/builtins.md`](docs/builtins.md) are proposals. To suggest a change, open
an issue with the current word, your word, and a sentence on why it reads
better. No programming knowledge is needed.

## Report a bug

Include the shortest `.sapp` program that shows the problem, what you expected,
what happened, and the output of `sapp --version`. A Rust panic is always a bug
in Sapp, whatever the program looked like.

## Change the code

```bash
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

All four must pass; CI runs them on Linux, macOS and Windows.

- **The specification decides.** Behaviour comes from [`SPEC.md`](SPEC.md). If it
  is unclear or silent, open an issue before writing code.
- **Tests first.** Add a program under `tests/conformance/<area>/` with its
  expected result beside it: `.out` (output), `.err` (diagnostic), `.tokens` or
  `.ast`. The runner finds new files by itself and runs programs on both engines.
- **Never write a Gurmukhi keyword in Rust code.** Names come from
  [`keywords.toml`](keywords.toml).
- **After editing `keywords.toml` or a message,** regenerate the files built from it with
  `SAPP_BLESS=1 cargo test -p sapp_syntax -p sapp_eval -p sapp_diag`, and review the diff.
- **Messages to users are in Punjabi** and live in the catalogue in
  `crates/sapp_diag`, each with a stable code.
- **Record design choices** the spec doesn't cover in
  [`docs/DECISIONS.md`](docs/DECISIONS.md).

[`CLAUDE.md`](CLAUDE.md) has the full rules and the repository layout. Other
useful commands:

```bash
scripts/bench.sh                                      # benchmarks (docs/benchmarks.md)
cargo +nightly fuzz run parser -- -max_total_time=60  # fuzzing
playground/build.sh && node --test playground/test.mjs  # playground tests
python3 -m http.server -d playground                  # playground at localhost:8000
```
