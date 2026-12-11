#!/usr/bin/env bash
# Throwaway (start-writes probe): as ../restart-profile-after/restart.sh, plus an optional client probe.
# usage: TOOL=b|bp restart-sw.sh <label> <count> [clients]
# clients: at `serving`, one plain `squeal status` and then one `squeal status --wait 20000 <path>`
# (a named wait), each timed from its launch to its exit, output kept; and plain statuses at 3, 5, 7, 9 s after the spawn.
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
label=$1; count=$2; mode=${3:-}
CLI=$HOME/${TOOL:?}/plugins/claude-code/dist/cli/squeal.mjs
ROOT=$HOME/proj
STORE=$ROOT/.git/squeal
OUT=$HOME/rp/$label; mkdir -p "$OUT"
ms() { echo $(( $(date +%s%N) / 1000000 )); }
stopd() {
  (cd "$ROOT" && node "$CLI" stop >/dev/null 2>&1)
  for _ in $(seq 1 600); do pgrep -f "squeal.mjs daemon $ROOT" >/dev/null || break; sleep 0.1; done
}
stopd; sleep 5
for i in $(seq 1 "$count"); do
  log=$OUT/run-$i.log
  t0=$(ms)
  (cd "$STORE" && SQUEAL_START_MARKS=1 setsid node "$CLI" daemon "$ROOT" > "$log" 2>&1 < /dev/null &)
  if [ "$mode" = clients ]; then
    # plain status during the start, at fixed offsets from the spawn
    ( for off in 3 5 7 9; do
        while [ $(( $(ms) - t0 )) -lt $(( off * 1000 )) ]; do sleep 0.02; done
        a=$(ms); (cd "$ROOT" && node "$CLI" status > "$OUT/early-$i-$off.txt" 2>&1); b=$(ms)
        echo "$label run=$i early_status_at=$(( a - t0 )) ms=$(( b - a ))" >> "$OUT/clients.txt"
      done ) &
  fi
  until grep -q "squeal daemon: serving" "$log" 2>/dev/null; do sleep 0.02; done
  t1=$(ms)
  echo "$label run=$i wall_ms=$(( t1 - t0 )) at=$(date -u +%FT%TZ)" | tee -a "$OUT/summary.txt" >> "$HOME/rp/restarts.txt"
  if [ "$mode" = clients ]; then
    c0=$(ms); (cd "$ROOT" && node "$CLI" status > "$OUT/status-$i.txt" 2>&1); c1=$(ms)
    (cd "$ROOT" && node "$CLI" status --wait 20000 src/core/types/common.ts > "$OUT/wait-$i.txt" 2>&1); c2=$(ms)
    echo "$label run=$i status_from_spawn=$(( c0 - t0 )) status_ms=$(( c1 - c0 )) wait_ms=$(( c2 - c1 )) wait_end_from_spawn=$(( c2 - t0 ))" >> "$OUT/clients.txt"
  fi
  sleep 40
  stopd
  sleep 5
done
echo "RESTARTS-DONE $label" >> "$OUT/summary.txt"
