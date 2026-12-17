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
