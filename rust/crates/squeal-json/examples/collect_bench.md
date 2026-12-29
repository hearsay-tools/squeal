# Object collection component measurement

`collect_bench.rs` exercises the public production `Object::from_iter` and compact writer.
It models Oxlint's `{key,config:null,linted:{path:true}}` cache document, with 37-byte
project-relative paths. `collect` measures only object collection and destruction.
`oxlint` includes collection, envelope construction, compact writing and destruction.
`numeric` collects descending canonical index keys. `unknown` uses a `from_fn`
iterator with no size bound. Duplicate-heavy cases repeat a fixed set of path keys.
`write` and `parse` use an already-collected document and expose construction's
allocator/layout effects on later operations. `write_control` and `parse_control`
prepare their inputs with the parser without first invoking the collector, to
measure the unchanged writer/parser independently of those effects.

Inputs and the control document are built before timing. Each driver validates its
output against the parser outside timing and asserts that `Object` remains the size
of its entries vector. Small cases batch repeated operations; CSV times are per
operation including output destruction. Seven samples alternate before/after order
on the same sandbox and pin each driver to CPU 0. Hashing stays randomly seeded.
These are release component measurements, not end-to-end `Cache::remember` or
daemon latency measurements. Provider lookups, backend writes and I/O are excluded.

The collector retains the original insert path up to 128 distinct keys, then uses
a temporary key-to-position map and the existing `from_unique` ordering. Promotion
uses actual cardinality rather than an iterator size hint, so a long stream of a
few repeated keys retains the small-object path. The temporary map is dropped
before ordering. No index is stored in the result. Array-index order, first named
key position and last duplicate value are preserved, including lone surrogates.

## Reproduce both versions

Run from the candidate's repository root. Rust 1.100.1 must already be installed.
The crate has no dependencies; neither release build needs a workspace binary.
The baseline is built from its actual source in a separate worktree. Both drivers
use the exact same candidate harness, compiled with the same compiler options.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_BUILD_JOBS=2
json_candidate=$PWD
json_baseline=$(mktemp -d /tmp/squeal-json-baseline.XXXXXX)
json_probe=$(mktemp -d /tmp/squeal-json-probe.XXXXXX)
git worktree add --detach "$json_baseline" 81a980ababf218f78e4ca93ae2d75c2660a767ed
cd "$json_candidate/rust"
CARGO_TARGET_DIR="$json_baseline/rust/target" cargo build --locked --release \
  --manifest-path "$json_baseline/rust/Cargo.toml" -p squeal-json
CARGO_TARGET_DIR="$json_candidate/rust/target" cargo build --locked --release -p squeal-json
rustc +1.100.1 --edition 2024 -O crates/squeal-json/examples/collect_bench.rs \
  --extern "squeal_json=$json_baseline/rust/target/release/libsqueal_json.rlib" \
  -o "$json_probe/before"
rustc +1.100.1 --edition 2024 -O crates/squeal-json/examples/collect_bench.rs \
  --extern "squeal_json=$json_candidate/rust/target/release/libsqueal_json.rlib" \
  -o "$json_probe/after"
cp crates/squeal-json/examples/collect_pair.py "$json_probe/"
boat new --no-env --no-snapshots --name json-collect-repro --json
# Set json_sandbox to the ID returned by that command.
boat push "$json_sandbox" "$json_probe" --to /tmp/json-collect --json
# Compare these digests with the local drivers before measuring.
sha256sum "$json_probe/before" "$json_probe/after"
boat exec "$json_sandbox" -- sha256sum /tmp/json-collect/before /tmp/json-collect/after
# Run this long command through the task's managed job facility.
boat exec --timeout 240 "$json_sandbox" -- sh -c \
  'python3 /tmp/json-collect/collect_pair.py /tmp/json-collect > /tmp/json-collect/results.csv'
