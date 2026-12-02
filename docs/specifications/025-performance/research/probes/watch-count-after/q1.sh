#!/usr/bin/env bash
# Throwaway: watches and start per daemon of this repository. Three rounds; each round starts bef, aft,
# bef22, aft22 one after another on /home/user/q1 (the repository without the probe area, no
# node_modules), so the versions alternate on the machine. After each start: the WCPU watch line
# (wall, main-thread CPU around the backend's watch; for aft also the scan's own CPU) and watches.mjs
# 30 s later (by inode kind, instances, RSS), then the first pass's line.
set -u
source /home/user/probe/env.sh; source /home/user/wc/lib-wc.sh; source /home/user/wca/lib-wca.sh
Q=/home/user/q1; O=$P/wc/q1; mkdir -p $O
git -C $Q ls-files | wc -l > $O/tracked.txt
git -C $Q ls-files | sed 's,/[^/]*$,,' | sort -u | wc -l >> $O/tracked.txt
for n in 1 2 3; do for T in bef aft bef22 aft22; do
  l=$O/daemon-$T.out; touch $l; ( sleep 1; WCLOG=$l start_wc $T $Q ) & wait_watch $l; sleep 30
  d=$(daemon_pid $Q)
  echo "{\"tag\":\"$T\",\"n\":$n,\"start\":$(grep '"k":"watch"' $l | tail -1 | cut -c6-),\"pass\":$(grep '"k":"pass"' $l | tail -1 | cut -c6- | grep . || echo null),\"w\":$(node /home/user/wc/watches.mjs $d $Q)}" | tee -a $O/q1.jsonl | cut -c1-300
  stop_wc $Q; sleep 3
done; done
echo Q1-DONE
