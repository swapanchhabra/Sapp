# ਸੱਪ (Sapp)

A Python-shaped programming language with Punjabi (Gurmukhi) keywords,
built from scratch in Rust. Every keyword, built-in name and error message is
Punjabi; text is measured in the letters a reader sees.

```
ਕਾਰਜ ਨਮਸਕਾਰ(ਨਾਮ):
    ਮੋੜੋ "ਸਤ ਸ੍ਰੀ ਅਕਾਲ, " + ਨਾਮ + "!"

ਹਰ ਨਾਮ ਵਿੱਚ ["ਦੁਨੀਆ", "ਪੰਜਾਬ"]:
    ਲਿਖੋ(ਨਮਸਕਾਰ(ਨਾਮ))
```

*(def greet(name): return "Hello, " + name + "!" — for name in [...]: print(greet(name)))*

**Status:** version 0.1.0 (unreleased). All ten execution phases are in
[`docs/ROADMAP.md`](docs/ROADMAP.md).

## Install

```bash
cargo install --path crates/sapp_cli
```

This installs the `sapp` command. Pre-built binaries will be attached to
GitHub releases (see `.github/workflows/release.yml`).

## Use

```bash
sapp run ਪ੍ਰੋਗਰਾਮ.sapp      # run (bytecode VM)
sapp run --eval ਪ੍ਰੋਗਰਾਮ.sapp  # run with the reference interpreter
sapp repl                    # interactive
sapp fmt ਪ੍ਰੋਗਰਾਮ.sapp      # format in place (--check to only check)
sapp tokens ਪ੍ਰੋਗਰਾਮ.sapp   # show tokens
sapp ast ਪ੍ਰੋਗਰਾਮ.sapp      # show the syntax tree
sapp lsp                     # language server for editors
```

Exit codes: `0` success, `1` uncaught run-time error, `2` compile-time error.

## Learn

Website: <https://swapanchhabra.github.io/sapp/> (built from these docs by
`.github/workflows/pages.yml`).


- [`docs/guide.md`](docs/guide.md) — a short guide to the language (Punjabi, with English glosses)
- [`SPEC.md`](SPEC.md) — the language specification
- [`docs/builtins.md`](docs/builtins.md) — built-in functions, types, methods and modules
- [`docs/errors.md`](docs/errors.md) — every diagnostic with an English gloss
- [`examples/`](examples) — sample programs

## Editor support

[`editors/vscode`](editors/vscode) is a VS Code extension with highlighting,
diagnostics as you type, formatting and hover help, backed by `sapp lsp`.

## Develop

```bash
cargo build
cargo test                              # unit, conformance (both engines), CLI
cargo clippy --all-targets -- -D warnings
cargo fmt --check
scripts/bench.sh                        # benchmarks (docs/benchmarks.md)
cargo +nightly fuzz run parser          # fuzzing (in fuzz/)
```

- [`CLAUDE.md`](CLAUDE.md) — contributor rules, layout and roadmap
- [`keywords.toml`](keywords.toml) — the single source of truth for every Gurmukhi name
- [`docs/DECISIONS.md`](docs/DECISIONS.md) — design decisions log
- [`CHANGELOG.md`](CHANGELOG.md)

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option. Unless you explicitly state
otherwise, any contribution you submit for inclusion in this project shall be
dual licensed as above, without any additional terms or conditions.
