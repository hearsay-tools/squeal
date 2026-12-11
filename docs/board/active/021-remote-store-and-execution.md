# Open rows: Feature 021: remote store and remote execution

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/021-remote-store-and-execution.md`.

## Feature 021: remote store and remote execution

Spec folder `specifications/021-remote-store-and-execution/` (stage: research; the human, 2026-11-11). Coordinator 52f4f62a. Extends 018-03 (`remote-store.md`) and 019-04 (`remote-runner.md`), both "not now".

### Later waves (spec 021; not briefed)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 021-15 proof on a real second machine | boat.dev part done (`research/boat-trial.md`, researcher d649a293, 2026-11-12: lane works over a real network, not usable as shipped: D1 coverage refuses every remote run, D2 Git-reading tests store false failures, D3 a resume onto a new machine refuses every run, D4 `~/.cache` lost; sandbox stopped, cost $0.0502 of plan hours; fix rows 021-22 to 021-25 done in 0.1.454 and 0.1.457); the team LXC host later (`tasks/021-15-host.md`) | This repository over a real network: save to verdict, install, stop and resume. | Findings file. |
| 021-41 the long-write test's rounding boundary | planned (found 2026-11-30 by coordinator 7a72a9c4: main CI [46388390182](https://github.com/hearsay-tools/squeal/actions/runs/46388390182) Node 22 shard 5 failed on it, passed on rerun) | `test/store-process/guard.test.ts` "tells D3's long-write log of a write that held the lock past 250 ms" asserts `ms > 250`, but `src/core/store/long-write.ts` logs a write above `LONG_WRITE_MS` and reports `Math.round(ms)`, so a 250.3 ms write is logged as 250 and fails the test ("expected 250 to be greater than 250"). Decide whether the log reports the unrounded or ceiling duration, or the test asserts `>= LONG_WRITE_MS`. | The test cannot fail on a logged write at the boundary; the logged `ms` and the logging condition agree. |

### Wave 9: after the week-after measurements (2026-11-19, coordinator 585446dc)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 021-34 design: one daemon per project (per clone; D16 gate met) | design done, decision needed (worker 5458ecdb, opus high, 2026-11-19; `tasks/021-34/design.md`: first step one writer per clone inside today's daemons (the first daemon writes, the others send D15 batches to it, a writer thread off the main thread, an ordered queue, fallback to direct writes when the writer exits); it removes the measured busy wait (10%); a project daemon on one thread fails (1.1 to 1.5 cores of main-thread work at peak); the full project daemon only with a thread per worktree and after a profile; smallest slice: `code.sqlite` alone; the human asked 2026-11-19 about the lock and a write queue, answered in section 6; the human, 2026-11-19: "Run the design, but also let me know what you'd how that would improve") | A project daemon per clone as the only store writer, worktrees as clients, runner hosts as separate processes (`daemon-model.md` Q2 (a), Q6 step 5; 011-52's risks: blast radius, mixed versions, per-worktree config). Design and migration only. | Design file and spec amendment the human approves. |
| 021-35 a busy first code-store open retries its index build | planned (coordinator 585446dc, 2026-11-19; review 0.1.568 R1 note N1, `reviews/0.1.568.md`) | If the first creating code-store open fails busy before the new indexes exist (`states_complexity_blob` (was `states_by_blob` until row 021-38), `views_by_check`), the code pass schedules no retry (`src/core/code/pass/index.ts`, `store === null`), and the hourly prune, which opens with `create: false`, skips the count and check rules until a later edit, nudge or restart. Give failed creating opens one bounded retry, or retry the index build alone; keep `create: false` readers and prune slices free of index builds; never fall back to a scan. | A test holds the lock during the first open, releases it with no edit, and sees the indexes built and the next prune delete; review PASS. |
| 021-37 a week of the store process: D22.6 | planned (coordinator 8f88fe1f, 2026-11-20) | After 0.1.575 has run a week on this host: from the store process and daemon log lines (D22.6), the daemons' busy wait on `code.sqlite` (target 0), the queue's wait and busy time by kind, direct writes by reason, store-process exits; the daemons' main-thread delay under contention on a quiet host (the rebuild's 50 ms line, measured only under load so far). Then propose `store.sqlite` or the project daemon, or stop. | Findings file; a proposal for the human. |

### Wave 38 of spec 018: CI timing failures (2026-12-11; brief `specifications/018-ci-and-shared-results/tasks/wave-38.md`; coordinator ee5e5c6c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 021-47 a store process from `test/daemon/composite-runner.test.ts` outlives the CI run (was Triage `ci-46519525658`) | running (Wave 38; the human, 2026-12-11, to coordinator ee5e5c6c: "Fix all three") | Name and fix why a daemon the test stops can leave its `squeal sq-bare-… store` process for `test/global-teardown.ts` to kill (main CI 46519525658, 46565696176; 2026-12-11 exact-main 48756192526 and squeal#370 48764008698), test or product; reproduce under CI's load before and after. | The cause is named with evidence and fixed with a test that fails without the fix; touched tests pass on Node 26 and 22.19. |
