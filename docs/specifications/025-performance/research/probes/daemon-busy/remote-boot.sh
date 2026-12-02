#!/usr/bin/env bash
# Throwaway (sandbox only): as boot.sh, with the fake ssh remote first on PATH for every step.
sudo sysctl -w fs.inotify.max_user_watches=501369 >/dev/null
mkdir -p /home/user/p/out /home/user/p/xdg/config/squeal
bash /home/user/probe/setup.sh > /home/user/setup.log 2>&1
export NVM_DIR=$HOME/.nvm; . $NVM_DIR/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
bash /home/user/probe/fake-ssh.sh /home/user/repo /home/user/wt-r1 > /home/user/p/out/remote-json.txt 2>&1
export PATH=/home/user/p/fake/bin:$PATH
(cd /home/user/plugin/dist/cli && node /home/user/probe/patch.mjs squeal.mjs instr)
bash /home/user/probe/seed.sh > /home/user/p/out/seed.out 2>&1 &
exec bash /home/user/probe/after-seed.sh "$@"
