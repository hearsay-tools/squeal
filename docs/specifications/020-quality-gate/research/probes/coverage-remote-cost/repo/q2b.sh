#!/usr/bin/env bash
# Throwaway (question 2, coverage on, repeated): as q2.sh's on arm, but each gate starts only once
# the daemon's wait returns on quiet (q2.sh's single wait also returned on news, with files running).
set -u
source /home/user/probe/env.sh
O=$P/q2b; mkdir -p $O
log() { echo "$(date -u +%FT%TZ) $*" >> $O/log; }
quietLoop() { local out=$1; shift; for i in $(seq 1 20); do $S status --wait 1800000 "$@" > $out 2>&1; grep -q "Returned on quiet" $out && return 0; done; }
gate() { log "gate $1 start"; /usr/bin/time -v -o $O/$1.time $S code --base $2 --timeout 3000 --json > $O/$1.json 2> $O/$1.err; log "gate $1 exit $?"; }
cd $R
$S stop >/dev/null 2>&1; sleep 3
git checkout -q -f main-on && git clean -fdq; rm -rf .git/squeal
$S start > $O/start.txt 2>&1; quietLoop $O/settle.txt
for b in narrow wide; do
  f=src/harness/antigravity/kept.ts; [ $b = wide ] && f=src/core/code/gate/estimate.ts
  s=$(date +%s)
  git checkout -q $b-main-on
  quietLoop $O/$b-path.txt $f; quietLoop $O/$b-all.txt
  log "$b daemon quiet after $(( $(date +%s) - s )) s"
  $S status --full > $O/$b-status.txt 2>&1
  for n in 1 2; do gate on-$b-$n main-on; done
done
$S stop >/dev/null 2>&1
log DONE
