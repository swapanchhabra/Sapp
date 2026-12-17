//! Runs the whole conformance suite.

#![allow(clippy::print_stderr, clippy::panic)]

#[test]
fn conformance_suite() {
    let files = sapp_conformance::discover(&sapp_conformance::suite_dir());
    assert!(!files.is_empty(), "no conformance tests found");
    let problems: Vec<String> = files
        .iter()
        .flat_map(|f| sapp_conformance::check(f))
        .collect();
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
