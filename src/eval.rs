//! Evaluator with tail-call optimization (ANALYSIS §4.3–4.5, fixing the "no TCO" bug).
//!
//! The outer `loop` is a trampoline: tail positions (the taken branch of `if`, the last form
//! of `do`/`let`/`cond`/`and`/`or`, and a function-application body's last form) reassign
//! `expr`/`env` and `continue` instead of recursing — so tail-recursive Lisp runs in O(1) stack.

use std::rc::Rc;

use crate::env::{self, Env};
use crate::value::*;

pub fn eval(mut expr: Value, mut env: Env) -> Result<Value, LispError> {
    loop {
        match expr {
            Value::Symbol(s) => return env::get_sym(&env, &s),
            Value::Dict(d) => {
                // dict literals evaluate each value (keys unchanged)
                let mut nd = OrderedDict::default();
                for k in d.keys.iter() {
                    nd.insert(k.clone(), eval(d.map[k].clone(), env.clone())?);
                }
                return Ok(Value::Dict(Rc::new(nd)));
            }
            Value::List(items) => {
                if items.is_empty() {
                    return Ok(Value::List(items));
                }

                // ---- special forms (head is a bare symbol) ----
                if let Value::Symbol(head) = &items[0] {
                    match &**head {
                        "quote" => return Ok(items.get(1).cloned().unwrap_or(Value::Null)),
                        "quasiquote" => {
                            return quasiquote(items.get(1).unwrap_or(&Value::Null), &env)
                        }
                        "if" => {
                            need(&items, 3, "if expects a test and a value")?;
                            let c = eval_arg(&items[1], &env)?;
                            expr = if is_truthy(&c) {
                                items[2].clone()
                            } else {
                                items.get(3).cloned().unwrap_or(Value::Null)
                            };
                            continue;
                        }
                        "do" | "begin" => {
                            if items.len() == 1 {
                                return Ok(Value::Null);
                            }
                            for e in &items[1..items.len() - 1] {
                                eval_arg(e, &env)?;
                            }
                            expr = items[items.len() - 1].clone();
                            continue;
                        }
                        "def" => return eval_def(&items, &env),
                        // `defun` is the Common Lisp spelling of the same form — accepted so
                        // code pasted from a CL reference runs unchanged.
                        "defn" | "defun" => return eval_defn(&items, &env),
                        "fn" | "lambda" => return eval_fn(&items, &env),
                        "defmacro" => return eval_defmacro(&items, &env),
                        "set!" => {
                            need(&items, 3, "set! expects a name and a value")?;
                            let v = eval(items[2].clone(), env.clone())?;
                            return match &items[1] {
                                Value::Symbol(name) => {
                                    env::set(&env, name, v.clone())?;
                                    Ok(v)
                                }
                                _ => Err(LispError::InvalidSyntax("set! expects a symbol".into())),
                            };
                        }
                        "let" => {
                            need(&items, 2, "let expects bindings")?;
                            let scope = env::child(&env);
                            if let Value::List(binds) = &items[1] {
                                // Two accepted binding forms, both sequential (let*-style):
                                //   flat (EELisp):  (let (a 1 b 2) …)
                                //   nested (Scheme): (let ((a 1) (b 2)) …)
                                if matches!(binds.first(), Some(Value::Symbol(_))) {
                                    let mut i = 0;
                                    while i + 1 < binds.len() {
                                        if let Value::Symbol(name) = &binds[i] {
                                            let v = eval_arg(&binds[i + 1], &scope)?;
                                            env::define_sym(&scope, name, v);
                                        }
                                        i += 2;
                                    }
                                } else {
                                    for b in binds.iter() {
                                        if let Value::List(pair) = b {
                                            // without a name and a value it binds nothing, as in the flat form
                                            if let [Value::Symbol(name), value, ..] = &pair[..] {
                                                let v = eval_arg(value, &scope)?;
                                                env::define_sym(&scope, name, v);
                                            }
                                        }
                                    }
                                }
                            }
                            if items.len() == 2 {
                                return Ok(Value::Null);
                            }
                            for e in &items[2..items.len() - 1] {
                                eval(e.clone(), scope.clone())?;
                            }
                            expr = items[items.len() - 1].clone();
                            env = scope;
                            continue;
                        }
                        "cond" => {
                            // EELisp flat form: (cond test1 expr1 test2 expr2 … [true default])
                            let mut chosen: Option<Value> = None;
                            let mut i = 1;
                            while i + 1 < items.len() {
                                let is_catch_all = matches!(&items[i], Value::Symbol(s) if matches!(&**s, "true" | "else" | "otherwise"));
                                let test = if is_catch_all {
                                    Value::Bool(true)
                                } else {
                                    eval(items[i].clone(), env.clone())?
                                };
                                if is_truthy(&test) {
                                    chosen = Some(items[i + 1].clone());
                                    break;
                                }
                                i += 2;
                            }
                            match chosen {
                                Some(e) => {
                                    expr = e; // tail position
                                    continue;
                                }
                                None => return Ok(Value::Null),
                            }
                        }
                        "loop" => {
                            need(&items, 2, "loop expects bindings")?;
                            // Clojure-style: (loop (v1 i1 v2 i2 …) body). `recur` re-enters with new values.
                            let scope = env::child(&env);
                            let mut names: Vec<Sym> = Vec::new();
                            if let Value::List(binds) = &items[1] {
                                let mut j = 0;
                                while j + 1 < binds.len() {
                                    if let Value::Symbol(name) = &binds[j] {
                                        let v = eval_arg(&binds[j + 1], &scope)?;
                                        env::define_sym(&scope, name, v);
                                        names.push(name.clone());
                                    }
                                    j += 2;
                                }
                            }
                            let body = items.get(2).cloned().unwrap_or(Value::Null);
                            loop {
                                match eval(body.clone(), scope.clone()) {
                                    Ok(v) => return Ok(v),
                                    Err(LispError::Recur(vals)) => {
                                        for (n, v) in names.iter().zip(vals) {
                                            env::define_sym(&scope, n, v);
                                        }
                                    }
                                    Err(e) => return Err(e),
                                }
                            }
                        }
                        "try" => {
                            // (try body… (catch e handler…)) — the body runs as an ordinary
                            // evaluation (not a tail call), so an error in it is caught here;
                            // a `recur` passing through is a loop's signal, not an error, and
                            // goes on to its loop.
                            let (body, catch) = match items.last() {
                                Some(Value::List(c))
                                    if items.len() > 1
                                        && matches!(c.first(), Some(Value::Symbol(s)) if &**s == "catch") =>
                                {
                                    (&items[1..items.len() - 1], Some(c.clone()))
                                }
                                _ => (&items[1..], None),
                            };
                            let mut result = Ok(Value::Null);
                            for e in body {
                                result = eval(e.clone(), env.clone());
                                if result.is_err() {
                                    break;
                                }
                            }
                            match result {
                                Ok(v) => return Ok(v),
                                Err(LispError::Recur(vals)) => return Err(LispError::Recur(vals)),
                                Err(err) => {
                                    let Some(c) = catch else { return Ok(Value::Null) };
                                    let scope = env::child(&env);
                                    if let Some(Value::Symbol(name)) = c.get(1) {
                                        env::define_sym(&scope, name, error_dict(&err));
                                    }
                                    if c.len() <= 2 {
                                        return Ok(Value::Null);
                                    }
                                    for e in &c[2..c.len() - 1] {
                                        eval(e.clone(), scope.clone())?;
                                    }
                                    expr = c[c.len() - 1].clone();
                                    env = scope;
                                    continue;
                                }
                            }
                        }
                        "recur" => {
                            let mut vals = Vec::with_capacity(items.len().saturating_sub(1));
                            for a in &items[1..] {
                                vals.push(eval_arg(a, &env)?);
                            }
                            return Err(LispError::Recur(vals));
                        }
                        "and" => {
                            if items.len() == 1 {
                                return Ok(Value::Bool(true));
                            }
                            for e in &items[1..items.len() - 1] {
                                let v = eval_arg(e, &env)?;
                                if !is_truthy(&v) {
                                    return Ok(v);
                                }
                            }
                            expr = items[items.len() - 1].clone();
                            continue;
                        }
                        "or" => {
                            if items.len() == 1 {
                                return Ok(Value::Bool(false));
                            }
                            for e in &items[1..items.len() - 1] {
                                let v = eval_arg(e, &env)?;
                                if is_truthy(&v) {
                                    return Ok(v);
                                }
                            }
                            expr = items[items.len() - 1].clone();
                            continue;
                        }
                        "for-each" => {
                            need(&items, 3, "for-each expects a name and a list")?;
                            if let Value::Symbol(var) = &items[1] {
                                let lst = eval(items[2].clone(), env.clone())?;
                                if let Value::List(l) = lst {
                                    for item in l.iter() {
                                        let scope = env::child(&env);
                                        env::define_sym(&scope, var, item.clone());
                                        for e in &items[3..] {
                                            eval(e.clone(), scope.clone())?;
                                        }
                                    }
                                }
                            }
                            return Ok(Value::Null);
                        }
                        _ => {}
                    }
                }

                // ---- application ----
                let head_val = eval_arg(&items[0], &env)?;
                if let Value::Macro(m) = &head_val {
                    expr = expand_macro(m, &items[1..])?;
                    continue;
                }
                match head_val {
                    Value::Builtin(b) => {
                        // Up to four evaluated arguments live on the stack: most builtin calls
                        // (bget, band, +, =…) then allocate nothing for their arguments.
                        if matches!(b.arg_mode, ArgMode::Eval) && items.len() <= 5 {
                            let mut buf: [Value; 4] = [Value::Null, Value::Null, Value::Null, Value::Null];
                            let n = items.len() - 1;
                            for (slot, a) in buf.iter_mut().zip(&items[1..]) {
                                *slot = eval_arg(a, &env)?;
                            }
                            return (b.func)(&buf[..n], &env);
                        }
                        let args = eval_builtin_args(&b.arg_mode, &items, &env)?;
                        return (b.func)(&args, &env);
                    }
                    Value::Function(f) if f.code.is_some() => {
                        let mut args = Vec::with_capacity(items.len() - 1);
                        for a in &items[1..] {
                            args.push(eval_arg(a, &env)?);
                        }
                        return crate::vm::call(&f, args);
                    }
                    Value::Function(f) => {
                        // Arguments are evaluated straight into the new scope's bindings.
                        let mut locals: Vec<(Sym, Value)> =
                            Vec::with_capacity(f.params.len() + f.rest.is_some() as usize);
                        let mut extra = Vec::new();
                        for (i, a) in items[1..].iter().enumerate() {
                            let v = eval_arg(a, &env)?;
                            match f.params.get(i) {
                                Some(p) => locals.push((p.clone(), v)),
                                None => extra.push(v),
                            }
                        }
                        for p in f.params.iter().skip(items.len() - 1) {
                            locals.push((p.clone(), Value::Null));
                        }
                        if let Some(rest) = &f.rest {
                            locals.push((rest.clone(), Value::List(Rc::new(extra))));
                        }
                        let scope = env::child_from(&f.closure, locals);
                        if f.body.is_empty() {
                            return Ok(Value::Null);
                        }
                        for e in &f.body[..f.body.len() - 1] {
                            eval(e.clone(), scope.clone())?;
                        }
                        expr = f.body[f.body.len() - 1].clone();
                        env = scope;
                        continue;
                    }
                    other => {
                        return Err(LispError::TypeMismatch {
                            expected: "function".into(),
                            got: type_name(&other),
                        })
                    }
                }
            }
            other => return Ok(other), // self-evaluating
        }
    }
}

