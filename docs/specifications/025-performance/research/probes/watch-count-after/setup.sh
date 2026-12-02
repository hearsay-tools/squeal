#!/usr/bin/env bash
# Throwaway, on the sandbox only: Node 26.13.0 and 22.19.0 through nvm, this repository (the candidate's
# tree, git archive of abe5eb0d53) as one commit on main with pnpm install, and the two plugin bundles
# pushed to /home/user/plugin-bef (tag squeal--v0.1.735) and /home/user/plugin-aft (the candidate's
# committed plugins/claude-code, 0.1.736), each patched by patch.mjs into squeal-wc<tag>.mjs.
set -euxo pipefail
export NVM_DIR=$HOME/.nvm
[ -s $NVM_DIR/nvm.sh ] || { curl -fsSo /tmp/nvm.sh https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.3/install.sh && PROFILE=/dev/null bash /tmp/nvm.sh; }
. $NVM_DIR/nvm.sh
nvm install 22.19.0 >/dev/null; nvm install 26.13.0 >/dev/null; nvm use 26.13.0
corepack enable || npm i -g corepack
cd $HOME
rm -rf repo && mkdir repo && tar xzf in/repo.tgz -C repo
cd repo
git init -q -b main
git config --global user.email probe@example.invalid; git config --global user.name probe
git add -A >/dev/null && git commit -qm base
COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile
for t in bef aft; do node /home/user/wca/patch.mjs /home/user/plugin-$t/dist/cli $t; node /home/user/plugin-$t/dist/cli/squeal-wc$t.mjs --version; done
sysctl fs.inotify
echo SETUP-DONE
