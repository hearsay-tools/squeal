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

### Wave 35: a failed start releases its remote machine (Triage row `failed-start-remote-release`; finding `specifications/011-core/research/runner-assembly.md` "Found, not changed"; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-35.md`; coordinator 50012cdc)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-99 a daemon start that fails after its remote machine was acquired releases the machine | running (repair round 1, brief `tasks/wave-35.5.md`, after `reviews/0.1.734.md` FAIL; the human, 2026-12-01, task 8e9f68fe: "Q31 Release: B: give up after 30 seconds": the failed start's release capped at 30 s, then one log line "remote release did not finish in 30 s; left to the unused-machine prune"; candidate `cand/0.1.734` at `d358f19013`; coordinator 50012cdc); was: planned (coordinator 50012cdc, 2026-12-01); was: approved (the human, 2026-12-01, task 8e9f68fe: "Q26 Machine: Fix it now"; found by lane R while moving the runner assembly, `specifications/011-core/research/runner-assembly.md` "Found, not changed") | Today, when the daemon's start throws after its remote exists (for example while the listed runners are built), `beginExit` reaches the remote but nothing releases its machine: only the composite runner's close does, and the composite is not held yet. The daemon exits with "daemon exited: could not start: <error>" and the machine stays acquired, awake, until another daemon of the worktree takes it or the unused-machine prune removes it (`keepHours`, default 8). Frequency: not measured, no report. Owner: spec 026 (the remote lane), in `src/core/daemon/runner-assembly/`. What a user sees stays the same exit text; the machine is put to sleep or released at once, as a clean stop does. A release that itself fails must not hide the start's error or hang the exit. | A start that fails after the remote was created releases the remote's machine before the daemon exits, exactly once, also when an acquire is still in flight (the abort stays) and when the release rejects (the start's error is still the one reported, the exit is not delayed past the stop's own bound); the pin in `test/daemon/runner-assembly/order.test.ts` marked CORNER asserts the release; a start that fails before the remote exists and a clean stop behave as today. |
