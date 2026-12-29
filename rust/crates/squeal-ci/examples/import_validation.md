# Borrowed CI bundle validation

Baseline: `81a980ababf218f78e4ca93ae2d75c2660a767ed`. The candidate moves the
existing structural checks into a crate-private borrowed validator. Both import
entry points call it before the unchanged import constraints. The public owned
`parse_bundle(Value)` still validates and returns the original value. No check,
error, output, schema, encoding, key or protocol is changed.

## Reproduce

The example and its fixture contain no unsafe code or allocation instrumentation.
Build the same harness against both revisions. From the candidate checkout:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
candidate=$(git rev-parse HEAD)
comparison=$(mktemp -d)
git worktree add --detach "$comparison/before" 81a980ababf218f78e4ca93ae2d75c2660a767ed
for file in examples/import_validation.rs tests/support/import_bundle.rs; do
  mkdir -p "$comparison/before/rust/crates/squeal-ci/$(dirname "$file")"
  git show "$candidate:rust/crates/squeal-ci/$file" > "$comparison/before/rust/crates/squeal-ci/$file"
done
(
  cd "$comparison/before/rust"
  CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR="$PWD/target" cargo build --locked --release -p squeal-ci --example import_validation
)
(
  cd rust
  CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR="$PWD/target" cargo build --locked --release -p squeal-ci --example import_validation
)
```

Run the two resulting binaries on the same isolated machine. The recorded runs
used our own disposable boat.dev `--no-env --no-snapshots` sandbox. Copy both
binaries and `import_validation_pair.py` there; name the binaries `baseline` and
`candidate`. Create private `private-home` and `private-tmp` directories. In that
directory on the sandbox:

```sh
HOME="$PWD/private-home" XDG_CACHE_HOME="$PWD/private-home/cache" TMPDIR="$PWD/private-tmp" \
  taskset -c 0 python3 import_validation_pair.py ./baseline ./candidate 7 > paired.csv
HOME="$PWD/private-home" XDG_CACHE_HOME="$PWD/private-home/cache" TMPDIR="$PWD/private-tmp" \
  taskset -c 1 python3 import_validation_pair.py ./baseline ./candidate 21 \
    --scales 1000:100 2550:1300 --modes valid dry parse > confirmation.csv
