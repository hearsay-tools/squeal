#!/usr/bin/env bash
# Throwaway (restart-profile-after probe): the repaired candidate (23c64bcb38, review 0.1.785 B1),
# measured after sequence.sh on the same sandbox and store: path (a), then (b1), 8 restarts each,
# then one restart with store snapshots per path. Expects ~/in/b785r.tgz (sources with instrument.py applied).
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
until [ -e ~/rp/DONE ]; do sleep 30; done
b=b785r
rm -rf "${HOME:?}/$b"; mkdir -p ~/$b; tar -xzf ~/in/$b.tgz -C ~/$b
(cd ~/$b && COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile >/dev/null && pnpm exec tsx src/harness/claude-code/build.ts >/dev/null)
cp ~/ship/verified-machine.ts ~/$b/verified-machine.ts
# (a): drop the verified-machine row sequence.sh left (it needs pools.json to name the key), then pools.json
cp ~/ship/pools.json ~/.config/squeal/pools.json
(cd ~/$b && pnpm exec tsx verified-machine.ts ~/proj remove >> ~/rp/meta.txt 2>&1); rm -f ~/.config/squeal/pools.json
TOOL=$b bash ~/ship/restart.sh a-$b 8; TOOL=$b bash ~/ship/restart.sh a-$b-snap 1 snap
# (b1)
cp ~/ship/pools.json ~/.config/squeal/pools.json
(cd ~/$b && pnpm exec tsx verified-machine.ts ~/proj >> ~/rp/meta.txt 2>&1)
TOOL=$b bash ~/ship/restart.sh b1-$b 8; TOOL=$b bash ~/ship/restart.sh b1-$b-snap 1 snap
rm -f ~/.config/squeal/pools.json
for p in a b1; do bash ~/ship/diff-store.sh ~/rp/$p-$b-snap/snap-before-1 ~/rp/$p-$b-snap/snap-after-1 > ~/rp/$p-$b-storediff.txt 2>&1; done
node ~/ship/marks.mjs --skip-first ~/rp/a-b784 ~/rp/a-b785 ~/rp/a-b785r ~/rp/b0-b784 ~/rp/b0-b785 ~/rp/b1-b784 ~/rp/b1-b785 ~/rp/b1-b785r > ~/rp/marks-all.txt 2>&1
echo REPAIR-DONE > ~/rp/DONE-REPAIR
