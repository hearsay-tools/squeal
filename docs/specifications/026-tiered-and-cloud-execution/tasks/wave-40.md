# Wave 40: recover an ended remote without restarting the daemon (row 026-108)

Row `026-108` (`docs/board/active/026-tiered-and-cloud-execution.md`, Wave 40) holds issue #343 and the joined issues #341, #351 and #352, approved by the human on 2026-12-02 (digest `docs/triage/2026-12-02-digest.md`, groups A and M). Coordinator `7e70c1ae`. None of the original incidents was reproduced; each slice starts with a test that reproduces its failure at source level.

Read first: `research/issue-343.md`, `research/issue-341.md`, `../011-core/research/issue-351.md`, `../011-core/research/issue-352.md`, the comments on #343 (`gh issue view 343 --comments`), spec 026 D7.3, D8.3, D12, D14, D15, spec 021 D13, spec 011 C4, C6, C9, C15.

## Rules for every worker of this wave

- Use `/worker`. Shape: repair, reproduction first.
- Do not edit `docs/board*`, `docs/specifications/*/spec.md`, `status.md`, `package.json`, `install.sh` or `plugins/*/dist/`. Do not run `pnpm run build`.
- Test first: write the regression test, show it fail on `2d464fe6de`, then fix. If the test passes on that commit, change no code for that slice and record it in the notes file.
- Stop and report, do not decide, when a fix needs: a local run under `whenLost: "not-run"`, a forced replacement of a running daemon, a requeue of source-path selections beyond C15, or a new config key. Those are the human's.
- Never store PASS or FAIL for a file that did not run. Files that cannot run stay UNKNOWN with their reason. Keep revision and environment provenance.
- Out of scope (separate approved rows): 026-76 (`not connected` reason), 026-92 (outage `since` time), 026-93 (status says awake while files list the remote unreachable). Leave `src/core/scheduler/placement/` alone (sibling row 026-108's area).
- Checks: touched tests with `pnpm exec vitest run <paths>` on Node 26 and on Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths>`), `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed paths>`. No full suite. Give each vitest run a timeout (`timeout 900`). Run `test/harness/work-per-call.test.ts` if a hook path gains store calls.
- One commit per slice, message `fix(026-108 S<n>): ...` (or `test(...)` for a test-only slice). Write `tasks/wave-40-notes.md`: per slice, the reproduction, its result on `2d464fe6de`, the fix, and decisions the spec did not settle.
- End with every exported name you added or changed.

## Slices

**S1. An ended machine is acquired again.** `src/core/runner-host/remote/machine-share.ts` `reachOnce` wakes a retained machine and never acquires while `machine !== null`; Agent37's `providers/agent37/machine.ts` wake throws a plain error when the instance is gone (probe: 3 wakes, 0 acquires, `research/probes/issue-343/reach.mjs`). Fix: a wake that proves the instance gone (a typed error from the provider, not a message match) drops the retained machine and releases its claim, so the next reach acquires. Also: an explicit request (`squeal retry`, `squeal run`, a rerun of `squeal proof`, whose message says "run the same squeal proof again to wake it") reaches the remote past the lane's backoff in `lane.ts` instead of answering with the cached outage. Tests: `test/runner-host/remote/` (machine-share, lane-reconnect), both loss policies; under `not-run` nothing runs locally.

**S2. A new daemon recovers its predecessor's outage.** `lane.ts` raises `onRecovered` only after an outage it saw itself (`hadOutage`), so after a restart or handover files left UNKNOWN by an outage stay UNKNOWN (#352: 695 files). Fix in `src/core/daemon/runner-assembly/remote.ts` and `src/core/scheduler/outage-recovery.ts`: on the first ready connect, files whose stored reason passes `healsOnRecovery` and the predecessor's pending outage request are re-planned and acknowledged. Unrelated UNKNOWN files stay. Test: seed a store with outage rows and a pending request, start, connect ready, see them planned and the request acknowledged.

**S3. A named wait with no possible verdict returns at once.** `src/cli/wait/named.ts` and `src/cli/status-wait-ask.ts`: with selected files held by a recorded outage and nothing in flight that can produce a verdict (no reach in progress, no live acknowledgement of the request), the wait returns before its deadline with the blocker and the supported command, instead of timing out (#343: 103 s; #351). While the daemon is acquiring or recovering, it keeps waiting. Add one line on a lost remote to each harness copy of the squeal skill (`plugins/*/skills/squeal/SKILL.md`, `plugins/codex/seed/`; the copies differ, `test/harness/skill*.test.ts` pin them): what the outage message means and which command retries. Tests: `test/cli/remote-lost-asked.test.ts` and a named-wait test with the #351 fixture.

**S4. Recovery is bounded and never stalls the daemon.** `src/core/scheduler/request-intake.ts` `afterRunnerWork` awaits remote recovery planning under the scheduler lock (#341, #352; #343 comment of 2026-12-02: recovery repeated more than 12 times with no verdict). Test first with a recovery planning held on a deferred promise: heartbeat writes and a second scheduler request still proceed, and the recovery ends after a finite bound with the files UNKNOWN and a reason. Fix to the bound or the lock, whichever the test shows.

**S5. `squeal start` names an older daemon with a late heartbeat.** `src/cli/start.ts`, `src/core/daemon/ensure.ts`: an older daemon that answers ping but whose heartbeat is late is reported as such, with the supported command (`squeal stop && squeal start`), not as "alive". No automatic replacement. Test beside `test/daemon/start-short.test.ts`.

## Dispatch

One shared worker at a time: W1 takes S1 to S3, then W2 takes S4 and S5 (`--backend claude --model opus --effort high`). Before review the coordinator compares the `@scheduler` cells, base release paired with the candidate (`bench/boat-run.sh`), and writes the result in the notes file.
