# Spec 026 Wave 32: a run back from the remote that waits for CPU says so (row `026-94`)

Approved: the human, 2026-12-01, task 8e9f68fe ("Fix the CPU-wait line only"). The contract is `research/returning-run-wait.md`: read it whole before any edit; its words and log lines are exact. Coordinator 64a131aa. One worker, one row. Shape: **slice**. Use /worker.

**Outcome.** While a background run that gave its CPU permits back waits for them again, the wait is in the `pool-wait` row under the run's own key, and the running line of its files says so.

## Rules

- You are new to this repository. Read `CLAUDE.md`, `docs/styleguide.md`, the design file, then only the files named here.
- Edit nothing under `src/core/runner-host/`, `src/core/scheduler/placement/`, `src/core/capacity/`, and not `src/core/types/runner.ts` (`LocalPermits` keeps its two members). Do not edit `docs/board*`, any `spec.md` or `status.md`.
- Change no existing test assertion and delete no existing test. Add cases to existing files, or new files. The one exception is `test/scheduler/returning-run-wait.test.ts`, which pins today's line and is yours to turn into the new one.
- Every output a file without such a wait gets stays byte-equal: text, `--json`, the daemon's log lines of a lane's wait.
- Do not run `pnpm run build`; do not commit `plugins/*/dist`. Never run the full suite. A direct run gets explicit paths and a timeout: `timeout 600 pnpm exec vitest run <paths>`. Before you finish, read `squeal status --wait 60000 <changed paths>` once and report what is still pending as pending.
- Finish with `pnpm run lint` and `pnpm run typecheck` clean, commits on your branch, and a notes file `tasks/026-94/notes.md` under this spec's folder (decisions, any name you changed from this brief, what you did not verify).

## Seam and first edit

First edit: `test/scheduler/returning-run-wait.test.ts`. It passes today. Change its expectations to the design's: every file's standing is `{ kind: "running", lane: "vitest", since, files, pool }`, where `pool.since` lies between the clock before the run's `back` call and the clock at the read, and its gate is what the pool read (four of four slots held); the reason is the tier words plus `; back from the remote, waiting for CPU since <timeText(pool.since)>: the host is busy (<gateText(pool)>); the daemon asks again every 2 s`; the worktree's `pool-wait` row holds exactly one key, `run:<the run's id>` (`options.runId` in `gate.before`), and no `vitest` key; after the holder releases and the scheduler is quiet, the row is gone. It then fails; make it pass with the edits below.

| File | Edit |
|---|---|
| `src/core/scheduler/pool-wait.ts` | `runWaitKey(runId)` giving `run:<id>`; `PoolWaits.left(key)`: ends a wait with no grant (reads the clock and elapsed time as `granted` does, returns with no log and no write when the key has no entry, else one log line and one write); the three log lines of a run's wait, worded by the key's kind. A lane's lines stay as they are. |
| `src/core/scheduler/capacity.ts` | Two members on `TierCapacity`: one tells a run's refused look (the private `#told(key, false)`: the gate, then `PoolWaits.refused`), one ends a run's wait (`granted` true: `PoolWaits.granted`; false: `PoolWaits.left`). `take` does not change. |
| `src/core/scheduler/local-permits.ts` | A fifth constructor parameter, the wait's key or `null` (default `null`: nothing is recorded, as today). In `back`, `take` is called exactly as today. After a look that answers `WAIT_FOR_CAPACITY`, tell the refusal before the sleep. On a grant, a `null` (failed pool) or the loop's end by the signal, end the wait, only if this call told at least one refusal. |
| `src/core/scheduler/tiers.ts` | `tierPermits` passes `CAPACITY_RECHECK_MS` and `runWaitKey(tier.runId)`. Nothing else. |
| `src/core/types/standing.ts` | `pool?: PoolWait` on the `running` standing, documented. |
| `src/core/status/standing.ts` | In `standingsOf`, the running file's `pending` gains `pool` from `pool?.get(runWaitKey(run.id))` when its open run `run` is read and the entry exists. No other branch changes. |
| `src/core/status/next-step.ts` | One function builds `waiting for CPU since …: the host is busy (…); the daemon asks again every 2 s`; `queuedStep` uses it (its line byte-equal) and `runningStep` appends `; back from the remote, ` plus it to `where`, so every branch and the short form carry it. |
| `src/core/status/standing-groups.ts` | The `running` group id gains the wait's `since`, as the `queued` id has. |
| `src/cli/named-file-lines.ts` | `yieldFields` gives `pool` for a running standing too. |

