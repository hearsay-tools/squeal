# UTF-16 path sorting microbenchmark

This example calls the public production `sort_utf16` and `sorted_unique` functions.
It checks each generated input against stable sorting by `encode_utf16()` before
timing. Timings include cloning/allocating the output and dropping it. Input
generation and reference validation are outside the timed interval. These are
release microbenchmarks, not end-to-end daemon or CLI measurements.

## Reproduce both versions

From the candidate repository root, with the pinned Rust 1.100.1 toolchain:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
sort_repo=$PWD
sort_before=$(mktemp -d)
git worktree add --detach "$sort_before" 81a980ababf218f78e4ca93ae2d75c2660a767ed
mkdir -p "$sort_before/rust/crates/squeal-keys/examples"
cp rust/crates/squeal-keys/examples/sort_utf16.rs \
  "$sort_before/rust/crates/squeal-keys/examples/"
(cd "$sort_before/rust" && CARGO_BUILD_JOBS=2 cargo build --locked --release \
  -p squeal-keys --example sort_utf16)
(cd rust && CARGO_BUILD_JOBS=2 cargo build --locked --release \
  -p squeal-keys --example sort_utf16)
taskset -c 0 python3 rust/crates/squeal-keys/examples/sort_utf16.py \
  "$sort_before/rust/target/release/examples/sort_utf16" \
  "$sort_repo/rust/target/release/examples/sort_utf16" > raw.csv 2> medians.tsv
