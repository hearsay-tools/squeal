#!/bin/sh
# Throwaway (031 boat-api-and-live). The steps of Squeal's NODE_SCRIPT
# (src/core/runner-host/remote/providers/bootstrap/node.ts at 0d03c4e5b6), timed:
# download the nodejs.org .tar.xz, check SHASUMS256, extract under ~/.local/node-v$V.
set -eu
V=$1
D=$HOME/.local/node-v$V
s=$(date +%s.%N)
A=$(uname -m); case $A in x86_64) A=x64;; aarch64) A=arm64;; esac
F=node-v$V-linux-$A.tar.xz
W=$(mktemp -d); cd "$W"
curl -fsSLO "https://nodejs.org/dist/v$V/$F"
d=$(date +%s.%N)
curl -fsSL "https://nodejs.org/dist/v$V/SHASUMS256.txt" | grep " $F\$" | sha256sum -c - >/dev/null
mkdir -p "$D"; tar -xJf "$F" -C "$D" --strip-components=1
cd /; rm -rf "$W"
e=$(date +%s.%N)
echo "node $V: download $(echo "$d - $s" | bc) s, check+extract $(echo "$e - $d" | bc) s, total $(echo "$e - $s" | bc) s, runs: $("$D/bin/node" -v)"
