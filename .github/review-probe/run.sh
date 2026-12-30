#!/usr/bin/env bash
set -euo pipefail
export GIT_NO_REPLACE_OBJECTS=1
probe_dir="$RUNNER_TEMP/review-input"
result_dir="$RUNNER_TEMP/review-output"
mkdir -p "$probe_dir" "$result_dir" "$RUNNER_TEMP/rv"
cp .github/review-probe/* "$probe_dir/"
export TMPDIR="$RUNNER_TEMP/rv"
for label in base head legacy; do
  case "$label" in
    base) ref=53a04aa2f0 ;;
    head) ref=fc9fb680f7 ;;
    legacy) ref=squeal--v0.2.0-beta.255 ;;
  esac
  if [[ "$label" == legacy && "$PART" == cost* ]]; then continue; fi
  git checkout --force "$ref"
  git rev-parse HEAD > "$result_dir/$label-sha"
  pnpm run build > "$result_dir/build-$label.log" 2>&1
  (cd rust && cargo build --locked -p squeal-cli) > "$result_dir/cargo-$label.log" 2>&1
  mkdir -p "$result_dir/$label"
  cp rust/target/debug/squeal "$result_dir/$label/squeal"
  cp -R plugins/claude-code/dist "$result_dir/$label/dist"
  ln -s "$GITHUB_WORKSPACE/node_modules" "$result_dir/$label/node_modules"
done
git checkout --force fc9fb680f7
mkdir -p "$result_dir/stable"
git archive squeal--v0.1.812 plugins/claude-code/dist | tar -x -C "$result_dir/stable"
mv "$result_dir/stable/plugins/claude-code/dist" "$result_dir/stable/dist"
rm -rf "$result_dir/stable/plugins"
ln -s "$GITHUB_WORKSPACE/node_modules" "$result_dir/stable/node_modules"
python3 -m venv "$result_dir/venv"
"$result_dir/venv/bin/pip" install pytest==8.4.2 > "$result_dir/pytest-install.log" 2>&1
set +e
python3 "$probe_dir/runtime.py" "$result_dir" "$GITHUB_WORKSPACE" > "$result_dir/probe.log" 2>&1
probe_exit=$?
set -e
echo "$probe_exit" > "$result_dir/probe-exit"
if [[ "$PART" != cost* ]]; then
  pnpm run build > "$result_dir/build-final.log" 2>&1
  cp "$result_dir/head/squeal" rust/target/debug/squeal
  (cd rust && cargo test --locked -p squeal-cli --test cli run::runtime_files -- --include-ignored --nocapture --test-threads=1) > "$result_dir/row-tests.log" 2>&1
  (cd rust && cargo test --locked -p squeal-engine runtime -- --nocapture --test-threads=1) > "$result_dir/engine-tests.log" 2>&1
  (cd rust && cargo clippy --locked -p squeal-cli -p squeal-engine -p squeal-daemon -p squeal-status --all-targets -- -D warnings) > "$result_dir/clippy.log" 2>&1
  pnpm run lint > "$result_dir/lint.log" 2>&1
  pnpm run typecheck > "$result_dir/typecheck.log" 2>&1
fi
exit "$probe_exit"
