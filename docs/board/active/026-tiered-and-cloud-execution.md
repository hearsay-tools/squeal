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

### Wave 43: `runtimeFiles[].createdByRun` for run-created runtime files (brief `specifications/026-tiered-and-cloud-execution/tasks/wave-43.md`; coordinator a3bdc5e5)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-111 `runtimeFiles[].createdByRun` avoids fresh-worktree double-runs for run-created runtime files while verifying presence at run end | review (candidate `cand/0.1.770-026-111`, worker aef5a7b4 claude opus, coordinator a3bdc5e5, 2026-12-06); was: running (worker aef5a7b4 claude opus, coordinator a3bdc5e5, 2026-12-06); planned (coordinator a3bdc5e5, 2026-12-06); approved (the human, 2026-12-06, "Get it done. Make sure relevant docs are updated as well") | Spec 026 D28.3 (amended 2026-12-06). Add optional `createdByRun?: boolean` (default `false`) to `RuntimeFileRule`. Missing `createdByRun` paths apply without entering `missing` or causing tentative/unverified missing conflicts (non-regular files still conflict), keeping steady-state keys byte-identical. After a completed run, any applied `createdByRun` path still missing or non-regular stores nothing (scheduler and `squeal code`) and marks the file `unknown` naming the path(s) with no re-run. Flipping `createdByRun` mid-run discards/refuses to keep. Update all four `policy.md` and three `setup/SKILL.md` copies. | Unit, scheduler, `run-evidence` / code-gate, key-validity (`test/keys/key-format.test.ts` passes with `KEY_FORMAT_VERSION` unchanged), and `test/harness/setup-skill.test.ts` tests cover all cases; regression test proves a missing `createdByRun` file created mid-run stores on the first run in one pass (`--wait` exits 0); lint and typecheck pass; `@scheduler` bench pair compared before review if needed. |
