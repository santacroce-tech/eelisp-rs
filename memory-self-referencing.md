# Where we are: a handoff for the next agent

*Written 2026-11-13, rewritten 2026-11-29 on branch `exp/register-vm` (milestone tag
`register-vm-18`; the commits after it are this handoff and its tools). It's for any agent picking
this up. The repository has everything needed to continue. Read this first, then the files it
points to.*

## Start here

```sh
git fetch && git checkout exp/register-vm && git status      # clean, level with origin
git log --oneline -5 && git tag | grep register-vm-18
gh pr list                                                   # what's open now
cargo build --release --bin eelisp && scripts/compare-engines.sh   # 14 of 14 still differ
```

Then read `docs/plans/roadmap.md` (Status, "Known differences") and chapter 25 of the book,
`docs/self-hosting/25-the-known-differences.md`.

## What the user decided (don't reopen these)

1. **Nothing goes to `main` yet** (2026-11-29). In their words: "i don't want to bring things to
   main yet. i want to keep working on it". Don't merge any PR into `main`, mark #38 or #39
   ready, or push to `main`. This replaces their earlier yes to sending the crash fixes to
   `main`. Keep working on `exp/register-vm`.
2. **Whether compiled mode becomes the default isn't decided.** They want to **test it, benchmark
   it and document the results first, as a separate task** (below). Until they decide, the
   interpreter stays the default and compiled mode stays opt-in. Don't present it as settled.
3. **Keep the old branches and tags** "as a reference until we finish the whole thing". Never
   squash, rebase or delete them.
