# Open rows: Feature 026: tiered local checks and cloud sandboxes

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/026-tiered-and-cloud-execution.md`.

## Feature 026: tiered local checks and cloud sandboxes

Spec folder `specifications/026-tiered-and-cloud-execution/` (stage: approved, human 2026-11-24: Track 1 local slim/tiered checks + Track 2 provider-agnostic remote execution targeting Agent37 EU `vm`; D2 2-min default settled; D5 pending human pick). Coordinator `2960bce7`.

### Waves 1 to 7 (`specifications/026-tiered-and-cloud-execution/spec.md`, `tasks/wave-1.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-q1 unify file lock (`machines-store.ts` + `tree-host.ts`) | proposed (`/quality` scan `8880743e` on `68f81651d..1e6877453`, 2026-11-24; awaits human approval) | Subtract ~100–220 src lines + merge lock tests: move local `machines-store.ts` onto `daemon/lock.ts` (`withFileLock`), extract shared lock helper for remote `tree-host.ts` | Single local lock + shared remote lock helper; lock tests pass |
| 026-q2 remove unused `withDaemonRemoteLane` / `remoteLaneOf` / `sleepsRemote` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Port `daemon-lane.test.ts` and `daemon-lane-sleep.test.ts` to `createDaemonRemote` + `vitestOver`, delete ~45 unused lines in `remote/daemon-lane.ts` | Dead exports removed; tests cover production wiring |
| 026-q4 reuse `runInGroup` in `remote/providers/hook.ts` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Move `runInGroup` from `lint/provider/oxlint/spawn.ts` to a shared process module and reuse in `remote/providers/hook.ts` (~55 lines saved) | Both callers share one group spawner; hook + oxlint tests pass |
| 026-q5 share `nodeTestStart` / `pytestStart` from `process-host.ts` | proposed (`/quality` scan `8880743e`, 2026-11-24; awaits human approval) | Export start-option builders from `runner-host/process-host.ts` and drop duplicate copies (`NO_VITEST_POLICY`, etc.) in `daemon/{node-test,pytest}-runners.ts` (~35 lines saved) | Single builder per runner; daemon runner tests pass |

### Wave 15: the remote cluster (gh-304, gh-303, gh-300, gh-289; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-15.md`; coordinator c507f083)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-42 an intent-to-add file whose name begins with a space reaches the remote index | proposed (from `reviews/0.1.662-r2.md` N2, coordinator c507f083, 2026-11-27; awaits the human) | `agent37/git-index.ts` `intentToAdd` reads `git ls-files --debug`, which prints a leading-space name unquoted; the parser takes it as stat data, so that entry is not transferred. The freshness hash sees the difference, so the remote stays not current (no false current result) and each check tries the sync again. | A `git add -N " leading.txt"` reaches the remote index as intent-to-add; the staged diffs match; an unchanged index makes no SSH call. |

### Wave 27: a closed set of reasons for "not run" (card 2 of `specifications/011-core/research/architecture-review-2026-11-30.md`; design `specifications/026-tiered-and-cloud-execution/research/not-run-reasons.md`; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-27.md`; coordinator b5be8b17)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-86 one sizing formula for a tier that goes remote | approved (the human, 2026-11-30, task 8e9f68fe: implement all Strong cards); running (worker dispatched 2026-12-01, Neon high, with row 026-87; `tasks/wave-31.md`); cut down 2026-12-01 from "one grant, one permit wait" (the design file's slice 5 says why: the grant cannot move without changing when permits are held, one wait loop would add an await to the synchronous local look, and the card's named defect needs new status words: proposed row 026-94); rides in slice 6's candidate | `specifications/026-tiered-and-cloud-execution/research/run-placement.md`, slice 5 as cut down. `admitRun` (`src/core/runner-host/remote/admission.ts`) sizes a tier with the scheduler's formula from `src/core/scheduler/tier-width.ts`, where it repeats it today. | One definition of the formula in `src`; `test/runner-host/remote/admission.test.ts` passes unchanged (it asks `want: 4, least: 1`); no hop moved in `admitRun`. |
| 026-87 the pool router's list of async runner members is checked by the compiler | approved (the human, 2026-11-30, task 8e9f68fe: implement all Strong cards); running (worker dispatched 2026-12-01, Neon high, with row 026-86; `tasks/wave-31.md`); cut down 2026-12-01 from "no proxy between the composite runner and the lane" (the design file's slice 6 says why: the proxy forwards and reads live every member of whatever runner it wraps, an explicit object would change what a spread or `in` gives; the composed close, the binding value and the split of `lane.ts` are not moves) | `specifications/026-tiered-and-cloud-execution/research/run-placement.md`, slice 6 as cut down. `pool-router.ts`'s `ASYNC` is derived from an object that `satisfies` a record over the members of `RunnerAdapter` that answer a promise. The `Proxy` stays. | A member of `RunnerAdapter` that answers a promise and has no entry does not compile, and neither does an entry that is no such member (a negative type test for each); the set holds the same eleven names; `test/runner-host/remote/pool-router*.test.ts` pass unchanged. |
