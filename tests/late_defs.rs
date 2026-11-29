//! A closure sees every variable of the scopes around it, also those bound after it was made
//! (docs/plans/roadmap.md, "Known differences"): a later `def`, or a `let`'s or `loop`'s later
//! variables, its own name included. Until such a variable is bound, its name means what it
//! means outside that scope. Both engines are held to the same results.

use eelisp::printer::print_value;
use eelisp::Interpreter;

fn run(src: &str, compiled: bool) -> String {
    let it = Interpreter::new();
    it.set_compiled(compiled).unwrap();
    match it.eval_str(src) {
        Ok(v) => print_value(&v, false),
        Err(e) => format!("error: {e}"),
    }
}

/// Every (name, program, result), in both engines; all the ones that fail, not only the first.
fn check(cases: &[(&str, &str, &str)]) {
    let mut wrong = Vec::new();
    for (name, src, want) in cases {
        for (engine, compiled) in [("interpreted", false), ("compiled", true)] {
            let got = run(src, compiled);
            if got != *want {
                wrong.push(format!("{name}, {engine}: {got}, not {want}"));
            }
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn closures_see_a_def_made_after_them() {
    check(&[
        ("basic", r#"(defn f () (def g (fn () y)) (def y 5) (g)) (try (f) (catch e (dict-get e :message)))"#, "5"),
        ("global hides", r#"(def y :global) (defn f () (def g (fn () y)) (def y 5) (g)) (f)"#, "5"),
        ("mutual", r#"(defn f (n) (defn ev? (n) (if (= n 0) true (od? (- n 1)))) (defn od? (n) (if (= n 0) false (ev? (- n 1)))) (ev? n)) (try (f 10) (catch e (dict-get e :message)))"#, "true"),
        ("called before and after", r#"(def y :global) (defn f () (def g (fn () y)) (def a (g)) (def y 5) (list a (g))) (f)"#, "(:global 5)"),
        ("set", r#"(def y :global) (defn f () (def g (fn () (set! y 9))) (def y 5) (g) y) (list (f) y)"#, "(9 :global)"),
        ("in let", r#"(def y :global) (let (g (fn () y)) (def y 5) (g))"#, "5"),
        ("nested fn", r#"(def y :global) (defn f () (def g (fn () (fn () y))) (def y 5) ((g))) (f)"#, "5"),
        ("inner block", r#"(def y :global) (defn f () (def g (fn () y)) (let (a 1) (def y 5)) (g)) (f)"#, ":global"),
        ("def in if", r#"(def y :global) (defn f (c) (def g (fn () y)) (if c (def y 5) nil) (g)) (list (f true) (f false))"#, "(5 :global)"),
        ("param then def", r#"(defn f (y) (def g (fn () y)) (def y 5) (g)) (f 1)"#, "5"),
        ("direct use", r#"(def y :global) (defn f () (def a y) (def y 5) (list a y)) (f)"#, "(:global 5)"),
        ("call head", r#"(defn h () :global) (defn f () (def g (fn () (h))) (defn h () :local) (g)) (f)"#, ":local"),
        ("fn in arg", r#"(def y :global) (defn f () (def r (map (fn (i) y) (list 1))) (def y 5) (list r (map (fn (i) y) (list 1)))) (f)"#, "((:global) (5))"),
        ("try body", r#"(def y :global) (defn f () (def g (fn () y)) (try (def y 5) (catch e nil)) (g)) (f)"#, "5"),
        ("catch block", r#"(def y :global) (defn f () (try (error "x") (catch e (def g (fn () y)) (def y 5) (g)))) (f)"#, "5"),
        ("def again", r#"(defn f () (def y 1) (def g (fn () y)) (def y 2) (g)) (f)"#, "2"),
    ]);
}

#[test]
fn closures_see_a_lets_later_variables() {
    check(&[
        ("let rebinding", r#"(let (a 1 g (fn () a) a 2) (list (g) a))"#, "(2 2)"),
        ("let later binding", r#"(def b :global) (let (g (fn () b) b 2) (list (g) b))"#, "(2 2)"),
        ("let recursion", r#"(try (let (f (fn (n) (if (= n 0) :done (f (- n 1))))) (f 3)) (catch e (dict-get e :message)))"#, ":done"),
        ("let mutual", r#"(try (let (ev? (fn (n) (if (= n 0) true (od? (- n 1)))) od? (fn (n) (if (= n 0) false (ev? (- n 1))))) (ev? 10)) (catch e (dict-get e :message)))"#, "true"),
        ("let shadow in init", r#"(let (x 10) (let (x (map (fn (y) (+ x y)) (list 1 2))) x))"#, "(11 12)"),
        ("let in loop fresh", r#"(def y :global) (def fs (list)) (for-each i (list 1 2) (let (g (fn () y) y i) (set! fs (append fs (list g))))) (map (fn (g) (g)) fs)"#, "(1 2)"),
        ("let rebind direct", r#"(let (a 1 a (+ a 1) a (* a 10)) a)"#, "20"),
        ("counter rebind", r#"(let (n 1 inc (fn () (set! n (+ n 1)) n) n 10) (list (inc) n))"#, "(11 11)"),
    ]);
}

#[test]
fn loops() {
    check(&[
        ("foreach", r#"(def y :global) (def out (list)) (for-each i (list 1 2) (def g (fn () y)) (set! out (append out (list (g)))) (def y i) (set! out (append out (list (g))))) out"#, "(:global 1 :global 2)"),
        ("loop", r#"(def y :global) (loop (i 0) (do (def g (fn () y)) (def y i) (if (< i 2) (recur (+ i 1)) (g))))"#, "2"),
        ("loop direct", r#"(def y :global) (loop (i 0 acc (list)) (if (= i 3) acc (do (def seen y) (def y i) (recur (+ i 1) (append acc (list seen))))))"#, "(:global 0 1)"),
        ("loop init", r#"(try (loop (f (fn (n) (if (= n 0) :done (f (- n 1)))) i 0) (f 3)) (catch e (dict-get e :message)))"#, ":done"),
    ]);
}

#[test]
#[ignore = "not fixed yet"]
fn a_name_an_outer_scope_binds_too() {
    check(&[
        ("outer let then def", r#"(let (y 1) (let (a 2) (def g (fn () y)) (def y 5) (g)))"#, "5"),
        ("let shadow later", r#"(let (x 10) (let (g (fn () x) a (g) x 20) (list a (g))))"#, "(10 20)"),
    ]);
}

#[test]
#[ignore = "not fixed yet"]
fn macros_and_late_defs() {
    check(&[
        ("def via macro", r#"(def y :global) (defmacro mk (n v) `(def ,n ,v)) (defn f () (def g (fn () y)) (mk y 5) (g)) (f)"#, "5"),
        ("macro vs local def", r#"(defn f () (def g (fn (x) (when x 1))) (defn when (a b) :local) (g true)) (f)"#, ":local"),
    ]);
}
