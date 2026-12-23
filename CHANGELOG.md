# Changelog

## 0.1.0 — unreleased

First version of Sapp, built in ten execution phases (`docs/ROADMAP.md`).

### Language (SPEC v0.1)
- Gurmukhi keywords from `keywords.toml`, matched with nukta folding;
  phrase keywords (`ਨਹੀਂ ਤਾਂ`, `ਜਦੋਂ ਤੱਕ`, `ਵਿੱਚ ਨਹੀਂ`, `ਹੈ ਨਹੀਂ`).
- NFC source text; columns, `ਲੰਬਾਈ`, indexing and iteration of text in
  grapheme clusters; Gurmukhi and ASCII digits.
- Arbitrary-precision ਪੂਰਨ, ਦਸ਼ਮਲਵ, ਲਿਖਤ, ਸੂਚੀ, ਜੁੱਟ, ਕੋਸ਼, ਸਮੂਹ, ranges.
- Functions with closures, defaults evaluated per call, ਸਾਂਝਾ / ਬਾਹਰਲਾ.
- Classes with single inheritance, `ਮੂਲ()`, `__ਸ਼ੁਰੂ__`, `__ਲਿਖਤ__`.
- Exceptions with Punjabi tracebacks; `ਕੋਸ਼ਿਸ਼ / ਫੜੋ / ਅਖੀਰ`; `ਨਾਲ`.
- Modules (`ਲਿਆਓ`, `… ਤੋਂ ਲਿਆਓ …`, `SAPP_PATH`), `ਗਣਿਤ`, `ਸਮਾਂ`, files.

### Tools
- `sapp run` (bytecode VM; `--eval` for the reference interpreter),
  `sapp repl`, `sapp tokens`, `sapp ast`, `sapp fmt`, `sapp lsp`,
  `sapp --version`.
- VS Code extension (`editors/vscode`): highlighting, diagnostics,
  formatting, hover.
- Example game ਕਲੀ ਜੋਟਾ (Kali Jota, odd or even).
- Browser playground (`playground/`): typing in English letters, on-screen
  Gurmukhi keyboard, shareable links, errors also explained in English.
- Every user-facing message is Punjabi with a stable code (`docs/errors.md`).

### Quality
- Over 200 conformance test programs; those that run do so on both engines
  (differential testing), and again with garbage collection every 50
  allocations; property tests;
  cargo-fuzz targets for lexer and parser.
