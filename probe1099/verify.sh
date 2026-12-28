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
echo 'VERIFY_BUILD_DIFF'
git diff --stat
review_home=$(mktemp -d /tmp/review-squeal.XXXXXX)
env HOME="$review_home" XDG_RUNTIME_DIR="$review_home" TMPDIR="$review_home" node plugins/claude-code/dist/cli/squeal.mjs checks
env HOME="$review_home" XDG_RUNTIME_DIR="$review_home" TMPDIR="$review_home" node plugins/claude-code/dist/cli/squeal.mjs status --wait 60000 rust/crates/squeal-engine/src/listing/scratch.rs rust/crates/squeal-engine/src/assembly/learn.rs
env HOME="$review_home" XDG_RUNTIME_DIR="$review_home" TMPDIR="$review_home" node plugins/claude-code/dist/cli/squeal.mjs stop
