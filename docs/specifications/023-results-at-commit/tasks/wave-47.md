# Wave 47 (rows 023-101, 023-102): card 3, the commit daemon client in its own folder; its waits in the wait engine. Use /worker.

The human, 2026-11-30 (task 8e9f68fe: implement all Strong cards; coordinator ff9429e9). Design: `research/commit-side.md`, decisions 5 and 6, "Counts that must move". Two rows, one after the other: 023-102 starts from 023-101's head.

Both rows: nothing a user sees changes. No text, exit code, JSON shape, deadline, pause or key moves. Do not edit `docs/`, `package.json`, `plugins/*/dist`, `src/cli/remote-outage-text.ts`, `src/cli/code-gate*.ts`, `src/core/proof/`, `src/core/daemon/`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files stay under about 300 lines.

## 023-101: the commit daemon client out of the `status-at-*` files

Shape: slice. A move: no line of logic changes. If a move seems to need a logic change, stop and ask.

Outcome: everything that reaches a commit daemon (make its worktree, start it, ask, read, wake, wait) lives in `src/cli/commit-daemon/`; `src/core/commit-side/client.ts` holds the port the two commands and the tests give; proof imports no client code from a `status-at-*` file.

Read: `src/cli/status-at-daemons.ts` (all), `status-at-commit-ask.ts` (all), `status-at-start.ts` (all), `status-at-call.ts:187-235` (`commitAllowlist`, `environmentOf`), `status-at-now-ask.ts:40-56` (`keptAlive`), `status-at-after.ts:22-26` (`idOf`), `src/cli/proof-green.ts` and `proof-green-steps.ts` (their imports), `test/cli/status-at-kit.ts` (`NO_DAEMONS`, `standIn`: the stand-ins tests give).

First edit: create `src/core/commit-side/client.ts` exporting the type `CommitDaemonClient` with the members of today's `AtDaemons` that reach a commit daemon (`commit`, `commitAsk`, `commitRead`, `commitWake?`, `find`, and `wait`, which waits on any daemon's files), and `CommitDaemonInput`, as types only; in `src/cli/status-at-daemons.ts` make `AtDaemons extends RecordedJoins, CommitDaemonClient` with its own remaining members (`worktree`, `now`, `ask`). Typecheck: every test that builds an `AtDaemons` still compiles unchanged.

Then move, file by file, with `git mv` where a whole file moves:
- `status-at-commit-ask.ts` to `src/cli/commit-daemon/ask.ts` (all of it: `CommitAsked`, `askCommit`, `joinCommit`, `wakeCommit`, `readUntilQueued`, `Read`).
- From `status-at-start.ts` to `src/cli/commit-daemon/start.ts`: `SERVE_WAIT_MS`, `Started`, `StartCommit`, `spawnCommitDaemon`, `lockHolder`, `serveWait`. `worktreeStops` and `quietStart` are the working tree daemon's and stay.
- From `status-at-daemons.ts` to `src/cli/commit-daemon/client.ts`: the commit members of `realDaemons` as `realCommitDaemons(starts)`, `findCommitWorktree`, `withinCall`, `notMade`, `messageOf`; `realDaemons` spreads `realCommitDaemons(...)` and keeps `worktree`, `now`, `ask`, `recorded`, `joinRequest`.
- `commitAllowlist`, `environmentOf` (from `status-at-call.ts`), `greenDaemon` (from `proof-green.ts`), `keptAlive` (from `status-at-now-ask.ts`), `idOf` (from `status-at-after.ts`) to `src/cli/commit-daemon/` files named for what they hold; each old file imports them from there.
Every importer changes its import line only. No barrel: importers name the file.

Owns: `src/cli/commit-daemon/*` (new), `src/core/commit-side/client.ts` (new), the moved parts of the five source files above, import lines anywhere under `src/` and `test/`.

Done when:
- `src/cli/status-at-commit-ask.ts` does not exist.
- `grep -ho 'from "./status-at[a-z-]*.js"' src/cli/proof*.ts | sort -u` lists at most 4 files, and none of `status-at-daemons`, `status-at-start`, `status-at-now-ask`, `status-at-after`, `status-at-call`.
- `src/core/commit-side/` imports nothing from `src/cli`.
- `git diff --stat` against your base shows, for every test file, import lines only; every test passes: read `squeal status --wait 60000 src/cli/commit-daemon/client.ts src/cli/commit-daemon/ask.ts`, and run the pins (`test/cli/commit-side-pins-*.test.ts`), `test/cli/status-at-deadline.test.ts`, `status-at-setup-bound.test.ts`, `status-at-commit-daemon.test.ts`, `proof-green-daemon.test.ts`, `proof-dormant-wake.test.ts` once directly with `timeout 600`.

