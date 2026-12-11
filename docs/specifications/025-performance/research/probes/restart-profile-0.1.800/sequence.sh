#!/usr/bin/env bash
# Throwaway (restart-profile-0.1.800 probe): the whole measurement, started detached on the sandbox.
# Fills the store once (0.1.793), then for each release in turn (0.1.793, then 0.1.800): path (a) local,
# (b0) dormant without a listing, (b1) dormant with the listing; 8 no-change restarts each, then one restart
# with store snapshots for diff-store.sh. As ../restart-profile-after/sequence.sh.
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
mkdir -p ~/rp ~/.config/squeal
[ -s ~/proj/.git/squeal/store.sqlite ] || bash ~/ship/fullrun.sh > ~/rp/fullrun.txt 2>&1
(cd ~/proj && node ~/b793/plugins/claude-code/dist/cli/squeal.mjs stop >/dev/null 2>&1); sleep 5
for b in b793 b800; do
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
for p in a b0 b1; do for b in b793 b800; do bash ~/ship/diff-store.sh ~/rp/$p-$b-snap/snap-before-1 ~/rp/$p-$b-snap/snap-after-1 > ~/rp/$p-$b-storediff.txt 2>&1; done; done
for p in a b0 b1; do for b in b793 b800; do node ~/ship/marks.mjs --skip-first ~/rp/$p-$b > ~/rp/$p-$b-marks.txt 2>&1; done; done
node ~/ship/w800.mjs ~/rp/a-b793 ~/rp/a-b800 ~/rp/b0-b793 ~/rp/b0-b800 ~/rp/b1-b793 ~/rp/b1-b800 > ~/rp/w800.txt 2>&1
node ~/ship/lock.mjs ~/rp/b1-b793 ~/rp/b1-b800 > ~/rp/lock-timeline.txt 2>&1
echo SEQUENCE-DONE > ~/rp/DONE