/// Evaluate a form that is usually a symbol or a constant — an argument, a test, a binding's
/// value — without cloning it and its environment into the full evaluator: a symbol is looked
/// up, a constant is itself, and only a list takes the full path.
#[inline]
fn eval_arg(expr: &Value, env: &Env) -> Result<Value, LispError> {
    match expr {
        Value::Symbol(s) => env::get_sym(env, s),
        Value::List(_) | Value::Dict(_) => eval(expr.clone(), env.clone()),
        other => Ok(other.clone()),
    }
}

/// Evaluate a builtin call's arguments according to its `ArgMode` (dBASE selective evaluation).
fn eval_builtin_args(mode: &ArgMode, items: &[Value], env: &Env) -> Result<Vec<Value>, LispError> {
    match mode {
        ArgMode::Eval => {
            let mut a = Vec::with_capacity(items.len().saturating_sub(1));
            for x in &items[1..] {
                a.push(eval_arg(x, env)?);
            }
            Ok(a)
        }
        ArgMode::TableFirst => {
            // arg 0 (table name) is passed raw, so a bare `(query contacts)` names the table; the
            // rest evaluate normally. A call in that place is evaluated, which is how a program
            // names a table it holds in a variable: `(query (str "con" "tacts"))`. `'x` evaluates
            // to the symbol x, so that spelling keeps working too.
            let mut a = Vec::with_capacity(items.len().saturating_sub(1));
            if items.len() > 1 {
                a.push(match &items[1] {
                    Value::List(l) if !l.is_empty() => eval(items[1].clone(), env.clone())?,
                    other => other.clone(),
                });
            }
            for x in items.iter().skip(2) {
                a.push(eval_arg(x, env)?);
            }
            Ok(a)
        }
        ArgMode::AllRaw => Ok(items[1..].to_vec()),
    }
}

