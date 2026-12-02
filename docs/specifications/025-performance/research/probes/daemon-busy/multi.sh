#!/usr/bin/env bash
# Throwaway (sandbox only): three worktrees of one repository at one commit, sharing the stores,
# each with its daemon (instr), all three profiled. Usage: multi.sh <id> [variant]
#   1. a: a wide change (WIDE: four source files edited), run in a; b and c stay as they are, so
#      the results a records are not theirs: what b and c pay when results arrive in the stores.
#   2. c: the same edit (same bytes) a few seconds after a's, before a's results exist: c's results
#      arrive from a's run (or c runs them itself; the daemon logs say which).
#   3. b: the same edit after a's results are all stored: b reads its results from the stores.
# Phase boundaries per daemon go to $P/out/<id>/phases-<a|b|c>.jsonl.
. /home/user/probe/denv.sh
id=$1 V=${2:-instr}
WIDE=${WIDE:-"src/core/daemon/desk-messages.ts src/harness/build.ts src/core/code/pass/index.ts src/core/scheduler/refinement.ts"}
O=$P/out/$id; mkdir -p $O
[ -e $O/phases-a.jsonl ] && { echo "exists: $O"; exit 1; }
port=9400
for w in a b c; do
  W=/home/user/wt-$id-$w
  git -C $R worktree add -q $W -b wt-$id-$w HEAD
  install $W $O/install-$w.log
  port=$((port + 1))
  start_daemon $W $V $O/daemon-$w.log $port
  for i in $(seq 50); do d=$(daemon_pid $W); [ -n "$d" ] && break; sleep 0.1; done
  node $PR/prof.mjs $d $O/prof-$w.cpuprofile $O/stop $port > $O/prof-$w.log 2>&1 &
  echo $! >> $O/prof.pids
  eval "D_$w=$d"
done
markall() { for w in a b c; do eval "mark $O/phases-$w.jsonl \$D_$w $1"; done; }
markall start
for w in a b c; do ( cd /home/user/wt-$id-$w && $S status --wait 600000 > $O/status-start-$w.txt 2>&1 ); done
for w in a b c; do eval "quiet \$D_$w 10 900"; done
markall started
# The edit's bytes, the same in every worktree.
stamp="// probe wide edit $id $(date +%s%N)"
edit() { for f in $WIDE; do echo "$stamp" >> /home/user/wt-$id-$1/$f; done; }
edit a; markall a-edit
sleep 5; edit c; markall c-edit
( cd /home/user/wt-$id-a && $S status --wait 1800000 $WIDE > $O/status-a.txt 2>&1 ) & WA=$!
( cd /home/user/wt-$id-c && $S status --wait 1800000 $WIDE > $O/status-c.txt 2>&1 ) & WC=$!
wait $WA $WC; sleep 150
quiet $D_a 10 3600; quiet $D_c 10 1800; markall a-done
edit b; markall b-edit
( cd /home/user/wt-$id-b && $S status --wait 1800000 $WIDE > $O/status-b.txt 2>&1 )
sleep 150; quiet $D_b 10 1800; markall b-done
sleep 60; markall idle
touch $O/stop; for p in $(cat $O/prof.pids); do wait $p 2>/dev/null; done; sleep 2
for w in a b c; do ( cd /home/user/wt-$id-$w && $S status > $O/status-end-$w.txt 2>&1; $S stop > /dev/null 2>&1 ); done
echo MULTI-DONE $id
