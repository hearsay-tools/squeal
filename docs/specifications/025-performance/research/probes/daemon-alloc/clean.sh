#!/usr/bin/env bash
# Throwaway (sandbox only): stops this sandbox's chains and lives and removes their worktrees and outputs.
for p in $(pgrep -f 'probe/(chain2|life2)\.sh'); do kill $p; done; sleep 1
for p in $(pgrep -f "squeal-[a-z0-9+]*\.mjs (daemon|store-process)"); do kill $p; done; sleep 3
cd /home/user && for w in wt-*; do [ -d "$w" ] && { git -C repo worktree remove --force "$w" 2>/dev/null; rm -rf "/home/user/$w"; }; done
git -C repo worktree prune; git -C repo branch | grep -o 'wt-[a-z0-9]*' | xargs -r git -C repo branch -D >/dev/null
rm -rf p/out/l* p/out/life-l* p/out/r[0-9]* p/out/life-r*
pgrep -af 'squeal-' | head -3; ls p/out
