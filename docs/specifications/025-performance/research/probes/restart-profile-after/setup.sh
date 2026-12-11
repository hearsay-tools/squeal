#!/usr/bin/env bash
# Throwaway (restart-profile-after probe): sandbox setup. Expects ~/in/{proj,b784,b785}.tgz:
# proj = Squeal at 6dcc3038ae (the project, as in ../restart-profile), b784 and b785 = the two builds'
# sources (squeal--v0.1.784 and cand/0.1.785) with instrument.py already applied.
set -eu
export NVM_DIR=$HOME/.nvm
[ -s "$NVM_DIR/nvm.sh" ] || curl -fsSL https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.3/install.sh | bash
source "$NVM_DIR/nvm.sh"; nvm install 26.13.0 >/dev/null; nvm use 26.13.0 >/dev/null
corepack enable >/dev/null 2>&1 || npm i -g corepack >/dev/null
command -v sqlite3 >/dev/null || sudo apt-get install -y sqlite3 >/dev/null
for d in proj b784 b785; do rm -rf "${HOME:?}/$d"; mkdir -p ~/$d; tar -xzf ~/in/$d.tgz -C ~/$d; done
cd ~/proj && git init -q -b main && git add -A && git -c user.email=probe@example.invalid -c user.name=probe commit -qm probe \
  && git remote add origin https://example.invalid/squeal-probe.git
(cd ~/proj && COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile >/dev/null)
for b in b784 b785; do (cd ~/$b && COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile >/dev/null && pnpm exec tsx src/harness/claude-code/build.ts >/dev/null && grep -c start-mark plugins/claude-code/dist/cli/squeal.mjs); done
node -v; nproc; grep -m1 bogomips /proc/cpuinfo; grep -m1 "model name" /proc/cpuinfo
cd /tmp && s=$(date +%s%N); dd if=/dev/zero of=/tmp/dsync.bin bs=4k count=200 oflag=dsync 2>&1 | tail -1; rm -f /tmp/dsync.bin
echo SETUP-DONE
