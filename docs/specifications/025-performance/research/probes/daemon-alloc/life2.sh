#!/usr/bin/env bash
# Throwaway (sandbox only): ../daemon-busy/life.sh with the allocation probes. One worker's daemon
# life: a fresh worktree, the daemon as `ensure` starts it, three edits (fan-out 97, 229, 693 of
# 2,585 stored closures) each answered by `status --wait`, a pause past catch-up, a commit, 60 s idle.
# Usage: life2.sh <id> <variant> <port> <prof: heap|none>
#   heap: hprof.mjs samples allocations per phase (heap-<phase>.json); cpu: ../daemon-busy's
#   prof.mjs, a 1 ms CPU profile of the life (prof.cpuprofile); snap: a heap snapshot after the
#   start and at the end (snap.mjs); none: no inspector at all.
#   The variant's gc layer writes DGC/DMEM lines into daemon.log; with "waste" in the variant the
#   counts go to waste.json and waste-<phase>.json (copied at each boundary).
# SHORT=1: 20 s after each answer, no catch-up and no commit (the option lives).
. /home/user/probe/denv2.sh
id=$1 V=${2:-gc} PORT=${3:-9301} PROF=${4:-heap}
EDITS=${EDITS:-"src/core/daemon/desk-messages.ts src/harness/build.ts src/core/scheduler/refinement.ts"}
O=$P/out/$id; mkdir -p $O; W=/home/user/wt-$id
[ -e $O/phases.jsonl ] && { echo "exists: $O"; exit 1; }
export DALLOC_WASTE=$O/waste.json DALLOC_LOW=$O/low CUT=$O/cut
echo $V > $O/variant
git -C $R worktree add -q $W -b wt-$id HEAD
install $W $O/install.log
start_daemon $W $V $O/daemon.log $PORT
for i in $(seq 50); do d=$(daemon_pid $W); [ -n "$d" ] && break; sleep 0.1; done
PROFPID=
if [ "$PROF" = heap ]; then
  node $PR/hprof.mjs $d $O $CUT $O/stop $PORT > $O/hprof.log 2>&1 & PROFPID=$!
  for i in $(seq 50); do grep -q started $O/hprof.log 2>/dev/null && break; sleep 0.1; done
elif [ "$PROF" = cpu ]; then
  node $PR/prof.mjs $d $O/prof.cpuprofile $O/stop $PORT > $O/prof.log 2>&1 & PROFPID=$!
  for i in $(seq 50); do grep -q started $O/prof.log 2>/dev/null && break; sleep 0.1; done
fi
[ -n "${THREADS:-}" ] && { node $PR/threads.mjs $O/stop > $O/threads.json 2> $O/threads.err & }
snap() { [ -e $DALLOC_WASTE ] && cp $DALLOC_WASTE $O/waste-$1.json; return 0; }
mark $O/phases.jsonl $d start
( cd $W && $S status --wait 600000 > $O/status-start.txt 2>&1 )
quiet $d 10 900; sleep 11; snap started; mark $O/phases.jsonl $d started
[ "$PROF" = snap ] && node $PR/snap.mjs $d $O/started.heapsnapshot $PORT >> $O/snap.log 2>&1
n=0
for f in $EDITS; do n=$((n + 1))
  echo "// probe edit $id-$n $(date +%s%N)" >> $W/$f
  mark $O/phases.jsonl $d edit$n
  ( cd $W && $S status --wait 600000 $f > $O/status-edit$n.txt 2>&1 )
  quiet $d 10 900; sleep 11; snap edit$n-answered; mark $O/phases.jsonl $d edit$n-answered
  [ -n "${SHORT:-}" ] && { sleep 20; continue; }
  sleep 150
  quiet $d 10 1800; sleep 11; snap edit$n-caughtup; mark $O/phases.jsonl $d edit$n-caughtup
done
if [ -z "${SHORT:-}" ]; then
  ( cd $W && git add -A && git commit -qm "probe $id" )
  mark $O/phases.jsonl $d commit
  ( cd $W && $S status --wait 600000 > $O/status-commit.txt 2>&1 )
  quiet $d 10 900; sleep 11; snap committed; mark $O/phases.jsonl $d committed
  sleep 60; snap idle; mark $O/phases.jsonl $d idle
else
  snap end; mark $O/phases.jsonl $d end
fi
[ "$PROF" = snap ] && node $PR/snap.mjs $d $O/end.heapsnapshot $PORT >> $O/snap.log 2>&1
touch $O/stop; [ -n "$PROFPID" ] && wait $PROFPID
( cd $W && $S status > $O/status-end.txt 2>&1; $S stop > /dev/null 2>&1 )
echo LIFE-DONE $id
