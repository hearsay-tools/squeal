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

### Wave 32: a run back from the remote that waits for CPU says so (the human, 2026-12-01, task 8e9f68fe: "Fix the CPU-wait line only"; design `specifications/026-tiered-and-cloud-execution/research/returning-run-wait.md`; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-32.md`; coordinator 64a131aa)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-94 a background run that came back from the remote and waits for CPU reads as running | running (coordinator 64a131aa, wave 32, 2026-12-01: one `/worker`, `--backend antigravity --model gemini-4-neon --effort high`; design `specifications/026-tiered-and-cloud-execution/research/returning-run-wait.md`; reproduced by `test/scheduler/returning-run-wait.test.ts` at `3832fa9357`: the tier reads `in the vitest tier of 5 test files running since …` and no wait row is written); was: approved (the human, 2026-12-01, task 8e9f68fe, asked what to do with the rest of card 1: "Fix the CPU-wait line only"; the restructuring of card 1 stops where it is; the words start from this row's example and follow a queued tier's wait line); was: proposed (coordinator b5be8b17, 2026-12-01, the defect card 1 of the architecture review of 2026-11-30 names; read in source code, not run) | `specifications/026-tiered-and-cloud-execution/research/run-placement.md`, slice 5. A tier that went to the remote gave its local CPU permits back. When it comes back to run here (`whenLost: "local"`: the remote was lost during the run, its grant went back three times, it refused some files after the sync, or files failed there as not a Git repository), it waits for local permits again, asking every 2 s (`src/core/scheduler/local-permits.ts`). While it waits, status shows its files as running: `in the vitest tier of 8 test files running since 14:02:11`. Nothing says it waits for CPU, as a queued tier's line does. How often: only under `whenLost: "local"`, only after the remote admission was reached, and only when the local pool then refuses; not measured. The fix has two parts: the wait is recorded under the run's own key (under the lane's key the scheduler's own grant would end it), and the status line of a running tier gains words such as `...; back from remote box, waiting for CPU since 14:03:40: the host is busy (21 of 24 cores in use; ...); the daemon asks again every 2 s`. The words are new, so they are the human's to choose. Cost: one more entry in the wait row while such a run waits, two daemon log lines per wait, no new store read in status. | Status and a wait name a returning run that waits for CPU, with the reason a queued tier's wait gives; the line goes at the grant or the cancel; a queued tier's wait in the same lane is not ended by it; `status --json` unchanged for files without such a wait. |