```

For a single public-path observation on either version:

```sh
./baseline 2550 1300 valid 1
./candidate 2550 1300 valid 1
./baseline 2550 1300 late 1
./candidate 2550 1300 late 1
```

The arguments are files, closure paths per file, condition and repetitions.
Each file has seventeen passing cases plus a passing file result. `valid` and
`dry` use public `transfer::import_results`, a fresh in-memory `ScratchStore`,
and no local re-keying. `early` rejects the format, `late` rejects final
`projectDiscovery`, and `carry`/`key` reject unchanged import constraints after
structural validation. `parse` is the unchanged owned API including caller
clone and drop, a negative control. Every invocation asserts exact errors,
result/closure counts, stored result count, and unchanged serialized input.

The behavioral tests additionally exercise both public import entry points,
real and dry modes, malformed sections, error precedence, no database writes or
directory creation on rejection, descriptors, project patterns, unknown
metadata, GitHub source metadata and an unpaired UTF-16 surrogate.

## Measurement limits

All timings are release `Instant` elapsed time for the operation, excluding
fixture construction, serialization, opening the scratch store and assertions.
They include dropping the baseline's validation clone. This is public production
import logic, not an end-to-end CLI benchmark: startup, JSON/gzip decoding,
disk/WAL/fsync, between-slice sleeps, environment matching and local re-keying
are excluded. The owned-parser control is a separate operation; do not subtract
or add it to import timings. The allocator is Rust's default System allocator,
not the CLI's jemalloc. No new allocation, cumulative-byte, peak-memory or RSS
measurement is claimed. The scout's allocation figures are not candidate data.

The sandbox was x86_64, AMD EPYC family 26/model 68, 8583.84 BogoMIPS, 4 vCPU,
8 GB. Each operation/binary is warmed once, then order alternates AB/BA per pair.
The two campaigns pin CPU 0 and CPU 1 respectively; comparisons stay within
each campaign. The first 30-second Boat API call timed out and was excluded in
full. The complete campaigns use an explicit 1200-second API timeout. No product
assertion failed. Wall-time variability is retained in the raw samples.

## Results

All times below are medians in milliseconds. A positive change is slower.
The first campaign has seven observations per version/condition/scale, 392
samples. Raw data: [paired.csv](import_validation/paired.csv).

| Files | Paths/file | Condition | Before ms | After ms | Change |
| ---: | ---: | --- | ---: | ---: | ---: |
| 0 | 0 | valid | 0.109163 | 0.096360 | -11.7% |
| 0 | 0 | dry | 0.088725 | 0.081031 | -8.7% |
| 0 | 0 | early | 0.008827 | 0.004328 | -51.0% |
| 0 | 0 | late | 0.008856 | 0.003837 | -56.7% |
| 0 | 0 | carry | 0.007313 | 0.005019 | -31.4% |
| 0 | 0 | key | 0.012884 | 0.013805 | +7.1% |
| 0 | 0 | parse | 0.006161 | 0.009488 | +54.0% |
| 10 | 10 | valid | 1.998030 | 1.870453 | -6.4% |
| 10 | 10 | dry | 2.073282 | 1.872627 | -9.7% |
| 10 | 10 | early | 0.101359 | 0.005270 | -94.8% |
| 10 | 10 | late | 0.100288 | 0.020769 | -79.3% |
| 10 | 10 | carry | 0.128720 | 0.027081 | -79.0% |
| 10 | 10 | key | 0.110736 | 0.024405 | -78.0% |
| 10 | 10 | parse | 0.096190 | 0.116999 | +21.6% |
| 1000 | 100 | valid | 256.902448 | 224.903251 | -12.5% |
| 1000 | 100 | dry | 297.895451 | 294.089996 | -1.3% |
| 1000 | 100 | early | 32.167152 | 0.008035 | -100.0% |
| 1000 | 100 | late | 32.139915 | 3.332234 | -89.6% |
| 1000 | 100 | carry | 24.330228 | 2.880220 | -88.2% |
| 1000 | 100 | key | 29.991064 | 3.054807 | -89.8% |
| 1000 | 100 | parse | 34.968195 | 48.739842 | +39.4% |
| 2550 | 1300 | valid | 2352.032104 | 1702.885954 | -27.6% |
| 2550 | 1300 | dry | 2018.556420 | 1397.853267 | -30.7% |
| 2550 | 1300 | early | 300.977811 | 0.006352 | -100.0% |
| 2550 | 1300 | late | 315.067993 | 21.687199 | -93.1% |
| 2550 | 1300 | carry | 312.384100 | 20.891688 | -93.3% |
| 2550 | 1300 | key | 322.418810 | 18.560023 | -94.2% |
| 2550 | 1300 | parse | 305.806346 | 307.247802 | +0.5% |

The unchanged parser control moved +39.4% at 1,000 files in the first campaign.
The empty key rejection (+7.1%) and empty/small parser controls (+54.0%/+21.6%)
also moved slower. These include microsecond operations; neither those nor the
noisy typical-scale changes establish a speedup or a regression by themselves.
The confirmation below retains the same operations with more pairs rather than
discarding the slower controls.

The confirmation has 21 observations per version/condition/scale, 252 samples.
Raw data: [confirmation.csv](import_validation/confirmation.csv).

| Files | Paths/file | Condition | Before ms | After ms | Change | Median paired change | Faster pairs |
| ---: | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 1000 | 100 | valid | 254.989119 | 225.732788 | -11.5% | -12.0% | 19/21 |
| 1000 | 100 | dry | 260.920313 | 240.597920 | -7.8% | -8.2% | 20/21 |
| 1000 | 100 | parse | 29.311028 | 29.590272 | +1.0% | +0.4% | 9/21 |
| 2550 | 1300 | valid | 1540.585894 | 1432.393176 | -7.0% | -13.3% | 17/21 |
| 2550 | 1300 | dry | 1403.578787 | 1050.417006 | -25.2% | -16.6% | 19/21 |
| 2550 | 1300 | parse | 187.080719 | 177.070409 | -5.4% | -8.2% | 15/21 |

The confirmed typical import saves 29.256 ms (11.5%) and is faster in 19/21
pairs; its unchanged owned-parser control moves +1.0%. The large import saves
108.193 ms by the medians (7.0%), with a median paired change of -13.3%.
Large dry import improves 25.2% by the medians. Large late rejection improves
315.068 to 21.687 ms (14.5x) in the seven-pair campaign; early, carry and
key-format rejection also improve substantially with the exact same errors.
The large parser control itself moves -5.4%, and wall-time outliers remain;
do not present the first campaign's 27.6% valid-import difference as a stable
universal gain. Neither campaign demonstrates a 10x valid-import improvement.

**Win: medium. Risk: low.** The accepted public path improves modestly and
rejected large bundles improve much more. One existing validation body is
shared without copying the input; all constraints and their order remain.
The main limitation is noisy synthetic in-memory timing and lack of an
end-to-end CLI/disk measurement, not a change to the acceptance contract.

## Verification

Final Rust validation uses this worktree's private `rust/target`,
`CARGO_BUILD_JOBS=1`, toolchain 1.100.1. The earlier shared-target gate job was
deliberately stopped after the warning about artifacts from another tree.
Only private-target final results count here.

```sh
cd rust
export PATH="$HOME/.cargo/bin:$PATH" CARGO_BUILD_JOBS=1 CARGO_TARGET_DIR="$PWD/target"
cargo fmt --check
cargo test --locked -p squeal-ci --test bundle_validation
cargo test --locked -p squeal-ci --test ci ci::transfer
cargo test --locked -p squeal-ci --test ci ci::contracts
cargo clippy --locked --all-targets -- -D warnings
```

Actual final results: all commands exited 0. `bundle_validation`: 3 passed;
`ci::transfer`: 11 passed (52 filtered); `ci::contracts`: 6 passed (57 filtered).
Workspace clippy with warnings denied passed, including this crate's example
and regression target. `cargo fmt --check` passed. `git diff --check` passed.
The private log records fresh `Compiling squeal-ci` and `Checking squeal-ci`
from this worktree; all test executables are under its private `target/debug`.
The new test names, all passing, are:

- `imports_keep_owned_parser_errors_and_reject_before_store_access`
- `import_constraints_still_follow_structural_validation`
- `owned_parser_preserves_metadata_and_import_leaves_input_unchanged`

The measurement sandbox was deleted after collecting both complete CSVs.

Squeal was queried with `checks` and `status --wait 60000` for the changed
source/test/example paths. It has no Rust coverage. The final path wait returned
exit 3 at revision 13: no selected verdict, 2,961 TypeScript test files unknown,
1,030 tests stale, and revision 13 not listed yet. An earlier path wait also
reported `remote wake not confirmed ... invalid data`. No affected Squeal pass
or full-suite pass is claimed. Rust evidence comes from the explicit gates
above. No full workspace test suite was run.


## Changed files

All paths are relative to `rust/crates/squeal-ci/`:

- `src/codec/bundle.rs`: extract the unchanged read-only checks.
- `src/codec/mod.rs`: crate-private re-export of the validator.
- `src/transfer/mod.rs`: borrow in public scratch import.
- `src/transfer/repository.rs`: borrow before repository access.
- `tests/bundle_validation.rs`: behavioral preservation tests.
- `tests/support/import_bundle.rs`: shared synthetic fixture.
- `examples/import_validation.rs`: safe public-path release harness.
- `examples/import_validation_pair.py`: alternating pair driver.
- `examples/import_validation.md`: commands, results and limits.
- `examples/import_validation/paired.csv`: all first-campaign samples.
- `examples/import_validation/confirmation.csv`: all confirmation samples.
