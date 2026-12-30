#!/usr/bin/env bash
set -euo pipefail
export GIT_NO_REPLACE_OBJECTS=1
probe_dir="$RUNNER_TEMP/review-input"
result_dir="$RUNNER_TEMP/review-output"
mkdir -p "$probe_dir" "$result_dir/head" "$RUNNER_TEMP/rv"
cp .github/review-probe/* "$probe_dir/"
export TMPDIR="$RUNNER_TEMP/rv"
git checkout --force 135f0662275649de088e62ac24d158726349521e
git rev-parse HEAD > "$result_dir/head-sha"
pnpm run build > "$result_dir/build.log" 2>&1
git diff --exit-code > "$result_dir/build-clean.log"
(cd rust && cargo build --locked -p squeal-cli) > "$result_dir/cargo.log" 2>&1
cp rust/target/debug/squeal "$result_dir/head/squeal"
cp -R plugins/claude-code/dist "$result_dir/head/dist"
ln -s "$GITHUB_WORKSPACE/node_modules" "$result_dir/head/node_modules"
(cd rust && cargo test --locked -p squeal-daemon --features dev-harness --lib a_guest_omission_is_recorded -- --nocapture --test-threads=1) > "$result_dir/row-1160-omission.log" 2>&1
(cd rust && cargo test --locked -p squeal-store --test not_run -- --nocapture --test-threads=1) > "$result_dir/row-1160-store.log" 2>&1
pnpm exec vitest run test/runners/vitest/computed-only.test.ts > "$result_dir/row-1160-runner.log" 2>&1
(cd rust && cargo fmt --check && cargo clippy --locked --features squeal-daemon/dev-harness -p squeal-cli -p squeal-engine -p squeal-daemon -p squeal-status --all-targets -- -D warnings) > "$result_dir/clippy.log" 2>&1
