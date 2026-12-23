//! Native standard library: `ਗਣਿਤ` (math), `ਸਮਾਂ` (time) and files.
//! Names come from `keywords.toml` (`[[module]]`, `[[module_member]]`).

use crate::int::Int;
use crate::runtime::*;
use crate::value::*;
use sapp_diag::Code;
use sapp_syntax::keywords::{Method, ModuleMember, StdModule};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::rc::Rc;

/// Builds a standard-library module.
pub fn module(m: StdModule) -> Rc<ModuleObj> {
    let mut globals = HashMap::new();
    for &member in ModuleMember::ALL {
        if member.module() == m {
            globals.insert(member.canonical().to_owned(), member_value(member));
        }
    }
    crate::gc::module(ModuleObj {
        name: m.canonical().to_owned(),
        globals: crate::gc::vars(globals),
    })
}

/// Constant members are values, not functions.
pub fn constant(m: ModuleMember) -> Option<Value> {
    match m {
        ModuleMember::MathPi => Some(Value::Float(std::f64::consts::PI)),
        ModuleMember::MathE => Some(Value::Float(std::f64::consts::E)),
        _ => None,
    }
}

fn number(engine: &dyn Engine, f: ModuleMember, v: &Value) -> RResult<f64> {
    match v {
        Value::Int(i) => i.to_f64().ok_or_else(|| error(engine, Code::R0226, &[])),
        Value::Float(x) => Ok(*x),
        other => fail(
            engine,
            Code::R0233,
            &[
                ("f", f.canonical().to_owned()),
                (
                    "expected",
                    sapp_syntax::keywords::BuiltinType::Float
                        .canonical()
                        .to_owned(),
                ),
                ("type", type_name(other)),
            ],
        ),
    }
}

fn domain(engine: &dyn Engine, f: ModuleMember) -> Box<Exception> {
    error(engine, Code::R0232, &[("f", f.canonical().to_owned())])
}

/// Calls a module function.
pub fn call_member(engine: &mut dyn Engine, f: ModuleMember, args: Vec<Value>) -> RResult<Value> {
    use ModuleMember::*;
    let want = |n: usize| -> RResult<()> {
        if args.len() == n {
            Ok(())
        } else {
            fail(
                engine,
                Code::R0207,
                &[
                    ("f", f.canonical().to_owned()),
                    ("n", n.to_string()),
                    ("m", args.len().to_string()),
                ],
            )
        }
    };
    let a = args.first().cloned().unwrap_or(Value::None);
    match f {
        MathPi | MathE => fail(
            engine,
            Code::R0212,
            &[("type", type_name(&member_value(f)))],
        ),
        MathSqrt => {
            want(1)?;
            let x = number(engine, f, &a)?;
            if x < 0.0 {
                return Err(domain(engine, f));
            }
            Ok(Value::Float(x.sqrt()))
        }
        MathAbs => {
            want(1)?;
            match a {
                Value::Int(i) => {
                    if i.signum() < 0 {
                        i.neg()
                            .map(Value::Int)
                            .map_err(|_| error(engine, Code::R0226, &[]))
                    } else {
                        Ok(Value::Int(i))
                    }
                }
                other => Ok(Value::Float(number(engine, f, &other)?.abs())),
            }
        }
        MathFloor | MathCeil => {
            want(1)?;
            if let Value::Int(_) = a {
                return Ok(a);
            }
            let x = number(engine, f, &a)?;
            let r = if f == MathFloor { x.floor() } else { x.ceil() };
            Int::from_f64(r)
                .map(Value::Int)
                .ok_or_else(|| error(engine, Code::R0226, &[]))
        }
        MathPow => {
            want(2)?;
            let x = number(engine, f, &a)?;
            let y = number(engine, f, &args.get(1).cloned().unwrap_or(Value::None))?;
            let r = x.powf(y);
            if r.is_nan() && !x.is_nan() && !y.is_nan() {
                return Err(domain(engine, f));
            }
            Ok(Value::Float(r))
        }
        MathSin => {
            want(1)?;
            Ok(Value::Float(number(engine, f, &a)?.sin()))
        }
        MathCos => {
            want(1)?;
            Ok(Value::Float(number(engine, f, &a)?.cos()))
        }
        MathLog => {
            want(1)?;
            let x = number(engine, f, &a)?;
            if x <= 0.0 {
                return Err(domain(engine, f));
            }
            Ok(Value::Float(x.ln()))
        }
        TimeNow => {
            want(0)?;
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            Ok(Value::Float(secs))
        }
        TimeSleep => {
            want(1)?;
            let x = number(engine, f, &a)?;
            if !(0.0..=1.0e7).contains(&x) {
                return Err(domain(engine, f));
            }
            let _ = engine.rt().out.borrow_mut().flush();
            std::thread::sleep(std::time::Duration::from_secs_f64(x));
            Ok(Value::None)
        }
    }
}

