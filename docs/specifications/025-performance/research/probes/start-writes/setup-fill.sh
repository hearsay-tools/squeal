#!/usr/bin/env bash
# Throwaway (start-writes probe): sandbox setup, then one full run to fill the store.
# Expects ~/in/proj.tgz = Squeal at the probed commit (git archive). The project's own committed
# Claude Code bundle fills the store; the instrumented build comes later (~/b).
set -u
export NVM_DIR=$HOME/.nvm
[ -s "$NVM_DIR/nvm.sh" ] || curl -fsSL https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.3/install.sh | bash >/dev/null
source "$NVM_DIR/nvm.sh"; nvm install 26.13.0 >/dev/null; nvm use 26.13.0 >/dev/null
corepack enable >/dev/null 2>&1 || npm i -g corepack >/dev/null
command -v sqlite3 >/dev/null || sudo apt-get install -y sqlite3 >/dev/null
rm -rf ~/proj; mkdir -p ~/proj; tar -xzf ~/in/proj.tgz -C ~/proj
cd ~/proj && git init -q -b main && git add -A && git -c user.email=probe@example.invalid -c user.name=probe commit -qm probe \
  && git remote add origin https://example.invalid/squeal-probe.git
(cd ~/proj && COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile >/dev/null)
node -v; nproc; grep -m1 bogomips /proc/cpuinfo
echo SETUP-DONE
SQ="node $HOME/proj/plugins/claude-code/dist/cli/squeal.mjs"
mkdir -p ~/.config/squeal ~/rp
cd ~/proj; date -u +%FT%TZ; s=$(date +%s)
$SQ start
$SQ run --all --wait > ~/fullrun.out 2>&1; echo "run exit=$?"
echo "full run $(( $(date +%s) - s )) s"
$SQ status > ~/fullrun.status 2>&1
$SQ stop
echo FULLRUN-DONE
