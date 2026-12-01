#!/usr/bin/env bash
# Throwaway (question 4): $K worktrees of the probe repository (git worktree add, no dependencies
# installed), one daemon of variant $T on each plus the repository's own, started one after another
# under fs.inotify.max_user_watches = 65,536 and max_user_instances = 128 (the sandbox's values).
# Reads each daemon's watches and instances, the user's totals, which daemons logged a refused watch,
# then edits a file in the last worktree's unwatched directory (if any) and one in a watched one.
# Usage: limit.sh <tag> [K]
set -u
source /home/user/probe/env.sh; source /home/user/wc/lib-wc.sh
T=$1; K=${2:-16}; O=$P/wc/limit-$T; mkdir -p $O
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
  d=$(daemon_pid $r)
  echo "{\"root\":\"$(basename $r)\",\"refusedLogged\":$(grep -c 'refused a file watch' $O/daemon-$(basename $r).out),\"w\":$(node /home/user/wc/watches.mjs $d $r)}" >> $O/watches.jsonl
done
# The user's totals over every process (this script's shell included).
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
echo LIMIT-READ-$T
