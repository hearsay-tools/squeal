#!/usr/bin/env bash
# Rust setup inside the common boat-remote.sh deadline and exit recorder.
set -euo pipefail
umask 077
export GIT_NO_REPLACE_OBJECTS=1
export PATH="$HOME/.cargo/bin:$PATH"
if [[ $(node -v) != v26.13.0 ]]; then
  arch=x64
  if [[ $(uname -m) == aarch64 ]]; then arch=arm64; fi
  file=node-v26.13.0-linux-$arch.tar.xz
  curl -fsSLO "https://nodejs.org/dist/v26.13.0/$file"
  curl -fsSL https://nodejs.org/dist/v26.13.0/SHASUMS256.txt | grep "  $file$" | sha256sum -c -
  tar xf "$file"
  export PATH="$PWD/${file%.tar.xz}/bin:$PATH"
fi
[[ $(node -v) == v26.13.0 ]]
if ! command -v rustup >/dev/null; then
  curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
fi
rustup toolchain install 1.100.1 --profile minimal --no-self-update
node bench/run-all.mjs "$@"
