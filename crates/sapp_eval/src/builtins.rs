//! Built-in functions and type conversions (SPEC §6).

use crate::int::Int;
use crate::runtime::*;
use crate::value::*;
use sapp_diag::Code;
use sapp_syntax::keywords::{Builtin, BuiltinType, Parameter};
use std::io::{BufRead, Write};
use std::rc::Rc;

/// Splits keyword arguments into the ones a built-in accepts.
struct Kwargs {
    items: Vec<(String, Value)>,
    callee: Value,
}

impl Kwargs {
    /// Bind one parameter, checking for duplicates before any I/O.
    fn bind(
        &mut self,
        engine: &dyn Engine,
        p: Parameter,
        positional: Option<&Value>,
    ) -> RResult<Option<Value>> {
        let Some(i) = self.items.iter().position(|(n, _)| p.matches(n)) else {
            return Ok(positional.cloned());
        };
        let (name, value) = self.items.remove(i);
        if positional.is_some() || self.items.iter().any(|(n, _)| p.matches(n)) {
            return fail(
                engine,
                Code::R0218,
                &[("f", callable_name(&self.callee)), ("name", name)],
            );
        }
        Ok(Some(value))
    }

    fn finish(self, engine: &dyn Engine) -> RResult<()> {
        no_kwargs(engine, &self.callee, &self.items)
    }
}

fn arg_count(engine: &dyn Engine, f: &str, expected: &str, got: usize) -> Box<Exception> {
    error(
        engine,
        Code::R0207,
        &[
            ("f", f.to_owned()),
            ("n", expected.to_owned()),
            ("m", got.to_string()),
        ],
    )
}

fn expect_args(
    engine: &dyn Engine,
    f: &str,
    args: &[Value],
    min: usize,
    max: usize,
) -> RResult<()> {
    if args.len() < min || args.len() > max {
        let expected = if min == max {
            min.to_string()
        } else {
            format!("{min}-{max}")
        };
        return Err(arg_count(engine, f, &expected, args.len()));
    }
    Ok(())
}

fn wrong_type(engine: &dyn Engine, f: &str, expected: &str, got: &Value) -> Box<Exception> {
    error(
        engine,
        Code::R0233,
        &[
            ("f", f.to_owned()),
            ("expected", expected.to_owned()),
            ("type", type_name(got)),
        ],
    )
}

/// Reads a text argument.
pub fn text_arg(engine: &dyn Engine, f: &str, v: &Value) -> RResult<String> {
    match v {
        Value::Str(s) => Ok(s.as_str().to_owned()),
        other => Err(wrong_type(engine, f, BuiltinType::Str.canonical(), other)),
    }
}

/// Reads an integer argument that fits in `i64`.
pub fn int_arg(engine: &dyn Engine, f: &str, v: &Value) -> RResult<i64> {
    match v {
        Value::Int(i) => i.as_i64().ok_or_else(|| error(engine, Code::R0226, &[])),
        other => Err(wrong_type(engine, f, BuiltinType::Int.canonical(), other)),
    }
}

