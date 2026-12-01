#!/usr/bin/env bash
# Throwaway (question 2, coverage on, wide change, again): q2b.sh's remote runner host stopped answering
# (30 s) during the wide change and 256 files went unrun. Fresh store, straight from main-on to wide-main-on.
set -u
source /home/user/probe/env.sh
O=$P/q2c; mkdir -p $O
log() { echo "$(date -u +%FT%TZ) $*" >> $O/log; }
quietLoop() { local out=$1; shift; for i in $(seq 1 20); do $S status --wait 1800000 "$@" > $out 2>&1; grep -q "Returned on quiet" $out && return 0; done; }
gate() { log "gate $1 start"; /usr/bin/time -v -o $O/$1.time $S code --base $2 --timeout 3000 --json > $O/$1.json 2> $O/$1.err; log "gate $1 exit $?"; }
cd $R
$S stop >/dev/null 2>&1; sleep 3
git checkout -q -f main-on && git clean -fdq; rm -rf .git/squeal
$S start > $O/start.txt 2>&1; sleep 5; quietLoop $O/settle.txt
s=$(date +%s); git checkout -q wide-main-on
quietLoop $O/wide-path.txt src/core/code/gate/estimate.ts; quietLoop $O/wide-all.txt
log "wide daemon quiet after $(( $(date +%s) - s )) s"
$S status --full > $O/wide-status.txt 2>&1
cp .git/squeal/logs/daemon-*.log $O/ 2>/dev/null
for n in 1 2; do gate on-wide-$n main-on; done
$S stop >/dev/null 2>&1
log DONE
