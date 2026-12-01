# Spec 026 Wave 34: the lease behind the shared tree (rows `026-97`, `026-98`)

Approved: the human, 2026-12-01, task 8e9f68fe ("Yes, fix it now"). The contract is `research/remote-tree-owner.md`, its sections "A late heartbeat alone frees no lease" (row 026-97) and "A daemon that lost its lease while busy lets go when the run ends" (row 026-98): read the whole file and `research/remote-mixed-tree-failures.md` (findings F2, F3; probes E1, E2 in `research/probes/remote-mixed-tree/lease.probe.test.ts`) before any edit. Coordinator c600901c. Two workers, one row each, disjoint files. Shape: **slice**. Use /worker.

## Rules for both

- You are new to this repository. Read `CLAUDE.md`, `docs/styleguide.md`, the two research files, then only the files your row names.
- Edit only the files your row names. Do not edit `docs/board*`, any `spec.md` or `status.md`, `src/core/runner-host/remote/lane*.ts`, `tree-owner.ts`, `tree-host.ts`, `src/core/runner-host/host.ts`, `protocol.ts`, `connection.ts` (row 026-96's worker is in them), `src/core/daemon/daemon.ts`, `src/core/scheduler/`, `src/core/runner-host/remote/providers/`.
- Change no existing test assertion and delete no existing test. If an existing test fails after your edit, stop and ask the coordinator which, before changing it.
- Test first: write each new test, run it, keep its failing output for your notes; then make it pass.
- Squeal's own background results in this worktree can be wrong (the defect being fixed). Accept your work only on direct runs: `timeout 600 pnpm exec vitest run <paths> --maxWorkers=2`, one run at a time, explicit paths, always with the timeout. Never the full suite. Read `squeal status --wait 60000 <changed paths>` once before you finish and report it as a second opinion, pending as pending.
- Never connect to a real remote machine: the tests' fake cloud only (`test/runner-host/remote/share-fixture.ts`). Do not edit `~/.config/squeal/remote.json` or `squeal.config.json`. Do not run `pnpm run build`; do not commit `plugins/*/dist`.
- Finish with `pnpm run lint` and `pnpm run typecheck` clean, commits on your branch, and a notes file `docs/specifications/026-tiered-and-cloud-execution/tasks/<row>/notes.md` (decisions the design did not settle, each new test's red output before the fix, what you did not verify).

## Row 026-97: a late heartbeat alone frees no lease

**Outcome.** `recordedDaemonLiveness` answers `absent` only when no process holds the worktree's daemon lock; a daemon whose heartbeat is late keeps its lease.

Files: `src/core/daemon/ensure.ts` (`recordedDaemonLiveness` and its comment only), the comment above `leaseExpired` in `src/core/runner-host/remote/lease.ts` (no code there), new `test/daemon/recorded-liveness.test.ts`, new `test/runner-host/remote/lease-late-heartbeat.test.ts`.

First edit: `test/daemon/recorded-liveness.test.ts`, the four cases of the design's "Tests". Find how other tests under `test/daemon/` make a store with a daemon record and a worktree (`grep -rn "heartbeatAt" test/daemon test/helpers | head`), and the lock's path with `lockFileFor(commonDir, worktreeIdFor(root))` (`src/core/store/paths.ts`); hold it with `acquireDaemonLock` (`src/core/daemon/lock.ts`). Then the edit: after the store read (connection closed) did not say `alive`, `absent` when the lock file is missing or `acquireDaemonLock` takes it (release at once), else `unknown`; a probe that throws: `unknown`. Reuse `lockFree` of `src/core/presence/marks.ts` only if importing it makes no import cycle; else call `acquireDaemonLock` directly.

The three state reads and their pins are in the design ("State reads, each with its pin"); each is a test case.

Done when: the two new files are red before and green after; `timeout 600 pnpm exec vitest run test/runner-host/remote/lease.test.ts test/runner-host/remote/slot-lease.test.ts test/runner-host/remote/prune-keep.test.ts test/runner-host/remote/prune-pools.test.ts test/runner-host/remote/prune-unused.test.ts test/runner-host/remote/prune.test.ts test/runner-host/remote/machine-share-lease.test.ts --maxWorkers=2` stays green unchanged.

## Row 026-98: a daemon that lost its lease while busy lets go when the run ends

**Outcome.** Told its lease was taken while a lane has a run in flight, the machine share closes its lanes' channels at the first `activity()` after the lanes are free, and its next reach claims a machine again.

Files: `src/core/runner-host/remote/machine-share.ts` only, new `test/runner-host/remote/machine-share-lease-lost.test.ts`.

First edit: the new test file, from probe E2 (`lease.probe.test.ts`, second `describe`: copy its setup with corrected import paths). Change its ending to the design's: after `busy = null`, call `share.activity()`; expect the lane's `sleep` to have run once, then `await share.reach()` and expect `share.current()?.id` to differ from the first machine and the log to hold "no longer this worktree's; reaching another". Add the two other cases of the design's "Tests". Then the edit in `machine-share.ts`: `leaseLost` keeps what `sleepAll` answered; on `{ busy }` (or a rejection) it remembers `{ machine: m, incarnation }`; `activity()` (line 896) keeps `last = now()` first and then, with a loss remembered, drops it when `machine !== m`, the incarnation moved, `awake` is true or `exited()`, else runs the same `sleepAll(m, <close the master>)` unless one such retry is in flight, and drops the memory when it answers `slept`.

The two state reads and their pins are in the design; each is a test case.

Done when: the new file is red before and green after; `timeout 600 pnpm exec vitest run test/runner-host/remote/machine-share-lease.test.ts test/runner-host/remote/machine-share.test.ts test/runner-host/remote/machine-share-exit.test.ts test/runner-host/remote/lane-sleep.test.ts test/runner-host/remote/daemon-lane-sleep.test.ts --maxWorkers=2` stays green unchanged.
