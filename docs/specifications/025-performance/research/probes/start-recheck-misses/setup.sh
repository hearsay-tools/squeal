#!/usr/bin/env bash
# Throwaway (start-recheck-misses probe): project and tool checkouts on the sandbox.
set -eu
exec > ~/setup.log 2>&1
source ~/.nvm/nvm.sh
nvm install 26.13.0 >/dev/null
nvm use 26.13.0
node -v
P=~/src/docs/specifications/025-performance/research/probes/start-recheck-misses
# the project: the same tree as a fresh one-commit repository
rm -rf ~/proj && mkdir ~/proj && cp -a ~/src/. ~/proj/ && rm -rf ~/proj/docs/specifications/025-performance/research/probes/start-recheck-misses
cd ~/proj && git init -q && git add -A && git -c user.name=probe -c user.email=probe@example.invalid commit -qm probe && git remote add origin https://example.invalid/squeal-probe.git
corepack enable 2>/dev/null || true
pnpm install --frozen-lockfile
# the tool: the same tree with the probe's dump
rm -rf ~/tool && mkdir ~/tool && cp -a ~/src/. ~/tool/
cd ~/tool && python3 $P/instrument.py $P/miss-dump.ts
pnpm install --frozen-lockfile
pnpm run typecheck
pnpm run build
ls -la plugins/claude-code/dist/cli/squeal.mjs
grep -c "SQUEAL_MISS_DUMP" plugins/claude-code/dist/cli/squeal.mjs
echo SETUP-DONE
