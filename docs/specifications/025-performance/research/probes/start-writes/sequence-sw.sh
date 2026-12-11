#!/usr/bin/env bash
# Throwaway (start-writes probe): the whole measurement after setup-fill.sh and setup-builds.sh.
# 1. (b1) dormant with listing, ~/b: 8 restarts (marks, statement stats of deferredStart's commit, lock traces).
# 2. The clean store as every (b1) restart finds it, copied; the write variants on copies of it (variants.ts).
# 3. (b1) with ~/bp (serve-first, estimate only): 6 restarts.
# 4. Clients at `serving`: 3 restarts each of ~/b and ~/bp (last: a named wait may change the store).
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
mkdir -p ~/rp ~/.config/squeal ~/clean
(cd ~/proj && node ~/b/plugins/claude-code/dist/cli/squeal.mjs stop >/dev/null 2>&1); sleep 5
cp ~/ship/pools.json ~/.config/squeal/pools.json
(cd ~/b && pnpm exec tsx verified-machine.ts ~/proj >> ~/rp/meta.txt 2>&1)
TOOL=b bash ~/ship/restart-sw.sh b1-b 8
# the store as the next (b1) restart finds it
sqlite3 ~/proj/.git/squeal/store.sqlite "PRAGMA wal_checkpoint(TRUNCATE);" > ~/rp/checkpoint.txt 2>&1
cp ~/proj/.git/squeal/store.sqlite ~/clean/store.sqlite
ls -la ~/clean >> ~/rp/checkpoint.txt
cd ~/b
pnpm exec tsx sw/variants.ts ~/clean/store.sqlite sink ~/swc --stats >> ~/rp/variants.jsonl 2>> ~/rp/variants.err
for round in 1 2 3 4 5; do
  for v in sink set set-marker-once row-update sink-nomarker sink-noborn sink-notrig sink-noidx; do
    pnpm exec tsx sw/variants.ts ~/clean/store.sqlite $v ~/swc >> ~/rp/variants.jsonl 2>> ~/rp/variants.err
  done
done
pnpm exec tsx sw/variants.ts ~/clean/store.sqlite sink ~/swc --stats >> ~/rp/variants.jsonl 2>> ~/rp/variants.err
TOOL=bp bash ~/ship/restart-sw.sh b1-bp 6
TOOL=b bash ~/ship/restart-sw.sh b1-b-clients 3 clients
TOOL=bp bash ~/ship/restart-sw.sh b1-bp-clients 3 clients
node ~/ship/marks.mjs --skip-first ~/rp/b1-b ~/rp/b1-bp > ~/rp/marks.txt 2>&1
echo SEQUENCE-DONE > ~/rp/DONE
