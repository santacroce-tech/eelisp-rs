# Probes

Programs and scripts used to find where compiled mode differs from the interpreter (chapter 25 of
[the book](../../docs/self-hosting/25-the-known-differences.md)). They're kept so the results can
be tried again. They aren't run by CI, and most became tests: see `tests/late_macros.rs`,
`late_defs.rs`, `malformed.rs`, `call_heads.rs` and `own_globals.rs`. These are working tools, so
expect rough edges.

Build first with `cargo build --release --bin eelisp`. The scripts use that binary, and write only
to a temporary folder.

| what | does |
|---|---|
| `programs/late-macros`, `names-before-binding`, `edge-cases`, `replaced-by-arguments` | 97 small programs: `scripts/compare-engines.sh scripts/probes/programs/<folder>` |
| `programs/extreme-dates.eel` | `date-add` and its relatives with huge amounts and years |
| `malformed_forms.py` | malformed special forms in seven places, in both engines (became `tests/malformed.rs`, with more) |
| `call_heads.py` | 1,413 calls to things that aren't functions, in both engines |
| `redefined_names.py` | redefines each name the compiler and reader use, and runs a program that doesn't use it |
| `panics.py` | special forms that panic, and the builtins in `src/builtins.rs` that panic with no arguments (their fix is in draft PR #39) |
| `builtin_args_long.rs.txt` | the 2.2 million call version of PR #39's `tests/builtin_args.rs`. To run it, copy it over that file, on that PR's branch |
| `speed/*.eel` | the programs timed for the interpreter: special-form checks, and builtin argument checks |
