#!/usr/bin/env bash
# Throwaway (restart-profile-after probe): after sequence-repair.sh, the repaired candidate with the
# extra walk marks (instrument-walk.py) on path (a): 4 no-change restarts, then 1 with --cpu-prof
# (the daemon and the Vitest child it forks). Splits the walk phase into runner start and per-file walk,
# and names why the own-walk record does not prove each walked file. Expects ~/in/b785w.tgz.
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
until [ -e ~/rp/DONE-REPAIR ]; do sleep 30; done
b=b785w
rm -rf "${HOME:?}/$b"; mkdir -p ~/$b; tar -xzf ~/in/$b.tgz -C ~/$b
(cd ~/$b && COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile >/dev/null && pnpm exec tsx src/harness/claude-code/build.ts >/dev/null)
cp ~/ship/verified-machine.ts ~/$b/verified-machine.ts
cp ~/ship/pools.json ~/.config/squeal/pools.json
(cd ~/$b && pnpm exec tsx verified-machine.ts ~/proj remove >> ~/rp/meta.txt 2>&1); rm -f ~/.config/squeal/pools.json
TOOL=$b bash ~/ship/restart.sh a-$b 4; TOOL=$b bash ~/ship/restart.sh a-$b-prof 1 prof
echo WALK-DONE > ~/rp/DONE-WALK
