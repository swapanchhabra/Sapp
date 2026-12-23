//! End-to-end tests of the `sapp` binary: exit codes (SPEC §7.2), files,
//! module search paths.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sapp-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sapp(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sapp"))
        .args(args)
        .current_dir(dir)
        .env_remove("SAPP_PATH")
        .output()
        .unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn exit_codes() {
    let d = temp_dir("exit");
    std::fs::write(d.join("ok.sapp"), "ਲਿਖੋ(੧)\n").unwrap();
    std::fs::write(d.join("runtime.sapp"), "ਲਿਖੋ(੧ / ੦)\n").unwrap();
    std::fs::write(d.join("compile.sapp"), "ਜੇ ਕ\n").unwrap();
    for engine in ["--vm", "--eval"] {
        assert_eq!(sapp(&d, &["run", engine, "ok.sapp"]).0, 0);
        let (code, _, err) = sapp(&d, &["run", engine, "runtime.sapp"]);
        assert_eq!(code, 1);
        assert!(err.contains("ਸਿਫ਼ਰ_ਭਾਗ_ਗਲਤੀ"));
        let (code, _, err) = sapp(&d, &["run", engine, "compile.sapp"]);
        assert_eq!(code, 2);
        assert!(err.contains("E0102"));
    }
    assert_eq!(sapp(&d, &["ok.sapp"]).1, "1\n");
    assert_eq!(sapp(&d, &["tokens", "ok.sapp"]).0, 0);
    assert_eq!(sapp(&d, &["ast", "compile.sapp"]).0, 2);
    let (code, _, err) = sapp(&d, &["ਉੱਡੋ"]);
    assert_eq!(code, 2);
    assert!(err.contains("E0302"));
    let (code, _, err) = sapp(&d, &["run", "missing.sapp"]);
    assert_eq!(code, 2);
    assert!(err.contains("E0301"));
    let (code, out, _) = sapp(&d, &["help"]);
    assert_eq!(code, 0);
    assert!(out.contains("sapp run"));
}

#[test]
fn version() {
    let d = temp_dir("version");
    for flag in ["--version", "-V", "version"] {
        let (code, out, err) = sapp(&d, &[flag]);
        assert_eq!((code, err.as_str()), (0, ""), "{flag}");
        assert_eq!(
            out,
            format!("ਸੱਪ (Sapp) {}\n", env!("CARGO_PKG_VERSION")),
            "{flag}"
        );
    }
}

/// A malformed invocation should show usage without executing a program.
#[test]
fn invalid_arguments_show_usage() {
    let d = temp_dir("usage");
    std::fs::write(d.join("ok.sapp"), "ਲਿਖੋ(੧)\n").unwrap();
    for args in [
        &["run"][..],
        &["run", "--eval"],
        &["run", "--vm", "ok.sapp", "extra"],
        &["run", "--eval", "ok.sapp", "extra"],
        &["tokens"],
        &["ast"],
        &["fmt"],
        &["fmt", "--check"],
    ] {
        let (code, out, err) = sapp(&d, args);
        assert_eq!((code, out.as_str()), (2, ""), "{args:?}");
        assert!(err.contains("sapp run"), "{args:?}: {err}");
        assert!(!err.contains("E0302"), "{args:?}: {err}");
    }
}

/// `sapp … | head` closes our stdout early; that must not be a crash.
#[test]
fn closed_stdout_is_not_a_panic() {
    use std::io::Write;
    let d = temp_dir("pipe");
    std::fs::write(d.join("ok.sapp"), "ਲਿਖੋ(੧)\n").unwrap();
    std::fs::write(d.join("messy.sapp"), "ਕ=੧\n").unwrap();
    for args in [
        &["help"][..],
        &["version"],
        &["repl"],
        &["run", "ok.sapp"],
        &["tokens", "ok.sapp"],
        &["fmt", "messy.sapp"],
    ] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sapp"))
            .args(args)
            .current_dir(&d)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        // The read end goes away before the child is given any input.
        drop(child.stdout.take());
        let mut stdin = child.stdin.take().unwrap();
        let _ = stdin.write_all("੧ + ੧\n੨ + ੨\n".as_bytes());
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!err.contains("panicked"), "{args:?}: {err}");
        assert_ne!(out.status.code(), Some(70), "{args:?}");
    }
}

