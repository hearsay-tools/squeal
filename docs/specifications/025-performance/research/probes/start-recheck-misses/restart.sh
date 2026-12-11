#!/usr/bin/env bash
# Throwaway (start-recheck-misses probe): <count> no-change restarts of ~/proj's daemon, spawned
# as ensureDaemonProcess spawns it, each with SQUEAL_MISS_DUMP=~/rm/<label>/dump-<i>.jsonl.
# usage: restart.sh <label> <count>
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
label=$1; count=$2
CLI=$HOME/tool/plugins/claude-code/dist/cli/squeal.mjs
ROOT=$HOME/proj
STORE=$ROOT/.git/squeal
OUT=$HOME/rm/$label; mkdir -p "$OUT"
stopd() {
  (cd "$ROOT" && node "$CLI" stop >/dev/null 2>&1)
  for _ in $(seq 1 600); do pgrep -f "squeal.mjs daemon $ROOT" >/dev/null || break; sleep 0.1; done
}
stopd; sleep 5
for i in $(seq 1 "$count"); do
  log=$OUT/run-$i.log
  t0=$(date +%s%N)
  (cd "$STORE" && SQUEAL_MISS_DUMP=$OUT/dump-$i.jsonl setsid node "$CLI" daemon "$ROOT" > "$log" 2>&1 < /dev/null &)
  until grep -q "squeal daemon: serving" "$log" 2>/dev/null; do sleep 0.05; done
  t1=$(date +%s%N)
  echo "$label run=$i wall_ms=$(( (t1 - t0) / 1000000 )) at=$(date -u +%FT%TZ)" | tee -a "$OUT/summary.txt"
  sleep ${SETTLE:-30}
  stopd
  sleep 3
done
echo "RESTARTS-DONE $label" >> "$OUT/summary.txt"
