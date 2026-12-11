#!/usr/bin/env bash
# Throwaway (restart-profile-0.1.800 probe): interleaved control after sequence.sh. Per path (a, b0, b1) and pair
# i = 1..PAIRS, one restart of 0.1.793 then one of 0.1.800 (order swapped on even pairs), each from the store
# snapshot its own series left (~/rp/<path>-<build>-snap/snap-after-1), so both releases start from a
# steady-state store of their own and the machine's drift falls on both alike. Logs: ~/rp/ab-<path>-<build>/run-<i>.log.
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
PAIRS=${PAIRS:-6}
ROOT=$HOME/proj; STORE=$ROOT/.git/squeal
one() { # <path> <build> <i>
  local p=$1 b=$2 i=$3 CLI=$HOME/$2/plugins/claude-code/dist/cli/squeal.mjs OUT=$HOME/rp/ab-$1-$2
  mkdir -p "$OUT"
  (cd "$ROOT" && node "$CLI" stop >/dev/null 2>&1)
  for _ in $(seq 1 600); do pgrep -f "squeal.mjs daemon $ROOT" >/dev/null || break; sleep 0.1; done
  rm -f "$STORE"/store.sqlite "$STORE"/store.sqlite-wal "$STORE"/store.sqlite-shm
  cp "$HOME/rp/$p-$b-snap/snap-after-1/"store.sqlite* "$STORE/"
  sync; sleep 5
  local log=$OUT/run-$i.log t0 t1
  t0=$(date +%s%N)
  (cd "$STORE" && SQUEAL_START_MARKS=1 setsid node "$CLI" daemon "$ROOT" > "$log" 2>&1 < /dev/null &)
  until grep -q "squeal daemon: serving" "$log" 2>/dev/null; do sleep 0.02; done
  t1=$(date +%s%N)
  echo "ab-$p-$b run=$i wall_ms=$(( (t1 - t0) / 1000000 )) at=$(date -u +%FT%TZ)" >> "$HOME/rp/ab-restarts.txt"
  sleep 25
}
for p in a b0 b1; do
  if [ "$p" = a ]; then rm -f ~/.config/squeal/pools.json; else cp ~/ship/pools.json ~/.config/squeal/pools.json; fi
  for i in $(seq 1 "$PAIRS"); do
    if [ $((i % 2)) = 1 ]; then one $p b793 $i; one $p b800 $i; else one $p b800 $i; one $p b793 $i; fi
  done
done
(cd "$ROOT" && node ~/b800/plugins/claude-code/dist/cli/squeal.mjs stop >/dev/null 2>&1)
rm -f ~/.config/squeal/pools.json
node ~/ship/w800.mjs ~/rp/ab-a-b793 ~/rp/ab-a-b800 ~/rp/ab-b0-b793 ~/rp/ab-b0-b800 ~/rp/ab-b1-b793 ~/rp/ab-b1-b800 > ~/rp/ab-w800.txt 2>&1
echo AB-DONE > ~/rp/AB-DONE