```

Run the comparison on an isolated machine; this repository uses boat.dev.
Both release executables and the Python driver can be copied to the same sandbox
without source or credentials. Append case names such as `unicode late-unicode`
to run controls alone. For a single shape, run either executable with
`ascii 2550 100` (case, input count, iterations).

The driver warms both versions, alternates their order for nine paired samples,
and reports the median time per operation. Each sample averages
`min(10000, max(5, 30000 / max(1, count)))` operations (integer division).
The seed, permutation and data are identical for both binaries.

## Inputs and limits

- ASCII paths have a shared `src/shared/component/` prefix and unique eight-digit
  ids. Counts 10 and 100 represent small collections; 1,300 and 2,550 reflect the
  approximate library/test file counts of the existing used-store benchmark.
  Actual closure sizes and invocation frequency were not measured.
- Empty, one-element and two-element slices expose dispatch overhead.
- 10,000 and 100,000 paths are stress cases, not a claim about typical projects.
- Unicode inputs mix accented BMP, CJK, astral, emoji, private-use and U+FFFF
  suffixes. `late-unicode` has one emoji-suffixed path among ASCII paths, then
  the same deterministic shuffle. These exercise the fallback; distinct numeric
  ids determine most comparisons. Unit tests separately exercise actual ordering
  differences, stability of equal generic elements, arbitrary scalar strings,
  and non-ASCII values at the end of the ASCII scan.
- `sorted` and `reverse` cover already ordered inputs. `duplicates` repeats 100
  distinct paths. `long` repeats a long shared prefix 16 times.
- No hash-based deduplication or cached sort keys are added. The fast path scans
  strings once and uses the same stable-sort scratch-storage policy as before.
  `sorted_unique` still allocates owned strings, sorts, then deduplicates.

The Unicode sort stays in a separate non-inlined helper: putting both stable
sort bodies in the dispatch function made the Unicode control slower in the
first experiment. The direct `compare_utf16` function is unchanged.

## Measured 2026-12-29

Linux x86_64 boat.dev sandbox, four virtual CPUs reported as AMD EPYC, CPU 0
affinity, Rust 1.100.1, release profile, nine interleaved pairs. The baseline
was first built and measured before editing the production implementation.
Only the candidate was then rebuilt; both executables ran on the same sandbox.
No other workload was launched in that sandbox.

Medians per operation in microseconds, using the driver above:

| Shape / count | Sort before | Sort after | Unique before | Unique after |
| --- | ---: | ---: | ---: | ---: |
| ASCII 10 | 0.726 | 0.179 | 0.603 | 0.166 |
| ASCII 100 | 15.089 | 4.602 | 15.119 | 4.323 |
| ASCII 1,300 | 490.995 | 90.417 | 479.993 | 63.517 |
| ASCII 2,550 | 743.220 | 148.364 | 704.937 | 135.073 |
| ASCII 10,000 | 3,188.514 | 723.021 | 3,373.269 | 826.773 |
| ASCII 100,000 | 57,627.481 | 18,634.245 | 61,175.245 | 16,772.720 |
| Unicode 2,550 | 761.990 | 742.199 | 720.875 | 686.415 |
| Unicode 100,000 | 60,748.683 | 55,553.259 | 58,432.030 | 49,249.333 |
| One Unicode 2,550 | 614.171 | 602.087 | 629.934 | 592.369 |
| One Unicode 100,000 | 59,815.324 | 58,687.313 | 53,147.541 | 53,800.725 |
| Sorted ASCII 2,550 | 77.228 | 49.407 | 76.082 | 45.857 |
| Reverse ASCII 2,550 | 89.423 | 57.363 | 87.754 | 53.415 |
| Repeated ASCII 100,000 | 30,526.092 | 12,992.224 | 27,663.828 | 12,967.158 |
| Long ASCII 2,550 | 9,548.010 | 418.267 | 9,690.552 | 401.712 |
| Long ASCII 100,000 | 776,437.763 | 68,324.334 | 664,855.618 | 89,896.338 |

Tiny cases, in nanoseconds:

| Count | Sort before | Sort after | Unique before | Unique after |
| --- | ---: | ---: | ---: | ---: |
| 0 | 2.178 | 2.525 | 5.379 | 8.026 |
| 1 | 21.857 | 21.559 | 21.126 | 20.348 |
| 2 | 55.385 | 52.561 | 43.173 | 53.557 |

Do not interpret the relative ratios of these tiny measurements as an
application-level gain. Empty `sorted_unique` costs about 3 ns more and the
two-element case about 10 ns more in this run. Scanning mixed inputs can add
work before the unchanged Unicode sort; the one-Unicode 100k `sorted_unique`
control costs 1.2% more in the averaged run.

Timing varied substantially even in this sandbox. An earlier nine-pair run of
the same final binaries used only one operation per sample at 100k and measured
mixed Unicode sort at 45.880 ms before / 49.771 ms after, unique at
45.507 / 50.293 ms. Another nine-pair control measured 78.616 / 80.713 ms sort,
83.126 / 73.484 ms unique. These observations motivated the minimum of five
operations per sample; they are not discarded failures. The sustained ASCII
gain appears in every comparison. The Unicode measurements do not support a
speedup claim or establish a consistent material regression.

Win: medium. Typical ASCII collections improve about 3 to 5 times; the larger
long-prefix ratio is a sensitivity case. No end-to-end speedup is established.
Risk: low for correctness; ordering, stable equality, deduplication and frozen
key vectors are preserved. Workload frequency and exact performance on other
machines remain unknown.

## Verification

Private `rust/target`, `CARGO_BUILD_JOBS=1`, pinned toolchain:

- `git diff --check`: passed.
- `cargo fmt --check`: passed.
- `cargo test --locked -p squeal-keys`: 38 unit and 25 integration tests passed;
  includes `reproduces_every_vector` and all three new sorting regressions.
- `cargo clippy --locked --all-targets -- -D warnings`: passed for the workspace.

The test and Clippy logs both name this worktree's freshly compiled
`squeal-keys`; tests ran from its private target. An earlier shared-target gate
was stopped while waiting for the build lock, then replaced by this private
gate. No real failure was retried.

`squeal checks` lists no Rust coverage. `squeal status --wait 60000` on the changed
paths reports no verdict because no test closure covers them. Its unrelated
TypeScript results remain mostly unknown; no full workspace suite was run.
