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
