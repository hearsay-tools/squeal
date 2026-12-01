#!/usr/bin/env bash
# Throwaway (questions 1 and 2): one daemon per variant, three starts each, on /home/user/q1, a
# worktree of the repository as it is on main (no probe area, no node_modules; the parcel variant
# resolves @parcel/watcher from /home/user/node_modules, outside the tree). After each start: the watcher's start
# line (wall and main-thread CPU), the watches by kind and the daemon's RSS (watches.mjs).
set -u
source /home/user/probe/env.sh; source /home/user/wc/lib-wc.sh
Q=/home/user/q1; O=$P/wc/q1; mkdir -p $O
[ -d $Q ] || git -C $R worktree add -q --detach $Q main~1
mkdir -p /home/user/node_modules && ln -sfn $R/node_modules/@parcel /home/user/node_modules/@parcel
git -C $Q ls-files | wc -l > $O/tracked.txt
git -C $Q ls-files | sed 's,/[^/]*$,,' | sort -u | wc -l >> $O/tracked.txt
for T in rel fsdir chokdir parcel fsdir22; do for n in 1 2 3; do
  l=$O/daemon-$T.out; touch $l; ( sleep 1; WCLOG=$l start_wc $T $Q ) & wait_watch $l; sleep 30
  d=$(daemon_pid $Q)
  echo "{\"tag\":\"$T\",\"n\":$n,\"start\":$(grep '"k":"watch"' $l | tail -1 | cut -c6-),\"w\":$(node /home/user/wc/watches.mjs $d $Q)}" | tee -a $O/q1.jsonl | cut -c1-300
  stop_wc $Q; sleep 3
done; done
echo Q1-DONE