#[test]
fn files_and_with() {
    let d = temp_dir("files");
    std::fs::write(
        d.join("main.sapp"),
        "ਨਾਲ ਖੋਲ੍ਹੋ(\"ਨੋਟ.txt\", \"ਲ\") ਵਜੋਂ ਫ:\n    ਫ.ਲਿਖੋ(\"ਸਤ ਸ੍ਰੀ ਅਕਾਲ\\n\")\n    ਫ.ਲਿਖੋ(੪੨)\n\
         ਨਾਲ ਖੋਲ੍ਹੋ(\"ਨੋਟ.txt\", \"ਜ\") ਵਜੋਂ ਫ:\n    ਫ.ਲਿਖੋ(\"!\")\n\
         ਨਾਲ ਖੋਲ੍ਹੋ(\"ਨੋਟ.txt\") ਵਜੋਂ ਫ:\n    ਲਿਖੋ(ਫ.ਪੜ੍ਹੋ().ਵੰਡੋ(\"\\n\"))\n\
         ਕੋਸ਼ਿਸ਼:\n    ਫ.ਪੜ੍ਹੋ()\nਫੜੋ ਫ਼ਾਈਲ_ਗਲਤੀ ਵਜੋਂ ਗ:\n    ਲਿਖੋ(ਗ)\n\
         ਕੋਸ਼ਿਸ਼:\n    ਖੋਲ੍ਹੋ(\"ਨਹੀਂ_ਹੈ.txt\")\nਫੜੋ ਫ਼ਾਈਲ_ਗਲਤੀ ਵਜੋਂ ਗ:\n    ਲਿਖੋ(ਗ)\n\
         ਕੋਸ਼ਿਸ਼:\n    ਖੋਲ੍ਹੋ(\"ਨੋਟ.txt\", \"x\")\nਫੜੋ ਮੁੱਲ_ਗਲਤੀ ਵਜੋਂ ਗ:\n    ਲਿਖੋ(ਗ)\n",
    )
    .unwrap();
    for engine in ["--vm", "--eval"] {
        let (code, out, err) = sapp(&d, &["run", engine, "main.sapp"]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(
            out,
            "['ਸਤ ਸ੍ਰੀ ਅਕਾਲ', '42!']\n\
             ਬੰਦ ਫ਼ਾਈਲ ਨਾਲ ਕੰਮ ਨਹੀਂ ਹੋ ਸਕਦਾ\n\
             'ਨਹੀਂ_ਹੈ.txt' ਫ਼ਾਈਲ ਨਾਲ ਕੰਮ ਨਹੀਂ ਹੋ ਸਕਿਆ: ਨਹੀਂ ਮਿਲੀ\n\
             ਅਣਜਾਣ ਫ਼ਾਈਲ ਢੰਗ 'x'\n"
        );
    }
}

#[test]
fn sapp_path_is_searched() {
    let d = temp_dir("path");
    let lib = d.join("ਲਾਇਬ੍ਰੇਰੀ");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(lib.join("ਸਹਾਇਕ.sapp"), "ਮੁੱਲ = \"ਲਾਇਬ੍ਰੇਰੀ ਤੋਂ\"\n").unwrap();
    std::fs::write(d.join("main.sapp"), "ਲਿਆਓ ਸਹਾਇਕ\nਲਿਖੋ(ਸਹਾਇਕ.ਮੁੱਲ)\n").unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_sapp"))
        .args(["run", "main.sapp"])
        .current_dir(&d)
        .env("SAPP_PATH", &lib)
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ਲਾਇਬ੍ਰੇਰੀ ਤੋਂ\n");
    let (code, _, err) = sapp(&d, &["run", "main.sapp"]);
    assert_eq!(code, 1);
    assert!(err.contains("ਲਿਆਓ_ਗਲਤੀ"));
}

#[test]
fn reads_input() {
    use std::io::Write;
    let d = temp_dir("input");
    std::fs::write(d.join("q.sapp"), "ਲਿਖੋ(ਪੂਰਨ(ਪੁੱਛੋ()) * ੨)\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_sapp"))
        .args(["run", "q.sapp"])
        .current_dir(&d)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("੨੧\n".as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "42\n");
}

