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
| 026-72 the not-run reason: one closed set, one report, one writer of the words | running (worker fd208942, Neon high, from `ee98bc120d`, 2026-11-30; approved, the human, 2026-11-30, task 8e9f68fe: implement all Strong cards) | `specifications/026-tiered-and-cloud-execution/research/not-run-reasons.md`, "The module". New `src/core/types/not-run.ts` and `src/core/not-run.ts`; the 10 writing places in `remote/lane.ts`, `pool-router.ts`, `lane-planning.ts`, `admission.ts`, `container/runner.ts` and `daemon/container-guard.ts` build their report or error through it; `RunReport.notRun` with its merge rule. A move: no sentence and no reader changes. | The six hand-built reports of a run that did not start are gone; no not-run sentence is written outside `notRunText`; `test/not-run/reason.test.ts` holds one row per kind with today's sentence, the merge cases and the bridge to today's predicates; every existing test passes unchanged. |
| 026-73 the scheduler reads the reason | approved (the human, 2026-11-30, task 8e9f68fe: implement all Strong cards); planned; after 026-72 | `specifications/026-tiered-and-cloud-execution/research/not-run-reasons.md`, rules 3 and 4, decisions 4 and 5. A file's `unknown` and `blocked` state carries the reason; `tryRunner` and `block` pass it; the outage recovery and `requeueUnknown` take `healsOnRecovery` or `healsOnLease`. Shared files: two lines each of `daemon/daemon.ts` and `remote/daemon-lane.ts` (lane B told). | `isRemoteOutageReason`, `isLeaseWaitReason` and `FileState.unknownReason` are gone from `src/` and `test/`; a lost, a refused and a full pool's files are queued again on recovery and a lease wait's on a claim, from the value; a timed-out lost run's are not; no sentence changes. |
| 026-74 the stored record, status and the CLI read the reason | approved (the human, 2026-11-30, task 8e9f68fe: implement all Strong cards); planned; after 026-73 | `specifications/026-tiered-and-cloud-execution/research/not-run-reasons.md`, decisions 6 to 9. The unknown-files record, the unknown-run record and a failed listing's note store the reason; the snapshot carries it and its JSON form leaves it out; `status/next-step.ts` and `cli/remote-outage-text.ts` read it. | `reasonOutage` and `LOST_REMOTE` are gone; `status --json` of a worktree with a lost remote is byte for byte what it was; a named file past the 256-file sample names its outage; a record without the value prints its sentence and names no outage (`status.md`); no sentence, exit code or key changes. |
