//! Runs the whole conformance suite.

#![allow(clippy::print_stderr, clippy::panic)]

#[test]
fn conformance_suite() {
    let files = sapp_conformance::discover(&sapp_conformance::suite_dir());
    assert!(!files.is_empty(), "no conformance tests found");
    // Engines recurse; give them the same large stack the CLI uses.
    let problems: Vec<String> = std::thread::Builder::new()
        .stack_size(sapp_conformance::STACK_SIZE)
        .spawn(move || {
            files
                .iter()
                .flat_map(|f| sapp_conformance::check(f))
                .collect::<Vec<_>>()
        })
        .expect("spawn test thread")
        .join()
        .expect("test thread panicked");
    let files = sapp_conformance::discover(&sapp_conformance::suite_dir());
    if !problems.is_empty() {
        for p in &problems {
            eprintln!("{p}\n");
        }
        panic!(
            "{} of {} conformance files failed",
            problems.len(),
            files.len()
        );
    }
}

#[test]
fn examples_run_without_errors() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let files = sapp_conformance::discover(&dir);
    assert!(!files.is_empty(), "no examples found");
    let failures: Vec<String> = std::thread::Builder::new()
        .stack_size(sapp_conformance::STACK_SIZE)
        .spawn(move || {
            let mut failures = Vec::new();
            for f in &files {
                for &engine in sapp_conformance::ENGINES {
                    let (_, err) = sapp_conformance::run(f, engine);
                    if !err.is_empty() {
                        failures.push(format!("{} ({engine:?}):\n{err}", f.display()));
                    }
                }
            }
            failures
        })
        .expect("spawn")
        .join()
        .expect("join");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Every ```sapp block in the documentation must compile, so the first code
/// a visitor copies is never broken.
#[test]
fn documentation_code_compiles() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for doc in ["README.md", "SPEC.md", "docs/guide.md"] {
        let text = std::fs::read_to_string(root.join(doc)).expect("read document");
        let text = text.replace("\r\n", "\n");
        let mut blocks = 0;
        for part in text.split("```sapp\n").skip(1) {
            let code = part.split("```").next().unwrap_or_default();
            let src = sapp_syntax::SourceFile::new(doc, code);
            if let Err(d) = sapp_syntax::compile(&src) {
                panic!("{doc}: {}\nin:\n{code}", d.short(&src));
            }
            blocks += 1;
        }
        assert!(blocks > 0, "{doc}: no ```sapp blocks found");
    }
}

/// The whole suite again, collecting garbage every 50 allocations: the
/// collector must never free anything a program can still reach.
#[test]
fn conformance_suite_under_gc_stress() {
    let files = sapp_conformance::discover(&sapp_conformance::suite_dir());
    let problems: Vec<String> = std::thread::Builder::new()
        .stack_size(sapp_conformance::STACK_SIZE)
        .spawn(move || {
            sapp_eval::gc::set_fixed_threshold(Some(50));
            files
                .iter()
                .filter(|f| !f.to_string_lossy().contains("recursion"))
                .flat_map(|f| sapp_conformance::check(f))
                .collect::<Vec<_>>()
        })
        .expect("spawn")
        .join()
        .expect("join");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
