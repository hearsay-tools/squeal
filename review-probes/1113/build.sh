#!/bin/bash
set -eu
mkdir -p probe-binaries
cargo +1.100.1 test --manifest-path rust/Cargo.toml --locked -j 6 -p squeal-daemon --features dev-harness --lib --test store_and_engine --no-run --message-format=json > build.jsonl
python3 - <<'PY'
import json,shutil
for row in map(json.loads,open('build.jsonl')):
    if row.get('reason')=='compiler-artifact' and row.get('executable') and row['target']['name'] in ['squeal_daemon','store_and_engine']:
        shutil.copy2(row['executable'],'probe-binaries/head-'+row['target']['name'])
PY