#[test]
fn repl_shares_input_with_the_running_program() {
    use std::io::Write;
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let mut child = Command::new(env!("CARGO_BIN_EXE_sapp"))
        .arg("repl")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all("ਨ = ਪੁੱਛੋ(\"ਨਾਂ? \")\nਜੱਸ\nਲਿਖੋ(ਨ)\n੧ + ੨\n".as_bytes())
        .unwrap();
    // A second lock on stdin used to deadlock the prompt.
    let deadline = Instant::now() + Duration::from_secs(5);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("REPL hung while reading input");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(
        out.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains("ਨਾਂ? ") && text.contains("ਜੱਸ\n") && text.contains("3\n"),
        "{text}"
    );
}

/// Text printed before a question must be visible while the program waits.
#[test]
fn output_is_flushed_before_reading_input() {
    use std::io::{Read, Write};
    let d = temp_dir("flush");
    std::fs::write(d.join("q.sapp"), "ਲਿਖੋ(\"ਨਾਮ?\")\nਲਿਖੋ(ਪੁੱਛੋ())\n").unwrap();
    for engine in ["--vm", "--eval"] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_sapp"))
            .args(["run", engine, "q.sapp"])
            .current_dir(&d)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let mut stdout = child.stdout.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut question = vec![0; "ਨਾਮ?\n".len()];
            let _ = stdout.read_exact(&mut question);
            let _ = tx.send(question);
        });
        let question = rx.recv_timeout(std::time::Duration::from_secs(10));
        // Answer either way, so that a failure does not leave a process behind.
        let _ = stdin.write_all("ਜੱਸ\n".as_bytes());
        drop(stdin);
        let _ = child.wait();
        assert_eq!(question.unwrap(), "ਨਾਮ?\n".as_bytes(), "{engine}");
    }
}

#[test]
fn language_server_round_trip() {
    use std::io::{BufRead, BufReader, Read, Write};
    let mut child = Command::new(env!("CARGO_BIN_EXE_sapp"))
        .arg("lsp")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());
    let mut send = |body: &str| {
        write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        stdin.flush().unwrap();
    };
    let mut recv = || -> String {
        let mut len = 0;
        loop {
            let mut line = String::new();
            stdout.read_line(&mut line).unwrap();
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some(v) = line.strip_prefix("Content-Length:") {
                len = v.trim().parse().unwrap();
            }
        }
        let mut body = vec![0; len];
        stdout.read_exact(&mut body).unwrap();
        String::from_utf8(body).unwrap()
    };
    send(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
    assert!(recv().contains("documentFormattingProvider"));
    send(r#"{"jsonrpc":"2.0","method":"initialized","params":{}}"#);
    // ਜੇ ਕ > ੫ (missing colon) — the diagnostic must be E0102 at line 0.
    send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didOpen","params":{"textDocument":{"uri":"file:///t.sapp","languageId":"sapp","version":1,"text":"ਜੇ ਕ > ੫\n    ਛੱਡੋ\n"}}}"#,
    );
    let diag = recv();
    assert!(
        diag.contains("publishDiagnostics") && diag.contains("E0102"),
        "{diag}"
    );
    assert!(
        diag.contains(r#""start":{"character":8,"line":0}"#),
        "{diag}"
    );
    send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///t.sapp","version":2},"contentChanges":[{"text":"ਕ=੧\n"}]}}"#,
    );
    assert!(recv().contains(r#""diagnostics":[]"#));
    send(
        r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/formatting","params":{"textDocument":{"uri":"file:///t.sapp"},"options":{"tabSize":4,"insertSpaces":true}}}"#,
    );
    assert!(recv().contains(r#""newText":"ਕ = ੧\n""#));
    send(
        r#"{"jsonrpc":"2.0","method":"textDocument/didChange","params":{"textDocument":{"uri":"file:///t.sapp","version":3},"contentChanges":[{"text":"ਜੇ ਸੱਚ:\n    ਲਿਖੋ(੧)\n"}]}}"#,
    );
    recv();
    send(
        r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///t.sapp"},"position":{"line":1,"character":6}}}"#,
    );
    let hover = recv();
    assert!(hover.contains("print"), "{hover}");
    send(r#"{"jsonrpc":"2.0","id":4,"method":"shutdown"}"#);
    recv();
    send(r#"{"jsonrpc":"2.0","method":"exit"}"#);
    assert!(child.wait().unwrap().success());
}
