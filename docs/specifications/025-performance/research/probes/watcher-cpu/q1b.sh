#!/usr/bin/env bash
# Throwaway (question 1, three worktrees): wt1 and wt2 beside $R, each with a daemon; only $R changes.
# Every window measures all three daemons. Then 25 minutes of nothing, five windows of 300 s.
set -u
source /home/user/probe/env.sh; source /home/user/probe/lib.sh
W1=/home/user/wt1; W2=/home/user/wt2
cd $R
for w in $W1 $W2; do
  [ -d $w ] || { git worktree add -q -b $(basename $w) $w main; (cd $w && env -u XDG_CACHE_HOME -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_RUNTIME_DIR pnpm install --frozen-lockfile --offline > /dev/null 2>&1); }
  [ -n "$(daemon_pid $w)" ] || start_daemon $w instr
done
sleep 10
for w in $W1 $W2; do (cd $w && timeout 900 $S status --wait 900000 > /dev/null 2>&1); done
export ROOTS="$R $W1 $W2"; O=$P/q1b; mkdir -p $O
export WAITRUN="^(src|test|checkout|build)-"
SRC=src/harness/opencode/entries/hooks/before.ts
TST=test/watcher/debounce.test.ts
settle 60
for i in 1 2 3; do
  settle; window src-$i "printf '\n// probe 3wt src $i\n' >> $SRC"
  settle; window test-$i "printf '\n// probe 3wt test $i\n' >> $TST"
  settle; window ignored-$i "echo $i > node_modules/.probe/g$i.txt"
  settle; window fetch-$i "(cd /home/user/other && echo 3wt$i >> docs/probe-fetch.md && git add -A && git commit -qm g$i && git push -q origin HEAD:main) && git fetch -q origin"
  settle; window checkout-$i "git checkout -q b100"
  settle 5; git checkout -q main; settle
done
# A new ignored directory (/coverage/ is ignored): the spec gains an exclusion, so chokidar's watcher
# is replaced and rescans the tree (chokidar-backend.ts, update); its removal afterwards is not measured.
for i in 1 2 3; do
  settle; window newignored-$i "mkdir -p coverage && echo $i > coverage/x.txt"
  settle 5; rm -rf coverage
done
settle 5
for i in 1 2 3 4 5; do window idle300-$i "sleep 300"; done
echo Q1B-DONE >> $O/windows.jsonl
