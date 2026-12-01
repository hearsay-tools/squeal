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

### Wave 33: a remote host serves a tree only while it is its worktree's (defect row `remote-mixed-tree-failures`; design `specifications/026-tiered-and-cloud-execution/research/remote-tree-owner.md`; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-33.md`; coordinator c600901c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-96 a remote host whose tree was handed to another worktree writes nothing more there and answers no run from it | running (worker 0dba53e7, antigravity gemini-4-neon high, from `9734ff7f24`); approved (the human, 2026-12-01, task 8e9f68fe: "Yes, fix it now", asked whether one coordinator should fix the shared-machine defect, beginning with: a run whose remote folder changed owner is refused and keeps nothing; until then the shared machine stays on: "Leave it on"); from Triage row `remote-mixed-tree-failures` | `research/remote-tree-owner.md`. `owner.json` holds the owner and a random mark of the hand-over that made it the owner (`tree-owner.ts`); another owner's attach writes a taking record before it sweeps. A host keeps the hold its first `tree` request got and reads the record again before each write, install and setup, before each run, and after a run's proof read before its reply (`tree-host.ts`, `host.ts`). A hold that is gone fails the request with an error marked `ends` (`protocol.ts`), on which the daemon's connection counts the host lost (`connection.ts`): the lane keeps nothing of the run, goes down and connects again, which claims a machine under the lease rules. No file under `remote/lane*.ts` changes. Visible, as the human decided: such a run reads as not run (the existing reason kind `remote-lost`, its `why` the host's sentence) where it could read pass or fail; under `whenLost: "local"` its files run here. Not in this row: the lease's own rules (a late heartbeat, a daemon that lost its lease), the proof's inputs under remote planning, one write in flight at the hand-over, daemons of older releases (they do not read the record). | The five test files of the design's "Tests" table are red at `6bf8783a77` and green after; the probes' scenarios E3a to E3d, with the foreign writer attached as another owner inside the run, keep 0 of 4 results of that run (4 of 4 before); the named hand-over, lock, lost-host and lane tests stay green unchanged; the candidate's CI is green. Accepted on direct runs and CI, not on Squeal's background results. |
