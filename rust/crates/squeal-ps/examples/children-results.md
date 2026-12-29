# Child tree append results

Baseline: `81a980ababf218f78e4ca93ae2d75c2660a767ed`. Candidate: the commit
containing this report. Only `below()`'s child grouping changes. Existing parent
vectors are appended through `PidMap::get_mut`, preserving SameValueZero PID keys
and table order. New parents get `vec![pid]`. No public type or contract changes.

Rust 1.100.1, release profile, default target CPU, same compiler and dependencies
for both builds. Measured on 2026-12-29 in one isolated boat.dev sandbox with
four x86_64 vCPUs, AMD EPYC family 26 / model 2, BogoMIPS 7100. Both versions
pinned to CPU 0. No OS processes are created for the synthetic process table.
See [children.md](children.md) for exact build and measurement commands.

## Time

Each value is the median of seven AB/BA alternating pairs. Each pair starts a
fresh process for each build. First-call and warmed batches are separate grids;
the warmed grid discards one batch per process. Each batch uses 100 iterations
at N<=100, 10 at N=1000, and one above that. Fixture construction is outside the
timer; consuming the output is inside. Every pair checks output length and
checksum. All comparisons matched. The ordinary-process command output is 539
bytes, checksum 6521537601709399969 throughout.

These are public-path release microbenchmarks with an injected process source,
clock and wait. They exclude the real two-second sampling delay, OS process
reads and real stores. They do not measure installed CLI startup or real-host
end-to-end latency.

| Path | Shape | N | First before ms | First after ms | Warm before ms | Warm after ms | Warm speedup |
|---|---|---:|---:|---:|---:|---:|---:|
| command | siblings | 10 | 0.0356 | 0.0335 | 0.0336 | 0.0328 | 1.02x |
| command | siblings | 100 | 0.0925 | 0.0699 | 0.0871 | 0.0666 | 1.31x |
| command | siblings | 1000 | 0.6608 | 0.4421 | 0.6995 | 0.4412 | 1.59x |
| command | siblings | 10000 | 61.4017 | 4.0471 | 18.0527 | 4.0238 | 4.49x |
| command | siblings | 50000 | 1270.5379 | 25.2654 | 359.7714 | 26.2353 | 13.71x |
| command | typical | 10 | 0.0262 | 0.0274 | 0.0318 | 0.0281 | 1.13x |
| command | typical | 100 | 0.0798 | 0.0694 | 0.0664 | 0.0534 | 1.24x |
| command | typical | 1000 | 0.5798 | 0.3897 | 0.4755 | 0.4259 | 1.12x |
| command | typical | 10000 | 7.5265 | 6.0059 | 6.9600 | 5.8306 | 1.19x |
| command | typical | 50000 | 40.9944 | 32.8033 | 41.2154 | 33.3539 | 1.24x |
| below | siblings | 1000 | 0.2899 | 0.0936 | 0.2803 | 0.1131 | 2.48x |
| below | siblings | 10000 | 32.2792 | 1.0902 | 7.6816 | 1.2901 | 5.95x |
| below | siblings | 50000 | 1096.3374 | 7.0645 | 180.1479 | 5.7815 | 31.16x |
| below | typical | 1000 | 0.2053 | 0.1125 | 0.2068 | 0.1510 | 1.37x |
| below | typical | 10000 | 2.1886 | 1.6527 | 1.9480 | 1.1827 | 1.65x |
| below | typical | 50000 | 9.6276 | 7.0039 | 11.2409 | 7.8618 | 1.43x |

`typical` means at most ten children per parent. `siblings` is the adversarial
case where all rows belong to unrelated PID 1; the command selects none of them
as Squeal rows. An empty table was also measured: command medians were
0.0220-0.0292 ms, with differences below 3 microseconds. The tree probe walks
from PID 1, so it also checks the large selected tree rather than only an empty
selection. Tests separately select a small tree among 10000 unrelated siblings.

## Negative controls and accepted cost

Each chain parent has one child, so there is no growing vector to copy. In the
seven-pair grid, the 50000-row first-call tree was 12.6223 -> 13.4717 ms (6.7%
slower), but warmed it was 13.8371 -> 12.9384 ms (6.5% faster). The 100-row
warmed command was 0.1684 -> 0.1837 ms (9.1% slower); first-call was faster.
Those mixed results prompted a separate 31-pair warmed control on the same CPU:

