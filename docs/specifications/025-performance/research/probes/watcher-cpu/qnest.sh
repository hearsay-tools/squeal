#!/usr/bin/env bash
# Throwaway (option E): one daemon in $R, the new-ignored-directory change three times, the released
# predicate (instr) then the cached one (nestcache). wt1 and wt2's daemons are stopped first.
set -u
source /home/user/probe/env.sh; source /home/user/probe/lib.sh
for w in /home/user/wt1 /home/user/wt2; do (cd $w && $S stop > /dev/null 2>&1); done
export ROOTS=$R; O=$P/qnest; mkdir -p $O
cd $R
for v in instr nestcache; do
  $S stop >/dev/null 2>&1; sleep 3; start_daemon $R $v; sleep 5
  timeout 600 $S status --wait 600000 > /dev/null 2>&1; settle 40
  for i in 1 2 3; do
    window $v-pass10-$i 'for k in 1 2 3 4 5 6 7 8 9 10; do $S status --wait 60000 > /dev/null 2>&1; done'; sleep 3
  done
  for i in 1 2 3; do
    settle; window $v-newignored-$i "mkdir -p coverage && echo $i > coverage/x.txt"
    settle 5; rm -rf coverage
  done
done
echo NEST-DONE >> $O/windows.jsonl
