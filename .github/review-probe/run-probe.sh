#!/usr/bin/env bash
set -euo pipefail
export GIT_NO_REPLACE_OBJECTS=1
probe_dir="$RUNNER_TEMP/review-input"
result_dir="$RUNNER_TEMP/review-output"
mkdir -p "$probe_dir" "$result_dir" "$RUNNER_TEMP/rv"
cp .github/review-probe/* "$probe_dir/"
export TMPDIR="$RUNNER_TEMP/rv"
if [[ "$PART" == glob* ]]; then
  candidate=794e9e6c58
else
  candidate=8f81b8d8f5
fi
# Frozen source heads, no product patching. The probe scripts live outside them.
for label in base head legacy; do
  case "$label" in
    base) ref=53a04aa2f0 ;;
    head) ref=$candidate ;;
    legacy) ref=squeal--v0.2.0-beta.255 ;;
  esac
  if [[ "$label" == legacy && "$PART" != glob* ]]; then continue; fi
  git checkout --force "$ref"
  git rev-parse HEAD | tee "$result_dir/$label-sha"
  pnpm run build > "$result_dir/build-$label.log" 2>&1
  (cd rust && cargo build --locked -p squeal-cli) > "$result_dir/cargo-$label.log" 2>&1
  mkdir -p "$result_dir/$label"
  cp rust/target/debug/squeal "$result_dir/$label/squeal"
  cp -R plugins/claude-code/dist "$result_dir/$label/dist"
  ln -s "$GITHUB_WORKSPACE/node_modules" "$result_dir/$label/node_modules"
done
git checkout --force "$candidate"
mkdir -p "$result_dir/stable"
git archive squeal--v0.1.812 plugins/claude-code/dist plugins/codex-runtime/dist | tar -x -C "$result_dir/stable"
mv "$result_dir/stable/plugins/claude-code/dist" "$result_dir/stable/dist"
mv "$result_dir/stable/plugins/codex-runtime/dist" "$result_dir/stable/codex"
rm -rf "$result_dir/stable/plugins"
ln -s "$GITHUB_WORKSPACE/node_modules" "$result_dir/stable/node_modules"
pnpm run build > "$result_dir/build-final.log" 2>&1
# Run the independent comparison first, retain a failing result and do not retry it.
set +e
if [[ "$PART" == glob* ]]; then
  python3 -m venv "$result_dir/venv"
  "$result_dir/venv/bin/pip" install pytest==8.4.2 > "$result_dir/pytest-install.log" 2>&1
  python3 "$probe_dir/probe-globs.py" "$result_dir" "$GITHUB_WORKSPACE" > "$result_dir/probe.log" 2>&1
else
  python3 "$probe_dir/probe-hooks.py" "$result_dir" "$GITHUB_WORKSPACE" > "$result_dir/probe.log" 2>&1
fi
probe_exit=$?
set -e
echo "$probe_exit" > "$result_dir/probe-exit"
# Range-owned checks only, no full suite.
if [[ "$PART" == glob* ]]; then
  (cd rust && cargo clippy --locked -p squeal-ci --all-targets -- -D warnings) > "$result_dir/clippy.log" 2>&1
  (cd rust && cargo test --locked -p squeal-ci -- --nocapture --test-threads=1) > "$result_dir/tests.log" 2>&1
  SQUEAL_BIN="$GITHUB_WORKSPACE/rust/target/debug/squeal" pnpm exec vitest run test/contracts/cli/ci-glob.test.ts > "$result_dir/contract.log" 2>&1
  pnpm run lint > "$result_dir/lint.log" 2>&1
  pnpm run typecheck > "$result_dir/typecheck.log" 2>&1
  # Mutation: remove membership certification; the added black-box cases must fail.
  python3 - <<'PY'
from pathlib import Path
p=Path('rust/crates/squeal-ci/src/export/key.rs')
s=p.read_text();assert 'glob_listings(self.root, &c, &mut paths)?;' in s
p.write_text(s.replace('glob_listings(self.root, &c, &mut paths)?;', 'let _ = glob_listings;'))
PY
  (cd rust && cargo build --locked -p squeal-cli) > "$result_dir/mutation-build.log" 2>&1
  set +e
  SQUEAL_BIN="$GITHUB_WORKSPACE/rust/target/debug/squeal" pnpm exec vitest run test/contracts/cli/ci-glob.test.ts > "$result_dir/mutation.log" 2>&1
  mutation_exit=$?
  set -e
  test "$mutation_exit" -ne 0
else
  (cd rust && cargo clippy --locked -p squeal-cli -p squeal-daemon -p squeal-hooks -p squeal-status --all-targets -- -D warnings) > "$result_dir/clippy.log" 2>&1
  (cd rust && cargo test --locked -p squeal-cli --test cli daemon::subagents -- --nocapture --test-threads=1) > "$result_dir/tests.log" 2>&1
  (cd rust && cargo test --locked -p squeal-hooks -p squeal-status -- --test-threads=1) > "$result_dir/hooks-tests.log" 2>&1
  # Mutation: turn the Git recovery loop off; delivery tests must catch it.
  python3 - <<'PY'
from pathlib import Path
p=Path('rust/crates/squeal-daemon/src/scratch/git.rs')
s=p.read_text();needle='let peers = self.common.join("worktrees");';assert needle in s
p.write_text(s.replace(needle,'let peers = self.common.join("worktrees-mutation");'))
PY
  set +e
  (cd rust && cargo test --locked -p squeal-cli --test cli daemon::subagents::codex_child_hears_its_own_failure_once -- --nocapture --test-threads=1) > "$result_dir/mutation.log" 2>&1
  mutation_exit=$?
  set -e
  test "$mutation_exit" -ne 0
fi
echo "$mutation_exit" > "$result_dir/mutation-exit"
git restore rust
# Binary/data outputs are deliberately excluded from uploaded artifacts.
find "$result_dir" -type f \( -name '*.log' -o -name '*results.json' -o -name '*-exit' -o -name '*-sha' \) -maxdepth 1 -print
exit "$probe_exit"
