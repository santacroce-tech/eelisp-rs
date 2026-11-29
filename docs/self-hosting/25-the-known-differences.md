# 25. The known differences

*Branch: `exp/register-vm`. Tags: `register-vm-13` (before), `register-vm-14` (late macros). Tests:
`tests/late_macros.rs`.*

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
