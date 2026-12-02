#!/usr/bin/env bash
# Throwaway: ../watch-count/limit.sh for this probe's tags, plus its write check. $K worktrees of the
# probe repository (git worktree add, no dependencies) and the repository's own, one daemon of tag $T
# each, started one after another under the sandbox's fs.inotify limits (read into sysctl.txt, not
# changed). Then each daemon's watches and instances, the user's totals, which daemons logged a
# refused watch, and three in-place writes to docs/probe/w.md alternately in the last worktree and
# in wt1, each to its revision (waitrev.mjs). Usage: limit.sh <tag> [K]
set -u
source /home/user/probe/env.sh; source /home/user/wc/lib-wc.sh; source /home/user/wca/lib-wca.sh
T=$1; K=${2:-14}; O=$P/wc/limit-$T; mkdir -p $O
sysctl fs.inotify > $O/sysctl.txt
ROOTS_ALL="$R"
for i in $(seq 1 $K); do
  [ -d /home/user/wt$i ] || git -C $R worktree add -q --detach /home/user/wt$i main
  ROOTS_ALL="$ROOTS_ALL /home/user/wt$i"
done
for r in $ROOTS_ALL; do
  l=$O/daemon-$(basename $r).out; touch $l; ( sleep 1; WCLOG=$l start_wc $T $r ) & wait_watch $l
done
sleep 60
: > $O/watches.jsonl
for r in $ROOTS_ALL; do
  d=$(daemon_pid $r); l=$O/daemon-$(basename $r).out
  echo "{\"root\":\"$(basename $r)\",\"refusedLogged\":$(grep -c 'refused a file watch' $l),\"start\":$(grep '"k":"watch"' $l | tail -1 | cut -c6-),\"w\":$(node /home/user/wc/watches.mjs $d $r)}" >> $O/watches.jsonl
done
tw=0; ti=0
for p in /proc/[0-9]*; do
  [ "$(stat -c %U $p 2>/dev/null)" = user ] || continue
  for fd in $p/fd/*; do
    [ "$(readlink $fd 2>/dev/null)" = anon_inode:inotify ] || continue
    ti=$((ti + 1)); tw=$((tw + $(grep -c '^inotify wd:' $p/fdinfo/${fd##*/} 2>/dev/null || echo 0)))
  done
done
echo "{\"userWatches\":$tw,\"userInstances\":$ti}" | tee $O/totals.json
cut -c1-260 $O/watches.jsonl
last=/home/user/wt$K
: > $O/edits.jsonl
for n in 1 2 3; do for r in $last /home/user/wt1; do
  sleep 5; s=$(date +%s%3N); printf '\nlimit %s %s\n' $n $s >> $r/docs/probe/w.md
  echo "{\"root\":\"$(basename $r)\",\"n\":$n,\"r\":$(node /home/user/wc/waitrev.mjs $R/.git/squeal/store.sqlite $s 150000 --log $O/daemon-$(basename $r).out docs/probe/w.md)}" | tee -a $O/edits.jsonl | cut -c1-300
done; done
for r in $ROOTS_ALL; do stop_wc $r; done
echo LIMIT-DONE-$T
