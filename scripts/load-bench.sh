#!/usr/bin/env bash
# Compare how long builds take to load eeditor's snippets in compiled mode (read, compile,
# assemble): run each build's examples/front_end in turn and keep each one's best time.
#
#   scripts/load-bench.sh <rounds> name=path/to/front_end [name=path …]
#
# Build it with `cargo build --release --example front_end`. To compare commits, build each in
# its own worktree with its own CARGO_TARGET_DIR. The files are in $SNIPPETS, by default
# ../eeditor-next/src/snippets. Use 10 rounds or more, and compare only within one run: the
# machine's speed varies from run to run.
set -euo pipefail
[ $# -ge 2 ] || { sed -n '2,11p' "$0"; exit 1; }
root=$(cd "$(dirname "$0")/.." && pwd)
snippets=${SNIPPETS:-$root/../eeditor-next/src/snippets}
[ -d "$snippets" ] || { echo "no snippets in $snippets (set SNIPPETS)" >&2; exit 1; }
rounds=$1; shift
work=$(mktemp -d "${TMPDIR:-/tmp}/eelisp-load.XXXXXX")
trap 'rm -rf "$work"' EXIT
for _ in $(seq "$rounds"); do
  for b in "$@"; do "${b#*=}" "$snippets" >> "$work/${b%%=*}.txt"; done
done
python3 - "$work" "$@" <<'PY'
import re, sys
work, builds = sys.argv[1], [b.split("=", 1)[0] for b in sys.argv[2:]]
print(f"{'best, in ms':14}{'load':>8}{'read':>8}{'compile':>9}{'assemble':>10}   runs")
for name in builds:
    text = open(f"{work}/{name}.txt").read()
    load = [float(x) for x in re.findall(r"first ([\d.]+) ms", text)]
    rows = re.findall(r"snippet files\s+([\d.]+) (ms|µs)\s+([\d.]+) (ms|µs)\s+([\d.]+) (ms|µs)", text)
    if not load or not rows:
        sys.exit(f"{name}: can't read front_end's output")
    ms = lambda i: min(float(r[i]) * (1 if r[i + 1] == "ms" else 0.001) for r in rows)
    print(f"{name:14}{min(load):8.2f}{ms(0):8.2f}{ms(2):9.2f}{ms(4):10.2f}   {len(rows)}")
PY
uptime
