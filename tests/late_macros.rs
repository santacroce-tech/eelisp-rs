//! Macros that arrive after the code that uses them was compiled (docs/plans/roadmap.md, "Known
//! differences"). The interpreter looks at a call's head each time it runs, so it expands a macro
//! whenever the macro was defined; compiled code is held to the same results here.

use eelisp::interpreter::Interpreter;
use eelisp::printer::print_value;

/// Each program's last value in the interpreter and compiled, as text (an error as its message).
fn both(src: &str) -> (String, String) {
    let run = |compiled: bool| {
        let it = Interpreter::new();
        it.set_compiled(compiled).unwrap();
        match it.eval_str(src) {
            Ok(v) => print_value(&v, false),
            Err(e) => format!("error: {e}"),
        }
    };
    (run(false), run(true))
}

fn same(name: &str, src: &str, want: &str) {
    let (interpreted, compiled) = both(src);
    assert_eq!(interpreted, want, "{name}, interpreted");
    assert_eq!(compiled, want, "{name}, compiled");
}

#[test]
fn a_macro_defined_after_its_caller() {
    same("basic", "(defn f (x) (m (+ x 1))) (defmacro m (x) `(list ,x ,x)) (f 1)", "(2 2)");
    same("through map", "(defn f (x) (m x)) (defmacro m (x) `(list ,x ,x)) (map f (list 1 2))", "((1 1) (2 2))");
}

#[test]
fn its_arguments_are_not_evaluated() {
    same("skipped", "(def n 0) (defn f () (m (set! n (+ n 1)))) (defmacro m (x) :skipped) (list (f) n)", "(:skipped 0)");
}

#[test]
fn a_caller_that_already_ran_or_already_exists() {
    same("called before", "(defn f (go x) (if go (m x) :not-yet)) (f false 1) (defmacro m (x) `(list ,x)) (f true 1)", "(1)");
    same("closure", "(defn make (a) (fn (x) (m a x))) (def g (make 10)) (defmacro m (a b) `(+ ,a ,b)) (g 5)", "15");
}

#[test]
fn a_macro_defined_in_the_same_form() {
    same("do", "(do (defmacro m (x) `(+ ,x 1)) (m 1))", "2");
    same("local", "(let (k 3) (defmacro m (x) `(+ ,x 1)) (m k))", "4");
}

#[test]
fn the_expansion_uses_the_callers_variables() {
    same("set!", "(defn f (x) (inc! x) (inc! x) x) (defmacro inc! (v) `(set! ,v (+ ,v 1))) (f 1)", "3");
    same("outer variable", "(defn make (n) (fn () (inc! n) n)) (def g (make 5)) (defmacro inc! (v) `(set! ,v (+ ,v 1))) (list (g) (g))", "(6 7)");
    same("a variable the call doesn't mention", "(defn f (it) (m)) (defmacro m () 'it) (f 5)", "5");
    same("closure it makes", "(defn f (x) (later (* x 2))) (defmacro later (e) `(fn () ,e)) (map (fn (g) (g)) (list (f 1) (f 2)))", "(2 4)");
    same("a loop's variable", "(defn f () (loop (i 0 acc (list)) (if (= i 3) acc (recur (+ i 1) (append acc (list (twice i))))))) (defmacro twice (x) `(* 2 ,x)) (f)", "(0 2 4)");
}

#[test]
fn it_works_wherever_a_call_can_be() {
    same("argument", "(defn f (x) (list 1 (m x) 3)) (defmacro m (x) `(+ ,x ,x)) (f 1)", "(1 2 3)");
    same("test", "(defn f (x) (if (m x) :yes :no)) (defmacro m (x) `(> ,x 1)) (list (f 1) (f 2))", "(:no :yes)");
    same("if's last branch", "(defn f (x) (if x (m 1) (m 2))) (defmacro m (x) `(+ ,x 10)) (list (f true) (f false))", "(11 12)");
    same("let and cond", "(defn f (x) (let (y (m x)) (cond (= y 2) (m y) true :other))) (defmacro m (x) `(+ ,x 1)) (list (f 1) (f 5))", "(3 :other)");
    same("recur inside", "(defn f () (loop (i 0) (step-to i 5))) (defmacro step-to (i n) `(if (< ,i ,n) (recur (+ ,i 1)) ,i)) (f)", "5");
    same("try around", "(defn f () (try (m) (catch e :caught))) (defmacro m () `(error \"no\")) (f)", ":caught");
    same("try inside", "(defn f () (m (error \"no\"))) (defmacro m (x) `(try ,x (catch e :caught))) (f)", ":caught");
    same("tail calls don't pile up", "(defn f (n) (m (= n 0) :done (f (- n 1)))) (defmacro m (c a b) `(if ,c ,a ,b)) (f 200)", ":done");
}

#[test]
fn late_tail_calls_do_not_grow_the_stack() {
    // too deep for the interpreter or for 100,000 frames, so only compiled
    let it = Interpreter::new();
    it.set_compiled(true).unwrap();
    let v = it.eval_str("(defn f (n) (m (= n 0) :done (f (- n 1)))) (defmacro m (c a b) `(if ,c ,a ,b)) (f 300000)");
    assert_eq!(print_value(&v.unwrap(), false), ":done");
}

#[test]
fn macros_in_expansions_and_macros_that_change() {
    same("nested", "(defn f (x) (a x)) (defmacro a (x) `(b ,x)) (defmacro b (x) `(list ,x)) (f 1)", "(1)");
    same("redefined", "(defn f (x) (m x)) (defmacro m (x) `(list :old ,x)) (def r (f 1)) (defmacro m (x) `(list :new ,x)) (list r (f 1))", "((:old 1) (:new 1))");
    same("a function, then a macro", "(defn f (x) (m x)) (defn m (x) (list :fn x)) (def r (f 1)) (defmacro m (x) `(list :macro ,x)) (list r (f 1))", "((:fn 1) (:macro 1))");
    same("a local macro from an inner function", "(let (k 3) (defmacro m (x) `(+ ,x k)) ((fn (y) (m y)) 4))", "7");
    same("a local macro that expands to itself", "(let (k 3) (defmacro m (n x) (if (= n 0) x `(m ,(- n 1) (+ 1 ,x)))) (m 3 k))", "6");
    same("a def at the top level", "(do (defmacro mk (n v) `(def ,n ,v)) (mk zed 9)) zed", "9");
    same("an error expanding", "(defn f () (m)) (defmacro m () (error \"bad expansion\")) (try (f) (catch e (dict-get e :message)))", "bad expansion");
}
