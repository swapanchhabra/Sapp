//! `sapp lsp`: a Language Server Protocol server over stdin/stdout.
//!
//! Supports: diagnostics on open/change (lex, parse and compile-time checks),
//! whole-document formatting, and hover on keywords and built-in names.

use crate::json::{self, Json};
use sapp_diag::{Diagnostic, Span};
use sapp_syntax::keywords::{self, Builtin, BuiltinException, BuiltinType, Reserved};
use sapp_syntax::SourceFile;
use std::collections::HashMap;
use std::io::{BufRead, Write};

/// Runs the server until `exit`. Returns the process exit code.
pub fn serve() -> u8 {
    let stdin = std::io::stdin();
    let mut input = stdin.lock();
    let mut server = Server {
        docs: HashMap::new(),
        out: std::io::stdout(),
        shutdown: false,
    };
    while let Some(msg) = read_message(&mut input) {
        if let Some(code) = server.handle(&msg) {
            return code;
        }
    }
    0
}

fn read_message(input: &mut impl BufRead) -> Option<Json> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(v) = line.strip_prefix("Content-Length:") {
            length = v.trim().parse::<usize>().ok();
        }
    }
    let len = length?.min(64 << 20);
    let mut body = vec![0; len];
    input.read_exact(&mut body).ok()?;
    json::parse(&String::from_utf8_lossy(&body)).or(Some(Json::Null))
}

struct Server {
    docs: HashMap<String, String>,
    out: std::io::Stdout,
    shutdown: bool,
}

impl Server {
    fn send(&mut self, msg: Json) {
        let body = msg.to_text();
        let mut out = self.out.lock();
        let _ = write!(out, "Content-Length: {}\r\n\r\n{body}", body.len());
        let _ = out.flush();
    }

    fn reply(&mut self, id: &Json, result: Json) {
        self.send(Json::obj([
            ("jsonrpc", Json::Str("2.0".into())),
            ("id", id.clone()),
            ("result", result),
        ]));
    }

    fn handle(&mut self, msg: &Json) -> Option<u8> {
        let id = msg.get("id");
        let params = msg.get("params");
        match msg.get("method").as_str().unwrap_or_default() {
            "initialize" => {
                let caps = Json::obj([
                    ("textDocumentSync", Json::Num(1.0)),
                    ("documentFormattingProvider", Json::Bool(true)),
                    ("hoverProvider", Json::Bool(true)),
                ]);
                let info = Json::obj([
                    ("name", Json::Str("sapp".into())),
                    ("version", Json::Str(env!("CARGO_PKG_VERSION").into())),
                ]);
                self.reply(
                    id,
                    Json::obj([("capabilities", caps), ("serverInfo", info)]),
                );
            }
            "textDocument/didOpen" => {
                let doc = params.get("textDocument");
                if let (Some(uri), Some(text)) = (doc.get("uri").as_str(), doc.get("text").as_str())
                {
                    self.docs.insert(uri.to_owned(), text.to_owned());
                    self.publish(uri);
                }
            }
            "textDocument/didChange" => {
                let uri = params
                    .get("textDocument")
                    .get("uri")
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                if let Json::Arr(changes) = params.get("contentChanges") {
                    if let Some(text) = changes.last().and_then(|c| c.get("text").as_str()) {
                        self.docs.insert(uri.clone(), text.to_owned());
                        self.publish(&uri);
                    }
                }
            }
            "textDocument/didClose" => {
                let uri = params
                    .get("textDocument")
                    .get("uri")
                    .as_str()
                    .unwrap_or_default()
                    .to_owned();
                self.docs.remove(&uri);
                self.send_diagnostics(&uri, Vec::new());
            }
            "textDocument/formatting" => {
                let uri = params
                    .get("textDocument")
                    .get("uri")
                    .as_str()
                    .unwrap_or_default();
                let edits = self.format(uri);
                self.reply(id, edits);
            }
            "textDocument/hover" => {
                let uri = params
                    .get("textDocument")
                    .get("uri")
                    .as_str()
                    .unwrap_or_default();
                let pos = params.get("position");
                let line = pos.get("line").as_usize().unwrap_or(0);
                let col = pos.get("character").as_usize().unwrap_or(0);
                let hover = self.hover(uri, line, col);
                self.reply(id, hover);
            }
            "shutdown" => {
                self.shutdown = true;
                self.reply(id, Json::Null);
            }
            "exit" => return Some(if self.shutdown { 0 } else { 1 }),
            _ => {
                if !matches!(id, Json::Null) {
                    self.send(Json::obj([
                        ("jsonrpc", Json::Str("2.0".into())),
                        ("id", id.clone()),
                        (
                            "error",
                            Json::obj([
                                ("code", Json::Num(-32601.0)),
                                ("message", Json::Str("method not found".into())),
                            ]),
                        ),
                    ]));
                }
            }
        }
        None
    }

    fn source(&self, uri: &str) -> Option<SourceFile> {
        let text = self.docs.get(uri)?;
        let name = uri.rsplit('/').next().unwrap_or(uri).to_owned();
        Some(SourceFile::new(name, text))
    }

