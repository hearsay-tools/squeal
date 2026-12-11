#!/bin/sh
# Throwaway: builds system, jemalloc and mimalloc variants and samples idle RSS.
set -eu
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
T=${TMPDIR:-/tmp}/sq032-alloc-probe
for f in system jemalloc mimalloc; do
  feat=""; [ "$f" = system ] || feat="--features $f"
  start=$(date +%s.%N)
  # shellcheck disable=SC2086
  nice -n 19 cargo build -q --release -j 2 --target-dir "$T/$f" $feat
  end=$(date +%s.%N)
  bin="$T/$f/release/alloc-probe"
  echo "build $f: $(echo "$end - $start" | bc) s, binary $(stat -c %s "$bin") bytes"
done
"$T/system/release/alloc-probe"
MALLOC_TRIM_THRESHOLD_=0 PROBE_LABEL="(trim_threshold=0)" "$T/system/release/alloc-probe"
"$T/jemalloc/release/alloc-probe"
_RJEM_MALLOC_CONF=background_thread:true PROBE_LABEL="(bg)" "$T/jemalloc/release/alloc-probe"
_RJEM_MALLOC_CONF=background_thread:true,dirty_decay_ms:1000 PROBE_LABEL="(bg,decay1s)" "$T/jemalloc/release/alloc-probe"
"$T/mimalloc/release/alloc-probe"
MIMALLOC_PURGE_DELAY=0 PROBE_LABEL="(purge0)" "$T/mimalloc/release/alloc-probe"
PROBE_COLLECT_AT=5 PROBE_LABEL="(collect@5s)" "$T/system/release/alloc-probe"
PROBE_COLLECT_AT=5 PROBE_LABEL="(collect@5s)" "$T/jemalloc/release/alloc-probe"
PROBE_COLLECT_AT=5 PROBE_LABEL="(collect@5s)" "$T/mimalloc/release/alloc-probe"
PROBE_WORKER_COLLECT=1 PROBE_LABEL="(worker-collect)" "$T/mimalloc/release/alloc-probe"
PROBE_WORKER_COLLECT=1 PROBE_LABEL="(worker-collect)" "$T/jemalloc/release/alloc-probe"
for v in system jemalloc mimalloc; do PROBE_KEEP=0 PROBE_LABEL="(keep-none)" "$T/$v/release/alloc-probe"; done
PROBE_KEEP=0 _RJEM_MALLOC_CONF=background_thread:true PROBE_LABEL="(keep-none,bg)" "$T/jemalloc/release/alloc-probe"
PROBE_KEEP=0 PROBE_WORKER_COLLECT=1 PROBE_LABEL="(keep-none,worker-collect)" "$T/mimalloc/release/alloc-probe"
