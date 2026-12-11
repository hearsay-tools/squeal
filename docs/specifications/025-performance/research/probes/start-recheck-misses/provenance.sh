#!/usr/bin/env bash
# Throwaway (start-recheck-misses probe): Q3. One file of the 211 edited while no daemon runs, one restart;
# the edit reverted, one restart. Its recheck line and status after each.
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
SQ="node $HOME/tool/plugins/claude-code/dist/cli/squeal.mjs"
F=test/runners/run-summary.test.ts
rm -f ~/.config/squeal/pools.json
cd ~/proj && $SQ stop >/dev/null 2>&1; sleep 3
cp $F /tmp/orig.ts
echo "// probe edit $(date +%s)" >> $F
SETTLE=20 ~/restart.sh c-edited 1
cd ~/proj && grep "\"$F\"" ~/rm/c-edited/dump-1.jsonl | grep -v first-miss > ~/rm/c-edited/file.txt
$SQ status $F > ~/rm/c-edited/status.txt 2>&1; $SQ stop >/dev/null 2>&1; sleep 3
cp /tmp/orig.ts $F
SETTLE=20 ~/restart.sh c-reverted 1
cd ~/proj && grep "\"$F\"" ~/rm/c-reverted/dump-1.jsonl | grep -v first-miss > ~/rm/c-reverted/file.txt
$SQ status $F > ~/rm/c-reverted/status.txt 2>&1; $SQ stop >/dev/null 2>&1
git -C ~/proj status --short | head -3
echo PROV-DONE
