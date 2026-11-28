# Issue 315: pending runner part after fast-forward

2026-11-28. Recommendation: retain this as evidence for a bounded discovery diagnosis alongside held gh-229; do not select the suggested scheduler wake repair from this report alone. The original incident is **not reproduced**. A small component probe reproduces its pending/zero-work status shape only by deliberately stalling a runner call, and the existing timeout clears it.

Examined: Squeal **0.1.668**, source `48d5b49eba4c89bd5b76ffb6bb4ed115f8bc26a2`; installed CLI 0.1.668; Vitest probe runner 5.0.3. Intake load supplied by the parent was 1.09/16 CPUs; researcher reads were 0.73 and **0.42/16** immediately before the probe. This was a lightweight scheduler fixture, not a performance run or full suite. No product changes, spec amendments or change to gh-229's human hold are authorized by these findings.

| Question | Answer and evidence |
| --- | --- |
| Did the original fast-forward strand discovery? | **Not determined.** Issue #315 reports it on 0.1.668; its daemon had already been restarted. This probe does not recreate that daemon, repository size, real adapters, policy or request stream. |
| Does a small fast-forward during a tier strand refinement normally? | **Verified by experiment, 0.1.668:** no in the one normal control. Three new test files are listed and current after the held refinement is released; revision and refined revision both become 1. |
| Can zero running/queued coexist with pending refinement for four minutes? | **Verified by experiment, 0.1.668:** yes with an explicitly injected stalled `invalidate`, for 240,001 virtual milliseconds. This proves a possible status shape, not the incident's trigger. |
| Is the current implementation missing every stalled-call recovery bound? | **Read in source code and verified by experiment, 0.1.668:** no. The default bound is 666,000 ms per runner-part call. At that bound the injected stall is abandoned; refinement advances and existing checks become UNKNOWN. |
| Do both names in `listingRunners` establish where the stall is? | **Read in source code, 0.1.668:** no. They are derived from configured runners while the revision is unrefined, not active calls or a stack trace. |
| Does #315 establish the same cause as held #229? | **Inferred, 0.1.668 source/report comparison:** overlapping post-HEAD-move missing inventory and restart recovery; common cause unverified. Preserve gh-229's hold. |

## Reported incident, not newly observed

[#315](https://github.com/hearsay-tools/squeal/issues/315) reports a fast-forward in `hearsay-tools/squawk` from `17c6e6e11` to `b8a36d1d4`, 35 changed files and three new tests. After a 200-file tier completed, revision 6 remained at refined revision 5 for over four minutes with `runnerPartPending: true`, `listingRunners: ["Vitest", "node:test"]`, and zero running or queued files. Three named group waits of 60 s expired with exit 3. Restart reportedly changed inventory from 2,109 to 2,112 and made all three selected files current and passing. The issue contains no exact runner-part stage, its call start time, effective `runner.timeoutMs`, bound wake, store-lock evidence or pre-restart daemon stack. Those omissions prevent identifying a lost wake or an unbounded call.

## Experiment

**Verified by experiment, 0.1.668.** [Throwaway probe and commands](probes/issue-315/README.md) use the real scheduler, store, keying and a real Git fast-forward with the existing `CatchUpRunner` fake adapter. One initial test's run is held. A second worktree commits three new tests; `git merge --ff-only other0` brings them into the running worktree. The probe passes their reconciled filesystem candidates directly to `handleBatch`, bypassing the real watcher. It deliberately holds the next `invalidate`, ends the tier and inspects the header.

The control releases `invalidate` immediately after observing the finished tier. All three added test files become current and the header becomes `revision: 1`, `refinedRevision: 1`, `runnerPartPending: false`. This tests completion after the modeled serialization gate, not the real adapter's gate ownership.

The stalled arm keeps that injected gate shut. After advancing the scheduler's virtual clock 240,001 ms, the header still has `refinedRevision: 0`, `runnerPartPending: true`, `testFilesByPhase: {running: 0, queued: 0}`, and progress `invalidating`. At 666,000 ms it becomes refined revision 1 with pending false and two UNKNOWN checks for the original file (its test and file-level check). The missing new tests do not gain passing results. The bound is a safe abandonment, not proof that discovery succeeds after abandonment.

Final run: **1 probe file, 2 tests passed, 1.71 s wall time**. Virtual elapsed time does not claim a real four-minute daemon observation. An initial probe assertion wrongly asked `Scheduler.status()` for phase counts (that interface contains only the revision); it was corrected to read header counts. That initial failure was in the probe, not a product failure. A subsequent 2/2 pass preceded the final run that also saved JSON snapshots. No existing test suite was rerun.

## Source evidence

All points below are **read in source code, 0.1.668 at `48d5b49eba`**:

- [`refinement.ts`](../../../../src/core/scheduler/refinement.ts): `fetchRunnerPart` invalidates, optionally refreshes the environment, relists on structural changes, asks affected files and fetches closures. The pending revision can therefore be waiting outside `testFiles()` itself. Every runner call uses `RunnerPartBound`.
- [`runner-work-bound.ts`](../../../../src/core/scheduler/runner-work-bound.ts): `runnerPartBoundMs` adds `CLAIM_GRACE_MS` (6,000) and `RUNNER_PART_MARGIN_MS` (60,000) to the run timeout. [`policy.ts`](../../../../src/core/types/policy.ts) defaults that timeout to 600,000. A call crossing the bound is abandoned and later calls of that runner part fail immediately. The original project's effective timeout was not inspected.
- [`runner-work.ts`](../../../../src/core/scheduler/runner-work.ts), `drain` and `#refine`, plus [`scheduler.ts`](../../../../src/core/scheduler/scheduler.ts), `#drain`: queued runner work is drained beside tiers; a completion posts `runner-work-drained`. A tier finishing is not the sole mechanism that can advance refinement. These sources do not prove that no wake bug exists on another path.
- [`refine-apply.ts`](../../../../src/core/scheduler/refine-apply.ts): application and recording the refined revision occur under the scheduler lock; busy-store writes retry until successful or closed. A pending refined marker alone does not identify which phase is waiting.
- [`state/header.ts`](../../../../src/core/state/header.ts), `runnerPartPending` and `listingRunnersField`: pending comes from refined revision coverage; runner labels come from policy/configuration. The two labels in #315 do not establish two stalled calls.

The relevant contracts are 011 **C2** (revision and reconciliation), **C4** (runner part, tier ordering and bounded calls), **C6** (truthful pending status), **C9** (lifecycle/restart), **C14** (adapter contracts), and **C15** (named demand waits for listing). No change to those contracts is selected here.

## Decision and remaining evidence

**Inferred, 0.1.668:** #315 strengthens the case that post-HEAD-move discovery deserves bounded diagnosis, but does not yet distinguish an adapter serialization stall, long runner work, busy application, or missed scheduler wake. Four minutes is below the default call bound measured here. That is not evidence that the reported delay is acceptable, nor that the incident would eventually recover.

If approved, the cheapest decisive evidence is the incident's effective runner timeout, runner-part stage/progress and start time, pending bound wake, daemon notes and store-busy state while stuck. Capture these before restarting. A real reproduction needs the actual runner/configuration and scheduler event history; it should run on boat.dev if it loads the host. Keep gh-229 held until the human explicitly changes that decision.

Sources: fetched issue body with `gh issue view 315 -R hearsay-tools/squeal --json title,body,url`; repository files above at the named commit; `docs/board.md` gh-229 and `docs/specifications/011-core/status.md`; probe output and five JSON snapshots in [probes/issue-315](probes/issue-315/).
