#!/usr/bin/env bash
# Throwaway (start-recheck-misses probe): Q5. Rebuilds ~/tool with the packages emulation, then
# d-base (no emulation; saves each walk's packages), e-fix (stored closures keyed with them),
# f-dormant (the dormant stack, with them).
set -eu
exec > ~/fix-runs.log 2>&1
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
P=~/src/docs/specifications/025-performance/research/probes/start-recheck-misses
cp ~/src/src/core/scheduler/bootstrap.ts ~/tool/src/core/scheduler/bootstrap.ts
cd ~/tool && python3 $P/instrument.py $P/miss-dump.ts && pnpm run typecheck && pnpm run build >/dev/null
echo BUILT
set +e
export SQUEAL_PKG_FILE=$HOME/pkg.json
rm -f ~/.config/squeal/pools.json
~/restart.sh d-base 3
SQUEAL_PKG_USE=1 ~/restart.sh e-fix 3
cp ~/pools.json ~/.config/squeal/pools.json
SQUEAL_PKG_USE=1 SETTLE=40 ~/restart.sh f-dormant 2
rm -f ~/.config/squeal/pools.json
echo FIX-DONE
