#!/usr/bin/env bash
# Throwaway (sandbox only): waits for the running chain2.sh to end, summarizes its lives
# (collect2.sh), stops leftover daemons and removes worktrees (outputs kept), then runs
# chain2.sh "$@" with its output in chain2-next.out. WAITFOR and NEXT name other files.
cd /home/user
until grep -q CHAIN-DONE ${WAITFOR:-chain2.out} 2>/dev/null; do sleep 30; done
bash probe/collect2.sh > collect.out 2>&1
for p in $(pgrep -f "squeal-[a-z0-9+]*\.mjs (daemon|store-process)"); do kill $p; done; sleep 3
for w in wt-*; do [ -d "$w" ] && { git -C repo worktree remove --force "$w" 2>/dev/null; rm -rf "/home/user/$w"; }; done
git -C repo worktree prune
exec bash probe/chain2.sh "$@" > ${NEXT:-chain2-next.out} 2>&1
