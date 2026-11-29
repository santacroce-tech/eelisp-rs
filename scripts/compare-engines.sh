#!/usr/bin/env bash
# Run every .eel program in a folder in both engines and compare the last line each prints.
#
#   scripts/compare-engines.sh [folder] [--all]
#
# The folder defaults to docs/plans/known-differences: the programs that still differ, named by
# their number on the roadmap's list. Shows the ones that differ (--all: every one). A crash shows
# as PANIC and counts as a difference even if both engines crash. Uses target/release/eelisp, or
# $EELISP; build it first with `cargo build --release --bin eelisp`.
set -euo pipefail
cd "$(dirname "$0")/.."
dir=docs/plans/known-differences all=
for a in "$@"; do if [ "$a" = --all ]; then all=1; else dir=$a; fi; done
exe=${EELISP:-target/release/eelisp}
[ -x "$exe" ] || { echo "no $exe: run cargo build --release --bin eelisp" >&2; exit 1; }

run() {
  local out
  out=$("$exe" "$@" 2>&1) || true
  case $out in *panicked\ at*) echo PANIC ;; *) printf '%s\n' "$out" | tail -1 ;; esac
}

differ=0 total=0
for f in "$dir"/*.eel; do
  [ -e "$f" ] || { echo "no .eel programs in $dir" >&2; exit 1; }
  total=$((total + 1))
  i=$(EELISP_COMPILED=0 run "$f") c=$(run --compiled "$f") mark=same
  if [ "$i" != "$c" ] || [ "$i" = PANIC ]; then mark=DIFF differ=$((differ + 1)); fi
  if [ $mark = DIFF ] || [ -n "$all" ]; then
    printf '%s  %s\n      interpreted: %s\n      compiled:    %s\n' "$mark" "$(basename "$f" .eel)" "$i" "$c"
  fi
done
echo "$differ of $total differ"
