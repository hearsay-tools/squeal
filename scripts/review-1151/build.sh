#!/usr/bin/env bash
set +e
set -u
export GIT_NO_REPLACE_OBJECTS=1
mkdir -p "$PROBE_RESULTS" "$TMPDIR"
git rev-parse HEAD > "$PROBE_RESULTS/probe-head.txt"
git diff  d44dd9ec57956eaa658be87d3d977d047ca33cfd -- rust/crates/squeal-engine/src rust/crates/squeal-daemon/src rust/crates/squeal-keys/src > "$PROBE_RESULTS/product-diff.txt"
cd rust
cargo test --locked -p squeal-daemon --test review_1151 --no-run --message-format=json > "$PROBE_RESULTS/build.jsonl" 2> "$PROBE_RESULTS/build.log"
rc=$?
echo "$rc" > "$PROBE_RESULTS/build.exit"
python3 - "$PROBE_RESULTS/build.jsonl" "$PROBE_RESULTS/driver" <<'PY'
import json,shutil,sys
for line in open(sys.argv[1]):
    row=json.loads(line)
    if row.get('reason')=='compiler-artifact' and row['target']['name']=='review_1151' and row.get('executable'):
        shutil.copy2(row['executable'],sys.argv[2])
PY
cargo test --locked -p squeal-daemon --features dev-harness --lib large_writes_use_the_main_writers_cache_and_memory_temp_store -- --nocapture > "$PROBE_RESULTS/writer.log" 2>&1
echo "$?" > "$PROBE_RESULTS/writer.exit"
cargo test --locked -p squeal-keys --test vectors packages -- --nocapture > "$PROBE_RESULTS/packages.log" 2>&1
echo "$?" > "$PROBE_RESULTS/packages.exit"
cargo test --locked -p squeal-daemon --features dev-harness --test store_and_engine registration::later::carry:: -- --ignored --nocapture --test-threads=1 > "$PROBE_RESULTS/siblings.log" 2>&1
echo "$?" > "$PROBE_RESULTS/siblings.exit"
test -x "$PROBE_RESULTS/driver"
