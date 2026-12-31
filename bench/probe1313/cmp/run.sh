#!/bin/sh
# run.sh <commit of the base> <commit of the head> <new empty folder>: builds one test binary that holds the
# keying of both, and the same with six faults that C1313_FAULT=1..6 turns on. Then, for example:
#   TMPDIR=<a folder> C1313_SEEDS=0..45 <folder>/compare --ignored --nocapture old_and_new
#   TMPDIR=<a folder> C1313_SEEDS=0..30 C1313_FAULT=3 <folder>/faults --ignored --nocapture old_and_new
# C1313_SAME=1 compares the base with itself. C1313_SAY=1 prints each refusal.
set -eu
T=$(cd "$(dirname "$0")" && pwd); base=$(git rev-parse "$1^{commit}"); head=$(git rev-parse "$2^{commit}")
mkdir -p "$3/tree"; O=$(cd "$3" && pwd)
git archive "$head" | tar x -C "$O/tree"
sh "$T/install.sh" "$O/tree/rust" "$base"
export CARGO_TARGET_DIR="$O/target"
for name in compare faults; do
  [ $name = compare ] || python3 "$T/mutants.py" "$O/tree/rust/crates/squeal-engine/src"
  (cd "$O/tree/rust" && cargo test --release --locked -p squeal-engine --lib --no-run) 2>&1 | tee "$O/$name.log" | tail -2
  cp "$(sed -n 's/.*Executable.*(\(.*\))/\1/p' "$O/$name.log")" "$O/$name"
done