/// Non-tail application, used by builtins (map/filter/reduce/apply).
pub fn apply_value(f: &Value, args: &[Value], env: &Env) -> Result<Value, LispError> {
    match f {
        Value::Builtin(b) => (b.func)(args, env),
        Value::Function(func) if func.code.is_some() => crate::vm::call_with(func, args),
        Value::Function(func) => {
            let scope = bind_params(func, args)?;
            let mut result = Value::Null;
            for e in &func.body {
                result = eval(e.clone(), scope.clone())?;
            }
            Ok(result)
        }
        other => Err(LispError::TypeMismatch {
            expected: "function".into(),
            got: type_name(other),
        }),
    }
}

fn bind_params(f: &Function, args: &[Value]) -> Result<Env, LispError> {
    let scope = env::child_with(&f.closure, f.params.len() + f.rest.is_some() as usize);
    for (i, p) in f.params.iter().enumerate() {
        env::define_sym(&scope, p, args.get(i).cloned().unwrap_or(Value::Null));
    }
    if let Some(rest) = &f.rest {
        let extra = if args.len() > f.params.len() {
            args[f.params.len()..].to_vec()
        } else {
            vec![]
        };
        env::define_sym(&scope, rest, Value::List(Rc::new(extra)));
    }
    Ok(scope)
}

