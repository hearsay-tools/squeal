#!/usr/bin/env bash
# Throwaway: Node 26.13.0, the bench's 500-file project (gen-project.mjs), 3 worktrees.
set -euxo pipefail
export NVM_DIR=$HOME/.nvm; . $NVM_DIR/nvm.sh
nvm install 26.13.0; nvm use 26.13.0
export COREPACK_ENABLE_DOWNLOAD_PROMPT=0
cd $HOME; rm -rf proj && mkdir proj
node b/bench/gen-project.mjs proj/wt0 500
cd proj/wt0
pnpm install --silent
git init -q -b main; git config user.email bench@example.invalid; git config user.name bench
git add -A; git commit -qm template
for w in 1 2; do git worktree add -q -b wt$w ../wt$w; cp -a node_modules ../wt$w/node_modules; done
node $HOME/b/plugin/dist/cli/squeal.mjs --version
echo SETUP-DONE