/// Stable merge sort with a fallible comparison.
pub fn sort_values(engine: &mut dyn Engine, items: &mut Vec<Value>) -> RResult<()> {
    let mut err = None;
    let mut cmp = |a: &Value, b: &Value| -> bool {
        // "b < a" decides whether to take from the right half.
        match compare(engine, sapp_syntax::ast::CmpOp::Lt, b, a) {
            Ok(x) => x,
            Err(e) => {
                err.get_or_insert(e);
                false
            }
        }
    };
    let v = std::mem::take(items);
    *items = merge_sort(v, &mut cmp);
    match err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

fn merge_sort(v: Vec<Value>, less_right: &mut dyn FnMut(&Value, &Value) -> bool) -> Vec<Value> {
    if v.len() <= 1 {
        return v;
    }
    let mut left = v;
    let right = left.split_off(left.len() / 2);
    let left = merge_sort(left, less_right);
    let right = merge_sort(right, less_right);
    let mut out = Vec::with_capacity(left.len() + right.len());
    let mut l = left.into_iter().peekable();
    let mut r = right.into_iter().peekable();
    loop {
        match (l.peek(), r.peek()) {
            (Some(a), Some(b)) => {
                if less_right(a, b) {
                    out.extend(r.next());
                } else {
                    out.extend(l.next());
                }
            }
            (Some(_), None) => out.extend(l.by_ref()),
            (None, Some(_)) => out.extend(r.by_ref()),
            (None, None) => break,
        }
    }
    out
}

/// Calls a built-in function.
pub fn call_builtin(
    engine: &mut dyn Engine,
    b: Builtin,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> RResult<Value> {
    let name = b.canonical();
    let mut kw = Kwargs {
        items: kwargs,
        callee: Value::Builtin(b),
    };
    match b {
        Builtin::Print => {
            let sep = match kw.bind(engine, Parameter::PrintSep, None)? {
                None | Some(Value::None) => " ".to_owned(),
                Some(v) => text_arg(engine, name, &v)?,
            };
            let end = match kw.bind(engine, Parameter::PrintEnd, None)? {
                None | Some(Value::None) => "\n".to_owned(),
                Some(v) => text_arg(engine, name, &v)?,
            };
            kw.finish(engine)?;
            let mut parts = Vec::with_capacity(args.len());
            for a in &args {
                parts.push(to_str(engine, a)?);
            }
            let text = format!("{}{end}", parts.join(&sep));
            write_out(engine, &text);
            Ok(Value::None)
        }
        Builtin::Input => {
            let prompt = kw.bind(engine, Parameter::InputPrompt, args.first())?;
            kw.finish(engine)?;
            expect_args(engine, name, &args, 0, 1)?;
            if let Some(p) = prompt.as_ref() {
                let p = to_str(engine, p)?;
                write_out(engine, &p);
            }
            // Whatever was printed so far must be visible while we wait.
            let _ = engine.rt().out.borrow_mut().flush();
            let mut line = String::new();
            let read = engine.rt().input.borrow_mut().read_line(&mut line);
            match read {
                Ok(0) | Err(_) => fail(engine, Code::R0237, &[]),
                Ok(_) => {
                    if line.ends_with('\n') {
                        line.pop();
                        if line.ends_with('\r') {
                            line.pop();
                        }
                    }
                    Ok(Value::str(line))
                }
            }
        }
        Builtin::Len => {
            kw.finish(engine)?;
            expect_args(engine, name, &args, 1, 1)?;
            let n = match args.first() {
                Some(Value::Str(s)) => s.len() as u64,
                Some(Value::List(l)) => l.borrow().len() as u64,
                Some(Value::Tuple(t)) => t.len() as u64,
                Some(Value::Dict(d) | Value::Set(d)) => d.borrow().len() as u64,
                Some(Value::Range(r)) => r.len(),
                Some(other) => {
                    return Err(error(
                        engine,
                        Code::R0233,
                        &[
                            ("f", name.to_owned()),
                            ("expected", BuiltinType::List.canonical().to_owned()),
                            ("type", type_name(other)),
                        ],
                    ))
                }
                None => 0,
            };
            Ok(Value::Int(match i64::try_from(n) {
                Ok(n) => Int::Small(n),
                Err(_) => Int::from_big(n.into()),
            }))
        }
        Builtin::Range => {
            let mut start = kw.bind(engine, Parameter::RangeStart, args.first())?;
            let mut stop = kw.bind(engine, Parameter::RangeStop, args.get(1))?;
            let step = kw.bind(engine, Parameter::RangeStep, args.get(2))?;
            kw.finish(engine)?;
            // A lone positional argument is the stop unless a stop was named.
            if args.len() == 1 && stop.is_none() {
                stop = start.take();
            }
            if args.len() > 3 {
                return Err(arg_count(engine, name, "1-3", args.len()));
            }
            let start = start.unwrap_or(Value::int(0));
            let stop = stop.ok_or_else(|| arg_count(engine, name, "1-3", 0))?;
            let step = step.unwrap_or(Value::int(1));
            let (start, stop, step) = (
                int_arg(engine, name, &start)?,
                int_arg(engine, name, &stop)?,
                int_arg(engine, name, &step)?,
            );
            if step == 0 {
                return fail(engine, Code::R0221, &[]);
            }
            Ok(Value::Range(Rc::new(Range { start, stop, step })))
        }
        Builtin::Type => {
            kw.finish(engine)?;
            expect_args(engine, name, &args, 1, 1)?;
            Ok(args.first().map(type_of).unwrap_or(Value::None))
        }
        Builtin::Isinstance => {
            kw.finish(engine)?;
            expect_args(engine, name, &args, 2, 2)?;
            let (v, t) = match (args.first(), args.get(1)) {
                (Some(v), Some(t)) => (v, t),
                _ => return Ok(Value::Bool(false)),
            };
            let types: Vec<Value> = match t {
                Value::Tuple(items) => items.to_vec(),
                other => vec![other.clone()],
            };
            for ty in &types {
                match is_instance(v, ty) {
                    Some(true) => return Ok(Value::Bool(true)),
                    Some(false) => {}
                    None => {
                        return Err(wrong_type(
                            engine,
                            name,
                            sapp_syntax::keywords::Keyword::Class.canonical(),
                            ty,
                        ))
                    }
                }
            }
            Ok(Value::Bool(false))
        }
        Builtin::Sum => {
            let start = kw.bind(engine, Parameter::SumStart, args.get(1))?;
            kw.finish(engine)?;
            expect_args(engine, name, &args, 1, 2)?;
            let mut total = start.unwrap_or(Value::int(0));
            let items = collect(engine, args.first().unwrap_or(&Value::None))?;
            for x in items {
                total = binary(engine, sapp_syntax::ast::BinOp::Add, &total, &x)?;
            }
            Ok(total)
        }
        Builtin::Min | Builtin::Max => {
            kw.finish(engine)?;
            if args.is_empty() {
                return Err(arg_count(engine, name, "1+", 0));
            }
            let items = if args.len() == 1 {
                collect(engine, args.first().unwrap_or(&Value::None))?
            } else {
                args
            };
            let mut it = items.into_iter();
            let Some(mut best) = it.next() else {
                return fail(engine, Code::R0222, &[("f", name.to_owned())]);
            };
            let op = if b == Builtin::Min {
                sapp_syntax::ast::CmpOp::Lt
            } else {
                sapp_syntax::ast::CmpOp::Gt
            };
            for x in it {
                if compare(engine, op, &x, &best)? {
                    best = x;
                }
            }
            Ok(best)
        }
        Builtin::Sorted => {
            kw.finish(engine)?;
            expect_args(engine, name, &args, 1, 1)?;
            let mut items = collect(engine, args.first().unwrap_or(&Value::None))?;
            sort_values(engine, &mut items)?;
            Ok(Value::list(items))
        }
        Builtin::Round => {
            kw.finish(engine)?;
            expect_args(engine, name, &args, 1, 2)?;
            let digits = match args.get(1) {
                None | Some(Value::None) => None,
                Some(v) => Some(int_arg(engine, name, v)?),
            };
            match (args.first(), digits) {
                (Some(Value::Int(i)), None) => Ok(Value::Int(i.clone())),
                (Some(Value::Int(i)), Some(d)) if d >= 0 => Ok(Value::Int(i.clone())),
                (Some(Value::Int(i)), Some(d)) => i
                    .round_decimal(d.unsigned_abs())
                    .map(Value::Int)
                    .map_err(|_| error(engine, Code::R0226, &[])),
                (Some(Value::Float(f)), None) => {
                    let r = round_half_even(*f);
                    match Int::from_f64(r) {
                        Some(i) => Ok(Value::Int(i)),
                        None => fail(engine, Code::R0226, &[]),
                    }
                }
                (Some(Value::Float(f)), Some(d)) => {
                    if !f.is_finite() || d > 300 {
                        return Ok(Value::Float(*f));
                    }
                    if d < -308 {
                        return Ok(Value::Float(0.0_f64.copysign(*f)));
                    }
                    if d < 0 {
                        let p = 10f64.powi(-d as i32);
                        return Ok(Value::Float(round_half_even(f / p) * p));
                    }
                    let s = format!("{:.*}", d as usize, f);
                    Ok(Value::Float(s.parse().unwrap_or(*f)))
                }
                (Some(other), _) => Err(wrong_type(
                    engine,
                    name,
                    BuiltinType::Float.canonical(),
                    other,
                )),
                (None, _) => Ok(Value::None),
            }
        }
        Builtin::Enumerate => {
            let start_kw = kw.bind(engine, Parameter::EnumerateStart, args.get(1))?;
            kw.finish(engine)?;
            expect_args(engine, name, &args, 1, 2)?;
            let start = match start_kw.as_ref() {
                Some(v) => int_arg(engine, name, v)?,
                None => 0,
            };
            let items = collect(engine, args.first().unwrap_or(&Value::None))?;
            Ok(Value::list(
                items
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| Value::tuple(vec![Value::int(start.saturating_add(i as i64)), v]))
                    .collect(),
            ))
        }
        Builtin::Zip => {
            kw.finish(engine)?;
            let mut columns = Vec::with_capacity(args.len());
            for a in &args {
                columns.push(collect(engine, a)?);
            }
            let n = columns.iter().map(Vec::len).min().unwrap_or(0);
            Ok(Value::list(
                (0..n)
                    .map(|i| {
                        Value::tuple(
                            columns
                                .iter()
                                .map(|c| c.get(i).cloned().unwrap_or(Value::None))
                                .collect(),
                        )
                    })
                    .collect(),
            ))
        }
        Builtin::Open => {
            let mode = kw.bind(engine, Parameter::OpenMode, args.get(1))?;
            kw.finish(engine)?;
            expect_args(engine, name, &args, 1, 2)?;
            let path = text_arg(engine, name, args.first().unwrap_or(&Value::None))?;
            let mode = match mode.as_ref() {
                None => "r".to_owned(),
                Some(v) => text_arg(engine, name, v)?,
            };
            crate::stdlib::open_file(engine, &path, &mode)
        }
        Builtin::Super => {
            kw.finish(engine)?;
            expect_args(engine, name, &args, 0, 0)?;
            match engine.current_method() {
                Some((class, this)) => Ok(Value::Super(Rc::new((class, this)))),
                None => fail(engine, Code::R0224, &[("f", format!("{name}()"))]),
            }
        }
    }
}

fn round_half_even(x: f64) -> f64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 {
        2.0 * (x / 2.0).round()
    } else {
        r
    }
}

