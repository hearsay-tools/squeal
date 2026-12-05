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

### Wave 28 of spec 018: runtime files that are missing (the human 2026-12-05, task 3de607ac: "Build both here"; coordinator 3de607ac; brief `specifications/018-ci-and-shared-results/tasks/wave-28.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-105 `--full` prints one `Runtime file conflict` line per test file that reads a missing runtime file, 114 lines for one missing file in the Squawk repository (runtime-conflict-lines) | running (worker 93cdd1e4, 2026-12-05); was: planned (approved by the human 2026-12-05, task 3de607ac: "Other rows: Build both here"; coordinator 3de607ac, brief `specifications/018-ci-and-shared-results/tasks/wave-28.md`) | Spec 026 D28 (runtime files), `src/core/status/runtime-files.ts` `runtimeFilesLines`. In a Squawk worktree without `.ai/qa/test-env.json` (19 of 28 worktrees on 2026-12-05), every browser spec gets its own line `Runtime file conflict: .ai/qa/test-env.json (missing) [web:<spec>]`, 114 in all; row 018-81 already names the path once in the import line. Decision for the human: the collapsed wording (for example one line per path and reason with a count of test files, the files in `--json`). | `--full` prints one line per missing or non-regular runtime file with the count of test files it blocks; `--json` keeps every test file; a status test with 114 readers of one missing file; the wording comes back to the human before it ships. |
| 026-106 deleting a test's required runtime file asks for a wake when the store holds an observation of that file, and the woken walk keys the test current at its stored key with the file still missing (woken-walk-missing-runtime-file) | running (worker 6dd351c1, 2026-12-05); was: planned (approved by the human 2026-12-05, task 3de607ac: "Other rows: Build both here"; coordinator 3de607ac, brief `specifications/018-ci-and-shared-results/tasks/wave-28.md`) | Spec 026 D28.3 (a tentative key needs each runtime file to be a regular file) and D28.4. A dormant worktree with `runtimeFiles` for test B (`data.json`) and a stored observation of `data.json` (CI's, or an earlier run's): deleting `data.json` puts the path back into B's closure through the observed entry, the deletion asks for a wake, and the woken baseline's walk keys B again at the stored key, current, with the file missing. Row 018-80's tests use a remote whose wake cannot lease to show the unkey. Decision for the human: whether a woken walk may adopt a stored pass while a required runtime file is missing, or must run or leave the test unknown. | A test at the dormant-wake seam: with the runtime file missing and its observation stored, the woken walk does not report B current from a stored pass (it runs B or leaves it unknown, as decided); the no-observation case unchanged; `test/keys/key-format.test.ts` passes. |
