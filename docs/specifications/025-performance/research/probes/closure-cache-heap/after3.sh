#!/usr/bin/env bash
# Throwaway (sandbox only): the change of plan at 13:40Z. Lets chain3.sh finish the first pair
# (a1r, a1c: 0.1.737 vs d93bbe9768), stops it as it starts its next life, removes that life, unpacks
# and patches /home/user/in/plugin-cand2.tgz (8b7b4aa636), then runs chain4.sh "$@".
cd /home/user
until grep -q 'start a2c' boot.out 2>/dev/null; do sleep 5; done
pkill -f 'probe/chain3\.sh'; pkill -f 'probe/life2\.sh a2c'; sleep 1
pkill -f 'pnpm install'; for p in $(pgrep -f "squeal-[a-z0-9+]*\.mjs (daemon|store-process)"); do kill $p; done; sleep 5
git -C repo worktree remove --force /home/user/wt-a2c 2>/dev/null; rm -rf /home/user/wt-a2c p/out/a2c p/out/life-a2c.out
git -C repo worktree prune; git -C repo branch -D wt-a2c >/dev/null 2>&1
rm -rf plugin-cand2 && mkdir -p plugin-cand2 && tar xzf in/plugin-cand2.tgz -C plugin-cand2 --strip-components=2
(. probe/denv2.sh; cd plugin-cand2/dist/cli && node $PR/patch2.mjs squeal.mjs gc && node squeal.mjs --version)
echo "$(date -u +%FT%TZ) first set stopped after a1c; second set starts"
exec bash probe/chain4.sh "$@"
