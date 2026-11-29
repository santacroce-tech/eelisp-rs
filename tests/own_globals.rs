//! The compiler and the reader are EELisp programs with globals of their own: whatever a program
//! redefines, it can't break what's read and compiled after that (docs/plans/roadmap.md, "Known
//! differences", 7). Every global name in the engine is redefined in turn.

use eelisp::printer::print_value;
use eelisp::{env, Interpreter, Value};

/// Uses every special form, and calls nothing but its own functions.
const PROGRAM: &str = r#"
    ; a comment
    (defn own-a (q . rest) (if q rest {:k q "s" 'sym}))
    (def own-b (let (x 1.5 y "a\n") (fn (z) (cond (and x z) `(y ,y ,@(own-a true 1 2)) true :none))))
    (defmacro own-m (a b) `(if ,a ,b nil))
    (defn own-c (z) (own-m z (loop (i 0 j z) (if i (or j (recur 1 nil)) nil))))
    (def own-n nil)
    (for-each e '(1 2 3) (set! own-n e))
    (do (own-b true) (own-c 5) (try (own-undefined) (catch e (own-a true (own-b nil) (own-b 1) (own-c 5) own-n (own-a nil)))))
"#;

fn run(it: &Interpreter, src: &str) -> String {
    match it.eval_str(src) {
        Ok(v) => print_value(&v, true),
        Err(e) => format!("error: {e}"),
    }
}

fn engine(compiled: bool) -> Interpreter {
    let it = Interpreter::new();
    it.set_compiled(compiled).unwrap();
    it
}

fn globals() -> Vec<String> {
    let it = engine(false);
    let scope = it.global.borrow();
    let mut names: Vec<String> = scope.bindings().map(|(k, _)| k.to_string()).collect();
    names.sort();
    names
}

#[test]
fn redefining_any_global_breaks_nothing_compiled_later() {
    let (interpreted, compiled) = (engine(false), engine(true));
    let names = globals();
    assert!(names.len() > 120, "only {} globals found", names.len());
    let mut wrong = Vec::new();
    for name in &names {
        for redefine in ["(def % 5)", "(defn % (. args) :mine)", "(defmacro % (. args) :mine)"] {
            let redefine = redefine.replace('%', name);
            let results: Vec<String> = [&interpreted, &compiled]
                .into_iter()
                .map(|it| {
                    let was: Value = env::get(&it.global, name).unwrap();
                    let defined = it.eval_str(&redefine).is_ok();
                    let result = format!("{}{}", if defined { "" } else { "can't redefine it; " }, run(it, PROGRAM));
                    env::define(&it.global, name, was);
                    result
                })
                .collect();
            if results[0] != results[1] {
                wrong.push(format!("{redefine}\n    interpreted: {}\n    compiled:    {}", results[0], results[1]));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ:\n{}", wrong.len(), 3 * names.len(), wrong.join("\n"));
}

#[test]
fn the_program_still_gets_what_it_redefined() {
    for (src, want) in [
        ("(defn second (xs) :mine) (defn f (xs) (second xs)) (f '(1 2))", ":mine"),
        ("(def list '(1 2)) (defn f () list) (f)", "(1 2)"),
        ("(defn drop (xs n) (cons n xs)) (drop '(1) 2)", "(2 1)"),
        ("(defmacro when (a b) `(if ,a :mine ,b)) (defn f () (when true 1)) (f)", ":mine"),
        ("(defn + (a b) (* a b)) (defn f (x) (+ x 5)) (f 3)", "15"),
        ("(defn f (x) (later x)) (defn filter (a b) 1) (defmacro later (x) `(+ ,x 1)) (f 1)", "2"),
    ] {
        assert_eq!(run(&engine(false), src), want, "{src}, interpreted");
        assert_eq!(run(&engine(true), src), want, "{src}, compiled");
    }
}

#[test]
fn even_before_compiled_mode_is_turned_on() {
    let it = engine(false);
    run(&it, "(def list 5) (defn head (x) :mine) (def dict-get nil) (defn str-join (a) 1)");
    it.set_compiled(true).unwrap();
    assert_eq!(run(&it, "(defn f (x) (if x 1 2)) (f nil)"), "2");
    assert_eq!(run(&it, "(defn g () (head list)) (g)"), ":mine");
}

#[test]
fn turning_it_on_keeps_what_the_program_defined() {
    let it = engine(false);
    run(&it, "(defn second (xs) :mine) (def take 5) (defmacro when (a b) :mine) (defn compile (x) :mine)");
    it.set_compiled(true).unwrap();
    assert_eq!(run(&it, "(list (second '(1 2)) take (when true 1) (compile 1))"), "(:mine 5 :mine :mine)");
    // what it didn't define is compiled, and turning it off and on again changes nothing
    assert!(matches!(env::get(&it.global, "last"), Ok(Value::Function(f)) if f.code.is_some()));
    run(&it, "(defn last (xs) :mine)");
    it.set_compiled(false).unwrap();
    it.set_compiled(true).unwrap();
    assert_eq!(run(&it, "(list (last '(1 2)) (second '(1 2)))"), "(:mine :mine)");
}

#[test]
fn a_program_can_still_use_the_compiler_and_the_reader() {
    let it = engine(true);
    for (src, want) in [
        ("(defmacro own (x) `(+ ,x 1)) (compile-run '(def z (own 41))) z", "42"),
        ("(head (compile '(own 1)))", "proto"),
        ("(read-all \"(a 1) b\")", "((a 1) b)"),
        ("(length (read-top \"(a 1) b\"))", "2"),
        ("(vm-run (compile '(def w 7))) w", "7"),
        ("(vm-global-kind 'own)", "\"macro\""),
    ] {
        assert_eq!(run(&it, src), want, "{src}");
    }
}
