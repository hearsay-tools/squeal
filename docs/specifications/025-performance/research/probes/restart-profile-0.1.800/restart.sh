#!/usr/bin/env bash
# Throwaway (restart-profile-0.1.800 probe, copied from ../restart-profile-after): restarts the daemon of ~/proj <count> times with no change,
# the way ensureDaemonProcess spawns it (node <cli> daemon <root>, cwd the store dir, detached),
# with the temporary start marks on, and records start-to-`serving` per restart.
# As ../restart-profile/restart.sh, with the build chosen by TOOL (b793 or b800, a directory under ~).
# usage: TOOL=b793 restart.sh <label> <count> [prof|snap]
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
label=$1; count=$2; mode=${3:-}
CLI=$HOME/${TOOL:?}/plugins/claude-code/dist/cli/squeal.mjs
ROOT=$HOME/proj
STORE=$ROOT/.git/squeal
OUT=$HOME/rp/$label; mkdir -p "$OUT"
stopd() {
  (cd "$ROOT" && node "$CLI" stop >/dev/null 2>&1)
  for _ in $(seq 1 600); do pgrep -f "squeal.mjs daemon $ROOT" >/dev/null || break; sleep 0.1; done
}
stopd; sleep 5
for i in $(seq 1 "$count"); do
  log=$OUT/run-$i.log
  if [ "$mode" = snap ]; then rm -rf "$OUT/snap-before-$i"; mkdir -p "$OUT/snap-before-$i"; cp "$STORE"/store.sqlite* "$OUT/snap-before-$i/"; fi
  prof=()
  if [ "$mode" = prof ]; then mkdir -p "$OUT/prof-$i"; prof=(--cpu-prof --cpu-prof-dir="$OUT/prof-$i" --cpu-prof-interval 500); fi
  t0=$(date +%s%N)
  (cd "$STORE" && SQUEAL_START_MARKS=1 setsid node "${prof[@]}" "$CLI" daemon "$ROOT" > "$log" 2>&1 < /dev/null &)
  until grep -q "squeal daemon: serving" "$log" 2>/dev/null; do sleep 0.02; done
  t1=$(date +%s%N)
  echo "$label run=$i wall_ms=$(( (t1 - t0) / 1000000 )) at=$(date -u +%FT%TZ)" | tee -a "$OUT/summary.txt" >> "$HOME/rp/restarts.txt"
  sleep 40   # after `serving`: the dormant listing, shared reader, code pass settle
  stopd
  if [ "$mode" = snap ]; then rm -rf "$OUT/snap-after-$i"; mkdir -p "$OUT/snap-after-$i"; cp "$STORE"/store.sqlite* "$OUT/snap-after-$i/"; fi
  sleep 5
done
echo "RESTARTS-DONE $label" >> "$OUT/summary.txt"
