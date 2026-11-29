# 25. The known differences

*Branch: `exp/register-vm`. Tags: `register-vm-13` (before), `register-vm-14` (late macros),
`register-vm-15` (names used before they're bound), `register-vm-16` (malformed forms),
`register-vm-17` (calling something that isn't a function), `register-vm-18` (the compiler's own
globals). Tests: `tests/late_macros.rs`, `tests/late_defs.rs`, `tests/malformed.rs`,
`tests/call_heads.rs`, `tests/own_globals.rs`.*

Compiled code had five known differences from the interpreter, listed in
[the roadmap](../plans/roadmap.md). Before compiled mode can be the default, each one has to be
fixed, with a test, or accepted on purpose. This chapter takes them one at a time, starting with
the one most likely to break a working program.

## Macros that come late

The roadmap described it like this: a macro defined *after* a function that uses it stops with
"macro … reached at run time". Nine small programs run in both engines showed it was wider than
that, and all nine differed:

| program | interpreter | compiled |
|---|---|---|
| macro defined after its caller | works | error |
| the same, the caller called through another function and `map` | works | error |
| a macro that skips its argument, `(m (set! n (+ n 1)))` | `n` stays 0 | error, **and `n` is 1** |
| defined in the same form: `(do (defmacro m …) (m 1))` | works | error |
| the caller ran before the macro existed, on another branch | works | error |
| the caller is a closure made before the macro existed | works | error |
| a macro defined inside a `let` | works | error |
| a function redefined as a macro | the macro | error |
| a macro redefined | the new one | **the old one, no error** |

The third is worse than an error. A call reads its head, computes its arguments, then calls. The
machine found the macro only at the last step, when the arguments had already run, and catching
the error couldn't undo what they did.

The programs also ruled out the first ideas. Compiling a function when it's first called, or again
when a macro appears, doesn't help a closure that already exists, or a form that's already
running. The decision has to be made at the call, between its head and its arguments.

## Deciding at the call

`(late-macro d r L top form vars)` sits there. Register `r` holds the head. If it isn't a macro,
the instruction is one check of a value's type. If it is, the machine:

1. expands `form`, the call as it was written;
2. has the compiler (`compiler-late-compile`) compile the expansion as a function of no arguments,
   whose outer variables are the caller's, listed in `vars`;
3. makes that function a closure over the caller's variables, as `closure` would, so a `set!` in
   the expansion changes the caller's variable;
4. calls it in place of the original call: its value goes to `d`, and the code goes on at `L`. A
   tail call stays one: a late macro in tail position runs 300,000 deep, more than the machine
   has frames for.

The compiled expansion is kept with the instruction until the head is a different macro. Between
those, it's expanded once, as any macro is in compiled code. `recur` inside an expansion reaches
the caller's loop, and errors reach its `try`, because the machine already passes both from one
frame to another.

The check is emitted only where the head could be a macro: for a global that meant nothing when the
call was compiled, and for a local name that a `defmacro` in the same top-level form binds. A
function's own name inside it is taken to be the function, so recursion doesn't pay. At the top
level the expansion is compiled as a top-level form, so a `def` in it is global. The VM calls the
compiler's internal function, not `compile`, because a program may define its own `compile`.

## Which variables, in three attempts

Each attempt is a commit. Times are for compiling eeditor's snippets and for loading them, the
best of 12 runs of each, taking turns:

| | compile | load |
|---|---|---|
| before | 12.69 ms | 33.90 ms |
| 1: the variables the call mentions | 13.60 ms | 35.08 ms |
| 2: every variable of the function in view | 14.48 ms | 35.07 ms |
| 3: the same, from the blocks' own dicts | 13.48 ms | 34.54 ms |

**The first** was the smallest, and wrong. A macro may expand to a variable its call doesn't
mention, and a macro known when the call is compiled can use it. A test found that. **The second**
listed every variable in view, and was expected to be cheaper, since most functions no longer
searched the call for names. It was slower: an entry for each variable at each call costs more
than the search did. **The third** lists the same variables at almost no cost. The compiler already
keeps a dict of name → slot for each block, so the instruction holds those dicts, and the
assembler, in Rust, reads them. It's as correct as the second, and compiling costs 6% more than
before, against 14%.

Outer functions' variables are different. This function must capture one when it's made, whether
or not a macro ever comes. So only those the call mentions are listed, unless the macro is itself
local, which is rare; then all of them are.

Assembling the same files went from 0.79 to 0.86 ms, and the image grew from 180,160 to 195,768
bytes, since each of these calls now keeps its source form.

The first attempt to time the second version had to be thrown away. Even the unchanged build took
17–19 ms instead of 12.6, because macOS was scanning the newly built binaries (XProtect, with a
load average of 28). Taking turns and keeping the best run gives numbers that can be compared.

Running code costs nothing that can be told from layout, in two runs of `scripts/ab.sh` against
0b6db56, the commit before:

| | 5 rounds | 8 rounds |
|---|---|---|
| `fib 25` | 1.01× | 1.00× |
| closures 200k | 1.01× | 1.00× |
| calls 300k | 1.01× | 1.02× |
| tail calls 300k | 0.98× | 0.97× |
| loop 1M | 0.99× | 0.99× |
| map/filter 100k | 1.00× | 1.00× |

Tail calls were 2–3% slower both times. That's within the 3–5% a new instruction's layout can
cost, but these runs can't say which it is.

## What's left of it

Seven of the nine programs now agree. The other two are the last two rows of the table: **a name
that already meant something** when its caller was compiled. The call was compiled for what the
name meant then (a function, a builtin or a macro), with no check. A function redefined as a macro
still fails after its arguments have run, and a redefined macro silently keeps its old expansion.
These belong with the roadmap's third difference, "a macro is expanded once", and will be decided
with it.

Three smaller limits, each checked by running it in both engines:

- **A definition in a late expansion, inside a function:** its `def` binds in the expansion alone, so the code
  after it doesn't see the name. At the top level it's global, as it should be.
- **A variable of an outer function that the call doesn't mention**, used by a late global macro's
  expansion, isn't found.
- **A function redefined as a macro of the same name**, whose old version is still called through
  another name, reaches the macro where it called itself, and fails as before.

The first two usually fail with "Undefined symbol", but if a global has the same name, they use it
and give a wrong answer with no error. With a global `y` set to `:global`, a function that runs
`(mk y 5)` (a late macro that expands to a `def`) and then returns `y` gives 5 interpreted and
`:global` compiled. With a global `k` set to 100, a closure made where `k` is 3 calls a late
`(m 4)` that expands to `(+ 4 k)`: 7 interpreted, 104 compiled.

## Names used before they're bound

*Tag: `register-vm-15`. Tests: `tests/late_defs.rs`.*

The roadmap's fourth difference was "a `def` made after a closure in the same local scope isn't
seen by that closure". Of 19 programs run in both engines, 16 differed, 14 of them with a wrong
value and no error. Two of the causes weren't `def` at all, and that led to a question nobody had
asked: does a function in a `let` see itself?

```lisp
(let (f (fn (n) (if (= n 0) :done (f (- n 1))))) (f 3))
; interpreted: :done        compiled: Undefined symbol: f
```

**It didn't.** The interpreter keeps all of a `let`'s variables in one scope, and a closure holds
the scope, not the variables it had when the closure was made. So a function in a `let` can call
itself, and two functions in one can call each other. Compiled code decided what each name meant
when it reached it: `f` wasn't bound yet, so it was the global `f`. None of the differential
test's 517 snippets does this. With more programs, 25 of 32 differed, 20 of them silently.

One more, found later, calls the wrong function and gives a plausible answer:

```lisp
(let (f (fn (n) (list :outer n)))
  (let (f (fn (n) (if (= n 0) :done (f (- n 1))))) (f 2)))
; interpreted: :done        compiled: (:outer 1)
```

### A block that looks ahead

A block now looks ahead for the names it will bind: its `let` or `loop` variables, and the `def`s
in its forms, except those inside forms with a scope of their own. When a function inside the block
uses such a name before it's bound, the name gets its slot then. The closure captures the slot
unbound, and in this machine an unbound slot already means the global of that name (chapter 6).
When the binding comes, it writes through to the same cell, so the closure sees it. A `let` with
no such closure compiles to the code it did before.

In a `loop`, `recur` can go back to a use from after the binding, so there any use counts, not
only a closure's.

Three cases needed more:

- **An outer scope binds the name too.** Until the inner one is bound, the name means the outer
  one, not the global. It resolves to `(either early outer)`, read with a new instruction,
  `jump-if-unbound`, which is emitted only for such names.
- **A macro makes the `def`.** Looking ahead doesn't expand macros, since that would expand them
  all twice. Instead, when the compiler reaches a `def` in a block that had looked ahead and didn't
  find it, it compiles the whole form again with that name added to every look ahead (three
  times at most, since a macro can make up a new name each time). In a block that doesn't bind the
  name, it's never bound, so it still means what it means outside. This also catches the `def`s
  that looking ahead skips, such as one in a `let`'s value.
- **The name is also a global macro's**, such as a variable called `when`. Until it's bound it
  means the macro, so a call to it gets the late-macro check from the first part of this chapter.
  The first attempt had no check there, and turned a wrong value into an error. A local `defmacro`
  after the closure is checked too.

### What it costs, in five attempts

Each attempt is a commit. Each row is measured against the build from before this work, the two
taking turns in one run (best of 12 for the first two, 15 for the others). Compare the
percentages, since the machine's speed varies between runs:

| | compile | change |
|---|---|---|
| 1: every block looks ahead | 12.87 → 14.94 ms | +16% |
| 2: only a block with a function inside, or a loop | 12.79 → 14.03 ms | +10% |
| 3: one dict for a block's names, bound or to come | 12.61 → 13.69 ms | +9% |
| 4: outer variables, defs made by macros, macro names | 12.59 → 14.06 ms | +12% |
| 5: cheaper blocks and global reads | 12.53 → 14.14 ms | +13%, reverted |
| final: 4, and local macros after a closure | 12.52 → 14.11 ms | +13% |

The second attempt rests on one observation: these names matter early only to a function inside
the block, and most blocks have none. The third came from counting calls. Looking ahead made few
of the extra ones; most came from finding names, where a name that a block didn't have now took
two lookups. After it, with looking ahead switched off, compiling still took 13.02 ms, against
12.35 for the build from before and 13.55 with it on. So it was about half what each block now
carries and half looking ahead. Neither is one large cost, and the fifth attempt, aimed at the
first half, gained nothing.

Two things went wrong on the way:

- **The third attempt was measured before it existed.** The script that edits the source stopped
  at a comment it didn't find and changed nothing, but the rest ran anyway and timed the second
  attempt again. It showed: the image was reported as "unchanged", and the two times were
  identical. After that, the steps stop at the first failure, and the new binary is compared with
  the old one before it's timed.
- **The first draft of `jump-if-unbound` made every instruction 16 bytes instead of 12**, because
  its variable took two words. It was noticed before anything was timed, and the variable is
  packed into one. The engine no longer builds if an instruction isn't 12 bytes.

Loading the snippets went from 32.15 to 34.02 ms, and the image from 195,768 to 219,230 bytes.
Running code costs nothing extra: in two runs of `scripts/ab.sh` against `d483787`, the commit
before, every benchmark was between 0.99× and 1.02×. (They compare the fourth attempt; the only
change since is in the compiler, not the machine.)

Compiling is 13% slower, and that's the price of a `let` whose functions can call themselves.

### What's left of it

All 53 programs in `tests/late_defs.rs` agree. Three rare cases still differ, each run in both
engines:

- **A form compiled a second time expands its macros again**, so a macro with a side effect, such
  as counting its uses, has it twice.
- **A `def` made by a late macro** still isn't seen by the code after it, as the first part of
  this chapter says, and a closure made before it doesn't see it either.
- **A variable with the name of a command that takes a table name as written**, such as `query`,
  called before it's bound: it means the command, as it should, but the table's name is evaluated
  like any other argument.

Another difference turned up that has nothing to do with this one. When a function has two
parameters with the same name, as in `(fn (a a) …)`, the interpreter uses the first and compiled
code the second. It's now the sixth on the roadmap's list, to be decided like the others.

## Malformed forms

*Tag: `register-vm-16`. Tests: `tests/malformed.rs`, and one in `tests/lang.rs`.*

The compiler leaves a malformed form such as `(def x)` to the interpreter, so that the error is the
interpreter's own (chapter 3). The roadmap's fifth difference was that such a form doesn't see
local variables. In a function where `v` is a parameter, `(set! 5 v)` said "Undefined symbol: v"
instead of "set! expects a symbol".

This time the programs were generated: malformed and unusual versions of every special form, each
put in many places. There were 119 forms in 7 places at first. The test has 136 in 23: at the top
level, as an argument, in a closure, as a test, in a branch that never runs, inside `try`, and so
on. A `recur` is left out of the place that's a loop, where it would restart the loop for ever, as
the first run of the test did.

### The reference crashed

| **648 of 3,128 programs differed or panicked** | programs |
|---|---|
| the interpreter panicked | 286 |
| a bad parameter list stopped the whole top-level form from compiling | 276 |
| `set!` of something that isn't a name, with a local in its value | 63 |
| valid or malformed code that didn't assemble: "register 1 is out of range" | 22 |
| a call whose head is an expression that gives a macro | 1 |

The interpreter is what compiled code is checked against, and ten of the forms made it panic:
`(if)`, `(if v)`, `(set!)`, `(set! v)`, `(let)`, `(loop)`, `(for-each)`, `(for-each i)`,
`(let ((a)) v)` and `(let (()) v)`. Each read past the end of the form. That isn't an EELisp error:
`try` can't catch it, nothing in the engine does, and typing `(if 1)` ended the REPL. It's the
default engine, so this was every user's bug, not compiled mode's. A differential test also can't
see it when both engines do the same. For eight of the ten, compiled code passed the form to the
interpreter and panicked with it, and the first comparison counted those as equal wherever the
two printed the same thing. The test now fails on any panic, even when the engines agree.

The first eight are now syntax errors, found before any part of the form is evaluated. A `let`
binding without a name and a value binds nothing, as the flat form `(let (a) …)` and compiled code
already did. This is a commit of its own, and it also applies cleanly to `main` (tried in a
separate worktree, where `tests/lang.rs` passes). The interpreter is as fast as before: 215.2 ms
before and 212.7 ms after for a `fib` and a loop, the best of 12 runs each, taking turns.

### The compiler's share

- **Bad parameter lists**, such as `(fn (5) v)` and `(fn (a .) v)`, were refused by the assembler,
  so nothing in the same top-level form ran, even when that function was in a branch never taken.
  They're now left to the interpreter, and are an error only if they run.
- **`set!` of something that isn't a name.** The interpreter computes the value and then reports
  the error. Compiled code now does the same: it computes the value itself, where its variables
  are, drops it, and leaves the interpreter only `(set! 5 nil)`, which has no variables to look up.
- **Valid code that didn't assemble.** `(if (and) 1 2)` and `(if (or) 1 2)` are legal, since an
  empty `and` is true and an empty `or` is false. The value went to a temporary that nothing had
  reserved, unless something else in the function had. Generating malformed code found a bug in
  compiling valid code.

Of the 648, one is left, and it isn't malformed: `((defmacro m (a)) v)`, a call whose head is an
expression that gives a macro. The late-macro check covers only heads that are names. Checking
the others would add to every call like `((dict-get d :f) x)`, so it's listed with the late macros,
and the test leaves out that one form in that one place.

Compiling the snippets takes 14.64 ms before and 14.75 after, and loading 35.49 and 35.60 (the
best of 15 runs each, taking turns). The image grew from 219,230 to 222,087 bytes, and the VM
didn't change.

### Found, and not fixed here

Builtins have the same bug. Of 98 in `src/builtins.rs` called with no arguments, 53 panic, among
them `(head)`, `(not)`, `(nth)` and `(map)`. It has nothing to do with the compiler and is the
default engine's bug too, so it should be fixed on its own.

## Calling something that isn't a function

*Tag: `register-vm-17`. Tests: `tests/call_heads.rs`.*

The roadmap's first difference: in a call to something that isn't a function, the interpreter
reports it before computing the arguments, and compiled code computes them first. Of 1,413
generated programs (19 kinds of head, 9 lists of arguments, up to 9 places), 888 differed and none
panicked. The kind of head and the place made no difference. Every example looked at was the same:
compiled code ran the arguments before it looked at the head. So their side effects happened, and
an argument that failed gave its error instead.

All of those programs end in an error, or in a `try` that catches one. Reading the VM for the cause
turned up a case that doesn't. `call-global` reads its function after the arguments have run, so if
one of them replaces the function, the new one is called:

```lisp
(defn h (x) :old)
(defn f () (h (do (set! h (fn (x) :new)) 1)))
(f)   ; interpreted: :old        compiled: :new
```

Of 20 such programs, 6 gave a different value with no error. So there were two problems. Some
heads were read before the arguments but not checked, and others were read after them.

### Heads read first: a check

A head that is a local variable, an expression or a name unknown when compiled is already in a
register before the arguments run (`call-at`). For many of those calls, the late-macro instruction
already sits between the two. It now lets only a function or a builtin through. Anything else is
the call's error, or a macro to expand. A call with no late-macro check, but with an argument that
could run code or fail, gets `(check-call r)`: the same instruction with nothing to expand, so the
dispatch loop has no new arm.

All 1,800 programs the test generates for such heads agree; before, at least 900 of the first 1,500
differed. (Each group's test stops at its first failing check, so the rest weren't counted.)
Compiling the snippets took 14.15 ms before and 14.09 after, and loading 33.97 both times, the
best of 15 runs each. Running was 0.97–1.02×; tail calls were at 0.97× both times.

### Names known when compiled: two versions

A call to a name that was a function or a builtin when its caller was compiled is the fast kind.
The simple fix is to compile it like a call to an unknown name whenever an argument could run code
or fail. That was measured two ways against the first fix, in copies of the repository, with the
same programs taking turns (the best of 12 runs for compiling and loading, and of 10 for running):

| | compile | load | running | image |
|---|---|---|---|---|
| the first fix | 14.36 ms | 34.01 ms | | 226,288 bytes |
| B1: functions | 14.85 ms (+3%) | 35.44 ms | 0.99–1.00× | 251,013 bytes |
| B2: functions and builtins | 24.17 ms (+68%) | 48.39 ms | `fib` 0.87×, calls 0.82× | 291,136 bytes |

B2 passes every test, but it's far too slow. Nearly every nested expression, such as
`(+ (fib …) (fib …))`, stops using `call1` and `call2`, which do arithmetic where the operands are
(chapter 16). That would slow every program to protect those that redefine a builtin after
compiling a call to it. It's a commit, followed by its revert.

**B1 is kept.** Functions are where a valid program went wrong, and it costs 3% of compiling. It
also helps late macros: when a function is redefined as a macro, calls compiled before that with
an argument that could run code or fail now expand the macro.

Together, the two fixes make compiling 4% slower and loading 3%: 13.94 → 14.56 ms and 33.54 →
34.49 ms, the best of 12 runs each, against `221c200`, the commit before. Running is 0.97–1.03× in
two runs of `scripts/ab.sh`. Tail calls were even in one and at 0.97× in the other.

Builtins keep the difference. If one is redefined after a call to it was compiled, the call still
computes its arguments before reading the builtin. When the replacement isn't a function, they
run before the error; and when an argument itself makes the replacement, that one is called. Two
ignored tests in `tests/call_heads.rs` show it. (Builtin calls that use the stack, such as ones
with three arguments, do read the builtin first, but don't check it until the arguments have run.)

## Found on the way: a program can break the compiler

B2's first failure wasn't about call heads. After a program ran `(def substr 5)`, the engine
couldn't evaluate anything, not even `n`. B2 only let the test get that far. The bug was already
there.

The compiler and the reader are EELisp programs, and **they use the same globals as the programs
they compile**. They use 54 of the engine's names. Each one was redefined in turn, and then a small
program that doesn't use it was run in both engines. The table counts the names for which
compiled code gave a different result from the interpreter (an error, in most of those printed):

| each of the 54 names redefined | compiled code differs |
|---|---|
| as a function that does something else | 23 |
| as a value, `(def name 5)` | 28 |

They aren't obscure names. `(def list (list 1 2))` makes the next definition fail with "expected
function, got list". So do ordinary definitions of `second`, `drop` and `filter`, with errors that
say nothing about the cause, such as "vm-assemble: a register expects a whole number". The
compiler's own names start with `compiler-` and `reader-` so as not to collide (chapter 3), and a
program may define its own `compile` (chapter 7). But nothing protects the builtins and prelude
functions that the compiler calls.

This is now the seventh on the roadmap's list, and it has to be fixed before compiled mode can be
the default. The last section of this chapter fixes it. The compiler needs globals of its own, while `vm-global-kind` and
`vm-macroexpand`, which ask about the program's names, must still see the program's.

## The compiler's own globals

*Tag: `register-vm-18`. Tests: `tests/own_globals.rs`.*

The tests came first, and went further than the 54 names the compiler and reader use. They
redefine every global name in the engine, 232 of them, in turn: as a value, a function and a macro,
696 redefinitions. Each is followed by a program that uses every special form and calls only its
own functions, and then the name is put back. One engine of each kind runs them all. The interpreter
gave the same result every time. **Compiled mode gave a different one for 693 of the 696.** That
isn't 693 names that break the compiler. Once one redefinition had broken it, it stayed broken
after the name was put back, so the damage could outlast the definition that did it.

### A scope of their own

Turning compiled mode on now makes a second global scope, with new builtins and a new prelude, and
loads the compiler and reader into it. A compiled function finds its globals in the scope it was
made in, so nothing in the compiler had to change, and neither did its image. Whatever the program
redefines is in the other scope, whether it was redefined before compiled mode was turned on or
after.

But the compiler has to see the program, and it does so through three builtins:

- `vm-global-kind`: what one of the program's names means;
- `vm-macroexpand`: expand one of the program's macros;
- `vm-run`: run the code, so its `def`s are the program's.

They used to look in their caller's global scope. That's now the compiler's, so in its scope they're
replaced by ones that always look in the program's (`vm::register_for`). The order matters. The
compiler compiles its own prelude first, while the three still mean its own scope, and only then
are they pointed at the program.

A program can still use `compile`, `compile-run`, `read-all` and `read-top`. They're put in its
scope, unless it has something by that name. They run with the compiler's globals, but act on the
program.

### A second bug

Turning compiled mode on recompiles the prelude, and it did that in the program's scope, whatever
was there. If the program had its own `second`, turning compiled mode on silently put the
prelude's back. Now a prelude definition is recompiled only if it's still the prelude's: the same
parameters and the same body, interpreted.

### What it costs

| | before | now |
|---|---|---|
| names of the 54 that break the compiler, as a function | 23 | **0** |
| the same, as a value | 28 | **0** |
| redefinitions that change the result, of 696 | 693 | **0** |
| starting in compiled mode (best of 40) | 12.64 ms | 13.09 ms |
| starting interpreted | 4.18 ms | 4.19 ms |
| compiling the snippets (best of 15, taking turns) | 15.50 ms | 15.57 ms |
| loading them | 36.52 ms | 36.99 ms |

Running is 0.99–1.01× (`scripts/ab.sh` against `21b15bf`, the commit before, 6 rounds). The
machine was busier than for the sections above, so compare within the table, not with them. The
second scope costs half a millisecond at startup, and that's all that stands out.

One of the compiler's names stays in the program's scope: `compiler-late-compile`, which the VM
looks up when a late macro turns up. A program that redefines it breaks its late macros and nothing
else (tried). Names that start with `compiler-` are the compiler's, so that is left as it is.
