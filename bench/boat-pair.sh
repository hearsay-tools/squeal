#!/usr/bin/env bash
# Remote entry only. Publish the terminal marker last, including on build failure.
set -euo pipefail
umask 077
export GIT_NO_REPLACE_OBJECTS=1
mkdir -p results
trap 'rc=$?; if ((rc)); then echo "pair exited $rc; see run.log" >> results/PARTIAL; fi; touch results/FINISHED' EXIT
trap 'exit 143' TERM HUP INT
export PATH="$HOME/.cargo/bin:$PATH"
if [[ $(node -v) != v26.13.0 ]]; then
  arch=x64
  if [[ $(uname -m) == aarch64 ]]; then arch=arm64; fi
  file=node-v26.13.0-linux-$arch.tar.xz
  curl -fsSLO "https://nodejs.org/dist/v26.13.0/$file"
  curl -fsSL https://nodejs.org/dist/v26.13.0/SHASUMS256.txt | grep "  $file$" | sha256sum -c -
  tar xf "$file"
  trap 'exit 143' TERM HUP INT
export PATH="$PWD/${file%.tar.xz}/bin:$PATH"
fi
[[ $(node -v) == v26.13.0 ]]
if ! command -v rustup >/dev/null; then
  curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
fi
rustup toolchain install 1.100.1 --profile minimal
node bench/run-all.mjs "$@"
