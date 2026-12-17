//! The cycle collector frees garbage cycles and nothing else.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use sapp_eval::gc;
use sapp_eval::value::{Dict, Value};
use std::cell::RefCell;
use std::io::Cursor;
use std::rc::Rc;

#[test]
fn self_referencing_list_is_collected() {
    gc::collect();
    let weak = {
        let l = gc::list(Vec::new());
        l.borrow_mut().push(Value::List(l.clone()));
        Rc::downgrade(&l)
    };
    assert!(
        weak.upgrade().is_some(),
        "a cycle survives reference counting"
    );
    gc::collect();
    assert!(weak.upgrade().is_none(), "the collector frees it");
}

#[test]
fn reachable_cycle_is_kept() {
    let l = gc::list(Vec::new());
    l.borrow_mut().push(Value::List(l.clone()));
    let d = gc::dict(Dict::new());
    d.borrow_mut()
        .insert(Value::str("ਕ"), Value::List(l.clone()))
        .unwrap();
    let root = Value::Dict(d);
    gc::collect();
    gc::collect();
    assert_eq!(l.borrow().len(), 1, "live data is never cleared");
    drop(root);
}

#[test]
fn cycle_through_shared_tuple_is_conservative() {
    let l = gc::list(Vec::new());
    let t = Value::tuple(vec![Value::List(l.clone())]);
    l.borrow_mut().push(t.clone());
    let weak = Rc::downgrade(&l);
    drop(l);
    // `t` is still held here, so the tuple is shared: nothing may be freed.
    gc::collect();
    assert!(weak.upgrade().is_some());
    drop(t);
    gc::collect();
    assert!(weak.upgrade().is_none());
}

fn run_program(text: &str) {
    let file = Rc::new(sapp_syntax::SourceFile::new("gc.sapp", text));
    let module = sapp_syntax::compile(&file).unwrap();
    let out = Rc::new(RefCell::new(Vec::new()));
    struct W(Rc<RefCell<Vec<u8>>>);
    impl std::io::Write for W {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    sapp_eval::run(
        file,
        &module,
        Box::new(W(out)),
        Box::new(Cursor::new(Vec::new())),
    )
    .unwrap();
}

#[test]
fn program_cycles_are_reclaimed() {
    gc::collect();
    let before = gc::live_objects();
    run_program(
        "ਕਾਰਜ ਬਣਾਓ():\n    ਸ = []\n    ਸ.ਜੋੜੋ(ਸ)\n    ਕਾਰਜ ਅੰਦਰ():\n        ਮੋੜੋ ਅੰਦਰ\n    ਮੋੜੋ ਅੰਦਰ\n\
         ਹਰ ਨ ਵਿੱਚ ਲੜੀ(੧੦੦):\n    ਬਣਾਓ()\n\
         ਸ਼੍ਰੇਣੀ ਗੰਢ:\n    ਛੱਡੋ\nਹਰ ਨ ਵਿੱਚ ਲੜੀ(੧੦੦):\n    ੳ = ਗੰਢ()\n    ਅ = ਗੰਢ()\n    ੳ.ਸਾਥੀ = ਅ\n    ਅ.ਸਾਥੀ = ੳ\n",
    );
    gc::collect();
    let after = gc::live_objects();
    assert!(
        after <= before + 2,
        "garbage left after collection: {before} → {after}"
    );
}
