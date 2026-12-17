//! The formatter: exact output for samples, idempotence and AST preservation
//! over the whole conformance suite.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use sapp_syntax::{compile, dump_module, format_source, SourceFile};

fn fmt(s: &str) -> String {
    format_source(&SourceFile::new("t.sapp", s)).unwrap()
}

#[test]
fn spacing_and_keywords() {
    assert_eq!(fmt("ਕ=੧+੨*-੩\n"), "ਕ = ੧ + ੨ * -੩\n");
    assert_eq!(fmt("ਲਿਖੋ( ੧ ,੨ , ਅੰਤ = '' )\n"), "ਲਿਖੋ(੧, ੨, ਅੰਤ='')\n");
    assert_eq!(fmt("ਸ[ ੧ : ੨ ]\n"), "ਸ[੧:੨]\n");
    assert_eq!(fmt("ਕ={'ੳ':੧}\n"), "ਕ = {'ੳ': ੧}\n");
    assert_eq!(
        fmt("ਜੇ ਕ>੧ :\n  ਲਿਖੋ(ਕ)\nਨਹੀਂ    ਤਾਂ:\n  ਛੱਡੋ\n"),
        "ਜੇ ਕ > ੧:\n    ਲਿਖੋ(ਕ)\nਨਹੀਂ ਤਾਂ:\n    ਛੱਡੋ\n"
    );
    // Nukta variants become canonical keywords.
    assert_eq!(fmt("ਕ = ਖ਼ਾਲੀ\n"), "ਕ = ਖਾਲੀ\n");
    assert_eq!(
        fmt("ਕਾਰਜ f(x:ਪੂਰਨ=੧)->ਪੂਰਨ:\n    ਮੋੜੋ -x\n"),
        "ਕਾਰਜ f(x: ਪੂਰਨ=੧) -> ਪੂਰਨ:\n    ਮੋੜੋ -x\n"
    );
    assert_eq!(fmt("x = ਝੱਟ ਕ:ਕ\n"), "x = ਝੱਟ ਕ: ਕ\n");
}

#[test]
fn comments_and_blank_lines() {
    let src = "# ਸਿਰਲੇਖ\nਕ = ੧  #ਟਿੱਪਣੀ\n\n\n\n\nਜੇ ਕ:\n    # ਅੰਦਰ\n    ਖ = ੨\n# ਅੰਤ\n";
    assert_eq!(
        fmt(src),
        "# ਸਿਰਲੇਖ\nਕ = ੧ # ਟਿੱਪਣੀ\n\n\nਜੇ ਕ:\n    # ਅੰਦਰ\n    ਖ = ੨\n# ਅੰਤ\n"
    );
}

#[test]
fn brackets_keep_line_breaks() {
    let src = "ਸ = [\n੧,\n        ੨,  # ਦੋ\n]\n";
    assert_eq!(fmt(src), "ਸ = [\n    ੧,\n    ੨, # ਦੋ\n]\n");
}

fn conformance_files() -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = Vec::new();
    let mut stack = vec![root.join("tests/conformance"), root.join("examples")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "sapp") {
                out.push(p);
            }
        }
    }
    out
}

#[test]
fn idempotent_and_preserves_meaning() {
    let mut checked = 0;
    for path in conformance_files() {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(src) = SourceFile::from_bytes("t.sapp", &bytes) else {
            continue;
        };
        let Ok(module) = compile(&src) else { continue };
        let once = format_source(&src).unwrap();
        let src2 = SourceFile::new("t.sapp", &once);
        let twice = format_source(&src2).unwrap();
        assert_eq!(once, twice, "not idempotent: {}", path.display());
        let module2 = compile(&src2).unwrap_or_else(|d| {
            panic!(
                "{}: formatted code does not compile: {}",
                path.display(),
                d.short(&src2)
            )
        });
        // Compare trees without positions: re-dump both from their own source.
        let strip = |s: String| {
            s.lines()
                .map(|l| {
                    l.trim_start()
                        .split_once(' ')
                        .map(|(_, r)| r.to_owned())
                        .unwrap_or_default()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            strip(dump_module(&src, &module)),
            strip(dump_module(&src2, &module2)),
            "meaning changed: {}",
            path.display()
        );
        checked += 1;
    }
    assert!(checked > 100, "only {checked} files checked");
}