4. **No language features for speed.** Multiple return values were dropped ("i don't think this is
   standard in lisp"). Keep EELisp's surface small. Language changes are the user's decision, so
   bring options and what each costs.
5. **Word-sized values (NaN-boxing) are set aside** (chapter 23).
6. **In compiled mode the engine reads with the EELisp reader.** Don't put the Rust one back.
7. **Always update the book** ("make sure you update our book"), dead ends included.

## What's next

Do the first two in either order. Start the benchmark task only when the user asks.

**A. The last two open differences, #3 and #6: the user decides.** Try the options, measure them
and bring the results *before* changing how the language works.

- **#3, redefined macros.** Code compiled before a macro is redefined keeps the old version, with
  no error. A function redefined as a macro fails in calls compiled before that, unless one of
  their arguments could run code or fail. The options so far: recompile the callers, which means
  tracking which functions use each macro (better for live editing in eeditor), or keep today's
  behaviour and document it.
- **#6, repeated parameter names**, `(fn (a a) …)`. The interpreter uses the first, compiled code
  the second. Suggested, not decided: an error in both engines.

**B. Builtins can still crash on this branch.** PR #39 fixes them, but it was made from `main`, so
the fix isn't here. The special forms are already fixed here (0723089). The user hasn't been asked
about this yet, so **ask first**: bring the builtin fixes (379646d, on branch
`fix/panics-on-bad-calls`) to this branch without going through `main`. That isn't a merge into
`main`, but a later merge of #39 would meet the same changes.

- It conflicts in `src/builtins.rs`: both branches changed the `b!` macro. Keep this branch's forms
  (`b!(name, f, fast, intrinsic)`) and add #39's `b!(name, minimum, f)`.
- Check that the VM can't skip the minimum check: intrinsics and fast arithmetic run inside
  `call1` and `call2`, without the builtin's own function.
- `tests/builtin_args.rs` comes with 379646d (it isn't on this branch yet). It lists globals with
  `scope.vars`, which is private here: use
  `bindings()`. Run it in compiled mode too. It also covers builtins that are only here (`dict?`
  panics with no arguments).
- Then compare the speed and write it up in the book.

**C. Test and benchmark compiled mode, then document it** (a separate task the user asked for, not
started). The goal is enough evidence for them to choose the default. They haven't set a plan, so
agree on one first. Suggestions:

- **In eeditor, the real use:** starting, loading the snippets for the first time and again (the
  read cache, chapter 15), evaluating one form, and live editing. Both engines.
- **Running:** `examples/bench.rs <snippets>` compares the engines on small workloads and on
  eeditor's own examples. `examples/calls.rs` and `scripts/ab.sh` compare commits. Also consider
  bigger, real programs.
- **Starting:** `examples/startup.rs`. Add memory use, which has never been measured.
- **Break-even:** how much must a program run before compiling pays for itself? Loading is
  compiled mode's main cost (table below).
- **Correctness:** run real eeditor code in both engines. Every remaining difference is listed in
  the roadmap and chapter 25, and 14 have programs in `docs/plans/known-differences/`.
- **To try if loading is the problem:** compile a top-level function when it's first called. It
  hasn't been tried, and it wouldn't fix late macros (chapter 25 says why).
- Write it up as a new chapter, with the commands, the machine, and what went wrong.

**Later, in roadmap order:** retire the stack instructions once compiled code rarely uses them
(`recur`, `loop`, `try`, closures and quasiquote need register forms first); step 5, moving
libraries into EELisp (the prelude, then agenda and sheet logic); then the dream list (native back
ends, eedb, a C compiler in EELisp, an OS).

## The known differences

`docs/plans/roadmap.md` has the details. `scripts/compare-engines.sh` runs a program for each one
marked ▸, named by its number.

| # | difference | state |
|---|---|---|
| 1 | calling something that isn't a function | fixed, except builtins redefined later ▸ (fixing those costs 68% more compile time: tried and reverted; two tests in `tests/call_heads.rs` are ignored on purpose) |
| 2 | macros defined after their callers | mostly fixed; rare cases left, **some silently wrong** ▸ |
| 3 | macros redefined after their callers were compiled | **open**, the user's decision; can be silently wrong ▸ |
| 4 | names used before they're bound (a function in a `let` couldn't call itself) | fixed, except rare cases ▸ |
| 5 | malformed forms | fixed |
| 6 | repeated parameter names | **open**, the user's decision ▸ |
| 7 | a program could break the compiler by redefining a name it uses | fixed: the compiler and reader have their own globals; only `compiler-late-compile` is still shared |

Each of #1, #2, #4 and #5 turned out to be much wider than the roadmap first said, and #7 was found
by accident. **So before changing anything, run many small programs in both engines**, generated
if possible. Count a crash as a failure even when both engines crash.

## The project in one paragraph

EELisp is a Lisp for an editor (eeditor). The goal is a **self-hosted EELisp**: the compiler
(`src/compiler.eel`) and the reader (`src/reader.eel`) are written in EELisp and emit bytecode for
a VM written in Rust (`src/vm.rs`). Rust stays as the host. The compiler compiles itself; the
result is committed as `boot/compiler.image`. The tree-walking interpreter remains, both as the
default engine and as the independent witness that rebuilds the image from source. Plan:
`docs/plans/roadmap.md` (steps 1–5) and `docs/plans/register-vm.md` (the register machine's own
plan, with a status list kept up to date).

## The book

Every step is written up as a chapter in `docs/self-hosting/` (index: its `README.md`), meant to
become a book. **Chapters 1–25 exist.** Every finding goes in, including dead ends and reverted
experiments, with their numbers. The user asked for this explicitly ("make sure you update our
book"). Style: plain, concrete, numbers in tables, honest about what didn't work.

| chapters | what |
|---|---|
| 1–13 | why self-host, the VM, the compiler, the bootstrap, slots, compiled mode, the EELisp reader, shared strings, cheaper calls |
| 14 | reshaping the VM (`exp/vm-redesign`) |
| 15 | the way in: reading is the cost; the read cache (`exp/compiled-default`) |
| 16–17 | registers: register instructions in the VM; the compiler's register back end |
| 18 | what a call costs |
| 19–20 | scanning builtins and a list builder for the reader; the reader's own costs |
| 21–22 | compiling and reading again; the compiler builds code in one list |
| 23 | word-sized values (NaN-boxing) prototyped, set aside |
| 24 | what the machine pays: line-level profiling of the dispatch loop |
| 25 | the known differences from the interpreter: late macros, then names used before they're bound (`let` recursion), then malformed forms, then call heads (#1) and the compiler's own globals (#7); #3 and #6 to come |

**Reading it as one page:** `python3 scripts/build-book.py` builds every chapter into
`target/book/book.html` (chapter list, Lisp highlighting, links between chapters kept inside the
page). It is published as a private Claude Artifact at
https://claude.ai/artifact/5ihfkuND1pwCRFp1ou5nkt. After new chapters, rebuild and publish again
**to that URL** (the Artifact tool with `url` set to it), so the link stays the same.

## Branches and pull requests (as of 2026-11-29; check with `gh pr list`)

```
main (4d1ca29, merged into exp/register-vm)
 ├ fix/panics-on-bad-calls      PR #39, draft: 83b5a91 (special forms), 379646d (builtins, date-add)
 └ feat/bytecode-vm             closed PR #34 (chapters 1–13)
    └ exp/vm-redesign           tag vm-redesign-final (chapter 14)
       └ exp/compiled-default   tags compiled-default-1/2 (chapter 15)
          └ exp/register-vm     PR #38, draft: tags register-vm-base … register-vm-18 (chapters 16–25)
```

- **PR #38** has all of the self-hosting work, and is where the user tests. To test in eeditor,
  build it against `exp/register-vm` and start it with `EELISP_COMPILED=1`.
- **PR #39** turns the default engine's crashes into errors. It's a **draft on hold**, because of
  decision 1. It merges cleanly with #36 and #37, and conflicts with #38 in `src/builtins.rs`.
- **PRs #36 and #37** are from another contributor (grobelr) and aren't part of this work. Leave
  them alone.
- If `main` moves on, merge it into `exp/register-vm` and run the checks (merging *from* `main` is
  fine). Two old CI runs for PR #34 are stuck "queued" on GitHub and don't matter.
- There are other git worktrees on this machine (`git worktree list`). Make your own for
  experiments, and don't remove ones you didn't make.

## How we work

- **Experiments are commits.** Each attempt is its own commit with its numbers in the message,
  failures included. A failed one is followed by a commit that reverts it and says why (check that
  the tree really is what it was). Tag each milestone with the next `register-vm-N`, and push the
  branch and the tag.
- **For each piece of work:** small programs in both engines; tests that fail first; the fix; every
  check below; the measurements; the book; `docs/plans/roadmap.md`, `docs/plans/register-vm.md` and
  this file; PR #38's description; the published book; then check CI (`gh pr checks 38`).
- **Measure, don't guess.** Guesses were wrong many times. Write down what went wrong too.
- **Only write what was run.** If something was worked out but not tried, say so, or try it.
- **Ask the user** about merging, language changes and the default engine.
- Commit and push only on the experiment branches.
- **Leave nothing only on the local machine** (the user, 2026-11-29: "i want to have the code on the
  repository for sure"). Before stopping, push every branch and tag, and save useful tools in the
  repository. Check with `git status` in every worktree, `git stash list`, and
  `git log --oneline --branches --tags --not --remotes`. That last one should list only the four
  commits of `backup-pre-rewrite-2026-08-09`, an old local copy from before the history was
  rewritten. Its files are exactly those of public commits (61c23fb and before). Don't push it
  unless the user asks: the rewrite may have removed something on purpose. **The repository is
  public**, so check for secrets and private details before pushing, and never commit
  `.deploy.env`.

## Verification (run before committing engine changes)

```sh
cargo test --release                                  # 27 suites "test result: ok"
EELISP_COMPILED=1 cargo test --release                # 27, compiled mode
cargo test --release --no-default-features            # 26
EELISP_COMPILED=1 cargo test --release --no-default-features   # 26
cargo clippy --all-targets --release -- -D warnings   # and with: cargo +1.99.1 clippy …
cargo build --no-default-features --target wasm32-unknown-unknown --lib --release
```

Count with `| grep -c "test result: ok"`. `cargo build` doesn't rebuild examples: build them with
`--example name` before measuring. CI doesn't check `cargo fmt`, and some untouched files aren't
formatted.

**After changing `src/compiler.eel` or `src/reader.eel`, rebuild the image:**
`cargo run --release --example bootstrap`. It builds from the committed image in three
generations (2 and 3 must be identical) and cross-checks against the interpreter. Use
`--from-source` when the new source defines and uses a macro in the same file. Then commit
`boot/compiler.image` with the source. The referees: `tests/compiler.rs` (517 snippets against the
interpreter, four setups), `tests/reader.rs` (the EELisp reader against the Rust one on hostile
input), `tests/bootstrap.rs`, `tests/registers.rs`, `tests/late_macros.rs`,
`tests/late_defs.rs`, `tests/malformed.rs`, `tests/call_heads.rs`,
`tests/own_globals.rs`.

## Measuring

- Make build-and-measure steps stop at the first failure: chain them with `&&`, since `set -e`
  has failed to stop commands run through an agent's shell. Also compare the new binary with the old (`cmp`)
  before timing it: an edit that failed was once timed as if it had worked (chapter 25).
- macOS scans newly built binaries (XProtect), which can slow everything by half. Check `uptime`,
  alternate the versions and keep the best of 10 or more runs.
- `scripts/ab.sh <before> <after> [rounds]`: builds both commits in worktrees, alternates runs of
  `examples/calls.rs`, keeps the best. **Code layout moves results by ±3–5% for a given binary,
  deterministically** (chapters 14, 17, 24): every new dispatch arm costs others a little; always
  A/B, run twice when it matters.
- `scripts/load-bench.sh <rounds> name=path/to/front_end …`: loading eeditor's snippets with
  several builds of `examples/front_end`, taking turns, the best of each. This is where the load
  and compile numbers in chapter 25 come from. Compare only within one run.
- `scripts/compare-engines.sh [folder] [--all]`: runs each `.eel` program in a folder in both
  engines. By default, the 14 in `docs/plans/known-differences/` that still differ.
- `scripts/probes/` (see its README): the programs and generators that found the differences in
  chapter 25, to run again. Put new ones there too, not only in a scratch folder.
- `examples/front_end.rs <dir>`: read / compile / assemble times. `examples/read_kinds.rs`: ns per
  character by kind of text. `examples/prof_compile.rs <dir>`: compiling alone.
  `examples/bench.rs <dir>`: eeditor's snippets, interpreter vs compiled.
- Benchmark corpus: `/Users/rob/projects/eeditor-next/src/snippets` (`*.eelisp`).
- `--features count-calls` with `examples/count_calls.rs <dir>`: calls per function/builtin, for
  reading and compiling.
- Sampling: `prof_one.rs "(expr)" N [defs.eel]`, `prof_read.rs`, `prof_compile.rs` under macOS
  `sample PID 5`. **Line-level profiling** of the dispatch loop: build with
  `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only` into its own target dir, `xcrun xctrace record
  --template 'Time Profiler' --attach PID`, export the time-profile table, `dsymutil` the binary,
  map leaf addresses with `atos -o bin -l <load-addr> <addr-1>` (chapter 24 has the recipe).
- Prototypes kept as yardsticks: `examples/regvm_proto.rs` (register machine, chapter 16),
  `examples/nanbox_proto.rs` (8-byte values, chapter 23), `examples/fib_variants.rs`.

## Where the numbers stand

eeditor's snippet files (108 KB, 157 forms) in compiled mode, without the read cache:

| | chapter 15 start | `register-vm-17` |
|---|---|---|
| read | 43.4 ms | 17.7 ms |
| compile | 14.9 ms | 14.6 ms |
| assemble | 0.9 ms | 0.8 ms |
| total load | 65 ms | 34.5 ms |
| interpreter, same files | 1.4 ms | 1.4 ms (not measured again lately) |

`register-vm-18` was measured later, when the machine was busier, so compare only within that run:
compiling 15.50 → 15.57 ms and loading 36.52 → 36.99, against the commit before. Starting the
command-line program takes 4.2 ms interpreted and 13.1 ms compiled (the best of 40).

Fixing the differences made compiling slower: about 6% for late macros (#2), 13% for names used
before they're bound (#4) and 4% for call heads (#1). For #5 and #7 it was under 1%. In each
before/after comparison made with `scripts/ab.sh`, running was 0.97–1.03×.

Compiled code runs 1.0–2.0× as fast as before the register work (loops and tail calls gained
most). The last broad comparison with the interpreter is in chapter 15 (1.1–2.1×), from before the
register work, **so it needs measuring again** (task C). The VM is 1.4–1.7× slower than the minimal
prototype, with no single large cost left (chapter 24).

## What the machine is now (for orientation in `src/vm.rs`)

- One VM with **stack and register instructions mixed** in a proto. Registers are a slot-mode
  proto's slots: variables, then temporaries `(t k)` (`:slots n :temps m`).
- Register instructions: `move`, `global`, `push`, `pop-to`, `call1`, `call2` (fast arithmetic
  and **intrinsics**: `nth`, `dict-get`, `=`, `!=`, `head`, `length`, `empty?`, `nil?`, `list?`,
  `symbol?`, `not`), `call-global` / `tail-call-global` (arguments computed into the callee's
  first registers, entered in place), `call-at` / `tail-call-at` (the function in a register
  first, as Lua's CALL; for callees unknown at compile time), `jump-if-not`, `return-value`, `late-macro` (a check between a call's head and its
  arguments) and `jump-if-unbound` (both chapter 25). An instruction must stay 12 bytes: the
  build checks.
- A register write is a new binding (as `init-local`), not a write through a closure's cell.
- The compiler (`compiler-to-dest` and friends) emits register code for calls, `let`, `if`,
  `and`, `or`; builds each function's code in one `list-builder` (`out` parameter). `recur`,
  `loop`, `try`, closures, quasiquote are still stack code.
- **The compiler's own globals:** `Interpreter::start_compiler` (`src/interpreter.rs`) loads the
  compiler and reader into a global scope of their own, with its own builtins and prelude.
  `vm::register_for` points `vm-global-kind`, `vm-macroexpand` and `vm-run` at the program's scope.
- **Looking ahead:** when there's a function inside a block, the compiler scans the block for the
  names it will bind (`compiler-look-ahead`). A name that may not be bound yet, and that an outer
  scope binds too, is `(either early outer)`. If a macro makes a `def` the scan missed, the whole
  form is compiled again (`compiler-again`).

## Also see (not needed to continue)

- On this machine, Claude's memory is in
  `~/.claude/projects/-Users-rob-projects-eelisp-rs/memory/`. Its `self-hosting-roadmap.md` is a
  dated log of the tags and decisions. If it disagrees with this file, trust this file, then check
  the code.
- The conversations, in `~/.claude/projects/-Users-rob-projects-eelisp-rs/`:
  `14f34a93-3e4f-40a6-88e6-b7ad900ff618.jsonl` (chapter 25 and PRs #38 and #39) and
  `c00e3cd8-0206-4241-babd-2907232250f3.jsonl` (earlier chapters). They're very large, so search
  them rather than reading them through.
