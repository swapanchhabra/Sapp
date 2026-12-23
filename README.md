# ਸੱਪ (Sapp)

[![CI](https://github.com/swapanchhabra/sapp/actions/workflows/ci.yml/badge.svg)](https://github.com/swapanchhabra/sapp/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

**A programming language in Punjabi, built from scratch in Rust.**

![Sapp code in Gurmukhi script next to the same program in Python](docs/assets/social-preview.png)

Sapp (ਸੱਪ, "snake") has the shape of Python, but every keyword, built-in
function and error message is in Punjabi, written in the Gurmukhi script. It
does not translate to Python or need Python installed: it has its own lexer,
parser, bytecode compiler and virtual machine.

**[Try it in your browser →](https://swapanchhabra.github.io/Sapp/playground/)**
Nothing to install. Type `print` or `likho` in English letters and it writes
`ਲਿਖੋ` for you; there is an on-screen Gurmukhi keyboard too, and every error is
also explained in English.

## Install it

You need [Rust](https://rustup.rs). On macOS, install the Xcode Command Line
Tools with `xcode-select --install` if you don't already have them. After
installing Rust with rustup, run `source "$HOME/.cargo/env"` in your current
terminal so it can find `cargo` and `sapp`.

```bash
git clone https://github.com/swapanchhabra/sapp
cd sapp
cargo install --locked --path crates/sapp_cli
sapp examples/ਜਾਨਵਰ.sapp
```

Or type `sapp repl` and experiment:

```
ਸੱਪ> ਲਿਖੋ("ਸਤ ਸ੍ਰੀ ਅਕਾਲ, ਦੁਨੀਆ!")
ਸਤ ਸ੍ਰੀ ਅਕਾਲ, ਦੁਨੀਆ!
ਸੱਪ> ੨ ** ੧੦੦
1267650600228229401496703205376
```

## Read it, even without Punjabi

The first few words are enough to follow most programs:

| Sapp | Say it | Meaning | Python |
|---|---|---|---|
| `ਲਿਖੋ` | likho | write | `print` |
| `ਜੇ` | je | if | `if` |
| `ਨਹੀਂ ਤਾਂ` | nahin taan | otherwise | `else` |
| `ਹਰ … ਵਿੱਚ` | har … vich | each … in | `for … in` |
| `ਜਦੋਂ ਤੱਕ` | jadon tak | as long as | `while` |
| `ਕਾਰਜ` | kaaraj | task | `def` |
| `ਮੋੜੋ` | moro | give back | `return` |
| `ਸ਼੍ਰੇਣੀ` | shreni | category | `class` |
| `ਸੱਚ` / `ਝੂਠ` | sach / jhooth | true / false | `True` / `False` |

The [guide](docs/guide.md) teaches the whole language, with an English summary
after each section.

## What makes it interesting

**Errors speak Punjabi, too.** Each one has a stable code and points at the
exact letter. This one says "a `:` was expected here":

```
ਗਲਤੀ[E0102]: ਇੱਥੇ ':' ਦੀ ਉਮੀਦ ਸੀ
  --> ਉਮਰ.sapp:2:11
   |
 2 | ਜੇ ਉਮਰ > ੧੮
   |           ^ ਇੱਥੇ ':' ਲਗਾਓ
```

**Text is counted the way people read it.** In Python, `len("ਪੰਜਾਬ")` is 5,
because vowel signs count separately. In Sapp the answer is 3 (ਪੰ · ਜਾ · ਬ),
and indexing, slicing and reversing keep each vowel sign with its letter.
(Conjuncts such as ਪ੍ਰ still count as two; that is an open question.)

```sapp
ਲਿਖੋ(ਲੰਬਾਈ("ਪੰਜਾਬ"))
```

**It forgives real-world spelling.** Many people leave out the dot (nukta) in
letters like ਖ਼, so `ਖਾਲੀ` and `ਖ਼ਾਲੀ` are the same keyword. Numbers can use
Gurmukhi digits (`੧੨੩`) or ASCII ones (`123`).

**Punjabi word order where it matters.** Python's `from math import sqrt`
becomes "from math, bring root":

```sapp
ਗਣਿਤ ਤੋਂ ਲਿਆਓ ਜੜ੍ਹ
ਲਿਖੋ(ਜੜ੍ਹ(੧੬))
```

## What's included

- **The language:** functions and closures, classes with inheritance,
  exceptions, modules, files, integers of any size, lists, dicts, sets.
- **The tools:** interactive prompt, code formatter, language server and a
  [VS Code extension](editors/vscode) with highlighting, live errors and hover help.
- **The [playground](playground):** Sapp compiled to WebAssembly, running entirely
  in the browser.
- **The documents:** a [specification](SPEC.md), a [guide](docs/guide.md),
  a [built-ins reference](docs/builtins.md) and an [error index](docs/errors.md).

Sapp is at version 0.1, before its first release. It is good for learning and
small programs; formatted strings, comprehensions and generators are
[planned for later versions](SPEC.md#8-not-in-v01-planned).

## How it works

```
source ──> normalizer ──> lexer ──> parser ──┬──> bytecode compiler ──> VM   (default)
           Unicode NFC    tokens    tree     └──> tree-walking interpreter  (--eval)
```

- **Two engines check each other.** Every run test must give the same
  result on the bytecode VM and on a simpler reference interpreter. The suite
  has over 200 test programs, and runs again with the garbage collector forced
  on every 50 allocations.
- **Bad input must never crash it.** Panic-prone Rust is a lint error in the
  whole workspace, and the lexer and parser are fuzzed.
- **One source of truth for words.** Every Punjabi keyword lives in
  [`keywords.toml`](keywords.toml). The lexer tables, VS Code highlighting,
  built-ins reference and playground word list are generated from it.

The reasoning behind each choice is in the [design decisions log](docs/DECISIONS.md).

## Commands

```bash
sapp ਪ੍ਰੋਗਰਾਮ.sapp              # run a program
sapp run --eval ਪ੍ਰੋਗਰਾਮ.sapp   # run it on the reference interpreter
sapp repl                      # interactive prompt
sapp fmt ਪ੍ਰੋਗਰਾਮ.sapp          # format in place (--check to only check)
sapp tokens ਪ੍ਰੋਗਰਾਮ.sapp       # show the tokens
sapp ast ਪ੍ਰੋਗਰਾਮ.sapp          # show the syntax tree
sapp lsp                       # language server, for editors
```

Exit codes: `0` success, `1` uncaught run-time error, `2` compile-time or usage error.

## Contributing

**Punjabi speakers: you don't need to know Rust to help.** Many of the words in
Sapp are still proposals, marked 🔎 in the [built-ins reference](docs/builtins.md).
If one sounds wrong, or you know a better one,
[open an issue](https://github.com/swapanchhabra/sapp/issues/new).

For code, start with [CONTRIBUTING.md](CONTRIBUTING.md). Progress and open
questions are in the [roadmap](docs/ROADMAP.md).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option. Unless you explicitly state
otherwise, any contribution you submit for inclusion in this project shall be
dual licensed as above, without any additional terms or conditions.
