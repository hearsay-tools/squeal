set -eu
name=an_end_reads_again_when_an_edit_is_recorded_during_it
for rev in "$head" "$base"; do
 git restore --source="$rev" -- rust/crates rust/Cargo.lock package.json plugins/claude-code/dist
 (cd rust; cargo test --locked -p squeal-daemon --features dev-harness --lib --no-run --message-format=json > "$TMPDIR/built")
 bin=$(jq -r 'select(.executable != null and .target.name == "squeal_daemon") | .executable' "$TMPDIR/built" | tail -1)
 echo "=== $rev"; pass=0
 for trial in $(seq 1 40);do
  echo "$rev $trial"
  if (cd rust/crates/squeal-daemon; "$bin" "$name" --ignored --test-threads=1) > "$TMPDIR/results" 2>&1 && grep -q '1 passed;' "$TMPDIR/results";then pass=$((pass+1));else cat "$TMPDIR/results";fi
 done
 echo "REPEAT $rev $pass / 40"
done
