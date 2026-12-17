//! Raw bytes → source file → lexer → diagnostic rendering. Must never panic.
#![no_main]

use libfuzzer_sys::fuzz_target;
use sapp_syntax::{lex, SourceFile};

fuzz_target!(|data: &[u8]| {
    match SourceFile::from_bytes("fuzz.sapp", data) {
        Ok(src) => {
            if let Err(d) = lex(&src) {
                let _ = d.render(&src);
            }
        }
        Err(e) => {
            let _ = e.diagnostic.render(&e.file);
        }
    }
});
