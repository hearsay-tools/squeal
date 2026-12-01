#!/usr/bin/env bash
# Throwaway (question 4 on this repository's copy): one daemon's main-thread CPU profile and samples
# while it works through the narrow change's runs on the fake remote, coverage off then on.
set -u
source /home/user/probe/env.sh
export ROOTS=/home/user/repo
O=$P/q4; mkdir -p $O
log() { echo "$(date -u +%FT%TZ) $*" >> $O/log; }
# status --wait also returns on news (a transition); wait again until it returns on quiet.
quietLoop() { local out=$1; shift; for i in $(seq 1 20); do $S status --wait 1800000 "$@" > $out 2>&1; grep -q "Returned on quiet" $out && return 0; done; }
cd $R
for arm in off on; do
  base=main; [ $arm = on ] && base=main-on
  $S stop >/dev/null 2>&1; sleep 3
  git checkout -q -f $base && git clean -fdq; rm -rf .git/squeal
  $S start > $O/$arm.start 2>&1; $S status --wait 900000 > $O/$arm.settle 2>&1
  log "$arm settled"
  rm -f $O/$arm.stop $O/$arm.prof-stop
  node /home/user/probe/sampler.mjs $O/$arm.samples.jsonl $O/$arm.stop & SP=$!
  DP=$(pgrep -f "squeal.mjs daemon $R" | head -1)
  node /home/user/probe/prof.mjs $DP $O/$arm.cpuprofile $O/$arm.prof-stop 9229 > $O/$arm.prof.txt 2>&1 & PP=$!
  sleep 3
  s=$(date +%s%3N); echo "{\"t\":$s,\"ev\":\"checkout\"}" > $O/$arm.events.jsonl
  git checkout -q narrow-$base
  quietLoop $O/$arm.wait src/harness/antigravity/kept.ts; m=$(date +%s%3N)
  quietLoop $O/$arm.quiet; q=$(date +%s%3N)
  echo "{\"t\":$q,\"ev\":\"quiet\",\"resultMs\":$((m - s)),\"quietMs\":$((q - s))}" >> $O/$arm.events.jsonl
  touch $O/$arm.prof-stop; wait $PP; touch $O/$arm.stop; wait $SP
  $S status --full > $O/$arm.status 2>&1
  log "$arm done $((q - s)) ms"
done
$S stop >/dev/null 2>&1
log DONE
