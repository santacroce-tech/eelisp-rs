//! Malformed and unusual special forms (docs/plans/roadmap.md, "Known differences"): each one, in
//! every place a form can be, gives the same value or the same error in both engines. None of
//! them may panic: that would end the host, and `try` can't catch it.

use eelisp::printer::print_value;
use eelisp::Interpreter;

const FORMS: &[&str] = &[
    r#"(if)"#,
    r#"(if v)"#,
    r#"(if v v v v)"#,
    r#"(def)"#,
    r#"(def v)"#,
    r#"(def 5 v)"#,
    r#"(def "s" v)"#,
    r#"(def (5) v)"#,
    r#"(def () v)"#,
    r#"(def (g))"#,
    r#"(def v v v)"#,
    r#"(defn)"#,
    r#"(defn g)"#,
    r#"(defn g (a))"#,
    r#"(defn 5 (a) a)"#,
    r#"(defn g a a)"#,
    r#"(defn g 5 v)"#,
    r#"(defun g)"#,
    r#"(fn)"#,
    r#"(fn v)"#,
    r#"(fn 5 v)"#,
    r#"(fn (a))"#,
    r#"(fn ())"#,
    r#"(lambda)"#,
    r#"(lambda v v)"#,
    r#"(fn (5) v)"#,
    r#"(fn (a .) a)"#,
    r#"(fn (a . b c) c)"#,
    r#"(defmacro)"#,
    r#"(defmacro m)"#,
    r#"(defmacro m (a))"#,
    r#"(defmacro 5 (a) a)"#,
    r#"(defmacro m a a)"#,
    r#"(set!)"#,
    r#"(set! v)"#,
    r#"(set! 5 v)"#,
    r#"(set! (f) v)"#,
    r#"(set! (f) 1)"#,
    r#"(set! v 1 2)"#,
    r#"(set! nosuch v)"#,
    r#"(set! (v) (error "ran"))"#,
    r#"(let)"#,
    r#"(let v)"#,
    r#"(let 5 v)"#,
    r#"(let (a))"#,
    r#"(let (a) v)"#,
    r#"(let (a v))"#,
    r#"(let (a v b) a)"#,
    r#"(let (5 v) v)"#,
    r#"(let ((a v)) a)"#,
    r#"(let ((a)) v)"#,
    r#"(let ((5 v)) v)"#,
    r#"(let (()) v)"#,
    r#"(let () v)"#,
    r#"(let ())"#,
    r#"(let ((a v) 5) a)"#,
    r#"(let (5) v)"#,
    r#"(let ((a v b)) a)"#,
    r#"(loop)"#,
    r#"(loop (i v))"#,
    r#"(loop v v)"#,
    r#"(loop 5 v)"#,
    r#"(loop (i) v)"#,
    r#"(loop (i v) i v)"#,
    r#"(loop (5 v) v)"#,
    r#"(loop ((i v)) v)"#,
    r#"(recur)"#,
    r#"(recur v)"#,
    r#"(loop (i 0) (if (= i 0) (recur 1 2 3) i))"#,
    r#"(loop (i 0 j v) (if (= i 0) (recur 1) j))"#,
    r#"(cond)"#,
    r#"(cond v)"#,
    r#"(cond true)"#,
    r#"(cond v v v)"#,
    r#"(cond else v)"#,
    r#"(cond false v)"#,
    r#"(cond otherwise)"#,
    r#"(and)"#,
    r#"(or)"#,
    r#"(do)"#,
    r#"(begin)"#,
    r#"(quote)"#,
    r#"(quote v v)"#,
    r#"(quasiquote)"#,
    r#"(quasiquote v v)"#,
    r#"(unquote v)"#,
    r#"(unquote-splicing v)"#,
    r#"`(,@v)"#,
    r#"`(1 ,@v)"#,
    r#"`(1 ,v)"#,
    r#"`(unquote)"#,
    r#"`(unquote v v)"#,
    r#"(try)"#,
    r#"(try v (catch))"#,
    r#"(try (error "x") (catch))"#,
    r#"(try (error "x") (catch e))"#,
    r#"(try (error "x") (catch 5 v))"#,
    r#"(try (error "x") (catch (e) v))"#,
    r#"(try (catch e v))"#,
    r#"(catch e v)"#,
    r#"(try v (catch e v) v)"#,
    r#"(for-each)"#,
    r#"(for-each i)"#,
    r#"(for-each i v)"#,
    r#"(for-each i (list v))"#,
    r#"(for-each 5 (list v) v)"#,
    r#"(for-each 5 (error "ran") v)"#,
    r#"(for-each (i) (list v) v)"#,
    r#"(for-each i v v)"#,
    r#"(for-each i nil v)"#,
    r#"(defn g (a) (nosuch a))"#,
    r#"(v)"#,
    r#"(v 1)"#,
    r#"(())"#,
    r#"((list))"#,
    r#"(nil)"#,
    r#"("s" 1)"#,
    r#"(:k {:k v})"#,
    r#"(. v)"#,
    r#"(defn g (5) v)"#,
    r#"(defn g (a .) v)"#,
    r#"(defn g (a . 5) v)"#,
    r#"(def (g 5) v)"#,
    r#"(def (g a .) v)"#,
    r#"(defmacro m (5) v)"#,
    r#"(defmacro m (a .) v)"#,
    r#"(lambda ("s") v)"#,
    r#"(fn (a . (b)) v)"#,
    r#"(fn ((a)) v)"#,
    r#"(set! "s" (nosuch))"#,
    r#"(set! nil v)"#,
    r#"(for-each 5)"#,
    r#"(let ((a 1) () (b v)) b)"#,
    r#"(let ((a) (b v)) b)"#,
    r#"(if (if) 1 2)"#,
    r#"(if (and) (or) (and))"#,
];

