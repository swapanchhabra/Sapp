//! Methods of built-in types (names in `keywords.toml`, `[[method]]`).

use crate::builtins::{int_arg, sort_values, text_arg};
use crate::runtime::*;
use crate::text::Text;
use crate::value::*;
use sapp_diag::Code;
use sapp_syntax::keywords::Method;
use std::cell::RefCell;
use std::rc::Rc;

fn arity(engine: &dyn Engine, m: Method, args: &[Value], min: usize, max: usize) -> RResult<()> {
    if args.len() < min || args.len() > max {
        let expected = if min == max {
            min.to_string()
        } else {
            format!("{min}-{max}")
        };
        return fail(
            engine,
            Code::R0207,
            &[
                ("f", m.canonical().to_owned()),
                ("n", expected),
                ("m", args.len().to_string()),
            ],
        );
    }
    Ok(())
}

fn arg(args: &[Value], i: usize) -> Value {
    args.get(i).cloned().unwrap_or(Value::None)
}

fn unhashable(engine: &dyn Engine, v: &Value) -> Box<Exception> {
    error(engine, Code::R0211, &[("type", type_name(v))])
}

fn not_found(engine: &mut dyn Engine, v: &Value) -> Box<Exception> {
    match repr(engine, v) {
        Ok(r) => error(engine, Code::R0229, &[("v", r)]),
        Err(e) => e,
    }
}