# The CSV is in stdout of the JSON envelope; check stdoutTruncated is false.
boat exec "$json_sandbox" -- cat /tmp/json-collect/results.csv
boat delete "$json_sandbox" --yes
```

For a single direct public-path sample on the sandbox:
`taskset -c 0 /tmp/json-collect/before oxlint 20000` and the same command with `after`.
No install, store, network, secret, live checkout or external service is used by
either driver. Remove the temporary baseline worktree after building if desired.

## Measured candidate, 2026-12-29

Baseline: `81a980ababf218f78e4ca93ae2d75c2660a767ed`. Candidate: this collector.
Rust 1.100.1, Linux x86_64, dedicated four-vCPU sandbox, AMD EPYC family 26 /
model 2, 6290.54 BogoMIPS, CPU 0 affinity. Seven interleaved samples per cell,
812 raw samples total. Both driver digests were verified after upload. No fixed
frequency, allocation instrumentation or end-to-end daemon measurement. The
20k-path document is 900,062 bytes.

Final 20k-path build plus write is **334.043 ms to 6.019 ms (55.5x)**. Collection
alone is 323.582 ms to 5.009 ms (64.6x). An earlier seven-sample run of the same
product source measured 407.293 ms to 6.223 ms; absolute baseline times vary,
but the bulk improvement holds. The original source was measured before editing.

Costs remain visible: 129 distinct paths add 9.28 microseconds to build plus
write (36.1%); 256 paths are already 21.8% faster. Small build-plus-write cases
through 64 keys vary from 5.3% faster to 7.4% slower. Collection alone adds
about 2 ns for an empty object, 6 ns for one key, 28 ns for eight and 0.71 us
for 64; the 128-key sample is 6.03 us slower. Duplicate-heavy 20k-input streams
with 1/16/32/33 distinct keys stay within 2.3%; 128/129 distinct keys improve
3.1x/3.3x. The parent accepted a disclosed microsecond crossover cost on the
candidate; the threshold was raised from 32 to 128 after the first experiment.

Writing the just-collected large object costs 1.067 to 1.374 ms (+28.8%).
Parsing after collection costs 5.055 to 5.937 ms (+17.4%). Independent parsed-input
controls are 2.9% and 2.6% faster respectively. The difference is consistent with
construction changing allocator/cache layout; that mechanism is inferred, not
proven. A later write of a large collected object may therefore pay a few tenths
of a millisecond. The bulk end-to-end component measurement already includes a
write and still wins by hundreds of milliseconds. Writer and parser source are
unchanged. Temporary indexing clones keys and increases transient memory; no
heap or RSS improvement is claimed. Object size remains one Vec (24 bytes here).
No unsafe, dependencies, public type changes, number changes or encoding changes.

All table values are medians in milliseconds per operation. A speed ratio below
1 means slower. Distinct is the number of unique input keys.

| Operation | Inputs | Distinct | Before ms | After ms | Before/after |
| --- | ---: | ---: | ---: | ---: | ---: |
| collect | 0 | 0 | 0.000008137 | 0.000010039 | 0.811 |
| collect | 1 | 1 | 0.000037586 | 0.000043158 | 0.871 |
| collect | 3 | 3 | 0.000071275 | 0.000074729 | 0.954 |
| collect | 8 | 8 | 0.000270852 | 0.000298583 | 0.907 |
| collect | 16 | 16 | 0.000642933 | 0.000650102 | 0.989 |
| collect | 32 | 32 | 0.001819074 | 0.001918103 | 0.948 |
| collect | 33 | 33 | 0.001862814 | 0.002106665 | 0.884 |
| collect | 64 | 64 | 0.004950048 | 0.005656208 | 0.875 |
| collect | 127 | 127 | 0.018996907 | 0.018050304 | 1.052 |
| collect | 128 | 128 | 0.016802264 | 0.022832031 | 0.736 |
| collect | 129 | 129 | 0.017084208 | 0.029108827 | 0.587 |
| collect | 256 | 256 | 0.064005885 | 0.042650402 | 1.501 |
| collect | 1000 | 1000 | 0.818576000 | 0.222202000 | 3.684 |
| collect | 5000 | 5000 | 20.982696000 | 0.999667000 | 20.990 |
| collect | 20000 | 20000 | 323.581938000 | 5.008522000 | 64.606 |
| oxlint | 0 | 0 | 0.000189685 | 0.000199306 | 0.952 |
| oxlint | 1 | 1 | 0.000295381 | 0.000286604 | 1.031 |
| oxlint | 3 | 3 | 0.000509937 | 0.000507151 | 1.005 |
| oxlint | 8 | 8 | 0.000954541 | 0.001014966 | 0.940 |
| oxlint | 16 | 16 | 0.001851000 | 0.001809331 | 1.023 |
| oxlint | 32 | 32 | 0.003924550 | 0.003717226 | 1.056 |
| oxlint | 33 | 33 | 0.003955817 | 0.004078752 | 0.970 |
| oxlint | 64 | 64 | 0.008722196 | 0.009364048 | 0.931 |
| oxlint | 127 | 127 | 0.024642937 | 0.025699830 | 0.959 |
| oxlint | 128 | 128 | 0.023987750 | 0.026178111 | 0.916 |
| oxlint | 129 | 129 | 0.025699153 | 0.034980868 | 0.735 |
| oxlint | 256 | 256 | 0.080560825 | 0.063028687 | 1.278 |
| oxlint | 1000 | 1000 | 0.881260000 | 0.224016000 | 3.934 |
| oxlint | 5000 | 5000 | 20.513404000 | 1.248330000 | 16.433 |
| oxlint | 20000 | 20000 | 334.042639000 | 6.019266000 | 55.496 |
| numeric | 32 | 32 | 0.001743729 | 0.001689810 | 1.032 |
| numeric | 33 | 33 | 0.001783996 | 0.001742254 | 1.024 |
| numeric | 64 | 64 | 0.004779925 | 0.004636638 | 1.031 |
| numeric | 127 | 127 | 0.014615418 | 0.014200000 | 1.029 |
| numeric | 128 | 128 | 0.014561969 | 0.014132685 | 1.030 |
| numeric | 129 | 129 | 0.014105797 | 0.023108618 | 0.610 |
| numeric | 256 | 256 | 0.052353984 | 0.043406153 | 1.206 |
| numeric | 1000 | 1000 | 0.921311000 | 0.175593000 | 5.247 |
| numeric | 20000 | 20000 | 310.448175000 | 4.912498000 | 63.196 |
| unknown | 32 | 32 | 0.001713788 | 0.001833091 | 0.935 |
| unknown | 33 | 33 | 0.001904014 | 0.001854587 | 1.027 |
| unknown | 64 | 64 | 0.004722819 | 0.005071950 | 0.931 |
| unknown | 127 | 127 | 0.017622193 | 0.020943146 | 0.841 |
| unknown | 128 | 128 | 0.016965541 | 0.018901068 | 0.898 |
| unknown | 129 | 129 | 0.017420962 | 0.027713831 | 0.629 |
| unknown | 256 | 256 | 0.060447919 | 0.041700231 | 1.450 |
| unknown | 1000 | 1000 | 0.810474000 | 0.171597000 | 4.723 |
| unknown | 20000 | 20000 | 354.409279000 | 5.259480000 | 67.385 |
| collect | 20000 | 1 | 0.318928000 | 0.319609000 | 0.998 |
| collect | 20000 | 16 | 0.530535000 | 0.537546000 | 0.987 |
| collect | 20000 | 32 | 0.958646000 | 0.951255000 | 1.008 |
| collect | 20000 | 33 | 0.931496000 | 0.952677000 | 0.978 |
| collect | 20000 | 128 | 2.573706000 | 0.833719000 | 3.087 |
| collect | 20000 | 129 | 2.764392000 | 0.840128000 | 3.290 |
| write | 20000 | 20000 | 1.067039000 | 1.374230000 | 0.776 |
| parse | 20000 | 20000 | 5.055404000 | 5.937254000 | 0.851 |
| write_control | 20000 | 20000 | 1.346537000 | 1.307649000 | 1.030 |
| parse_control | 20000 | 20000 | 5.816466000 | 5.667452000 | 1.026 |

## Verification

From `rust/`, with `CARGO_BUILD_JOBS=1` and `CARGO_TARGET_DIR=$PWD/target`:

- `cargo clippy --locked --all-targets -- -D warnings`: passed across the workspace.
  The log freshly checks this worktree's `squeal-json` crate.
- `cargo test --locked -p squeal-json`: 25 unit tests and 2 number tests passed.
  The log freshly compiles this worktree's crate and names all three new tests:
  `collection_matches_insert_across_bulk_boundary`,
  `collection_uses_actual_entries_not_iterator_upper_bound`, and
  `collection_stops_at_first_none`.
- `cargo fmt --check` and `git diff --check`: passed.

The final gates use a private debug target because a shared Cargo target can
reuse another worktree's binary. No shared-target pass is needed as evidence.
The first Clippy run caught a constant assertion in the benchmark harness;
its debug-build guard was corrected before the passing private run.
Squeal has no Rust closure for these paths. Its path status is reported in the
task result, including unknown unrelated checks and an engine admission error.
