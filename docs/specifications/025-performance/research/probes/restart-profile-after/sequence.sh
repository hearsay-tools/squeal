#!/usr/bin/env bash
# Throwaway (restart-profile-after probe): the whole measurement, started detached on the sandbox.
# Fills the store once (0.1.784), then for each build in turn: path (a) local, (b0) dormant without
# a listing, (b1) dormant with the listing; 8 no-change restarts each, then one restart with store
# snapshots for diff-store.sh.
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
mkdir -p ~/rp ~/.config/squeal
[ -s ~/proj/.git/squeal/store.sqlite ] || bash ~/ship/fullrun.sh > ~/rp/fullrun.txt 2>&1
(cd ~/proj && node ~/b784/plugins/claude-code/dist/cli/squeal.mjs stop >/dev/null 2>&1); sleep 5
for b in b784 b785; do
  cp ~/ship/verified-machine.ts ~/$b/verified-machine.ts
  # (a) no pools.json, no verified-machine row
  if [ -f ~/.config/squeal/pools.json ]; then
    (cd ~/$b && pnpm exec tsx verified-machine.ts ~/proj remove >> ~/rp/meta.txt 2>&1); rm -f ~/.config/squeal/pools.json
  fi
  TOOL=$b bash ~/ship/restart.sh a-$b 8; TOOL=$b bash ~/ship/restart.sh a-$b-snap 1 snap
  # (b0) the dormant stack, no verified machine, so no listing
  cp ~/ship/pools.json ~/.config/squeal/pools.json
  TOOL=$b bash ~/ship/restart.sh b0-$b 8; TOOL=$b bash ~/ship/restart.sh b0-$b-snap 1 snap
  # (b1) the dormant stack with the verified-machine row, so the dormant listing runs
  (cd ~/$b && pnpm exec tsx verified-machine.ts ~/proj >> ~/rp/meta.txt 2>&1)
  TOOL=$b bash ~/ship/restart.sh b1-$b 8; TOOL=$b bash ~/ship/restart.sh b1-$b-snap 1 snap
done
rm -f ~/.config/squeal/pools.json
for p in a b0 b1; do for b in b784 b785; do bash ~/ship/diff-store.sh ~/rp/$p-$b-snap/snap-before-1 ~/rp/$p-$b-snap/snap-after-1 > ~/rp/$p-$b-storediff.txt 2>&1; done; done
node ~/ship/marks.mjs --skip-first ~/rp/a-b784 ~/rp/a-b785 ~/rp/b0-b784 ~/rp/b0-b785 ~/rp/b1-b784 ~/rp/b1-b785 > ~/rp/marks.txt 2>&1
echo SEQUENCE-DONE > ~/rp/DONE
