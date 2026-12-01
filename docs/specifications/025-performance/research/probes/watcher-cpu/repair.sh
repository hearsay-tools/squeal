#!/usr/bin/env bash
# Throwaway (sandbox A, after the daemon stopped itself at 60 idle minutes and the offline install
# failed against the probe's own XDG cache): reinstall with the default cache, keep daemons up for
# 10 h (daemon.idleExitMinutes, unusedExitMinutes in this copy's squeal.config.json, on main and b100).
set -eu
source /home/user/probe/env.sh
cd $R
git checkout -q -- . ; git checkout -q main
env -u XDG_CACHE_HOME -u XDG_CONFIG_HOME -u XDG_STATE_HOME -u XDG_RUNTIME_DIR pnpm install --frozen-lockfile --offline > $P/repair-install.log 2>&1
node -e 'const f="squeal.config.json";const c=JSON.parse(require("fs").readFileSync(f,"utf8"));c.daemon={...(c.daemon??{}),idleExitMinutes:600,unusedExitMinutes:600};require("fs").writeFileSync(f,JSON.stringify(c,null,2)+"\n")'
git commit -qam "probe: keep daemons up"
git checkout -q b100 && git merge -q --no-edit main && git checkout -q main
git diff --stat main b100 | tail -1
echo REPAIR-DONE
