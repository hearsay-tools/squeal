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

### Wave 20: Slice 2, settings, slot registry and the Jest gate (approved, the human 2026-11-29, session `1f47b4e0`; spec Part 4; brief `specifications/026-tiered-and-cloud-execution/tasks/wave-20.md`; coordinator 2e847bcf)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-49 pools and stacks in `remote.json` | review (candidate `cand/0.1.671` at `9db8dc4df`, CI 46302486340, reviewer bdf2d485; worker 2396a6e8, 2026-11-29) | D18, D19.8: `pools`, stacked entries (`stack`, `start`, `whenFull`) and their validation, `stackFor` over both entry shapes, `laneOfRecord`, the live `maxLeases` read. No daemon wiring: `remoteLaneFor` still answers legacy entries only. | Tests: each D18 problem leaves out only its pool or entry; a `local` pool rejects every key but `provider` and `maxLeases`; `start` and `whenFull` defaults; a legacy entry reads as one anonymous pool and loads as in 0.1.670; `laneOfRecord` by pool, by repository, and for a legacy record under a stack; `maxLeases` read from an edited file. |
| 026-50 slot records and pool-scoped machines | review (candidate `cand/0.1.671` at `9db8dc4df`, CI 46302486340, reviewer bdf2d485; worker b9c7a578, 2026-11-29) | D19.1 to 7, 9: `provider: "slot"` records, claim (lowest free `slotIndex`, live cap, before any provider call), expiry, heartbeat folded with a machine lease, release; `pool` on machine records and `MachineGroup`. | Tests: a frozen 0.1.670 reader and writer keep slot and pooled records whole and never claim or evict a slot; two processes racing for the last lease, one wins; expiry by scope; one registry write renews slot and machine lease; pools of one provider, repository and template never claim or evict across. |
| 026-51 Jest members gated while the remote is dormant | review (candidate `cand/0.1.671` at `9db8dc4df`, CI 46302486340, reviewer bdf2d485; worker 408b6ebe, 2026-11-29) | D24: a regression test that fails on 0.1.670, then the dormancy-only gate for `jest` members. | A dormant remote with a Jest project makes no keying call to it and no provider call at start; a wake hands it what it missed; D1 deferral still never shuts Jest. |

### Wave 21: Slice 2, the pool router and the prune by pool (brief `specifications/026-tiered-and-cloud-execution/tasks/wave-21.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-52 pool router | running (worker e4a6d680, 2026-11-29) | D20, D21.1 and 2, D23.1: dormant stack, bind walk, spill, deferred `wrap()`, bound to `local`, idle release and re-claim, exit; `whenFull` `"local"` and `"not-run"`. | Tests: a stacked worktree holds no lease until a wake; fills `local`, then the next pool; spills on unreachable and 503, not on a refusal; `wrap()` after the bind; exit removes the slot; legacy entries unchanged. |
| 026-53 prune and CLI by pool | running (worker 4952dc6f, 2026-11-29) | D19.8, D23.2 and 3: every record-to-config lookup through `laneOfRecord`; expired slots pruned; `remote list` by pool with orphans; `ps` shows no slot as a machine. | Tests: a stacked agent37 machine is pruned and released by its pool's `keep` and `keepHours`; an expired slot is removed, a held one kept; `remote list` text and JSON of D23.2. |

### Wave 22: Slice 2, waiting for a lease, slot trees and proof (brief `specifications/026-tiered-and-cloud-execution/tasks/wave-22.md`, written when wave 21 is integrated)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 026-54 `whenFull: "wait"` | planned | D21.3 and 4: waiting summary that reads dormant, retry timer the exit aborts, the scheduler's owed wake at the bind, `run`, `status --wait` and Stop while waiting. | Tests: all pools full: no call blocks, a listing wait settles at once, Stop answers from stored results and names the wait; a freed lease binds and runs the owed work; exit ends the timer. |
| 026-55 one remote tree per slot on a capped `ssh` pool | planned | D22: `trees/repo-<hash>-slot-<i>` from the slot record's index, owner and `clean: true` on a worktree switch, no removal of sibling slot trees. | Tests: two worktrees on one capped `ssh` pool use two slot trees; a third worktree that takes a freed slot cleans it; an uncapped `ssh` pool keeps the per-worktree directory. |
| 026-56 Slice 2 end-to-end tests | planned | Proof: real daemons over the mock Agent37 API and a local ssh stand-in. | The cases of the spec's Slices table row 026-56 pass in CI. |
| 026-57 the skill's policy reference documents pools | planned | `plugins/*/skills/squeal/references/policy.md`: pools, stacks, `maxLeases`, `start`, `whenFull`, the lease held until the daemon exits, what an older Squeal does with the new file. | The four copies agree; the bundle check passes. |
