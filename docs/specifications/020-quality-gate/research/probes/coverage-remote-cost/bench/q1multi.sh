#!/usr/bin/env bash
# Throwaway (question 4, busier): as q1.sh with a profile of wt0's daemon, while all 3 worktrees
# work through the edit list at once (wt1 and wt2 on modules 250 and 125 further on; all edit src/core.ts).
# Usage: q1multi.sh <off|on>
set -u
source /home/user/b/probe/env.sh
ARM=$1
O=$P/q1m/$ARM; rm -rf $O; mkdir -p $O
ev() { echo "{\"t\":$(date +%s%3N),\"ev\":\"$*\"}" >> $O/events.jsonl; }
edit() { if [ $1 = core ]; then sed -i 's/return n % 7;/return (n % 7) + 0;/' src/core.ts; else sed -i "s/ + $1;\$/ + $1 + 0;/" src/m$1.ts; fi; }
pathOf() { if [ $1 = core ]; then echo src/core.ts; else echo src/m$1.ts; fi; }
list() { for e in 15 40 57 78 101 127 150 190 203 225 core 260; do if [ $e = core ]; then echo core; else echo $(( (e + $1) % 500 )); fi; done; }
loop() { # worktree offset
  cd $W/wt$1
  for e in $(list $2); do p=$(pathOf $e); edit $e; s=$(date +%s%3N)
    $S status --wait 600000 $p > $O/wait-$1-$e.txt 2>&1; m=$(date +%s%3N)
    $S status --wait 600000 > /dev/null 2>&1; q=$(date +%s%3N)
    echo "{\"wt\":$1,\"edit\":\"$e\",\"resultMs\":$((m - s)),\"quietMs\":$((q - s))}" >> $O/edits.jsonl
  done
}
for w in 0 1 2; do (cd $W/wt$w && $S stop >/dev/null 2>&1); done
sleep 3
for w in 0 1 2; do (cd $W/wt$w && git checkout -q -f . && git clean -fdq); done
(cd $W/wt0 && git checkout -q -f main) # q3.sh left wt0 on main with extra commits; same in both arms
rm -rf $W/wt0/.git/squeal
bash /home/user/b/probe/fake-ssh.sh node > /dev/null
for w in 0 1 2; do
  if [ $ARM = off ]; then echo '{ "coverage": { "enabled": false } }' > $W/wt$w/squeal.config.json; else echo '{}' > $W/wt$w/squeal.config.json; fi
done
rm -f $O/stop; node /home/user/b/probe/sampler.mjs $O/samples.jsonl $O/stop & SP=$!
cd $W/wt0
ev fill; $S start > /dev/null 2>&1; $S run --all --wait > $O/fill.txt 2>&1
for w in 1 2; do (cd $W/wt$w && $S start > /dev/null 2>&1 && $S run --all --wait > $O/fill-$w.txt 2>&1); done
for w in 0 1 2; do (cd $W/wt$w && $S stop > /dev/null 2>&1); done; sleep 3
ev clean-start
for w in 0 1 2; do (cd $W/wt$w && $S start > /dev/null 2>&1); done
for w in 0 1 2; do (cd $W/wt$w && $S status --wait 600000 > /dev/null 2>&1); done
ev settled
DP=$(pgrep -f "squeal.mjs daemon $W/wt0" | head -1)
node /home/user/b/probe/prof.mjs $DP $O/daemon.cpuprofile $O/prof-stop 9229 > $O/prof.txt 2>&1 & PP=$!
sleep 3
ev edits
loop 0 0 & L0=$!; sleep 1; loop 1 250 & L1=$!; sleep 1; loop 2 125 & L2=$!
wait $L0 $L1 $L2
ev end
touch $O/prof-stop; wait $PP
for w in 0 1 2; do (cd $W/wt$w && $S stop > /dev/null 2>&1); done
touch $O/stop; wait $SP
ev stopped
