#!/usr/bin/env bash
# Throwaway (attribution): one main-thread CPU profile per kind of change, for each variant in
# PVARIANTS, so a window's CPU can be split by step (analyze-prof.mjs).
set -u
source /home/user/probe/env.sh; source /home/user/probe/lib.sh
export ROOTS=$R; O=$P/qprof; mkdir -p $O
SRC=src/harness/opencode/entries/hooks/before.ts
cd $R
pwin() { # <tag> <action>: a window with the profiler on
  local tag=$1; shift; local d=$(daemon_pid $R)
  rm -f $O/$tag.stop; node $PR/prof.mjs $d $O/$tag.cpuprofile $O/$tag.stop 9229 > $O/$tag.prof.log 2>&1 &
  local pp=$!; sleep 2
  window $tag "$@"
  touch $O/$tag.stop; wait $pp
  node $PR/analyze-prof.mjs $O/$tag.cpuprofile $CLI/squeal-$V.mjs --json > $O/$tag.json 2>&1
  rm -f $O/$tag.cpuprofile
}
for V in ${PVARIANTS:-instr indexsync}; do
  $S stop >/dev/null 2>&1; sleep 3; start_daemon $R $V; sleep 5
  timeout 600 $S status --wait 600000 > /dev/null 2>&1; settle 40
  pwin $V-pass10 'for k in 1 2 3 4 5 6 7 8 9 10; do $S status --wait 60000 > /dev/null 2>&1; done'
  settle; pwin $V-checkout "git checkout -q b100"
  settle; pwin $V-checkback "git checkout -q main"
  settle; pwin $V-src "printf '\n// probe prof $V\n' >> $SRC"
  settle; pwin $V-build "pnpm run build"
  settle; pwin $V-idle300 "sleep 300"
done
echo PROF-DONE >> $O/windows.jsonl
