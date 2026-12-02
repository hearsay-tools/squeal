#!/usr/bin/env bash
# Throwaway (sandbox only): setup, seed, then chain.sh "$@", detached from one call.
sudo sysctl -w fs.inotify.max_user_watches=501369 >/dev/null
mkdir -p /home/user/p/out
bash /home/user/probe/setup.sh > /home/user/setup.log 2>&1
(cd /home/user/plugin/dist/cli && . /home/user/probe/denv.sh && node $PR/patch.mjs squeal.mjs instr)
bash /home/user/probe/seed.sh > /home/user/p/out/seed.out 2>&1 &
exec bash /home/user/probe/after-seed.sh "$@"
