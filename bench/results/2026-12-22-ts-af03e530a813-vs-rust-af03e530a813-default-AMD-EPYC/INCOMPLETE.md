# 032-435: candidate 5 failed during Rust stress startup

Squawk worker @1825.154 for @1825, job `hooks435`. Both inputs are the
staged `0.2.0-beta.7` commit. The benchmark and clone socket helper matched
that tree. One default Boat, default profile, separate from the `size-l`,
`wt-3`, `load-50` schedule. [Metadata](meta.json) records both digests and
the planned order. No retry, instrumentation or change to the workload.

```sh
export GIT_NO_REPLACE_OBJECTS=1
bench/boat-run.sh --ref af03e530a81309ec097472d2398f80ad228f7e0d --rust af03e530a81309ec097472d2398f80ad228f7e0d --steps 24 --repeat 3 --cells ref,stress
```

## Correctness: failed, exit 1

[The first Rust stress leg](cells/stress@rust-af03e530a813-r1/cell.json)
failed at the same point as [candidate 4](../../../docs/specifications/032-rust-core/tasks/beta-7.md#472-clone-stats-at-startup).
All six `start` commands exited 0. The wt0 checkpoint exited 0 in 93.47 s.
From spawn, the observer saw inventory by 12.222 s, a first matching result
by 45.433 s and settlement at 94.90 s (500 current, none pending, stale or
unknown). No other root recorded settlement.

- During concurrent settlement, [the cell log](cell-stress@rust-af03e530a813-r1.log)
  records `missing or invalid clone Stats` at `clone-socket.mjs:116`, via
  `bridge.mjs:78`, `Promise.all (index 4)`. It records neither the frame
  nor the cause. This does not establish a Busy reply or a failed CLI exit.
- The harness's `preStop` observation still showed six active registrations,
  two ready, with no owner or cleanup failures. [Samples](cells/stress@rust-af03e530a813-r1/samples.json)
  show one daemon, PID 122476, start ticks 277024, also the `preStop` PID.
  Four foreground processes appear together at 111.033 s from cell origin.
  Samples do not identify concurrent socket requests. No Rust daemon log
  was captured.
- Serial CLI stops exited 0/0/0/0/0/0 in 497, 296, 303, 253, 240 and 262 ms.
  Daemon last seen at 112.968 s, absent at 113.068 s. Final sample empty.
  `closed: true`. Store, code and lint copies passed integrity with zero
  foreign key violations. No final session revisions or offline impact result.

[The driver](run.log) stopped before Rust stress sessions. No TS stress
leg started. TS wt0 startup, progress and result are **unmeasured**, not a
pass or a recurrence of [candidate 2's 600 s startup failure](../2026-12-22-ts-112085c2a870-vs-rust-112085c2a870-default-AMD-EPYC/INCOMPLETE.md).
Neither implementation reached the six-root broad edit. Decision 45436
covers only the known TS 300 s broad-edit failure, not this Rust failure.
The [partial schedule](PARTIAL) has no stress pair or stress score.

## Reference only

All six legs exited 0. Rechecking `checkSession` on the six synthetic
sessions found no errors in 144 steps, 114 edits and 48 break/fix pushes.
Every broad verdict passed with 500/500 current. In the first pair TS took
47.11 s and Rust 43.57 s for that edit.

[Matched means](scorecard.md) over three repetitions, TS / Rust: scores
89 / 93, PostToolBatch p95 149 / 304 ms, status p95 218 / 47 ms, broad
verdict 46 / 44 s (overlapping ranges). No stress speed comparison.
