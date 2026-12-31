set -euo pipefail
project=1c4034343015b754f5892789f8f02141aeeb48ca
git fetch --depth=1 origin "$project" "refs/squeal/$project:refs/squeal/$project"
git show "refs/squeal/$project:squeal-results.json.gz" > "$TMPDIR/data.gz"
git init -q "$TMPDIR/p"
git -C "$TMPDIR/p" fetch -q --depth=1 "$PWD" "$project"
git -C "$TMPDIR/p" checkout -q --detach "$project"
(cd "$TMPDIR/p" && pnpm install --frozen-lockfile --ignore-scripts)
export K1313_ROOT="$TMPDIR/p" K1313_IN="$TMPDIR/in.json" K1313_N=8
python3 bench/independent/prep.py "$TMPDIR/data.gz" "$K1313_ROOT" "$K1313_IN"
for side in base head; do
  export CARGO_TARGET_DIR="$TMPDIR/$side.target"
  sha=$H; if [ "$side" = base ]; then sha=$B; fi
  echo "$side $sha"
  mkdir "$TMPDIR/$side"
  git archive "$sha" | tar x -C "$TMPDIR/$side"
  dir="$TMPDIR/$side/rust/crates/squeal-engine/src/keying"
  cp bench/independent/bench1313.rs "$dir/"
  sed -i '/^mod reads;$/a #[cfg(test)]\nmod bench1313;' "$dir/mod.rs"
  (cd "$TMPDIR/$side/rust" && rustup toolchain install && cargo test --release --locked -p squeal-engine --lib --no-run --message-format=json > "$TMPDIR/built")
  bin=$(jq -r 'select(.executable != null and .target.name == "squeal_engine") | .executable' "$TMPDIR/built" | tail -1)
  cp "$bin" "$TMPDIR/$side.bin"
  sha256sum "$TMPDIR/$side.bin"
done
python3 -u bench/independent/peak.py
