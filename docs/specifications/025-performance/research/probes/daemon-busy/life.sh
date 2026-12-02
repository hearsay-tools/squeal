#!/usr/bin/env bash
# Throwaway (sandbox only): one worker's daemon life, profiled from its start.
# Usage: life.sh <id> <variant> <port> [spread-seconds]
#   a fresh worktree (`git worktree add`), dependencies installed offline, the daemon started as
#   `ensure` does with this repository's configuration, the main thread profiled through the inspector;
#   then three edits of low, medium and high fan-out (EDITS: in 97, 229 and 693 of 2,585 stored closures), each followed by `squeal status --wait`
#   and a pause past catch-up's 120 s of quiet; a commit; 60 s idle. With spread-seconds the edits
#   are spread over that many seconds instead (the long-lived life). With SHORT=1 (the options'
#   paired lives): 20 s after each edit's answer, no catch-up, no commit; the daemon stops after edit 3.
# Phase boundaries (wall ms, main-thread and process ticks) go to $P/out/<id>/phases.jsonl.
. /home/user/probe/denv.sh
id=$1 V=${2:-instr} PORT=${3:-9301} SPREAD=${4:-0}
EDITS=${EDITS:-"src/core/daemon/desk-messages.ts src/harness/build.ts src/core/scheduler/refinement.ts"}
O=$P/out/$id; mkdir -p $O; W=/home/user/wt-$id
[ -e $O/phases.jsonl ] && { echo "exists: $O"; exit 1; }
git -C $R worktree add -q $W -b wt-$id HEAD
install $W $O/install.log
start_daemon $W $V $O/daemon.log $PORT
for i in $(seq 50); do d=$(daemon_pid $W); [ -n "$d" ] && break; sleep 0.1; done
node $PR/prof.mjs $d $O/prof.cpuprofile $O/stop $PORT > $O/prof.log 2>&1 &
PROF=$!
for i in $(seq 50); do grep -q started $O/prof.log 2>/dev/null && break; sleep 0.1; done
mark $O/phases.jsonl $d start
( cd $W && $S status --wait 600000 > $O/status-start.txt 2>&1 )
quiet $d 10 900; mark $O/phases.jsonl $d started
n=0
for f in $EDITS; do n=$((n + 1))
  echo "// probe edit $id-$n $(date +%s%N)" >> $W/$f
  mark $O/phases.jsonl $d edit$n
  ( cd $W && $S status --wait 600000 $f > $O/status-edit$n.txt 2>&1 )
  quiet $d 10 900; mark $O/phases.jsonl $d edit$n-answered
  [ -n "${SHORT:-}" ] && { sleep 20; continue; }
  if [ "$SPREAD" -gt 0 ]; then sleep $(( SPREAD / 3 )); else sleep 150; fi
  quiet $d 10 1800; mark $O/phases.jsonl $d edit$n-caughtup
done
if [ -n "${SHORT:-}" ]; then
  touch $O/stop; wait $PROF
  ( cd $W && $S stop > /dev/null 2>&1 ); echo LIFE-DONE $id; exit 0
fi
( cd $W && git add -A && git commit -qm "probe $id" )
mark $O/phases.jsonl $d commit
( cd $W && $S status --wait 600000 > $O/status-commit.txt 2>&1 )
quiet $d 10 900; mark $O/phases.jsonl $d committed
sleep 60; mark $O/phases.jsonl $d idle
touch $O/stop; wait $PROF
( cd $W && $S status > $O/status-end.txt 2>&1; $S stop > /dev/null 2>&1 )
echo LIFE-DONE $id
