#!/bin/bash
set -u
export GIT_NO_REPLACE_OBJECTS=1
git rev-parse HEAD
git status --porcelain
for action in 'pnpm install --frozen-lockfile' 'pnpm run lint' 'pnpm run typecheck' 'pnpm run build'; do
  echo "VERIFY_COMMAND $action"
  bash -c "$action"
  echo "VERIFY_EXIT $?"
done
git status --porcelain
git diff --stat
cd rust
cargo fmt --check
cargo clippy --locked -j 4 -p squeal-engine --all-targets -- -D warnings
