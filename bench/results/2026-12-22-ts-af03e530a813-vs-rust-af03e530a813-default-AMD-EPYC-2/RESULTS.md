# 032-435: candidate 5 scheduler cells

Squawk worker @1825.154 for @1825, job `scheduler435`. Default Boat and
profile, matching staged `0.2.0-beta.7` inputs, unchanged harness. This
schedule ran once on a separate machine from [the failed stress run](../2026-12-22-ts-af03e530a813-vs-rust-af03e530a813-default-AMD-EPYC/INCOMPLETE.md).
The two metadata files record identical source archive and TS bundle
hashes, but different Rust binary hashes from independent builds. See
[meta.json](meta.json) for this job. Compare only within each schedule.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref af03e530a81309ec097472d2398f80ad228f7e0d --rust af03e530a81309ec097472d2398f80ad228f7e0d --steps 24 --repeat 3 --cells size-l,wt-3,load-50
```

## Correctness: pass for these three cells only

All 18 legs exited 0. `checkSession` found no errors in 30 synthetic
sessions, 720 steps and 570 edits. All 240 break and recovery pushes
arrived. All 30 broad verdicts passed with the full selection current
(2,000 files for `size-l`, 500 otherwise). No wrong verdict or hook over
2 s. This does not resolve the Rust stress startup failure.

## Rust wt-3 shutdown

[Candidate 3](../2026-12-21-ts-529546820ab9-vs-rust-529546820ab9-default-AMD-EPYC/INCOMPLETE.md)
returned 0/1/0 with Busy on the middle CLI stop and never established
store closure. This time all three sessions exited 0 in each repetition.
After the 420 s idle observation, all serial CLI stops succeeded. These
measurements do not prove overlap with the expiry reservation in 474.

| Cell | CLI exits wt0/1/2 | CLI ms wt0/1/2 | Daemon last seen / first absent (s from cell origin) |
|---|---|---|---|
| [r1](cells/wt-3@rust-af03e530a813-r1/cell.json) | 0/0/0 | 102.220 / 105.730 / 92.897 | [819.508 / 819.608](cells/wt-3@rust-af03e530a813-r1/samples.json) |
| [r2](cells/wt-3@rust-af03e530a813-r2/cell.json) | 0/0/0 | 124.415 / 134.150 / 125.057 | [845.360 / 845.459](cells/wt-3@rust-af03e530a813-r2/samples.json) |
| [r3](cells/wt-3@rust-af03e530a813-r3/cell.json) | 0/0/0 | 88.442 / 113.590 / 99.329 | [851.548 / 851.649](cells/wt-3@rust-af03e530a813-r3/samples.json) |

Each final process sample was empty. Each cell recorded `closed: true`.
The store, code and lint copies passed integrity with zero foreign key
violations. Offline impact exited 0 and reported 500 test files each time.

## Timing

[Matched means](scorecard.md) across three repetitions. Each pair is TS / Rust.
No mean score dropped. Rust PostToolBatch p95 rose in all three cells.

| Cell | Score | PostToolBatch p95 (ms) | Status p95 (ms) | Broad verdict (s) |
|---|---:|---:|---:|---:|
| size-l | 65 / 85 | 237 / 1,073 | 194 / 154 | 170 / 175 (noise) |
| wt-3 | 75 / 91 | 166 / 561 | 216 / 60 | 134 / 114 |
| load-50 | 80 / 90 | 224 / 458 | 209 / 59 | 129 / 63 |
