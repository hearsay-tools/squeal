#!/usr/bin/env bash
# setup.sh <commit> <side>...: Node, pnpm, uv, Claude Code once; for each side its own HOME, clone and install, from the published places
set -euo pipefail
IN=$(cd "$(dirname "$0")" && pwd); C=$1; shift; cd /home/user
step() { echo "[$(date -u +%T)] $*"; }
mkdir -p n uvbin; curl --retry 6 --retry-all-errors -fsSL https://nodejs.org/dist/v26.13.0/node-v26.13.0-linux-x64.tar.xz | tar xJ --strip-components=1 -C n
PATH=/home/user/n/bin:$PATH npm install --global --no-audit --no-fund pnpm@12.15.0 @anthropic-ai/claude-code@2.1.355
curl --retry 6 --retry-all-errors -LsSf https://astral.sh/uv/0.12.2/install.sh | env UV_INSTALL_DIR=/home/user/n/bin UV_NO_MODIFY_PATH=1 sh
UV_PYTHON_INSTALL_DIR=/home/user/python n/bin/uv python install 3.10 3.13
step tools ready
for s in "$@"; do
  mkdir -p $s/home $s/run $s/out $s/tmp; chmod 700 $s/run; chmod 1777 $s/tmp; . "$IN/env.sh" $s
  clean git config --global user.email t@example.com; clean git config --global user.name t
  clean git clone -q https://github.com/hearsay-tools/squeal.git /home/user/$s/w
  ( cd $s/w; clean git checkout -q "$C"; clean pnpm install --frozen-lockfile 2>&1 | tail -n 2
    clean python3 -I "$IN/config.py"; clean git commit -qam "measured settings"; clean git log -2 --format='%h %s'; clean git status --short )
  step "clone $s ready"
  [ "$s" = P ] && continue
  { clean sh -c 'set -e; curl --retry 6 --retry-all-errors -fsSL https://raw.githubusercontent.com/hearsay-tools/squeal/squeal--v0.1.812/install.sh | sh'
    [ $s = S ] || clean sh -c 'curl --retry 6 --retry-all-errors -fsSL https://raw.githubusercontent.com/hearsay-tools/squeal/squeal--v0.2.0-beta.238/install.sh | sh -s -- --prerelease --version 0.2.0-beta.238 --claude-code --yes'
  } > $s/out/install.log 2>&1 || { tail -n 40 $s/out/install.log; exit 1; }
  v=$(cd $s/w && clean squeal --version); step "$s: $v"
  case $s:$v in S:*0.1.812*|B:*0.2.0-beta.238*) ;; *) echo "wrong version"; exit 1;; esac
  [ ! -e $s/w/.git/squeal ] || { echo "a store is there before the start"; exit 1; }
done
{ lscpu | grep -E '^(Model name|CPU family|Model|CPU\(s\)|BogoMIPS):'; grep MemTotal /proc/meminfo; df -h / /home/user; dd if=/dev/zero of=/home/user/dsync bs=4k count=200 oflag=dsync 2>&1 | tail -n 1; } | tee /home/user/machine.txt
step SETUP-DONE
