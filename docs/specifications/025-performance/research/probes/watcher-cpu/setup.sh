#!/usr/bin/env bash
# Throwaway: prepares the sandbox (Node 26.13.0, pnpm, this repository as one commit, Squeal plugin copy).
set -euxo pipefail
export NVM_DIR=$HOME/.nvm; . $NVM_DIR/nvm.sh
nvm install 26.13.0 >/dev/null
nvm use 26.13.0
corepack enable || npm i -g corepack
cd $HOME
rm -rf repo && mkdir repo && tar xzf in/repo.tgz -C repo
cd repo
git init -q -b main
git config --global user.email probe@example.invalid; git config --global user.name probe
git add -A >/dev/null && git commit -qm base
COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile
mkdir -p $HOME/plugin && cp -r plugins/claude-code/. $HOME/plugin/
node $HOME/plugin/dist/cli/squeal.mjs --version
echo SETUP-DONE
