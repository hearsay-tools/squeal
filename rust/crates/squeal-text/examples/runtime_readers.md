# Runtime reader rendering probe

This calls the public production `runtime_files_lines` function, including
grouping, deduplication, suffix rendering and output allocation. Inputs are
synthetic. The probe constructs inputs outside its timer, warms the function
once, then measures calls including output equality checks and deallocation.
It is a release microbenchmark, not a CLI latency measurement.

Build the same probe against both sources from the repository root:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_BUILD_JOBS=2
mkdir -p /tmp/squeal-runtime-before
git archive 81a980abab | tar -x -C /tmp/squeal-runtime-before
mkdir -p /tmp/squeal-runtime-before/rust/crates/squeal-text/examples
cp rust/crates/squeal-text/examples/runtime_readers.rs /tmp/squeal-runtime-before/rust/crates/squeal-text/examples/
(cd /tmp/squeal-runtime-before/rust && cargo build --locked --release -p squeal-text --example runtime_readers)
(cd rust && cargo build --locked --release -p squeal-text --example runtime_readers)
```

Copy the two binaries and `runtime_readers_pair.py` to an owned boat.dev
`--no-env` sandbox, as `before`, `after` and `pair.py`. Run there:

```sh
chmod +x before after
python3 pair.py ./before ./after 7
```

The Python driver pins itself and its subprocesses to the first allowed CPU,
compares complete outputs for every shape, alternates AB/BA for seven samples,
and reports raw samples and medians. Small cases batch repeated calls to reduce
timer noise. Each subprocess warms separately. A single cell is reproducible
as `./before shared 50000 1` and `./after shared 50000 1` (milliseconds/call).
Set `RUNTIME_READERS_OUTPUT=1` to print the complete JSON array instead of timing.

`shared` has unnamed projects and one database path; `typical` has four projects;
`projects` has distinct projects; `heads` has distinct database paths;
`duplicates` repeats one test-file ID; `conflicts` adds one conflict per reader;
`pending` marks the policy unverified. These exercise both formerly linear
searches and project deduplication, including cases with no quadratic behavior.

## Measured result

2026-12-29, boat.dev default sandbox, x86-64 AMD EPYC family 26/model 2,
6400 BogoMIPS, CPU 0 pinned, Rust 1.100.1, private release builds. Baseline
`81a980abab` versus the indexed renderer; seven samples per side, alternating
AB/BA on the same machine. Complete JSON outputs matched in every case.
Times include output comparison/deallocation inside the probe loop. They are
milliseconds per call; small cells batch 10,000/1,000 calls, 1k/3k cells batch ten.

| Shape | Readers | Before ms | After ms | Before / after |
| --- | ---: | ---: | ---: | ---: |
| shared | 0 | 0.000076 | 0.000053 | 1.43 |
| shared | 1 | 0.000495 | 0.000616 | 0.80 |
| shared | 10 | 0.005033 | 0.003906 | 1.29 |
| shared | 100 | 0.065359 | 0.037062 | 1.76 |
| shared | 1,000 | 2.036902 | 0.450583 | 4.52 |
| shared | 3,000 | 14.166154 | 1.602869 | 8.84 |
| shared | 10,000 | 154.387018 | 5.853417 | 26.38 |
| shared | 50,000 | 4290.481751 | 44.647790 | 96.10 |
| four projects | 1,000 | 1.878466 | 0.489546 | 3.84 |
| distinct projects | 10,000 | 348.350491 | 12.601917 | 27.64 |
| distinct heads | 10,000 | 193.090037 | 14.051262 | 13.74 |
| identical reader repeated | 10,000 | 1.878798 | 4.715468 | 0.40 |
| excluded path and conflict | 10,000 | 379.699168 | 15.700771 | 24.18 |
| pending policy | 10,000 | 148.571599 | 5.568247 | 26.68 |

The singleton is 0.121 microseconds slower; the identical-reader control is
2.837 ms slower (2.51 times baseline). These are measured regressions. Indexed
lookups have overhead when the old linear searches only inspect one entry.
The first seven-sample pair, before removing avoidable head/duplicate clones,
also showed these controls slower (0.300 to 0.412 microseconds; 1.401 to 1.743 ms).
Absolute timings varied between the two runs; compare only the paired sides
within a run. At 50k the final baseline samples ranged 4161.79 to 4396.38 ms and
the indexed samples 40.29 to 62.18 ms.

One separate `/usr/bin/time -f %M ./before shared 50000 1` sample versus the same
command for `after` reported peak RSS 27,028 versus 28,264 KiB, an extra 1,236 KiB
(4.6%). This includes the probe's input and expected output; it is not the
native CLI's memory footprint and does not bound the distinct-head case.

## Production reachability and limits

The CLI's pathless text `status --full` and `status --notes` reach
`squeal_status::status_text_with_daemon`, then `text::format_status`,
`squeal_text::detail::block::detail_lines`, then this function.
`squeal-status/src/snapshot.rs` splices in
`squeal_sections::runtime::runtime_files`, which reads
`runtimeFiles.<worktree-id>` from store metadata. Its reader array is copied
without truncation, even for an unmatched or pending policy. The decoder also
has no reader-count cap. A stored record containing many tests sharing one
runtime file therefore reaches the renderer unchanged. The TypeScript writer
`src/core/scheduler/keying.ts::writeRuntimeApplications` maps all selected refs
without truncation, so compatible stores can contain this shape without hand
editing metadata.

This is a conditional text-detail hot path: ordinary short text status only
renders hidden-part labels, and JSON status emits the reader data directly.
`why` filters the array to the selected test-file ref before calling the renderer.
No claim is made that an ordinary project has 50,000 runtime readers, that the
native daemon creates such a record in normal use, or that a full CLI command
gets the microbenchmark's speedup. The benchmark excludes SQLite I/O, JSON
parsing/decoding, status assembly, daemon communication, startup and stdout.
One runtime file shared by many selected tests is the important input shape;
50,000 readers, distinct heads and 10,000 projects are adversarial scale checks.

Indexing uses extra memory proportional to distinct heads and distinct IDs per
head, in exchange for expected constant-time additions. Hash maps never decide
output order. Group and reader vectors preserve insertion order and replacement
in place, including the existing `project + NUL + path` collision behavior.
Keys remain `JsString`; lone surrogates stay distinct from U+FFFD and project
names still sort by UTF-16 code units. No schema, protocol or public type changes.