// ------------------------------------------------------------------ files

fn file_error(engine: &dyn Engine, path: &str, e: &std::io::Error) -> Box<Exception> {
    let reason = match e.kind() {
        std::io::ErrorKind::NotFound => crate::words::FILE_NOT_FOUND,
        std::io::ErrorKind::PermissionDenied => crate::words::FILE_NO_PERMISSION,
        _ => crate::words::FILE_OTHER,
    };
    error(
        engine,
        Code::R0236,
        &[("path", path.to_owned()), ("reason", reason.to_owned())],
    )
}

/// `ਖੋਲ੍ਹੋ(path, mode)`: mode `"r"`/`"ਪ"` reads, `"w"`/`"ਲ"` writes,
/// `"a"`/`"ਜ"` appends (🔎 REVIEW, DECISIONS D021).
pub fn open_file(engine: &mut dyn Engine, path: &str, mode: &str) -> RResult<Value> {
    let (write, append) = match mode {
        "r" | "ਪ" => (false, false),
        "w" | "ਲ" => (true, false),
        "a" | "ਜ" => (true, true),
        other => return fail(engine, Code::R0239, &[("mode", other.to_owned())]),
    };
    let handle = if write {
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(!append)
            .append(append)
            .open(path)
    } else {
        std::fs::File::open(path)
    };
    match handle {
        Ok(h) => Ok(Value::File(Rc::new(RefCell::new(FileObj {
            path: path.to_owned(),
            writing: write,
            handle: Some(h),
        })))),
        Err(e) => Err(file_error(engine, path, &e)),
    }
}

/// Methods of file objects.
pub fn file_method(
    engine: &mut dyn Engine,
    f: &Rc<RefCell<FileObj>>,
    m: Method,
    args: Vec<Value>,
) -> RResult<Value> {
    let path = f.borrow().path.clone();
    match m {
        Method::FileClose => {
            f.borrow_mut().handle = None;
            Ok(Value::None)
        }
        Method::FileRead => {
            let mut text = String::new();
            let r = match f.borrow_mut().handle.as_mut() {
                None => return fail(engine, Code::R0238, &[]),
                Some(h) => h.read_to_string(&mut text),
            };
            match r {
                Ok(_) => Ok(Value::str(text)),
                Err(e) => Err(file_error(engine, &path, &e)),
            }
        }
        Method::FileWrite => {
            let text = match args.first() {
                Some(v) => to_str(engine, v)?,
                None => String::new(),
            };
            let writing = f.borrow().writing;
            let r = match f.borrow_mut().handle.as_mut() {
                None => return fail(engine, Code::R0238, &[]),
                Some(_) if !writing => {
                    Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
                }
                Some(h) => h.write_all(text.as_bytes()),
            };
            match r {
                Ok(()) => Ok(Value::None),
                Err(e) => Err(file_error(engine, &path, &e)),
            }
        }
        _ => fail(
            engine,
            Code::R0206,
            &[
                ("type", crate::words::FILE.to_owned()),
                ("attr", m.canonical().to_owned()),
            ],
        ),
    }
}
