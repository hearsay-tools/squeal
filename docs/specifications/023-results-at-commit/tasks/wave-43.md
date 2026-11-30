# Wave 43 (row 023-94, issue #329): a commit daemon wakes a dormant remote. Use /worker.

The human, 2026-11-30 (task f9850cc2, "go" on the three-part fix; coordinator 7572e314). One row. Harder row.

## 023-94: a commit daemon's start opens every runner; proof and `status --at --run` name a remote that lists nothing

Shape: repair (a failing test first, then the fix).

Outcome: `squeal proof` and `squeal status --at --run` on a repository whose remote starts on demand list, key and run a named test file at HEAD, and say why when the remote lists nothing.

Read: issue #329 (`gh issue view 329 --comments`), `research/issue-329.md` (the correction of 2026-11-30 is the cause), spec 023 D5, D7.3, D7.6, spec 026 D1.2, D14.3, D14.5, D21.3, `test/scheduler/dormant-remote.test.ts`, `test/scheduler/deferred-keying.test.ts`, `test/cli/proof-green-daemon.test.ts`, `test/cli/status-at-commit-daemon.test.ts`.

**Step 1, the failing tests, their own first commit.** With the existing fake-remote and commit-daemon fixtures: a commit daemon under an on-demand remote (`runners: "all"`, no `start` field), one named listed test file. Expected: listed, keyed and run, through proof's green side and through `status --at --run`. The same under a policy with no test group at `edit` or `pause` and no remote. Run them on the unfixed code. Send the coordinator the result as a question before any product edit. If any of them passes on the unfixed code, stop there: the cause is wrong and the human decides.

**Step 2, the fix.**

1. A commit daemon's start is an explicit request. Seam: `CommitStart.#start` in `src/core/daemon/commit-start.ts`, after `ports.run()`. Lead: one additive public method on the `Scheduler` that awaits the existing `#wakeKeying(ALL_RUNNERS)` path (wake the remote, hold the runners open, run the owed baseline); setup reads `starting` until it ended, then `ready`. Do not change the bodies of `#start`, `#wakeKeying`, `#wokeWaiting` or `#wakeDormant`, and do not change a working-tree daemon's start: `dormant-remote.test.ts` "a clean start stays dormant" stays as it is.
2. An honest reason when the wake lists nothing. Lead: setup stays `ready` (checkout, install and start are done) and the reason is read from the remote summary the daemon stores, with the texts `squeal status` uses (`remoteDormant`, `leaseWaitOf`, `dormantUnlisted`, `leaseWaitUnlisted`, `listingFailedOf` in `src/core/status/remote-status.ts`), in `blockedTexts` (`src/cli/proof-green.ts`) and in the `status --at --run` answer (`src/core/daemon/at-asks.ts` `choose`, `src/cli/status-at-commit-ask.ts`). If the stored summary cannot tell these states apart, report it before adding a setup phase. `no runner lists it at <HEAD>` stays for a completed listing that excludes the file. The retry command is the call itself.
3. A reused commit daemon whose listing is still absent (its first wake found no pool, or the remote was refused or lost) is woken again by the next `squeal proof`, `status --at --run` or `status --at --wait`. A plain `status --at` read never wakes: a wake from any fourth caller is a product change, so ask first.

Owns: `src/core/daemon/commit-start.ts`, `commit-mode.ts`, the `#makeCommitStart` ports in `daemon.ts`, `src/core/daemon/at-asks.ts`, `src/cli/proof-green.ts`, `proof-green-rows.ts`, `src/cli/status-at-*.ts`, the one additive method in `src/core/scheduler/scheduler.ts`, their tests, new tests under `test/daemon/commit-*`, `test/cli/proof-*`, `test/cli/status-at-*`.

Leave alone (row 026-58, coordinator 440d2df9, in review as `cand/0.1.674`): `src/cli/retry.ts`, `src/cli/remote-outage-text.ts`, `src/cli/wait/**`, `src/core/status/{next-step,unknown-files,remote-status}.ts` (call its exports, do not edit them), `src/core/scheduler/{failures,revision,outage-recovery}.ts`, `requeueUnknown` and `requestRetries` in `scheduler.ts`, `src/core/runner-host/remote/{lane,lane-planning,daemon-lane}.ts`, `runner-gate.ts`. Also `docs/`, `package.json`'s version, `plugins/*/dist`. No key-format change. Do not run `pnpm run build`.

Done when, as tests:

- Step 1's tests pass.
- A wake that lists nothing reads as dormant, lease wait (a stack with no pool free), refused or lost, with the retry command, the same in proof's text and JSON and in `status --at --run`; the retry on the reused daemon wakes again and gets a verdict once a remote serves.
- A completed listing that excludes the named file still reads `no runner lists it at <HEAD>`.
- Cold and reused commit daemons; a reused daemon with rows does not list again.
- Proof waits within `--timeout` while the first wake connects, and reads `not run (budget)` past it.
- Clean-checkout provenance and the exit code with no verdict are unchanged.
- A plain `status --at` read on a dormant commit daemon wakes nothing.

Finish: lint, typecheck, `squeal status --wait 60000 <changed paths>`; a direct `pnpm exec vitest run` only with explicit paths and a timeout, and say why. No full suite, no real remote machine, no orphan processes. Final message: the step 1 failure output, the decisions the spec did not settle (what setup reports, where the reused daemon's wake sits), every exported name and type you added, and the wording of each new text. Benchmark cells: `@quick` (the coordinator runs it).