| Path | Chain N | Before ms | After ms | Change |
|---|---:|---:|---:|---:|
| command | 100 | 0.175141 | 0.172367 | 1.6% faster |
| below | 1000 | 0.228163 | 0.237259 | 4.0% slower, +9.096 us |
| below | 10000 | 2.126124 | 2.206804 | 3.8% slower |
| below | 50000 | 10.719105 | 10.247915 | 4.4% faster |

These are medians per version. Median paired after/before ratios were 0.9985,
1.0435, 0.9990 and 0.9524 respectively. The 1000-row tree was slower in 23 of
31 pairs. Preserve that cost in the assessment: the parent accepted it in
exchange for the public command gains. First-child vector capacity differs
from the baseline's empty-Vec push, which may affect allocator costs; this is
an explanation to investigate, not an isolated causal measurement. Large
command chains above 1000 rows were excluded because they stress other
ancestry walks beyond this change.

## Allocation and peak memory are different

A separate, temporary System counting allocator measured three calls per case
on the same production paths. Instrumented timing is not used above. Counters
start after the fixture exists, count each successful allocation/reallocation
request, and track live requested bytes through frees. The committed probe is
safe Rust and has no allocator instrumentation, new dependency or unsafe code.

| Public command shape | N | Cumulative bytes before | Cumulative bytes after | Peak extra live bytes before | Peak extra live bytes after |
|---|---:|---:|---:|---:|---:|
| siblings | 1000 | 24518690 | 575314 | 384037 | 360277 |
| siblings | 10000 | 2404606114 | 5370258 | 3697461 | 3508581 |
| siblings | 50000 | 60022277282 | 25574290 | 17928629 | 16852965 |
| typical | 1000 | 792658 | 613458 | 372689 | 370961 |
| typical | 10000 | 7371858 | 5579858 | 3591377 | 3577017 |
| typical | 50000 | 36362386 | 27402386 | 17450017 | 17369889 |

At 50000 siblings this removes about 2347x cumulative allocation, not 2347x
peak memory. `below()` alone goes from 30003477216 to 5125720 cumulative bytes
and from 100034 to 51 allocation calls at that size. The public command goes
from 700334 to 500368 calls. A single whole-process `/usr/bin/time -v` diagnostic
on each uninstrumented command reported maximum RSS 39272 -> 37244 KiB; that
includes fixtures and is not the incremental heap metric or a repeated RSS
benchmark.

Win: high at wide sibling distributions, moderate for typical fanout. Risk:
low, because the change mutates one existing vector and retains the PID map and
traversal. The small chain cost above is accepted. No claim of tenfold gains at
normal host sizes, peak-memory reduction of gigabytes, or real-host CLI timing.

## Verification

From `rust/`, with `PATH=$HOME/.cargo/bin:$PATH`, `CARGO_BUILD_JOBS=1` and
`CARGO_TARGET_DIR=$PWD/target` (a private target, external dependencies seeded):

- `cargo fmt --check`: exit 0.
- `cargo clippy --locked --all-targets -- -D warnings`: exit 0, workspace-wide,
  with `Checking squeal-ps` naming this worker's source tree.
- `cargo test --locked -p squeal-ps`: exit 0, 83 passed, 2 ignored, 0 failed.
  The private log shows fresh compilation of this tree and all three new tests:
  `stack_order_overlapping_roots_cycles_and_replaced_rows`,
  `signed_zero_nan_payloads_and_fractional_pids_keep_same_value_zero_keys`, and
  `unrelated_siblings_do_not_change_selected_tree_or_order`.
- `git diff --cached --check`: exit 0.

`squeal checks` lists no Rust coverage. The final
`squeal status --wait 60000 <all six changed paths>` exited 3 after 60.4 seconds:
no selected test file verdict; 2961 test files unknown, 1030 stale tests, known
failures 0. An earlier status also encountered a remote wake `invalid data`
error. These are not passing Squeal results. Direct Cargo supplies the Rust
verification above. No full workspace test suite was run.