/// Parses a number written with ASCII or Gurmukhi digits (one system only).
fn parse_number(text: &str, float: bool) -> Option<Value> {
    let t = text.trim();
    let mut ascii = String::with_capacity(t.len());
    let (mut saw_ascii, mut saw_gurmukhi) = (false, false);
    for (i, c) in t.chars().enumerate() {
        match c {
            '0'..='9' => {
                saw_ascii = true;
                ascii.push(c);
            }
            '\u{0A66}'..='\u{0A6F}' => {
                saw_gurmukhi = true;
                ascii.push(char::from_digit(c as u32 - 0x0A66, 10).unwrap_or('0'));
            }
            '+' | '-' if i == 0 => ascii.push(c),
            '.' if float => ascii.push(c),
            '_' => {}
            _ => return None,
        }
    }
    if (saw_ascii && saw_gurmukhi) || !(saw_ascii || saw_gurmukhi) {
        return None;
    }
    if float {
        ascii.parse::<f64>().ok().map(Value::Float)
    } else {
        Int::parse(&ascii).map(Value::Int)
    }
}

/// Calls a built-in type as a conversion (`ਪੂਰਨ("੧੨")`, `ਸੂਚੀ(…)`, …).
pub fn call_type(
    engine: &mut dyn Engine,
    t: BuiltinType,
    args: Vec<Value>,
    kwargs: Vec<(String, Value)>,
) -> RResult<Value> {
    let name = t.canonical();
    no_kwargs(engine, &Value::Type(t), &kwargs)?;
    expect_args(engine, name, &args, 0, 1)?;
    let arg = args.into_iter().next();
    let cannot = |engine: &dyn Engine, v: &Value| {
        error(
            engine,
            Code::R0225,
            &[("type", type_name(v)), ("target", name.to_owned())],
        )
    };
    match t {
        BuiltinType::Int => match arg {
            None => Ok(Value::int(0)),
            Some(v @ Value::Int(_)) => Ok(v),
            Some(Value::Float(f)) => match Int::from_f64(f) {
                Some(i) => Ok(Value::Int(i)),
                None => fail(engine, Code::R0226, &[]),
            },
            Some(Value::Str(s)) => parse_number(s.as_str(), false)
                .ok_or_else(|| error(engine, Code::R0210, &[("text", s.as_str().to_owned())])),
            Some(other) => Err(cannot(engine, &other)),
        },
        BuiltinType::Float => match arg {
            None => Ok(Value::Float(0.0)),
            Some(v @ Value::Float(_)) => Ok(v),
            Some(Value::Int(i)) => i
                .to_f64()
                .map(Value::Float)
                .ok_or_else(|| error(engine, Code::R0226, &[])),
            Some(Value::Str(s)) => parse_number(s.as_str(), true)
                .ok_or_else(|| error(engine, Code::R0210, &[("text", s.as_str().to_owned())])),
            Some(other) => Err(cannot(engine, &other)),
        },
        BuiltinType::Str => match arg {
            None => Ok(Value::str("")),
            Some(v) => Ok(Value::str(to_str(engine, &v)?)),
        },
        BuiltinType::Bool => Ok(Value::Bool(arg.is_some_and(|v| v.truthy()))),
        BuiltinType::List => match arg {
            None => Ok(Value::list(Vec::new())),
            Some(v) => Ok(Value::list(collect(engine, &v)?)),
        },
        BuiltinType::Tuple => match arg {
            None => Ok(Value::tuple(Vec::new())),
            Some(v @ Value::Tuple(_)) => Ok(v),
            Some(v) => Ok(Value::tuple(collect(engine, &v)?)),
        },
        BuiltinType::Set => {
            let mut d = Dict::new();
            if let Some(v) = arg {
                for x in collect(engine, &v)? {
                    if d.insert(x.clone(), Value::None).is_err() {
                        return fail(engine, Code::R0211, &[("type", type_name(&x))]);
                    }
                }
            }
            Ok(Value::Set(crate::gc::dict(d)))
        }
        BuiltinType::Dict => {
            let mut d = Dict::new();
            match arg {
                None => {}
                Some(Value::Dict(src)) => d = src.borrow().clone(),
                Some(v) => {
                    for pair in collect(engine, &v)? {
                        let kv = unpack(engine, &pair, 2)?;
                        let mut kv = kv.into_iter();
                        if let (Some(k), Some(val)) = (kv.next(), kv.next()) {
                            if d.insert(k.clone(), val).is_err() {
                                return fail(engine, Code::R0211, &[("type", type_name(&k))]);
                            }
                        }
                    }
                }
            }
            Ok(Value::Dict(crate::gc::dict(d)))
        }
    }
}
