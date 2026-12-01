#!/usr/bin/env bash
# Throwaway (question 1, third repetition, one daemon) after repair.sh; install without the probe's cache.
set -u
source /home/user/probe/env.sh; source /home/user/probe/lib.sh
export ROOTS=$R; O=$P/q1; mkdir -p $O
export WAITRUN="^(src|test|atomic|checkout|build)-"
SRC=src/harness/opencode/entries/hooks/before.ts
TST=test/watcher/debounce.test.ts
cd $R
start_daemon $R instr; sleep 10; timeout 900 $S status --wait 900000 > /dev/null 2>&1; settle 60
for i in 3; do
  settle; window src-$i "printf '\n// probe src $i\n' >> $SRC"
  settle; window test-$i "printf '\n// probe test $i\n' >> $TST"
  settle; window atomic-$i "cp $SRC $SRC.tmp.4242.a$i && printf '\n// probe atomic $i\n' >> $SRC.tmp.4242.a$i && mv $SRC.tmp.4242.a$i $SRC"
  settle; window ignored-$i "mkdir -p node_modules/.probe && echo $i > node_modules/.probe/f$i.txt && mkdir -p dist/probe$i && echo $i > dist/probe$i/x.txt"
  settle; window fetch-$i "(cd /home/user/other && echo $i >> docs/probe-fetch.md && git add -A && git commit -qm f$i && git push -q origin HEAD:main) && git fetch -q origin"
  settle; window checkout-$i "git checkout -q b100"
  settle; window checkback-$i "git checkout -q main"
  settle; window build-$i "pnpm run build"
  for k in 1 2 3; do settle; window install-$k "env -u XDG_CACHE_HOME -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_RUNTIME_DIR pnpm install --frozen-lockfile --force --offline"; done
done
echo Q1-DONE >> $O/windows.jsonl
