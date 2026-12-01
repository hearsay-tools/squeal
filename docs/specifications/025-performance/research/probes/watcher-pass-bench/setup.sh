#!/usr/bin/env bash
# Throwaway: prepares the boat.dev sandbox for watcher-pass-bench
# (Node 26.13.0, pnpm, this repository at e3f1a841c4 as one commit, both plugin bundles).
set -euxo pipefail
export NVM_DIR=$HOME/.nvm
. "$NVM_DIR/nvm.sh"
nvm install 26.13.0 >/dev/null
nvm use 26.13.0
corepack enable || npm i -g corepack
cd "$HOME"
mkdir -p "$HOME/p"
{
  echo "hostname: $(hostname)"
  echo "kernel: $(uname -a)"
  echo "nproc: $(nproc)"
  echo "clk_tck: $(getconf CLK_TCK)"
  echo "mem_total: $(grep -m1 MemTotal /proc/meminfo)"
  grep -m1 -E '^(model name|cpu family|model|stepping|bogomips)' /proc/cpuinfo || true
  grep -E '^(model name|cpu family|model|bogomips)\s*:' /proc/cpuinfo | head -n 8
  echo "inotify_max_user_watches: $(cat /proc/sys/fs/inotify/max_user_watches)"
} > "$HOME/p/machine.txt"
rm -rf repo && mkdir repo && tar xzf in/repo.tgz -C repo
cd repo
git init -q -b main
git config --global user.email probe@example.invalid
git config --global user.name probe
git add -A >/dev/null && git commit -qm base
COREPACK_ENABLE_DOWNLOAD_PROMPT=0 pnpm install --frozen-lockfile
echo "plugin-733: $(node "$HOME/plugin-733/dist/cli/squeal.mjs" --version)"
echo "plugin-735: $(node "$HOME/plugin-735/dist/cli/squeal.mjs" --version)"
echo "tracked_files: $(git ls-files | wc -l)"
echo "tracked_dirs: $(git ls-files | xargs -r dirname | sort -u | wc -l)"
echo SETUP-DONE
