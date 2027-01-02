#!/usr/bin/env bash
# Every version of a run in one folder, with their names in versions.txt. Usage: packages.sh <run.json> <new folder>
# A commit that was never built is built here, as rust-release.yml builds the Linux package. It is kept for three
# days as the artifact `built-<commit>`, so the next run of the same commit takes that one.
set -euo pipefail
export GIT_NO_REPLACE_OBJECTS=1
RUN=$1 TO=$2
HERE=$(cd "$(dirname "$0")" && pwd)
T=x86_64-unknown-linux-musl
mkdir "$TO" "$TO.built"

build() {
  local commit=$1 line=$TO.line
  git fetch -q --depth 1 origin "$commit"
  if [ -d "$line" ]; then git -C "$line" checkout -qf "$commit"; else git worktree add -q --detach "$line" "$commit"; fi
  command -v musl-gcc >/dev/null || { sudo apt-get update -qq && sudo apt-get install -yqq musl-tools >/dev/null; }
  (
    cd "$line"
    corepack enable
    pnpm install --frozen-lockfile >/dev/null
    export RUSTFLAGS="-C target-feature=+crt-static" CC_x86_64_unknown_linux_musl=musl-gcc CARGO_INCREMENTAL=0
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc
    cd rust
    rustup toolchain install >/dev/null 2>&1 && rustup target add "$T" >/dev/null 2>&1
    cargo build --locked -q --release --target "$T" -p squeal-cli
    cd ..
    pnpm exec tsx scripts/package-rust-bundle.ts --target "$T" --binary "rust/target/$T/release/squeal" \
      --out "$TO.built/$commit" --version "$(node -p 'require("./package.json").version')" --commit "$commit"
  )
}

kept() { # an earlier run's package of this commit
  local id
  id=$(gh api "repos/{owner}/{repo}/actions/artifacts?name=built-$1" --jq '[.artifacts[] | select(.expired | not)][0].workflow_run.id // empty')
  [ -n "$id" ] && gh run download "$id" -n "built-$1" -D "$TO.built/$1"
}

while read -r arm tag; do
  rc=0
  "$HERE/../beta-check/load/package.sh" "$tag" "$TO/$arm" || rc=$?
  if [ "$rc" = 9 ]; then
    [ -d "$TO.built/$tag" ] || kept "$tag" || build "$tag"
    mkdir "$TO/$arm"
    tar xzf "$TO.built/$tag/squeal-linux-x64.tar.gz" -C "$TO/$arm"
  elif [ "$rc" != 0 ]; then
    exit "$rc"
  fi
  "$TO/$arm/bin/squeal" --version
  echo "$arm $tag" | tee -a "$TO/versions.txt"
done < <(node "$HERE/jobs.mjs" "$RUN" arms)
