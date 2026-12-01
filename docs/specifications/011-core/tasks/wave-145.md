# Wave 145: review of cand/0.1.718 (rows 011-480 to 011-483, the runner assembly module). Use /reviewer.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 61e10b47, lane R). Candidate: branch `cand/0.1.718`, commit `f8bddb7f68db6a6c708ae55574b9061b362e1f9a`, on main `4e2cff864c` (0.1.717). Range: `4e2cff864c..f8bddb7f68`, nine commits, the last one the version and the bundles. Design: `research/runner-assembly.md`. Briefs: `tasks/wave-140.md`, `wave-142.md`, `wave-143.md`. Write `reviews/0.1.718.md`.

## What the candidate claims

Lines 970 to 1271 of `Daemon.#run` (`src/core/daemon/daemon.ts` at `4e2cff864c`), with the nine private methods and two functions only that range called, moved into `src/core/daemon/runner-assembly/` behind `assembleRunners(host, parts?)`. The daemon keeps one field for five. Then the three builds of a Vitest recovering runner became one function. Nothing a user or agent sees changes: no daemon log line, note, status text, moment a runner opens, or outcome of a failed start.

## The criterion (the human's, for every piece of this recount)

- A change a command's user can see is a blocker.
- A moved state read is a blocker: a read of the store, the file system, the policy, the environment, a clock, or of the daemon's own state (`#exit`, `#coverage`, `#loop`), that now happens at another statement, a second time, or across a yield it did not cross before. Compare each line of the design's "State reads, before and after" with the code on both sides.
- The piece's counts must have moved: the design's "Counts that must move", each recounted by you on the candidate.
- No rule left behind in a caller: after the move, `daemon.ts` must hold none of the six order rules as statement order a later edit could change, except awaiting `runners.opened` before the coverage writer, which the types hold (the provider exists only in that value).

## Where to prosecute

1. **Yields.** Before the move the range's awaits were: seven `await import(...)` one after another, the dormant listing (an awaited async method), and the opens. The candidate claims each is still there, in order, and that it adds exactly one: `await runners.opened` in `#run` resumes one turn of the microtask queue after the opens settled (design, "The module", last invariant). Find any other. `test/daemon/runner-assembly/yields.test.ts` pins two places; the coordinator found and had repaired two added yields there (commit `2df0ec9af8`). Look for a third: an `async` helper, a `.then`, a promise wrapped again.
2. **The exit.** Review 0.1.623 B1 (026 `reviews/0.1.623.md`). `#shutdown`'s first statement must reach the remote from the statement after its creation; a remote created after the exit began must be told at once. Pins: `test/daemon/assembly-exit-remote.test.ts` (through a real daemon; written and shown to fail before the move) and `test/daemon/runner-assembly/order.test.ts` (rule 2).
3. **Field timing.** Each verb of the handle acts from the statement that wrote the field before: the remote at adoption, the container reconcile where the container route sets it, the listing after its await, the Vitest runner and the composite just before the opens are read. A failed open must still leave a composite the shutdown closes. A build that throws after the remote exists leaves the remote unreleased, as before (design, "Found, not changed"): confirm it is as before, not new.
4. **What every command loads.** `src/cli/main.ts` imports `daemon.ts` statically. `test/daemon/static-imports.test.ts` pins the static imports of `daemon.ts` and what main reaches; the candidate may only shorten that list. Check that no module the range loaded only inside `#run` is now loaded at command start, and that the module's own static imports are of modules the first batch of `#run` loaded before, or that `daemon.ts` loaded statically before.
5. **The fold (row 011-483).** Workers and the words of a failure are read when a lane's runner is made, the lane's mark at each instance's creation; the remote start carries no `optimizer`; only the fast runner notes a recovery and closes when idle. `test/daemon/runner-assembly/vitest-builds.test.ts` was committed before the fold and passes unedited after it: check that with `git log`.
6. **The pins bite.** Rows 011-480 and 011-481 are tests only. Pick three of their tests and three of the module's, make the mutation each brief names, and report whether the test fails.

## Evidence the coordinator has, to check and not to trust

- Direct runs on the candidate (Node 26 and the floor 22.19): the runner-assembly tests, the four pin files, `dormant-listing-daemon`, `dormant-listing-stop`, `dormant-listing-wake`, `composite-runner`, `container-status`, `coverage/daemon`, `remote-prune-start`, `step-reading`, `busy-start`, `deferred-keying`, `runner-idle`, `key-format`, `version-sensitive`, the two package tests: 22 files, 121 tests, pass.
- Candidate CI: run 46654088369 (read its result; a PASS does not land before it ends green).
- The benchmark pair 0.1.714 against the candidate, group `@quick` (`cmd.start.main`, `cmd.status.p95`, `res.daemonRss.max`): in the rows' notes on the board (`docs/board/active/011-core.md` on main).
- Squeal's background results in worktrees of this repository can be wrong today (a fault of the shared remote machine, 026 `research/remote-mixed-tree-failures.md`). Do not rest a finding or a pass on `squeal status` alone: run the test file directly, `timeout 900 pnpm exec vitest run --maxWorkers=2 <explicit paths>`, one run at a time. No full suite.

Counts the coordinator read on the candidate: `Daemon.#run` 255 lines (575); `daemon.ts` 1,538 (2,104); `import(` in `#run` 15 (31); the five fields and nine methods gone; `createRecoveringRunner(` once in `runner-assembly/vitest.ts`; `...vitestOptions` twice.

The first line of your last message is `PASS f8bddb7f68db6a6c708ae55574b9061b362e1f9a` or `FAIL f8bddb7f68db6a6c708ae55574b9061b362e1f9a`.
