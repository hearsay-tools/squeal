#!/usr/bin/env bash
# Throwaway (sandbox only): ends the scenario chain and its lives (not the seed), stops their
# daemons, removes their worktrees and outputs, keeps the seeded stores. Then runs chain.sh "$@".
. /home/user/probe/denv.sh
pkill -f "probe/(after-seed|chain|life|multi|boot|remote-boot)\.sh" ; pkill -f "probe/prof.mjs"; sleep 1
for w in /home/user/wt-*; do [ -d "$w" ] || continue
  d=$(daemon_pid $w); (cd $w && timeout 60 $S stop > /dev/null 2>&1); [ -n "$d" ] && kill $d 2>/dev/null
  git -C $R worktree remove --force $w; git -C $R branch -q -D $(basename $w) 2>/dev/null
done
pkill -f "squeal-[a-z0-9+]*\.mjs (daemon|run) /home/user/wt-" 2>/dev/null
cd $P/out && ls | grep -v -E '^seed' | xargs -r rm -rf
cd /home/user && exec bash $PR/chain.sh "$@"
