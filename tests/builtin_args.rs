//! No call of a builtin may panic, whatever its arguments: too few, or of the wrong type. `try`
//! can't catch a panic, and it ends the host. Every builtin in the engine is called with values
//! of every type: each alone, every pair, and three at a time from a shorter list.

use std::panic::{catch_unwind, AssertUnwindSafe};

use eelisp::{Interpreter, Value};

/// A few values of each type. Numbers include a negative one, a fraction and one past any index.
const VALUES: &[&str] = &[
    "nil", "true", "0", "1", "-1", "2.5", "100", "\"\"", "\"x\"", "\"é日\"", "\"2024-01-31\"", ":k", "'sym", "(list)",
    "(list 1 2)", "(list nil \"a\")", "(list (list 1 2))", "{}", "{:k 1}", "(fn () 1)", "(fn (x) x)", "+",
];

/// One or two of each type, for calls with three arguments.
const CORE: &[&str] = &["nil", "1", "-1", "\"x\"", ":k", "(list 1 2)", "{:k 1}", "(fn (x) x)"];

/// Numbers past any index, any date and what an integer holds, and text that looks like a date but
/// isn't. Alone, and with each of CORE before and after; `date-…` gets them with each unit too.
const EXTREMES: &[&str] = &[
    "1e18", "-1e18", "1e308", "(* 1e308 10)", "(- 0 (* 1e308 10))", "(- (* 1e308 10) (* 1e308 10))", "\"9999-12-31\"",
    "\"0000-00-00\"", "\"2024-99-99\"", "\"-1-01-01\"", "\"日-月-年\"", "\"99999999999-01-01\"",
];

/// With a huge number these make a list that long: they'd run out of memory, which isn't a panic.
const LONG: &[&str] = &["range"];

/// These would use the network if given a URL, so they're only called with no arguments.
const NETWORK: &[&str] = &["http-get", "http-post"];

fn builtins(it: &Interpreter) -> Vec<String> {
    let mut names: Vec<String> = it
        .global
        .borrow()
        .vars
        .iter()
        .filter(|(_, v)| matches!(v, Value::Builtin(_)))
        .map(|(k, _)| k.to_string())
        .collect();
    names.sort();
    names
}

#[test]
fn no_call_of_a_builtin_panics() {
    // some builtins write files where they run: give them a folder of their own
    let dir = std::env::temp_dir().join(format!("eelisp-builtin-args-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::env::set_current_dir(&dir).unwrap();
    std::panic::set_hook(Box::new(|_| {}));

    let names = builtins(&Interpreter::new());
    // so that a change to how they're found can't leave this testing nothing
    let least = if cfg!(feature = "sqlite") { 150 } else { 100 };
    assert!(names.len() > least, "only {} builtins found", names.len());
    let mut calls = vec![String::new()];
    calls.extend(VALUES.iter().map(|a| format!(" {a}")));
    for a in VALUES {
        calls.extend(VALUES.iter().map(|b| format!(" {a} {b}")));
    }
    for a in CORE {
        for b in CORE {
            calls.extend(CORE.iter().map(|c| format!(" {a} {b} {c}")));
        }
    }

    let (mut extremes, mut dates) = (Vec::new(), Vec::new());
    for e in EXTREMES {
        extremes.push(format!(" {e}"));
        for v in CORE {
            extremes.extend([format!(" {e} {v}"), format!(" {v} {e}"), format!(" {v} 1 {e}"), format!(" {v} {e} 1")]);
        }
        for v in ["\"2024-01-31\"", "1", "-1"].iter().chain(EXTREMES) {
            for unit in ["", " :days", " :weeks", " :months"] {
                dates.push(format!(" {v} {e}{unit}"));
            }
        }
    }

    let mut wrong = Vec::new();
    let mut total = 0;
    for name in &names {
        let mut it = Interpreter::new();
        it.output.borrow_mut().echo = false;
        let mut first: Option<String> = None;
        let mut count = 0;
        let network = NETWORK.contains(&name.as_str());
        let calls = if network { &calls[..1] } else { &calls[..] };
        let extremes = if network || LONG.contains(&name.as_str()) { &[] } else { &extremes[..] };
        let dates = if name.starts_with("date-") { &dates[..] } else { &[] };
        for args in calls.iter().chain(extremes).chain(dates) {
            let src = format!("({name}{args})");
            total += 1;
            if catch_unwind(AssertUnwindSafe(|| drop(it.eval_str(&src)))).is_err() {
                count += 1;
                first.get_or_insert(src);
                // a panic may have left the engine in the middle of something
                it = Interpreter::new();
                it.output.borrow_mut().echo = false;
            }
        }
        if let Some(first) = first {
            wrong.push(format!("{name}: {count} calls, the first {first}"));
        }
    }
    let _ = std::panic::take_hook();
    std::env::set_current_dir(std::env::temp_dir()).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(wrong.is_empty(), "{} of {} builtins panic ({total} calls):\n{}", wrong.len(), names.len(), wrong.join("\n"));
}

#[test]
fn too_few_arguments_is_an_error_that_names_the_builtin() {
    let it = Interpreter::new();
    for (src, want) in [
        ("(head)", "Arity mismatch: head expects 1 or more, got 0"),
        ("(car)", "Arity mismatch: car expects 1 or more, got 0"),
        ("(map head)", "Arity mismatch: map expects 2 or more, got 1"),
        ("(reduce + 0)", "Arity mismatch: reduce expects 3 or more, got 2"),
        ("(dict-set {} :k)", "Arity mismatch: dict-set expects 3 or more, got 2"),
        ("(apply head (list))", "Arity mismatch: head expects 1 or more, got 0"),
    ] {
        let e = it.eval_str(src).unwrap_err();
        assert_eq!((e.kind(), e.to_string().as_str()), ("arity", want), "{src}");
    }
    let shown = |src: &str| eelisp::printer::print_value(&it.eval_str(src).unwrap(), false);
    assert_eq!(shown("(try (not) (catch e (dict-get e :kind)))"), "arity");
    // optional arguments are still optional
    let src = "(list (round 2.5) (substr \"abc\" 1) (range 2) (date-add \"2024-01-31\" 1) (dict-get {} :k))";
    assert_eq!(shown(src), "(3 bc (0 1) 2024-02-01 nil)");
}

#[test]
fn a_date_too_far_away_is_an_error_not_another_date() {
    let it = Interpreter::new();
    for amount in ["1e308", "-1e308", "2e18", "(* 1e308 10)"] {
        for unit in ["", ":days", ":weeks", ":months"] {
            let e = it.eval_str(&format!("(date-add \"2024-01-31\" {amount} {unit})")).unwrap_err();
            assert_eq!(e.to_string(), "Error: date-add: the amount is too big", "{amount} {unit}");
        }
    }
    let v = it.eval_str("(date-add \"2024-01-31\" 1e18)").unwrap();
    assert_eq!(eelisp::printer::print_value(&v, false), "2737907006990531-09-20");
}
