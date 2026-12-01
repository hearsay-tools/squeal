#!/usr/bin/env bash
# Throwaway (question 3): each variant's daemon, one at a time in $R: ten asked passes three times,
# three checkouts of b100 and back, and the lost-event case (a file put back to its committed
# bytes through mmap, which raises no inotify event, then one asked pass).
set -u
source /home/user/probe/env.sh; source /home/user/probe/lib.sh
export ROOTS=$R; O=${O3:-$P/q3}; mkdir -p $O
F=docs/vision.md
cd $R
for v in ${VARIANTS:-instr sync worker index indexsync trust}; do
  $S stop >/dev/null 2>&1; sleep 3
  start_daemon $R $v; sleep 5
  timeout 600 $S status --wait 600000 > $O/$v.start.log 2>&1
  settle 40
  for r in 1 2 3; do
    window $v-pass10-$r 'for k in 1 2 3 4 5 6 7 8 9 10; do $S status --wait 60000 > /dev/null 2>&1; done'
    sleep 3
  done
  for r in 1 2 3; do
    settle; window $v-checkout-$r "git checkout -q b100"
    settle; window $v-checkback-$r "git checkout -q main"
  done
  # Lost event: edit F (seen), then put its committed byte back through mmap (not seen), then ask a pass.
  settle 5
  off=$(grep -bo 'Squeal' $F | head -1 | cut -d: -f1)
  python3 $PR/mmap-write.py $F $off X; sleep 1   # mmap too: the first edit has no event either
  timeout 120 $S status --wait 60000 > /dev/null 2>&1; sleep 2
  r1=$(node -e "const {DatabaseSync}=require('node:sqlite');const db=new DatabaseSync('$R/.git/squeal/store.sqlite',{readOnly:true});const r=db.prepare('select number,changes from revisions order by created_at desc limit 1').get();console.log(r.number, r.changes.includes('$F'))")
  python3 $PR/mmap-write.py $F $off S; sleep 1
  timeout 120 $S status --wait 60000 > /dev/null 2>&1; sleep 2
  r2=$(node -e "const {DatabaseSync}=require('node:sqlite');const db=new DatabaseSync('$R/.git/squeal/store.sqlite',{readOnly:true});const r=db.prepare('select number,changes from revisions order by created_at desc limit 1').get();console.log(r.number, r.changes.includes('$F'))")
  st=$(git status --porcelain $F)
  echo "{\"variant\":\"$v\",\"afterEdit\":\"$r1\",\"afterRestore\":\"$r2\",\"gitStatus\":\"$st\"}" >> $O/lost-event.jsonl
done
echo Q3-DONE >> $O/windows.jsonl
