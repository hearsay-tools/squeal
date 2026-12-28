#!/bin/bash
set -euo pipefail
side=$1
cd code
mkdir -p review-logs
# The binary is built from the unmodified pinned source.
(cd rust && cargo build --locked --release -j 4 -p squeal-cli) > review-logs/build-rust.log 2>&1
cp ../probes/review-probes/model.rs rust/crates/squeal-scheduler/tests/review_1109_model.rs
(cd rust && cargo test --locked -j 4 -p squeal-scheduler --test review_1109_model -- --nocapture) 2>&1 | tee review-logs/model.log
# Remove the injected test before recording candidate checks.
rm rust/crates/squeal-scheduler/tests/review_1109_model.rs
if [[ $side == head ]]; then
  (cd rust && cargo fmt --all -- --check && cargo clippy --locked -j 4 -p squeal-scheduler -p squeal-engine --all-targets -- -D warnings) > review-logs/rust-lint.log 2>&1
  (cd rust && cargo test --locked -j 4 -p squeal-scheduler --test backlog_cancellation --test early --test aside --test cut_rests --test second --test requested_choice --test requested_group --test runs --test plan --test lanes --test many --test kept_edits --test names) 2>&1 | tee review-logs/scheduler.log
  for nodever in 26.13.0 22.19.0; do
    if [[ $nodever == 22.19.0 ]]; then
      curl -fsSL https://nodejs.org/dist/v22.19.0/node-v22.19.0-linux-x64.tar.xz -o /tmp/floor.tar.xz
      tar -xJf /tmp/floor.tar.xz -C /tmp
      runner_node=/tmp/node-v22.19.0-linux-x64/bin/node
    else
      runner_node=$(command -v node)
    fi
    (cd rust && SQUEAL_NODE=$runner_node cargo test --locked -j 4 -p squeal-engine --test assembly -- --include-ignored --test-threads=2 discovery::early_cut:: discovery::cut_aside:: discovery::cut_wait:: discovery::busy_yield:: discovery::edit:: discovery::second_edit:: beside_hung:: walks_again::long::) 2>&1 | tee review-logs/engine-$nodever.log
  done
fi
git diff --exit-code