pub fn expand_macro(m: &Macro, args: &[Value]) -> Result<Value, LispError> {
    if let Some(code) = &m.code {
        return crate::vm::call_proto(code.clone(), &m.closure, m.upvals.clone(), args.to_vec());
    }
    let scope = env::child(&m.closure);
    for (i, p) in m.params.iter().enumerate() {
        env::define_sym(&scope, p, args.get(i).cloned().unwrap_or(Value::Null));
    }
    if let Some(rest) = &m.rest {
        let extra = if args.len() > m.params.len() {
            args[m.params.len()..].to_vec()
        } else {
            vec![]
        };
        env::define_sym(&scope, rest, Value::List(Rc::new(extra)));
    }
    let mut result = Value::Null;
    for e in &m.body {
        result = eval(e.clone(), scope.clone())?;
    }
    Ok(result)
}

/// Parse a param spec into (positional, rest) — `(a b . rest)`. Shared by fn/defn/defmacro,
/// which is why macro rest params work here (the Swift version's bug is fixed).
fn parse_params(spec: &[Value]) -> Result<(Vec<Sym>, Option<Sym>), LispError> {
    let mut params = Vec::new();
    let mut rest = None;
    let mut i = 0;
    while i < spec.len() {
        match &spec[i] {
            Value::Symbol(s) if &**s == "." => {
                match spec.get(i + 1) {
                    Some(Value::Symbol(r)) => rest = Some(r.clone()),
                    _ => return Err(LispError::InvalidSyntax("expected symbol after . ".into())),
                }
                break;
            }
            Value::Symbol(s) => params.push(s.clone()),
            other => {
                return Err(LispError::InvalidSyntax(format!(
                    "bad parameter: {}",
                    type_name(other)
                )))
            }
        }
        i += 1;
    }
    Ok((params, rest))
}

/// The head symbol of a form, for error messages — a form reached through an alias
/// (`defun` for `defn`, `lambda` for `fn`) should be named the way it was written.
fn head_of<'a>(items: &'a [Value], fallback: &'a str) -> &'a str {
    match items.first() {
        Some(Value::Symbol(s)) => s,
        _ => fallback,
    }
}

/// A special form needs at least `n` items, itself included: with fewer it's a syntax error,
/// before any of them is evaluated.
#[inline(always)]
fn need(items: &[Value], n: usize, message: &str) -> Result<(), LispError> {
    if items.len() < n {
        return Err(too_short(message));
    }
    Ok(())
}

#[cold]
fn too_short(message: &str) -> LispError {
    LispError::InvalidSyntax(message.into())
}

fn eval_def(items: &[Value], env: &Env) -> Result<Value, LispError> {
    if items.len() < 3 {
        return Err(LispError::InvalidSyntax("def expects a name and a value".into()));
    }
    match &items[1] {
        Value::Symbol(name) => {
            let v = eval(items[2].clone(), env.clone())?;
            env::define_sym(env, name, v.clone());
            Ok(v)
        }
        Value::List(sig) => {
            // (def (name p...) body...) shorthand
            if let Some(Value::Symbol(name)) = sig.first() {
                let (params, rest) = parse_params(&sig[1..])?;
                let f = Function {
                    name: Some(name.to_string()),
                    params,
                    rest,
                    body: items[2..].to_vec(),
                    closure: env.clone(),
                    code: None,
            upvals: None,
                };
                let val = Value::Function(Rc::new(f));
                env::define_sym(env, name, val.clone());
                Ok(val)
            } else {
                Err(LispError::InvalidSyntax("bad def".into()))
            }
        }
        _ => Err(LispError::InvalidSyntax("bad def".into())),
    }
}

