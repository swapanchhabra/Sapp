//! Raw bytes → lex → parse → checks → AST dump. Must never panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use sapp_syntax::{compile, dump_module, SourceFile};

fuzz_target!(|data: &[u8]| {
    if let Ok(src) = SourceFile::from_bytes("fuzz.sapp", data) {
        match compile(&src) {
            Ok(m) => {
                let _ = dump_module(&src, &m);
            }
            Err(d) => {
                let _ = d.render(&src);
            }
        }
    }
});
