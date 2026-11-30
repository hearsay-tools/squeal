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

### Wave 24: disk refusal recovery and retry status (gh-330; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-24.md`; coordinator 2d15e60a)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-59 recheck a refused remote's disk on a bounded schedule, name the next check, and report an unlisted selection as unknown | planned (approved, the human, 2026-11-30, task 2d15e60a, option A: recovery plus status, no local fallback) | [#330](https://github.com/hearsay-tools/squeal/issues/330), [research/issue-330.md](../../specifications/026-tiered-and-cloud-execution/research/issue-330.md); D8.3, D11, D12, D14.5-D14.7, D15.3-D15.5, D17; 021 D13. A degraded-disk refusal is cached per machine incarnation, so reconnects reuse it for as long as demand keeps the machine awake (65 min reported on 0.1.670; probe `research/probes/issue-330/`); only one replacement per share. Status names no recheck time or command. Comments 2 and 4 (0.1.675): while the remote is refused or unreachable the worktree's test files are unlisted and the selection reads empty, so a consumer (Squawk `prepr`) says "no test selects this path". `whenLost: "not-run"` unchanged: nothing runs locally. | While files wait on a refused remote, disk health is measured again on a bounded schedule rather than reused, and replacements follow a bounded budget; status, named waits and proof name the refusal, the time of the next health check and the command that forces one; the selection for an unlisted worktree under a refused or lost remote reads unknown with its reason, in text and JSON, never empty. Tests cover repeated refusal, a recovered disk, a healthy replacement, budget exhaustion, idle release and reclaim, and verdicts after recovery; under `not-run` unrun files stay unknown and nothing runs locally. |
