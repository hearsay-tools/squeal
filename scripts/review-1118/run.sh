#!/bin/bash
set +e
set -u
mkdir -p "$RUNNER_TEMP/review" rust/target/tmp
out="$RUNNER_TEMP/review"
base=74a51c0c0450392fbb136c9b4233013f9968fa13
head=f8bd6a75bdc388e1b9ad0f5cd6c4805be0e56eea
restore() {
  git archive "$1" rust | tar -x
  printf '\nmod review_1118;\n' >> rust/crates/squeal-daemon/src/inventory/tests/mirror.rs
  if [ "$1" = "$head" ]; then printf 'mod review_handover;\n' >> rust/crates/squeal-daemon/src/inventory/tests/mirror.rs; fi
  cat >> rust/crates/squeal-daemon/src/service/cleaner/removal.rs <<'RUST'
#[cfg(test)] pub(crate) fn review_remove_keys(tx: &Transaction<'_>, id: &str) -> Result<bool> { rows(tx, Main, "test_file_keys", id) }
RUST
  cat >> rust/crates/squeal-daemon/src/writer/database.rs <<'RUST'
#[cfg(test)] pub(super) fn review_complete(tx: &Transaction<'_>) -> rusqlite::Result<()> { complete_lazy(tx, StoreKind::Main) }
RUST
  cat >> rust/crates/squeal-daemon/src/writer/mod.rs <<'RUST'
#[cfg(test)] pub(crate) fn review_complete(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> { database::review_complete(tx) }
RUST
}
case "$1" in
oracle)
 restore "$head"
 printf 'mod review_result_oracle;\n' >> rust/crates/squeal-daemon/src/inventory/tests/mirror.rs
 cat scripts/review-1118/result-helpers.rs >> rust/crates/squeal-daemon/src/results/mod.rs
 REVIEW_ORACLE_EVENTS="$out/oracle-events.jsonl" timeout 1800 cargo test --manifest-path rust/Cargo.toml --locked -j 6 -p squeal-daemon --features dev-harness --lib review_result_oracle_1000 -- --nocapture --test-threads=1 > "$out/oracle-head.log" 2>&1
 echo "oracle head exit=$?" | tee "$out/oracle-exits.txt"; tail -n 22 "$out/oracle-head.log"
 python3 scripts/review-1118/result-oracle.py "$out/oracle-events.jsonl" | tee "$out/oracle-summary.txt"
 echo "oracle independent fold exit=${PIPESTATUS[0]}" | tee -a "$out/oracle-exits.txt"
 ;;

repair|stream-complete|ownership)
 restore "$head"
 timeout 1200 cargo test --manifest-path rust/Cargo.toml --locked -j 6 -p squeal-daemon --features dev-harness --lib review_handover_ -- --nocapture --test-threads=1 > "$out/repair-head.log" 2>&1
 echo "repair head exit=$?"; tail -n 35 "$out/repair-head.log"
 [ "$1" = ownership ] && export REVIEW_REPAIR_MUTATION=donor-key,donor-owner,unbound-hint,early-batch
 [ "$1" = stream-complete ] && export REVIEW_REPAIR_MUTATION=stream-complete
 python3 scripts/review-1118/repair-mutations.py "$out" | tee "$out/repair-mutations.txt"
 ;;

authors)
  restore "$head"
  timeout 1200 cargo test --manifest-path rust/Cargo.toml --locked -j 6 -p squeal-daemon --features dev-harness --lib inventory::tests:: -- --skip review_ --nocapture --test-threads=1 > "$out/authors-head.log" 2>&1
  echo "authors head exit=$?"; tail -n 16 "$out/authors-head.log"
  timeout 600 pnpm run build > "$out/build-realpath.log" 2>&1
  echo "build realpath exit=$?"; tail -n 6 "$out/build-realpath.log"
  git diff --exit-code -- plugins > "$out/bundle-drift.log"
  echo "bundle drift exit=$?"
  ;;

checks)
  # The exact candidate, without the disposable probe edits.
  git worktree add --detach "$out/exact" "$head"
  cd "$out/exact"
  ln -s "$GITHUB_WORKSPACE/node_modules" node_modules
  for check in lint typecheck build; do
    timeout 600 pnpm run "$check" > "$out/$check.log" 2>&1
    echo "pnpm $check exit=$?"; tail -n 8 "$out/$check.log"
  done
  timeout 600 cargo fmt --manifest-path rust/Cargo.toml --check > "$out/fmt.log" 2>&1
  echo "fmt exit=$?"; tail -n 6 "$out/fmt.log"
  CARGO_TARGET_DIR="$GITHUB_WORKSPACE/rust/target" timeout 1200 cargo clippy --manifest-path rust/Cargo.toml --locked -j 6 --features squeal-daemon/dev-harness --all-targets -- -D warnings > "$out/clippy.log" 2>&1
  echo "clippy exit=$?"; tail -n 8 "$out/clippy.log"
  git status --short
  ;;

random)
 mkdir -p "$out/stable"
 git archive squeal--v0.1.812 plugins/claude-code | tar -x -C "$out/stable"
 ln -s "$PWD/node_modules" "$out/stable/plugins/claude-code/node_modules"
  for side in base head; do
    rev=$head; [ "$side" = base ] && rev=$base
    restore "$rev"
    timeout 1800 node scripts/review-1118/e2e.mjs "$out/squeal-$side" "$out/stable/plugins/claude-code" "$out" "$side" mixed-random > "$out/random-$side.log" 2>&1
    echo "random $side exit=$?"
    tail -n 10 "$out/random-$side.log"
  done
  python3 scripts/review-1118/compare.py "$out" | tee "$out/compare.txt"
  ;;
guards|cold-key)
  restore "$head"
  timeout 1200 cargo test --manifest-path rust/Cargo.toml --locked -j 6 -p squeal-daemon --features dev-harness --lib review_guards -- --nocapture --test-threads=1 > "$out/guards-head.log" 2>&1
  echo "guards head exit=$?"; tail -n 22 "$out/guards-head.log"
  [ "$1" = cold-key ] && export REVIEW_MUTATION=cold-key
  python3 scripts/review-1118/mutations.py "$out" | tee "$out/mutations.txt"
  ;;
e2e|hint)
  for side in base head; do
    rev=$head; [ "$side" = base ] && rev=$base
    restore "$rev"
    timeout 1200 cargo build --manifest-path rust/Cargo.toml --locked -j 6 -p squeal-cli > "$out/build-$side.log" 2>&1
    echo "build $side exit=$?"; tail -n 4 "$out/build-$side.log"
    cp rust/target/debug/squeal "$out/squeal-$side"
  done
  mkdir -p "$out/stable"
  git archive squeal--v0.1.812 plugins/claude-code | tar -x -C "$out/stable"
  ln -s "$PWD/node_modules" "$out/stable/plugins/claude-code/node_modules"
  for side in base head; do
    timeout 1800 node scripts/review-1118/e2e.mjs "$out/squeal-$side" "$out/stable/plugins/claude-code" "$out" "$side" "$1" > "$out/e2e-$side.log" 2>&1
    echo "e2e $side exit=$?"; tail -n 22 "$out/e2e-$side.log"
  done
  ;;
esac
exit 0
