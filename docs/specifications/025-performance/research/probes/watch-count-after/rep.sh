#!/usr/bin/env bash
# Throwaway, after all.sh, for the repaired candidate 1f190cc1d6 (tag rep, /home/user/plugin-rep):
# three rounds of starts on /home/user/q1, each aft (abe5eb0d53) then rep, as q1.sh records them
# (to $P/wc/q1rep/q1.jsonl), then cases.sh rep: the edit cases that need no per-tag files (the
# in-place write and the hard-link write among them) and the three rescan windows.
set -u
source /home/user/probe/env.sh; source /home/user/wc/lib-wc.sh; source /home/user/wca/lib-wca.sh
until grep -q ALL-DONE /home/user/all.log; do sleep 20; done
Q=/home/user/q1; O=$P/wc/q1rep; mkdir -p $O
for n in 1 2 3; do for T in aft rep; do
  l=$O/daemon-$T.out; touch $l; ( sleep 1; WCLOG=$l start_wc $T $Q ) & wait_watch $l; sleep 30
  d=$(daemon_pid $Q)
  echo "{\"tag\":\"$T\",\"n\":$n,\"start\":$(grep '"k":"watch"' $l | tail -1 | cut -c6-),\"pass\":$(grep '"k":"pass"' $l | tail -1 | cut -c6- | grep . || echo null),\"w\":$(node /home/user/wc/watches.mjs $d $Q)}" | tee -a $O/q1.jsonl | cut -c1-300
  stop_wc $Q; sleep 3
done; done
bash /home/user/wca/cases.sh rep
echo REP-DONE