    fn publish(&mut self, uri: &str) {
        let Some(src) = self.source(uri) else {
            return;
        };
        let diags = match sapp_syntax::compile(&src) {
            Ok(_) => Vec::new(),
            Err(d) => vec![lsp_diagnostic(&src, &d)],
        };
        self.send_diagnostics(uri, diags);
    }

    fn send_diagnostics(&mut self, uri: &str, diags: Vec<Json>) {
        self.send(Json::obj([
            ("jsonrpc", Json::Str("2.0".into())),
            (
                "method",
                Json::Str("textDocument/publishDiagnostics".into()),
            ),
            (
                "params",
                Json::obj([
                    ("uri", Json::Str(uri.into())),
                    ("diagnostics", Json::Arr(diags)),
                ]),
            ),
        ]));
    }

    fn format(&self, uri: &str) -> Json {
        let Some(src) = self.source(uri) else {
            return Json::Arr(Vec::new());
        };
        match sapp_syntax::format_source(&src) {
            Ok(text) if text != src.original() => {
                let end = position(&src, src.text().len());
                let range = Json::obj([("start", pos_json(0, 0)), ("end", end)]);
                Json::Arr(vec![Json::obj([
                    ("range", range),
                    ("newText", Json::Str(text)),
                ])])
            }
            _ => Json::Arr(Vec::new()),
        }
    }

    fn hover(&self, uri: &str, line: usize, col: usize) -> Json {
        let Some(src) = self.source(uri) else {
            return Json::Null;
        };
        let offset = src.offset_of_utf16(line, col);
        let text = src.text();
        let is_word = |c: char| c == '_' || unicode_ident_like(c);
        let start = text
            .get(..offset)
            .and_then(|t| {
                t.char_indices()
                    .rev()
                    .take_while(|(_, c)| is_word(*c))
                    .last()
            })
            .map(|(i, _)| i)
            .unwrap_or(offset);
        let end = offset
            + text
                .get(offset..)
                .map(|t| {
                    t.chars()
                        .take_while(|c| is_word(*c))
                        .map(char::len_utf8)
                        .sum()
                })
                .unwrap_or(0);
        let word = text.get(start..end).unwrap_or_default();
        match describe(word) {
            Some(md) => Json::obj([(
                "contents",
                Json::obj([
                    ("kind", Json::Str("markdown".into())),
                    ("value", Json::Str(md)),
                ]),
            )]),
            None => Json::Null,
        }
    }
}

fn unicode_ident_like(c: char) -> bool {
    c.is_alphanumeric() || ('\u{0A00}'..='\u{0A7F}').contains(&c)
}

/// Markdown for a keyword or built-in name.
fn describe(word: &str) -> Option<String> {
    if word.is_empty() {
        return None;
    }
    if let Some(r) = keywords::lookup(word) {
        return Some(match r {
            Reserved::Keyword(k) => format!(
                "**{}** — {}: `{}` ({})",
                k.canonical(),
                crate::words::KEYWORD,
                k.id(),
                k.roman()
            ),
            Reserved::PhraseComponent(c) => format!(
                "**{}** — `{}`",
                c.canonical(),
                c.phrase().map(|k| k.canonical()).unwrap_or_default()
            ),
        });
    }
    if let Some(b) = Builtin::from_name(word) {
        return Some(format!(
            "**{}** — {}: `{}`",
            b.canonical(),
            crate::words::BUILTIN,
            b.id()
        ));
    }
    if let Some(t) = BuiltinType::from_name(word) {
        return Some(format!(
            "**{}** — {}: `{}`",
            t.canonical(),
            crate::words::TYPE,
            t.id()
        ));
    }
    if let Some(e) = BuiltinException::from_name(word) {
        return Some(format!(
            "**{}** — {}: `{}`",
            e.canonical(),
            crate::words::EXCEPTION,
            e.id()
        ));
    }
    None
}

fn pos_json(line: usize, col: usize) -> Json {
    Json::obj([
        ("line", Json::Num(line as f64)),
        ("character", Json::Num(col as f64)),
    ])
}

fn position(src: &SourceFile, offset: usize) -> Json {
    let (l, c) = src.utf16_position(offset);
    pos_json(l, c)
}

fn lsp_diagnostic(src: &SourceFile, d: &Diagnostic) -> Json {
    let span = d.span.unwrap_or(Span::point(0));
    let end = if span.end > span.start {
        span.end
    } else {
        span.start
    };
    let (sl, sc) = src.utf16_position(span.start);
    let (el, mut ec) = src.utf16_position(end);
    if (el, ec) == (sl, sc) {
        ec += 1;
    }
    Json::obj([
        (
            "range",
            Json::obj([("start", pos_json(sl, sc)), ("end", pos_json(el, ec))]),
        ),
        ("severity", Json::Num(1.0)),
        ("code", Json::Str(d.code.as_str().into())),
        ("source", Json::Str("sapp".into())),
        ("message", Json::Str(d.message())),
    ])
}