/// Programs with the form at `%`, where `v` is 7: global, a parameter, a captured variable…
const PLACES: &[&str] = &[
    "(def v 7) %",
    "(defn f (v) %) (f 7)",
    "(defn f (v) (list %)) (f 7)",
    "(defn f (v) (list v % v)) (f 7)",
    "(defn f (v) (fn () %)) ((f 7))",
    "(defn f (v) (if % :t :f)) (f 7)",
    "(defn f (v) (if v % :f)) (f 7)",
    "(defn f (v) (if false % :ok)) (f 7)",
    "(defn f (v) (and v %)) (f 7)",
    "(defn f (v) (if (and % v) :t :f)) (f 7)",
    "(defn f (v) (list (or false %))) (f 7)",
    "(defn f (v) (if (or % v) :t :f)) (f 7)",
    "(defn f (v) (cond % :t true :f)) (f 7)",
    "(defn f (v) (cond false 1 true %)) (f 7)",
    "(defn f (v) (do % v)) (f 7)",
    "(defn f (v) (let (a %) (list a v))) (f 7)",
    "(let (v 7) %)",
    "(defn f (v) (try % (catch e (list :caught (dict-get e :message) v)))) (f 7)",
    "(defn f (v) (try (error \"x\") (catch e %))) (f 7)",
    "(defn f (v) (for-each i (list 1 2) %)) (f 7)",
    "(defn f (v) (loop (i 0) (if (= i 0) (recur 1) %))) (f 7)",
    "(defn f (v) {:k %}) (f 7)",
    "(defn f (v) (% v)) (f 7)",
];

fn outcome(it: &Interpreter, src: &str) -> String {
    match it.eval_str(src) {
        Ok(v) => print_value(&v, false),
        Err(e) => format!("{}: {e}", e.kind()),
    }
}

fn engines() -> (Interpreter, Interpreter) {
    let (interpreted, compiled) = (Interpreter::new(), Interpreter::new());
    interpreted.set_compiled(false).unwrap();
    compiled.set_compiled(true).unwrap();
    (interpreted, compiled)
}

#[test]
fn every_form_in_every_place_is_the_same_in_both_engines() {
    let mut wrong = Vec::new();
    for place in PLACES {
        // a pair per place: a form that redefines something changes both alike
        let (interpreted, compiled) = engines();
        for form in FORMS {
            // there it would restart the loop for ever
            if place.contains("(loop") && form.starts_with("(recur") {
                continue;
            }
            // a call whose head is an expression giving a macro: a known difference (roadmap, 2)
            if place.contains("(% v)") && *form == "(defmacro m (a))" {
                continue;
            }
            let src = place.replace('%', form);
            let run = |it| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| outcome(it, &src)));
            let a = run(&interpreted).unwrap_or_else(|_| "PANIC".into());
            let b = run(&compiled).unwrap_or_else(|_| "PANIC".into());
            if a != b || a == "PANIC" {
                wrong.push(format!("{src}\n    interpreted: {a}\n    compiled:    {b}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {} differ or panic:\n{}", wrong.len(), FORMS.len() * PLACES.len(), wrong.join("\n"));
}

#[test]
fn a_form_with_parts_missing_is_a_syntax_error() {
    let (interpreted, compiled) = engines();
    for (form, want) in [
        ("(if)", "if expects a test and a value"),
        ("(if v)", "if expects a test and a value"),
        ("(set!)", "set! expects a name and a value"),
        ("(set! v)", "set! expects a name and a value"),
        ("(set! 5 v)", "set! expects a symbol"),
        ("(let)", "let expects bindings"),
        ("(loop)", "loop expects bindings"),
        ("(for-each)", "for-each expects a name and a list"),
        ("(for-each i)", "for-each expects a name and a list"),
        ("(fn (5) v)", "bad parameter: number"),
        ("(fn (a .) a)", "expected symbol after . "),
    ] {
        let src = format!("(defn f (v) {form}) (f 7)");
        let want = format!("syntax: Invalid syntax: {want}");
        assert_eq!(outcome(&interpreted, &src), want, "{src}, interpreted");
        assert_eq!(outcome(&compiled, &src), want, "{src}, compiled");
    }
}

#[test]
fn a_missing_part_is_found_before_anything_runs() {
    let (interpreted, compiled) = engines();
    for it in [&interpreted, &compiled] {
        let src = "(def n 0) (defn f () (if (set! n 1))) (list (try (f) (catch e (dict-get e :kind))) n)";
        assert_eq!(outcome(it, src), "(syntax 0)");
        // but `set!` computes its value before it looks at what it assigns to
        let src = "(def n 0) (defn f (v) (set! 5 (set! n v))) (list (try (f 7) (catch e (dict-get e :kind))) n)";
        assert_eq!(outcome(it, src), "(syntax 7)");
    }
}