## The moments, each with its pin

Eleven of seventeen candidates of these cards failed their first review on a state read that moved. The change adds these and no other; each needs a test that fails when it moves.

1. **No new read without a refusal.** A `back` with no `away` before, a `back` whose first look is granted, one whose first look answers `null`, one whose signal is already aborted: no call beyond today's `take` (none for the first and the last). Pin: a recording stand-in for `TierCapacity` in `test/scheduler/local-permits.test.ts`, the call list written out for each of the four.
2. **A refused look.** The gate is read once, after that look's `take` and before the sleep, with no `await` between; then `PoolWaits.refused` reads the clock and elapsed time once each. Pin: the stand-in's call list `take, refused, take, …`; with a real `TierCapacity` and `PoolWaits` on a counted clock, the row after the first refusal holds only `run:<id>`, its `since` is the clock's value at that look (not at `away`, not at construction), its gate is the pool's.
3. **The grant after a refusal.** One log line, one write, the entry gone. Pin: log lines and rows written out.
4. **A cancel after a refusal, and a failed pool after a refusal.** The `stopped waiting … with no grant` line, one write, `back` answers `null` (cancel) or the grant it gave back (failed pool). Pin: both cases.
5. **A lane's wait and a run's wait do not end each other.** Pin in `test/scheduler/pool-wait.test.ts`: both open; granting the run's leaves the lane's entry and logs the run's line; granting the lane's leaves the run's.
6. **Status reads nothing new.** Pin in a new `test/cli/status-wait-returning-run.test.ts` (seed as `test/cli/next-step-pending.test.ts` seeds a running tier, and `test/cli/status-wait-pool.test.ts` writes the row): count `store.meta.get` calls of a named read with and without the run's entry: equal.

## Done when

- `test/scheduler/returning-run-wait.test.ts` passes with the new expectations, and fails when `tierPermits` passes no key.
- `test/cli/status-wait-returning-run.test.ts`: a file of a several-file run and a file in a run of its own each read the design's line in the pending line and the deadline line; `--json` has `pool` in the entry and in the `running` standing; a wait under the lane's key only, a wait under another run's key, a predecessor's row and a row older than 30 s leave today's line and JSON byte-equal; two files of two runs, one with a wait, read on two lines.
- Pins 1 to 6 above.
- `timeout 600 pnpm exec vitest run test/scheduler/local-permits.test.ts test/scheduler/pool-wait.test.ts test/cli/status-wait-pool.test.ts test/cli/next-step-pending.test.ts test/runner-host/remote/lane-admission.test.ts test/status/group-yields.test.ts` passes with no existing assertion changed.
- Search `src/` for other code that words or lists a `running` standing's fields (`grep -rn 'quietCatchUp\|lastYield' src --include=*.ts -l`); if one needs `pool`, add it and say so; if a place outside your files does, stop and tell the coordinator.
- Benchmark: the coordinator runs it (`@scheduler`, 0.1.704 against the candidate, on boat.dev). You run none.

## Candidate and review

The coordinator verifies the tree, builds the candidate and has it reviewed (Sol, high effort, pinned to its SHA; told to check each moment above against the diff and that no file without such a wait reads differently). A question that is a product decision goes to the coordinator as one request with your default; continue on the default.
