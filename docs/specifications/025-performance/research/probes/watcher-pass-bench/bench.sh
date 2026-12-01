#!/usr/bin/env bash
# Throwaway: measures 0.1.733 vs 0.1.735 (rows 025-34/025-35) on one sandbox.
# - 3 alternating rounds of 10 `squeal status --wait` passes per version
# - 1 new-ignored-directory rescan (qnest-style) per version
# - lost-event case (mmap-write.py) on candidate 0.1.735
set -u
source /home/user/probe/env.sh
source /home/user/probe/lib.sh
export ROOTS=$R
O=$P/out
mkdir -p "$O"
cd "$R"

# Ensure no stale daemon is running
for v in 733 735; do stop_daemon "$R" "$v"; done

# Alternating 3 rounds: 733 then 735
for r in 1 2 3; do
  for v in 733 735; do
    CLI_PATH=$(cli_for "$v")
    S="node $CLI_PATH"
    start_daemon "$R" "$v"
    PID_BEFORE=$(daemon_pid "$R")
    timeout 600 $S status --wait 600000 > "$O/v${v}-r${r}.start.log" 2>&1
    START_RC=$?
    PID_AFTER=$(daemon_pid "$R")
    echo "{\"round\":$r,\"version\":\"0.1.$v\",\"pidBefore\":\"$PID_BEFORE\",\"pidAfter\":\"$PID_AFTER\",\"startRc\":$START_RC}" >> "$O/starts.jsonl"
    settle 40

    window "v${v}-pass10-${r}" "for k in 1 2 3 4 5 6 7 8 9 10; do $S status --wait 60000 > /dev/null 2>&1 || echo \"FAIL k=\$k rc=\$?\"; done"
    sleep 3

    if [ "$r" = 3 ]; then
      rm -rf "$R/coverage"
      settle 35
      window "v${v}-newignored-1" "mkdir -p coverage && echo 1 > coverage/x.txt"
      settle 5
      rm -rf "$R/coverage"

      if [ "$v" = 735 ]; then
        F=docs/vision.md
        settle 5
        rev_cmd="const {DatabaseSync}=require('node:sqlite');const db=new DatabaseSync('$R/.git/squeal/store.sqlite',{readOnly:true});const r=db.prepare('select number,changes from revisions order by created_at desc limit 1').get();console.log(r ? r.number + ' ' + r.changes.includes('$F') : 'none')"
        r0=$(node -e "$rev_cmd")
        off=$(grep -bo 'Squeal' "$F" | head -1 | cut -d: -f1)
        python3 "$PR/mmap-write.py" "$F" "$off" X
        sleep 1
        timeout 120 $S status --wait 60000 > "$O/lost-event-edit.log" 2>&1
        rc1=$?
        sleep 2
        r1=$(node -e "$rev_cmd")
        python3 "$PR/mmap-write.py" "$F" "$off" S
        sleep 1
        timeout 120 $S status --wait 60000 > "$O/lost-event-restore.log" 2>&1
        rc2=$?
        sleep 2
        r2=$(node -e "$rev_cmd")
        st=$(git status --porcelain "$F")
        echo "{\"version\":\"0.1.735\",\"offset\":$off,\"before\":\"$r0\",\"afterEdit\":\"$r1\",\"editRc\":$rc1,\"afterRestore\":\"$r2\",\"restoreRc\":$rc2,\"gitStatus\":\"$st\"}" >> "$O/lost-event.jsonl"
      fi
    fi

    stop_daemon "$R" "$v"
    sleep 2
  done
done

node "$PR/analyze.mjs" "$O" > "$O/summary.txt"
node "$PR/analyze.mjs" "$O" --json > "$O/rows.json"
echo BENCH-DONE >> "$O/windows.jsonl"
echo BENCH-DONE
