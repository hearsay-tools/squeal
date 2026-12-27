#!/bin/bash
# Temporary (032-1018): the benchmark's cell with six worktrees at full load, and what its daemon recorded.
# run.sh SQUEAL PLUGIN OUT
set -eu
bin=$(realpath "$1"); plugin=$(realpath "$2"); out=$3; here=$(realpath "$(dirname "$0")/..")
mkdir -p "$out"
node "$here/gen-project.mjs" "$out/template" 500 --profile default --cases 6 --functions 0
cd "$out/template"; pnpm install --silent
git init -q -b main; git add -A
git -c user.name=bench -c user.email=bench@example.invalid commit -qm "bench project"; cd - > /dev/null
work=$out/work
mkdir -p "$out/up"
n=0
(
  while [ ! -e "$out/ended" ]; do
    if [ -e "$work/wt0/.git/squeal/store.sqlite" ]; then
      printf '{"t":%s,"status":%s}\n' "$(date +%s%3N)" "$(cd "$work/wt0" && env -i HOME="$work/home" PATH="$(dirname "$(which node)"):/usr/local/bin:/usr/bin:/bin" XDG_RUNTIME_DIR="$work/run" XDG_CACHE_HOME="$work/cache" TMPDIR="$work/tmp" GIT_NO_REPLACE_OBJECTS=1 "$bin" status --json 2> /dev/null | tr -d '\n')" >> "$out/status.jsonl" || true
    fi
    # The cell removes its work folder at the end.
    rsync -a "$work/wt0/.git/squeal/logs" "$out/up/" 2> /dev/null || true
    [ $((n++ % 6)) -ne 0 ] || cp "$work"/wt0/.git/squeal/store.sqlite* "$out/up/" 2> /dev/null || true
    sleep 5
  done
) &
code=0
node "$here/run-cell.mjs" --name stress --template "$out/template" --files 500 --worktrees "${WORKTREES:-6}" --load 100 \
  --plugin "$plugin" --out "$out/cell" --work "$work" --profile default --backend rust --squeal-bin "$bin" > "$out/cell.log" 2>&1 || code=$?
touch "$out/ended"; wait
cp "$out"/cell/*.json* "$out/cell.log" "$out/status.jsonl" "$out/up/" || true
tail -5 "$out/cell.log"
echo "exit $code"
