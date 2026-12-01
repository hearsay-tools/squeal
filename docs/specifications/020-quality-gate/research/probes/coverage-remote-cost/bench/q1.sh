#!/usr/bin/env bash
# Throwaway (questions 1 and 4): one repetition of one arm on the bench's 500-file project, 3 worktrees.
# Usage: q1.sh <off|on> <rep> [prof]
set -u
source /home/user/b/probe/env.sh
ARM=$1 REP=$2 PROF=${3:-}
O=$P/q1/$ARM-$REP; rm -rf $O; mkdir -p $O
ev() { echo "{\"t\":$(date +%s%3N),\"ev\":\"$*\"}" >> $O/events.jsonl; }
EDITS="15 40 57 78 101 127 150 190 203 225 core 260"
edit() { if [ $1 = core ]; then sed -i 's/return n % 7;/return (n % 7) + 0;/' src/core.ts; else sed -i "s/ + $1;\$/ + $1 + 0;/" src/m$1.ts; fi; }
pathOf() { if [ $1 = core ]; then echo src/core.ts; else echo src/m$1.ts; fi; }
for w in 0 1 2; do (cd $W/wt$w && $S stop >/dev/null 2>&1); done
sleep 3
for w in 0 1 2; do (cd $W/wt$w && git checkout -q -f . && git clean -fdq); done
rm -rf $W/wt0/.git/squeal
for w in 0 1 2; do
  if [ $ARM = off ]; then echo '{ "coverage": { "enabled": false } }' > $W/wt$w/squeal.config.json; else echo '{}' > $W/wt$w/squeal.config.json; fi
done
rm -f $O/stop; node /home/user/b/probe/sampler.mjs $O/samples.jsonl $O/stop & SP=$!
cd $W/wt0
ev fill; $S start > $O/fill-start.txt 2>&1; $S run --all --wait > $O/fill.txt 2>&1; $S stop > /dev/null 2>&1; sleep 3
ev clean-start
for w in 0 1 2; do (cd $W/wt$w && $S start > $O/start-$w.txt 2>&1); done
for w in 0 1 2; do (cd $W/wt$w && $S status --wait 600000 > $O/settle-$w.txt 2>&1); done
ev settled
if [ -n "$PROF" ]; then
  DP=$(pgrep -f "squeal.mjs daemon $W/wt0" | head -1)
  node /home/user/b/probe/prof.mjs $DP $O/daemon.cpuprofile $O/prof-stop 9229 > $O/prof.txt 2>&1 & PP=$!
  sleep 3
fi
ev edits
for e in $EDITS; do
  p=$(pathOf $e); edit $e; ev "edit $e"
  s=$(date +%s%3N); $S status --wait 600000 $p > $O/wait-$e.txt 2>&1; m=$(date +%s%3N)
  $S status --wait 600000 > $O/quiet-$e.txt 2>&1; q=$(date +%s%3N)
  echo "{\"edit\":\"$e\",\"path\":\"$p\",\"resultMs\":$((m - s)),\"quietMs\":$((q - s))}" >> $O/edits.jsonl
  ev "done $e"
done
ev end
if [ -n "$PROF" ]; then touch $O/prof-stop; wait $PP; fi
$S status --full > $O/final-status.txt 2>&1
for w in 0 1 2; do (cd $W/wt$w && $S stop > /dev/null 2>&1); done
touch $O/stop; wait $SP
cp $W/wt0/.git/squeal/logs/daemon-*.log $O/ 2>/dev/null || true
ev stopped