fn eval_defn(items: &[Value], env: &Env) -> Result<Value, LispError> {
    if items.len() < 3 {
        let head = head_of(items, "defn");
        return Err(LispError::InvalidSyntax(format!("{head} expects a name and a parameter list")));
    }
    if let (Value::Symbol(name), Value::List(spec)) = (&items[1], &items[2]) {
        let (params, rest) = parse_params(spec)?;
        let f = Function {
            name: Some(name.to_string()),
            params,
            rest,
            body: items[3..].to_vec(),
            closure: env.clone(),
            code: None,
            upvals: None,
        };
        let val = Value::Function(Rc::new(f));
        env::define_sym(env, name, val.clone());
        Ok(val)
    } else {
        // Name the form the user actually wrote (`defn` or `defun`).
        Err(LispError::InvalidSyntax(format!("bad {}", head_of(items, "defn"))))
    }
}

fn eval_fn(items: &[Value], env: &Env) -> Result<Value, LispError> {
    if items.len() < 2 {
        let head = head_of(items, "fn");
        return Err(LispError::InvalidSyntax(format!("{head} expects a parameter list")));
    }
    if let Value::List(spec) = &items[1] {
        let (params, rest) = parse_params(spec)?;
        Ok(Value::Function(Rc::new(Function {
            name: None,
            params,
            rest,
            body: items[2..].to_vec(),
            closure: env.clone(),
            code: None,
            upvals: None,
        })))
    } else {
        Err(LispError::InvalidSyntax("bad fn".into()))
    }
}

fn eval_defmacro(items: &[Value], env: &Env) -> Result<Value, LispError> {
    if items.len() < 3 {
        return Err(LispError::InvalidSyntax("defmacro expects a name and a parameter list".into()));
    }
    if let (Value::Symbol(name), Value::List(spec)) = (&items[1], &items[2]) {
        let (params, rest) = parse_params(spec)?;
        let m = Macro {
            name: Some(name.to_string()),
            params,
            rest,
            body: items[3..].to_vec(),
            closure: env.clone(),
            code: None,
            upvals: None,
        };
        let val = Value::Macro(Rc::new(m));
        env::define_sym(env, name, val.clone());
        Ok(val)
    } else {
        Err(LispError::InvalidSyntax("bad defmacro".into()))
    }
}

/// What `(catch e …)` binds `e` to: `{:message … :kind …}`. A runtime error's message is its own
/// text — `(error "no price")` is "no price", without the "Error: " a printed error carries.
pub fn error_dict(err: &LispError) -> Value {
    let message = match err {
        LispError::Runtime(m) => m.clone(),
        other => other.to_string(),
    };
    let mut d = OrderedDict::default();
    d.insert("message".into(), Value::Str(message.into()));
    d.insert("kind".into(), Value::Str(err.kind().into()));
    Value::Dict(Rc::new(d))
}

/// Quasiquote with unquote / unquote-splicing (depth 1). Implemented, unlike the Swift version.
fn quasiquote(expr: &Value, env: &Env) -> Result<Value, LispError> {
    match expr {
        Value::List(items) => {
            // (unquote x)
            if items.len() == 2 {
                if let Value::Symbol(s) = &items[0] {
                    if &**s == "unquote" {
                        return eval(items[1].clone(), env.clone());
                    }
                }
            }
            let mut out: Vec<Value> = Vec::new();
            for it in items.iter() {
                if let Value::List(inner) = it {
                    if inner.len() == 2 {
                        if let Value::Symbol(s) = &inner[0] {
                            if &**s == "unquote-splicing" {
                                let spliced = eval(inner[1].clone(), env.clone())?;
                                match spliced {
                                    Value::List(l) => {
                                        out.extend(l.iter().cloned());
                                        continue;
                                    }
                                    other => {
                                        return Err(LispError::TypeMismatch {
                                            expected: "list".into(),
                                            got: type_name(&other),
                                        })
                                    }
                                }
                            }
                        }
                    }
                }
                out.push(quasiquote(it, env)?);
            }
            Ok(Value::List(Rc::new(out)))
        }
        other => Ok(other.clone()),
    }
}