/// Calls `method` on `receiver`.
pub fn call_method(
    engine: &mut dyn Engine,
    receiver: &Value,
    m: Method,
    args: Vec<Value>,
) -> RResult<Value> {
    use Method::*;
    match (receiver, m) {
        // ---------------------------------------------------------- list
        (Value::List(l), ListAppend) => {
            arity(engine, m, &args, 1, 1)?;
            l.borrow_mut().push(arg(&args, 0));
            Ok(Value::None)
        }
        (Value::List(l), ListPop) => {
            arity(engine, m, &args, 0, 1)?;
            let len = l.borrow().len();
            if len == 0 {
                return fail(engine, Code::R0230, &[("type", type_name(receiver))]);
            }
            let i = match args.first() {
                None => len - 1,
                Some(idx) => norm_index(engine, idx, len, receiver)?,
            };
            Ok(l.borrow_mut().remove(i))
        }
        (Value::List(l), ListInsert) => {
            arity(engine, m, &args, 2, 2)?;
            let len = l.borrow().len() as i64;
            let i = int_arg(engine, m.canonical(), &arg(&args, 0))?;
            let i = if i < 0 { (i + len).max(0) } else { i.min(len) } as usize;
            l.borrow_mut().insert(i, arg(&args, 1));
            Ok(Value::None)
        }
        (Value::List(l), ListRemove) => {
            arity(engine, m, &args, 1, 1)?;
            let x = arg(&args, 0);
            let pos = l.borrow().iter().position(|v| equal(v, &x));
            match pos {
                Some(i) => {
                    l.borrow_mut().remove(i);
                    Ok(Value::None)
                }
                None => Err(not_found(engine, &x)),
            }
        }
        (Value::List(l), ListExtend) => {
            arity(engine, m, &args, 1, 1)?;
            let items = collect(engine, &arg(&args, 0))?;
            l.borrow_mut().extend(items);
            Ok(Value::None)
        }
        (Value::List(l), ListIndex) => {
            arity(engine, m, &args, 1, 1)?;
            let x = arg(&args, 0);
            let pos = l.borrow().iter().position(|v| equal(v, &x));
            pos.map(|i| Value::int(i as i64))
                .ok_or_else(|| not_found(engine, &x))
        }
        (Value::Tuple(t), TupleIndex) => {
            arity(engine, m, &args, 1, 1)?;
            let x = arg(&args, 0);
            let pos = t.iter().position(|v| equal(v, &x));
            pos.map(|i| Value::int(i as i64))
                .ok_or_else(|| not_found(engine, &x))
        }
        (Value::List(l), ListCount) => {
            arity(engine, m, &args, 1, 1)?;
            let x = arg(&args, 0);
            Ok(Value::int(
                l.borrow().iter().filter(|v| equal(v, &x)).count() as i64,
            ))
        }
        (Value::Tuple(t), TupleCount) => {
            arity(engine, m, &args, 1, 1)?;
            let x = arg(&args, 0);
            Ok(Value::int(t.iter().filter(|v| equal(v, &x)).count() as i64))
        }
        (Value::List(l), ListSort) => {
            arity(engine, m, &args, 0, 0)?;
            let mut items = std::mem::take(&mut *l.borrow_mut());
            let r = sort_values(engine, &mut items);
            *l.borrow_mut() = items;
            r.map(|()| Value::None)
        }
        (Value::List(l), ListReverse) => {
            arity(engine, m, &args, 0, 0)?;
            l.borrow_mut().reverse();
            Ok(Value::None)
        }
        (Value::List(l), ListClear) => {
            arity(engine, m, &args, 0, 0)?;
            l.borrow_mut().clear();
            Ok(Value::None)
        }
        (Value::List(l), ListCopy) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::list(l.borrow().clone()))
        }
        // ---------------------------------------------------------- dict
        (Value::Dict(d), DictKeys) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::list(d.borrow().keys()))
        }
        (Value::Dict(d), DictValues) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::list(
                d.borrow().iter().map(|(_, v)| v.clone()).collect(),
            ))
        }
        (Value::Dict(d), DictItems) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::list(
                d.borrow()
                    .iter()
                    .map(|(k, v)| Value::tuple(vec![k.clone(), v.clone()]))
                    .collect(),
            ))
        }
        (Value::Dict(d), DictGet) => {
            arity(engine, m, &args, 1, 2)?;
            let k = arg(&args, 0);
            if hash(&k).is_err() {
                return Err(unhashable(engine, &k));
            }
            let found = d.borrow().get(&k);
            Ok(found.unwrap_or_else(|| arg(&args, 1)))
        }
        (Value::Dict(d), DictPop) => {
            arity(engine, m, &args, 1, 2)?;
            let k = arg(&args, 0);
            let removed = d.borrow_mut().remove(&k);
            match removed {
                Err(Unhashable) => Err(unhashable(engine, &k)),
                Ok(Some(v)) => Ok(v),
                Ok(None) if args.len() == 2 => Ok(arg(&args, 1)),
                Ok(None) => {
                    let r = repr(engine, &k)?;
                    fail(engine, Code::R0205, &[("k", r)])
                }
            }
        }
        (Value::Dict(d), DictUpdate) => {
            arity(engine, m, &args, 1, 1)?;
            let other = match arg(&args, 0) {
                Value::Dict(o) => o.borrow().clone(),
                v => {
                    let dict = crate::builtins::call_type(
                        engine,
                        sapp_syntax::keywords::BuiltinType::Dict,
                        vec![v],
                        Vec::new(),
                    )?;
                    match dict {
                        Value::Dict(o) => o.borrow().clone(),
                        _ => Dict::new(),
                    }
                }
            };
            for (k, v) in other.iter() {
                let _ = d.borrow_mut().insert(k.clone(), v.clone());
            }
            Ok(Value::None)
        }
        (Value::Dict(d), DictClear) | (Value::Set(d), SetClear) => {
            arity(engine, m, &args, 0, 0)?;
            d.borrow_mut().clear();
            Ok(Value::None)
        }
        (Value::Dict(d), DictCopy) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::Dict(Rc::new(RefCell::new(d.borrow().clone()))))
        }
        // ---------------------------------------------------------- set
        (Value::Set(d), SetAdd) => {
            arity(engine, m, &args, 1, 1)?;
            let x = arg(&args, 0);
            let r = d.borrow_mut().insert(x.clone(), Value::None);
            r.map(|()| Value::None)
                .map_err(|Unhashable| unhashable(engine, &x))
        }
        (Value::Set(d), SetRemove | SetDiscard) => {
            arity(engine, m, &args, 1, 1)?;
            let x = arg(&args, 0);
            let r = d.borrow_mut().remove(&x);
            match r {
                Err(Unhashable) => Err(unhashable(engine, &x)),
                Ok(None) if m == SetRemove => Err(not_found(engine, &x)),
                Ok(_) => Ok(Value::None),
            }
        }
        (Value::Set(_), SetUnion | SetIntersection | SetDifference) => {
            arity(engine, m, &args, 1, 1)?;
            let other = crate::builtins::call_type(
                engine,
                sapp_syntax::keywords::BuiltinType::Set,
                vec![arg(&args, 0)],
                Vec::new(),
            )?;
            let op = match m {
                SetUnion => sapp_syntax::ast::BinOp::BitOr,
                SetIntersection => sapp_syntax::ast::BinOp::BitAnd,
                _ => sapp_syntax::ast::BinOp::Sub,
            };
            binary(engine, op, receiver, &other)
        }
        (Value::Set(d), SetCopy) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::Set(Rc::new(RefCell::new(d.borrow().clone()))))
        }
        // ---------------------------------------------------------- text
        (Value::Str(s), StrUpper) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::str(s.as_str().to_uppercase()))
        }
        (Value::Str(s), StrLower) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::str(s.as_str().to_lowercase()))
        }
        (Value::Str(s), StrStrip) => {
            arity(engine, m, &args, 0, 0)?;
            Ok(Value::str(s.as_str().trim()))
        }
        (Value::Str(s), StrSplit) => {
            arity(engine, m, &args, 0, 1)?;
            let parts: Vec<Value> = match args.first() {
                None | Some(Value::None) => s.as_str().split_whitespace().map(Value::str).collect(),
                Some(sep) => {
                    let sep = text_arg(engine, m.canonical(), sep)?;
                    if sep.is_empty() {
                        return fail(engine, Code::R0222, &[("f", m.canonical().to_owned())]);
                    }
                    split_graphemes(s, &Text::new(sep))
                }
            };
            Ok(Value::list(parts))
        }
        (Value::Str(s), StrJoin) => {
            arity(engine, m, &args, 1, 1)?;
            let items = collect(engine, &arg(&args, 0))?;
            let mut parts = Vec::with_capacity(items.len());
            for i in &items {
                parts.push(text_arg(engine, m.canonical(), i)?);
            }
            Ok(Value::str(parts.join(s.as_str())))
        }
        (Value::Str(s), StrReplace) => {
            arity(engine, m, &args, 2, 2)?;
            let old = Text::new(text_arg(engine, m.canonical(), &arg(&args, 0))?);
            let new = text_arg(engine, m.canonical(), &arg(&args, 1))?;
            if old.is_empty() {
                return Ok(receiver.clone());
            }
            let parts: Vec<String> = split_graphemes(s, &old)
                .into_iter()
                .map(|v| match v {
                    Value::Str(t) => t.as_str().to_owned(),
                    _ => String::new(),
                })
                .collect();
            Ok(Value::str(parts.join(&new)))
        }
        (Value::Str(s), StrStartswith) => {
            arity(engine, m, &args, 1, 1)?;
            let p = Text::new(text_arg(engine, m.canonical(), &arg(&args, 0))?);
            Ok(Value::Bool(s.find(&p, 0) == Some(0)))
        }
        (Value::Str(s), StrEndswith) => {
            arity(engine, m, &args, 1, 1)?;
            let p = Text::new(text_arg(engine, m.canonical(), &arg(&args, 0))?);
            let start = s.len().checked_sub(p.len());
            Ok(Value::Bool(
                start.is_some_and(|st| s.slice(st, s.len()) == p.as_str()),
            ))
        }
        (Value::Str(s), StrFind) => {
            arity(engine, m, &args, 1, 1)?;
            let p = Text::new(text_arg(engine, m.canonical(), &arg(&args, 0))?);
            Ok(Value::int(s.find(&p, 0).map(|i| i as i64).unwrap_or(-1)))
        }
        (Value::Str(s), StrCount) => {
            arity(engine, m, &args, 1, 1)?;
            let p = Text::new(text_arg(engine, m.canonical(), &arg(&args, 0))?);
            Ok(Value::int(s.count(&p) as i64))
        }
        // ---------------------------------------------------------- file
        (Value::File(f), FileRead | FileWrite | FileClose) => {
            crate::stdlib::file_method(engine, f, m, args)
        }
        _ => fail(
            engine,
            Code::R0206,
            &[
                ("type", type_name(receiver)),
                ("attr", m.canonical().to_owned()),
            ],
        ),
    }
}

/// Splits on `sep`, matching only at grapheme boundaries.
fn split_graphemes(s: &Text, sep: &Text) -> Vec<Value> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = s.find(sep, from) {
        out.push(Value::str(s.slice(from, i)));
        from = i + sep.len();
    }
    out.push(Value::str(s.slice(from, s.len())));
    out
}
