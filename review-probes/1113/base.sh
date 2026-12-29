#!/bin/bash
set -eu
git restore --source=1fc85e09a4 --worktree rust
cp review-probes/1113/wrong-pass.rs rust/crates/squeal-daemon/tests/journal/review_1113.rs
printf '\nmod review_1113;\n' >> rust/crates/squeal-daemon/tests/journal/mod.rs
cargo +1.100.1 test --manifest-path rust/Cargo.toml --locked -j 6 -p squeal-daemon --features dev-harness --test store_and_engine --no-run --message-format=json > base-build.jsonl
python3 - <<'PY'
import json,shutil
for row in map(json.loads,open('base-build.jsonl')):
    if row.get('reason')=='compiler-artifact' and row.get('executable') and row['target']['name']=='store_and_engine':
        shutil.copy2(row['executable'],'probe-binaries/base-store_and_engine')
PY
