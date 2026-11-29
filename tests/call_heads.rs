//! A call reads its head, and checks that it can be called, before it computes its arguments
//! (docs/plans/roadmap.md, "Known differences"): if it can't, no argument runs, and the error is
//! about the head; and if an argument replaces the function, the one read first is called. Both
//! engines are held to the same results.

use eelisp::printer::print_value;
use eelisp::Interpreter;

fn engine(compiled: bool) -> Interpreter {
    let it = Interpreter::new();
    it.set_compiled(compiled).unwrap();
    it.eval_str("(def n 0) (defn tick () (set! n (+ n 1)) n)").unwrap();
    it
}

/// The program's value or error, and what its arguments counted in `n`.
fn run(it: &Interpreter, src: &str) -> String {
    it.eval_str("(set! n 0)").unwrap();
    let result = match it.eval_str(src) {
        Ok(v) => print_value(&v, false),
        Err(e) => format!("{}: {e}", e.kind()),
    };
    format!("{result}, n = {}", print_value(&it.eval_str("n").unwrap(), false))
}

/// `fresh`: each program replaces functions, so it gets engines of its own.
fn check(programs: &[String], fresh: bool) {
    let mut engines = (engine(false), engine(true));
    let mut wrong = Vec::new();
    for src in programs {
        if fresh {
            engines = (engine(false), engine(true));
        }
        let (a, b) = (run(&engines.0, src), run(&engines.1, src));
        if a != b {
            wrong.push(format!("{src}\n    interpreted: {a}\n    compiled:    {b}"));
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), programs.len(), wrong.join("\n"));
}

const ARGS: &[&str] = &[
    "",
    " 1",
    " 1 2",
    " (tick)",
    " (tick) 1",
    " 1 (tick)",
    " (tick) (tick) (tick)",
    " (error \"arg\")",
    " (tick) (error \"arg\")",
    " nosuch",
    " l nosuch",
    " {:a (tick)}",
    " (fn () (tick))",
    " '(tick)",
    " (if (tick) 1 2)",
];

/// Where a call can be; `l` is 5.
const PLACES: &[&str] = &[
    "(defn f (l) %)",
    "(defn f (l) (list %))",
    "(defn f (l) (+ 1 %))",
    "(defn f (l) (if % 1 2))",
    "(defn f (l) (if (and l %) 1 2))",
    "(defn f (l) (let (x %) x))",
    "(defn f (l) % 1)",
    "(defn f (l) ((fn () %)))",
    "(defn f (l) (loop (i 0) %))",
    "(defn f (l) (try % (catch e (list (dict-get e :kind) (dict-get e :message)))))",
];

fn programs(heads: &[&str], before: &str, after: &str) -> Vec<String> {
    let mut out = Vec::new();
    for head in heads {
        for args in ARGS {
            for place in PLACES {
                out.push(format!("{before} {} {after} (f 5)", place.replace('%', &format!("({head}{args})"))));
            }
        }
    }
    out
}

#[test]
fn a_head_that_is_no_function_is_found_before_the_arguments_run() {
    let heads = ["1", "\"s\"", ":k", "nil", "()", "{:a 1}", "l", "(list 1)", "(if false 1)", "nosuch"];
    check(&programs(&heads, "", ""), false);
    check(&programs(&["h"], "(def h 5)", ""), false);
    check(&programs(&["h"], "", "(def h 5)"), false);
}

#[test]
fn so_is_a_name_that_was_a_function_when_its_caller_was_compiled() {
    check(&programs(&["h"], "(defn h (a b) 1)", "(def h 5)"), true);
}

/// Reading a builtin first whenever an argument could do something was tried and is far too slow
/// (chapter 25): a known difference (roadmap, 1).
#[test]
#[ignore = "a builtin redefined after its caller was compiled: a known difference"]
fn and_a_builtin() {
    check(&programs(&["abs"], "", "(def abs 5)"), true);
    check(&programs(&["max"], "", "(def max 5)"), true);
    // (not a builtin the compiler itself uses: redefining one breaks it, roadmap 7)
    check(&programs(&["str-replace"], "", "(def str-replace 5)"), true);
}

#[test]
fn an_argument_that_replaces_the_function_comes_too_late() {
    let programs: Vec<String> = [
        "(defn h (x) :old) (defn f () (h (do (set! h (fn (x) :new)) 1))) (f)",
        "(defn h (x) :old) (defn f () (list (h (do (set! h (fn (x) :new)) 1)))) (f)",
        "(defn h (a b) (list :old a b)) (defn f () (h 1 (do (set! h (fn (a b) :new)) 2))) (f)",
        "(defn f () (h (do (set! h (fn (x) :new)) 1))) (defn h (x) :old) (f)",
        "(defn f (l) (l (do (set! l (fn (x) :new)) 1))) (f (fn (x) :old))",
        "(defn f () (str-replace (do (set! str-replace (fn (a b c) :new)) \"hello\") \"l\" \"L\")) (f)",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    check(&programs, true);
}

#[test]
#[ignore = "an argument that replaces a builtin: a known difference, as above"]
fn or_that_replaces_a_builtin() {
    let programs: Vec<String> = [
        "(defn f () (abs (do (set! abs (fn (x) :new)) -1))) (f)",
        "(defn f () (max (do (set! max (fn (a b) :new)) 1) 2)) (f)",
        "(defn f () (+ 1 (do (set! + (fn (a b) :new)) 2))) (f)",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    check(&programs, true);
}
