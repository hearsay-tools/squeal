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

### Wave 34: the lease behind the shared tree (defect row `remote-mixed-tree-failures`; design `specifications/026-tiered-and-cloud-execution/research/remote-tree-owner.md`, its last sections; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-34.md`; coordinator c600901c)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-97 a late heartbeat alone frees no lease: a daemon is confirmed absent only when no process holds its daemon lock | review (round 1 FAIL on cand/0.1.723 at `3e6bef5757`, `reviews/0.1.723.md`: one proven blocker B1 in row 026-98, a close in flight shut the master of a machine the share had claimed again; row 026-97 fits; repaired by the coordinator on cand/0.1.723 at `2931ead15b`, CI 46660525537, re-review PASS on `2931ead15b` (`reviews/0.1.723.md`, last section); it waits for its landing turn after lane V (0.1.724) and the gate (0.1.725), then is rebased, takes a number above theirs and is rebuilt); approved (the human, 2026-12-01, task 8e9f68fe: "Yes, fix it now"; the same approval as row 026-96, second row of the defect) | `research/remote-tree-owner.md`, "A late heartbeat alone frees no lease". `recordedDaemonLiveness` (`src/core/daemon/ensure.ts`) answers `absent` for a stale or missing daemon record only when the worktree's daemon lock is missing or free, else `unknown`; `leaseExpired` is unchanged, so `unknown` falls to `LEASE_TTL_MS`. Its four callers (the lease, the two prunes, `squeal remote list`) get the rule at once. What a user can meet: a dead daemon's lease is free as fast as today; a live daemon with a late heartbeat keeps its machine; a stuck daemon that holds its lock keeps it until 10 min after its last renewal. | `test/daemon/recorded-liveness.test.ts` and `test/runner-host/remote/lease-late-heartbeat.test.ts` are red before and green after; `lease.test.ts`, `slot-lease.test.ts` and the `prune-*.test.ts` files stay green unchanged; candidate CI green. |
| 026-98 a daemon that lost its lease while a lane was busy closes its channels when the run ends | review (round 1 FAIL on cand/0.1.723 at `3e6bef5757`, `reviews/0.1.723.md`: one proven blocker B1 in row 026-98, a close in flight shut the master of a machine the share had claimed again; row 026-97 fits; repaired by the coordinator on cand/0.1.723 at `2931ead15b`, CI 46660525537, re-review PASS on `2931ead15b` (`reviews/0.1.723.md`, last section); it waits for its landing turn after lane V (0.1.724) and the gate (0.1.725), then is rebased, takes a number above theirs and is rebuilt); approved (the human, 2026-12-01, task 8e9f68fe: "Yes, fix it now"; third row of the defect) | `research/remote-tree-owner.md`, "A daemon that lost its lease while busy lets go when the run ends". `machine-share.ts` only: the share remembers a loss it could not act on (machine and incarnation) and asks again at each `activity()` until it slept or the machine, incarnation, awake state or exit changed. Nothing in status or delivery changes; the log line is today's. | `test/runner-host/remote/machine-share-lease-lost.test.ts` is red before and green after (probe E2 as a test, and the pin that a reach in between drops the memory); `machine-share-lease.test.ts`, `machine-share.test.ts`, `machine-share-exit.test.ts`, `lane-sleep.test.ts` stay green unchanged; candidate CI green. |
