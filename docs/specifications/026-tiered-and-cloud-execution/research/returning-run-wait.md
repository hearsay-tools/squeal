# A run back from the remote that waits for CPU says so

Design for row 026-94, coordinator 64a131aa, 2026-12-01. Approved: the human, 2026-12-01 (task 8e9f68fe), on the rest of card 1 of the architecture review of 2026-11-30: "Fix the CPU-wait line only". It is the defect `run-placement.md` names under slice 5. Nothing else of card 1 moves: the grant, the two permit loops, the proxies and `lane.ts` stay as they are.

## The defect, reproduced

Read in source code by card 1's coordinator; run here. `test/scheduler/returning-run-wait.test.ts` drives a real scheduler, pool, store and status reader on the `basic` fixture. Its background tier's run does with its permits what the remote lane does: it gives them back (`LocalPermits.away`, as `admitRun` does), another daemon takes all four, and the run waits for them again (`LocalPermits.back`, as `runHere` does under `whenLost: "local"`). After two refused looks, status reads every file of the tier as

```
in the vitest tier of 5 test files running since 09:01:31
```

with the standing `{ kind: "running", lane: "vitest", since, files: 5 }`, and the worktree has no `pool-wait` row. Verified by experiment at `3832fa9357` (0.1.704), Node 26, one-minute load 1.3.

That the lane calls `back` before it runs a lost tier here is pinned by `test/runner-host/remote/lane-admission.test.ts`, "waits for local permits again before a run lost on the remote runs here". The reproduction does not build a lane.

## What is recorded, and under which key

The wait is one more entry of the `pool-wait` row a lane's wait already uses (`src/core/scheduler/pool-wait.ts`), with the same fields (`since` and the pool's reading at the last refusal), the same refresh (at most every 10 s) and the same liveness rules (a predecessor's row and a row not written for 30 s read as no wait).

Its key is the run's own: `run:<run id>` (`runWaitKey`). No lane has that form: a lane is a runner's name, `slow` with or without a runner, or `group:<group>:<runner>`. Under the lane's key the scheduler's own grant in that lane would end the returning run's wait, and the returning run's grant would end a queued tier's wait in that lane.

It is recorded where it is known: `TierPermits.back` (`src/core/scheduler/local-permits.ts`), the only place a run that holds no permit asks for one again. `TierPermits` is given the key when the scheduler builds it (`tiers.ts`, from `tier.runId`). The remote's name is not recorded: the permit object does not know it, and passing it would change `LocalPermits` (spec 021 D18) and `lane.ts`.

## The moments it adds

Each is a state read the change adds. A run that never gave its permits back, a `back` whose first look is granted, one whose first look finds a failed pool, and one whose signal is aborted before the first look read nothing new and write nothing.

1. **A refused look of `back`.** Right after that look's `take`, in the same synchronous step: the pool's gate (`PermitPool.gate`, what that look read), then the scheduler's clock and elapsed time once each and the calendar steps' total (`PoolWaits.refused`). The first refusal logs one line and writes the row; a later one writes the row at most every 10 s, or at once after a calendar step. `since` is the clock's reading at the first refused look, not when the permits went back and not when the run started.
2. **The granted look after at least one refusal.** The clock and elapsed time once each, one log line, one write of the row without the entry (the row goes when no wait is left).
3. **A cancel, or a pool that failed, after at least one refusal.** The same reads, one log line, one write. The run then ends cancelled, or runs at the grant it gave back.
4. **Status.** No read is added. The entry is taken from the waits status already reads once (`publishedPoolWaits` in `standingsOf`), by the id of the open run it already read for the file.

## When the line goes

At the grant; at the cancel of the tier; when the pool fails and the run goes on without a grant; when the daemon's scheduler closes (it clears every wait); and, as a queued tier's line, when the daemon stops looking for 30 s or is replaced.

## The words

A running file whose run has such a wait gains one clause after its tier words and before any other clause (a yield, an overrun, a kept yield, a slow pass's setup). The reason and the "since" form are the queued tier's line, built by one function both lines use:

```
in the vitest tier of 8 test files running since 14:02:11; back from the remote, waiting for CPU since 14:03:40: the host is busy (21 of 24 cores in use; Squeal's daemons hold 7 of 12 test slots); the daemon asks again every 2 s
running since 14:02:11 in the vitest lane; back from the remote, waiting for CPU since 14:03:40: the host is busy (Squeal's daemons hold 4 of 4 test slots); the daemon asks again every 2 s
```

The row's example said `back from remote box`. The name is left out: it is not known where the wait is recorded, the `Remote:` line of status names the remote and its state, and nothing an agent does next depends on it.

`squeal status`' `Outstanding:` block, a named wait's pending and deadline lines read the clause. In `--json` a `running` standing with such a wait, and its entry under `wait.testFiles`, gain `pool` with the fields a queued file's `pool` has. Files of a run with a wait do not share a line with files of a run without one. A file without such a wait reads as before in text and `--json`.

The daemon's log, two lines per wait:

```
the pool refused run 6f1c…, back from the remote: it waits for CPU (21 of 24 cores in use; Squeal's daemons hold 7 of 12 test slots); the daemon asks again every 2 s
the pool granted run 6f1c…, back from the remote, after 63 s of waiting for CPU
run 6f1c…, back from the remote, stopped waiting for CPU after 63 s with no grant
```

The second or the third, never both. A lane's two lines do not change.

## Not in the row

The remote machine's own permit wait is still not in status (proposed row 026-91). A run lost under `whenLost: "local"` whose pool is full and whose `whenFull` is not `local` is left not run (proposed row 026-89). Neither changes here.
