# ਸੱਪ (Sapp) for Visual Studio Code

Syntax highlighting, error diagnostics, formatting and hover help for
[Sapp](../../README.md) — a Python-shaped language with Punjabi keywords.

## Setup

1. Install the `sapp` command (see the main README) and make sure it is on
   your `PATH`, or set **Sapp: Path** (`sapp.path`) in the settings.
2. Build and install the extension:

   ```bash
   cd editors/vscode
   npm install
   npx @vscode/vsce package --skip-license
   code --install-extension sapp-0.1.0.vsix
   ```

## Features

- Highlighting generated from `keywords.toml` (keywords match with or without
  a nukta, like the language itself).
- Diagnostics from the compiler as you type (`sapp lsp`).
- **Format Document** uses `sapp fmt`.
- Hover over a keyword or built-in name to see its English counterpart.

`syntaxes/sapp.tmLanguage.json` is generated — do not edit it by hand; run
`SAPP_BLESS=1 cargo test -p sapp_syntax` after changing `keywords.toml`.
