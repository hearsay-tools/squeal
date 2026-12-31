# 032-1271: reading stored counts in one walk

PASS `0004ac9ffea6fd67ab615bf0e27f480a9f116125` against its parent
`ce0090305959cb79de8c9a83a93892ffae5e2062`. No blockers, should-fixes or nits.
This covers the lookup only, not the proposal to change publication.

## Verification

GitHub Linux run `52967262835`, Ubuntu 24.04. `git rev-parse HEAD` gave the two
commits above in separate clean checkouts on the same runner. `git diff --check
HEAD^ HEAD` was silent. The probe built `cargo build --locked -p squeal-cli -p
squeal-code-pass -p squeal-keys` on each and linked a separate Cargo driver to
each checkout. An earlier direct `rustc` link failed with E0463 before any
comparison. I used no results from that attempt.

- Head `cargo test --locked -p squeal-code-pass`: `66 passed; 0 failed; 2 ignored`.
  All three `reads` tests passed. The two ignored release measurements were
  `crap::cost::judgements` and `size_l::size_l`. `cargo fmt --check` exited 0.
- Head `pnpm install --frozen-lockfile`, `pnpm run lint` (`Checked 5680 files`,
  `Found 16 warnings`), `pnpm run typecheck`, `pnpm run build`: exit 0.
  `git status --short` was empty after the build.
- `squeal checks` here does not cover Rust. On the candidate, Private material
  passed. Rust and Rust parity were cancelled. No full-suite or release claim.

## Answers and rows

The driver ran `Pass::run` at revision 7 with fixed timestamps and threshold 1.
I compared the report or error, sorted source reads, row counts and SHA-256 of
ordered rows of every `code.sqlite` table. I also compared exit code, stdout and
stderr of `squeal checks`, `squeal code --json` and `squeal code one.ts --json`
at the same project and executable paths. All three commands exited 0. No
differences in 11 pairs:

| Fixture | Both commits |
| --- | --- |
| No, some, all counts | Six files, five distinct keys. Counted 5, 3, 0 respectively. |
| Identical content at two TS paths and one JS path | TS 2 at both, JS 8. No source reads. |
| Only version 5 | Recounted five. Five rows each for versions 5 and 6. |
| Malformed selected functions JSON | `counts.functions invalid JSON data`. No files or states published. |
| Malformed JS JSON for a Python blob | Ignored. Five states, no source reads. |
| 524,289-byte JS file with malformed stored errors | Seven files, five states. No source reads or error. |
| Empty | No counts, files or states. One metadata row. |
| Threshold change, exclusion, then edit | Counted 0, 0, 1. Removed `real.py::choose`, then `one.ts::pick`. |
| 50,000 other contents across ten worktrees | 50,005 counts, 50,006 files, five states. No source reads. |

Control: changing just the stored JS complexity from 8 to 17 on one side gave
`PLANT ['counts', 'states', "('code', '--json')"]`. The TS-only answer stayed equal.

## Cost

Medians of five pairs with alternating order. Each used a fresh scratch store,
all hits, valid space-padded empty function arrays (4,608 bytes for current
files), zero source reads. I checkpointed the WAL and shrank SQLite's cache,
not the OS page cache. Bytes are Linux `/proc/thread-self/io` `rchar` deltas,
not physical disk traffic. Seconds are wall time inside `Pass::run`, excluding
fixture creation, in the dev profile with optimized SQLite and rusqlite.

| Files / other counts / other array bytes | Store bytes before pass | Base read bytes / s | Head read bytes / s | Change |
| --- | ---: | ---: | ---: | ---: |
| 5,000 / 0 / n.a. | 24,408,064 | 301,176,287 / 0.376332 | 44,451,295 / 0.317913 | -58.4 ms |
| 20 / 50,000 / 320 | 36,249,600 | 725,053 / 0.002449 | 24,203,325 / 0.017461 | +15.0 ms |
| 20 / 50,000 / 900 | 72,949,760 | 888,896 / 0.002647 | 60,858,432 / 0.030968 | +28.3 ms |
| 20 / 50,000 / 4,608 | 257,847,296 | 2,043,969 / 0.003045 | 40,730,689 / 0.024576 | +21.5 ms |

For 5,000 files, timing `Plan::read` separately in another worktree gave
301,176,288 bytes / 0.113452 s on base and 44,443,103 / 0.051797 s on head.
The small project pays for the scan. One pair at 900 bytes took 0.058239 s
on head versus 0.002657 s on base. Run `52968296207` verified both driver
hashes and repeated this case ten times. The medians were 0.023888 s on head
and 0.002273 s on base (+21.6 ms). Two pairs added 96.0 and 60.8 ms. In all,
3 of 15 pairs at 900 bytes exceeded +50 ms. None of the separate `Plan::read`
measurements there took over 25 ms. I find no sustained slowdown above the
requested 50 ms, but would not claim that limit for each pass.

## What to preserve

`pass/snapshot.rs:35-53,147-150` records misses as well as hits by blob and
language. `store/counts.rs:116-131` restricts the walk to the current counter
version. JSON decoding still follows selection. Edits still load exact keys
for prior files and states. Keep both project sizes in future measurements:
the small-project cost depends on rows from other worktrees. Cold disk,
concurrent writers and the full daemon were not measured here.