Final message: the new files with what each holds and its line count, every moved symbol with its old and new place, the checks with their real output.

## 023-102: the client's waits through the wait engine

Shape: slice. Harder row. After 023-101. Three steps, each its own commit, in this order. Do not start a step before the one before it passes.

Outcome: the four loops that poll a commit daemon are four rows of one table in `src/cli/wait/`, read through the wait engine's ports, with their timing pinned on a stepped clock before they move.

Read: `src/cli/wait/wait.ts` (`untilTaken`: the pattern of a loop over a table row and a decision function), `wait/table.ts:284-305` (`REQUEST_LOOPS`), `wait/decide.ts` (`decideRequest`), `wait/socket.ts` (`WaitPorts`, `REAL_PORTS`), `test/cli/wait/request-loop.test.ts` and `request-table.test.ts` (how a stepped clock tests a loop), then the four loops: `wakeCommit` and `readUntilQueued` (`src/cli/commit-daemon/ask.ts`), `serveWait` (`commit-daemon/start.ts`), `readyTree` (`src/cli/proof-green-steps.ts`).

Step 1, a clock and a pause for the loops as they are. Each loop takes `ports: Pick<WaitPorts, "now" | "pause"> = REAL_PORTS` as its last parameter and reads `ports.now()` where it reads `Date.now()` and `ports.pause(ms)` where it calls `sleep(ms)`. Nothing else changes: the same reads in the same order, the same pause lengths, `keptAlive` around what it wraps today (in `readyTree`: the commit call, each read and each pause). `serveWait`'s `probeDaemon` and `started.lives()` stay calls it makes.

Step 2, pins on a stepped clock: `test/cli/wait/commit-loops.test.ts`. For each loop, with a fake client whose answers the test scripts and a clock the test steps: what it reads per turn and with which bound; its pause (`wakeCommit` and `readUntilQueued` and `readyTree`: 250 ms; `serveWait`: 100 ms; each capped at the time left to its deadline); `readUntilQueued` makes one read even when the wait is already over, each read bounded by `askBy` and the loop by `deadline`; every end and its answer or text as a literal: `wakeCommit` false with no `commitWake`, past the deadline, on a refused wake, on a failed read, at the deadline, and true once `wakesEnded` reaches the wake; `readUntilQueued` on every ask queued or failed, on a setup `failed` or `changed`, at the deadline, on a failed read (the problem); `serveWait`'s three texts ("the commit daemon exited before it served <tree>", "the call's wait ended before the commit daemon in <tree> answered (starting)", "the commit daemon in <tree> did not answer in 60 s") and the 60 s cap against the call's bound; `readyTree`'s ready, failed, changed, read-failed and budget ends. The file passes on step 1's code.

Step 3, the table. In `src/cli/wait/`: a table `COMMIT_LOOPS` with one row per loop (`wake`, `asks`, `serve`, `setup`): its pause, its cap, what it reads; one decision function `decideCommit(row, record)` that says, from what a turn read and whether the deadline passed, end with this outcome or read again, with an exhaustive switch; one loop `untilCommit(ask, ports)` that reads, decides and pauses. The four functions become calls to `untilCommit` that word its outcome as today. Add the table's own test beside `request-table.test.ts`. Step 2's pins pass unchanged.

Owns: `src/cli/wait/` (new files and additions; change no existing row or function there), `src/cli/commit-daemon/ask.ts` and `start.ts` (the three loops), `src/cli/proof-green-steps.ts` (`readyTree` only), `test/cli/wait/commit-loops.test.ts` and the table's test.

Done when:
- `grep -rn "timers/promises\|setTimeout" src/cli/commit-daemon src/cli/proof-green.ts src/cli/proof-green-steps.ts` finds nothing but `keptAlive`'s own interval.
- Step 2's file has not changed since step 2's commit (`git diff <step 2 commit> HEAD -- test/cli/wait/commit-loops.test.ts` is empty) and passes.
- The pins (`test/cli/commit-side-pins-*.test.ts`), `test/cli/status-at-deadline.test.ts`, `status-at-setup-bound.test.ts`, `status-at-dormant-wake.test.ts`, `proof-dormant-wake.test.ts`, `proof-green-daemon.test.ts`, `proof-green-review.test.ts`, `proof-rereview.test.ts` and `test/cli/wait/*.test.ts` pass unchanged (once directly with `timeout 600`).

Final message: the three commits, the table's rows, the decision function's outcomes, the pins by loop, the checks with their real output, and any timing you could not pin with why.
