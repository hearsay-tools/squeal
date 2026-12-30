#!/usr/bin/env bash
# The part of boat-run.sh that runs in the sandbox: installs the pinned Node and pnpm, then runs the check.
# Usage: boat-sandbox.sh <commit> <sha256 of the archive> <stable version> [store <trees>]
set -euo pipefail
cd "$HOME/bc"
trap 'rc=$?; echo "$rc" >FINISHED.tmp; mv FINISHED.tmp FINISHED' EXIT
# A failure up to the check itself says nothing about the beta: exit 3, not started.
prepare() {
  set -e
  local node pnpm name
  node=$(sed -n "s/^NODE = '\([0-9.]*\)'.*/\1/p" harness/inputs.py)
  pnpm=$(sed -n "s/^PNPM = '\([0-9.]*\)'.*/\1/p" harness/common.py)
  name=node-v$node-linux-x64
  {
    grep -m1 'model name' /proc/cpuinfo
    grep -m1 bogomips /proc/cpuinfo
    echo "processors $(nproc), $(free -m | awk '/^Mem/ { print $2 }') MB"
    uname -r
    python3 --version
    git --version
    dd if=/dev/zero of=dsync bs=4k count=100 oflag=dsync 2>&1 | tail -n 1
  } >machine.txt
  rm -f dsync
  curl -fsS --retry 5 --retry-all-errors "https://nodejs.org/dist/v$node/$name.tar.xz" -o "$name.tar.xz"
  curl -fsS --retry 5 --retry-all-errors "https://nodejs.org/dist/v$node/SHASUMS256.txt" | grep " $name.tar.xz\$" | sha256sum -c -
  tar xJf "$name.tar.xz"
  mv "$name" node
  PATH=$PWD/node/bin:$PATH npm install --global --no-audit --no-fund "pnpm@$pnpm"
  python3 -c 'import sys, zoneinfo; assert sys.version_info >= (3, 12); zoneinfo.ZoneInfo("Europe/Warsaw")'
}
(prepare) || exit 3
STORE=()
if [ "${4:-}" = store ]; then
  STORE=(--store "$HOME/beta-store" --trees "${5:-3}")
fi
rc=0
python3 -u harness/check.py run --local --package package --commit "$1" --archive-sha256 "$2" --stable "$3" "${STORE[@]}" \
  --node-bin "$PWD/node/bin" --work "$PWD/w" || rc=$?
exit "$rc"
