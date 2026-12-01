# Wave 147: re-review of the runner assembly after review 0.1.718 (cand/0.1.731). Use /reviewer.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 61e10b47, lane R). A re-review, bounded by the prior findings file `reviews/0.1.718.md` (FAIL `c424013576`, one proven blocker B1, no should-fix, no nit). Write `reviews/0.1.718-r2.md`.

Candidate: branch `cand/0.1.731`, commit `f37a5020f06770a9d562b6df3383318329cda7a8`, on main `5c52d801ef` (0.1.724). It is the reviewed candidate rebased onto main, plus two commits, with the version and the bundles redone as its last commit (main passed 0.1.718, so the number is 0.1.731).

## What changed since `c424013576`

1. `00a3d98ba4` `test/daemon/runner-assembly/remote-start-order.test.ts` (new): the reviewer's probe as a test, through `assembleRunners` with the fake remote: the last two reads before each Vitest `wrap` are `envFor:<lane>`, then the policy, for the fast, slow, group and beside lanes. It fails on `c424013576` (`[policy, envFor:vitest]` first).
2. `f715bfb9b4` `src/core/daemon/runner-assembly/vitest.ts`: `instanceOptions(lane, workers)` takes the workers as a function and calls it after `host.children.envFor(lane)`, inside one object literal. A local instance passes `() => workers` (its number was read when the runner was made); a remote start passes `() => instanceWorkers(lane)`, which reads the policy. One `createRecoveringRunner(` call and two `...vitestOptions` spreads, as before.
3. The rebase onto main: the commits since the old base `5211ff3d17` are 0.1.721 (row 026-96: `src/core/runner-host/{host,protocol,connection}.ts`, `runner-host/remote/{tree-owner,tree-host}.ts`) and 0.1.724 (the verdict rows: `src/core/verdict/`, `src/cli/`), and docs. They share no file with this candidate. Confirm that with `git diff --stat 5211ff3d17 5c52d801ef -- src test` against the candidate's own file list.

## What to check

- B1 is closed: the read order of a remote start is the base's (`daemon.ts:1222-1228` at `5211ff3d17`) for all four lane forms; the new pin fails without the fix (restore `vitest.ts` from `c424013576` in your tree, run it, restore).
- The repair moved nothing else: a local instance still captures its workers when the runner is made and reads the lane's mark at each creation; the remote start still carries no `optimizer`; `vitest-builds.test.ts` is unedited and passes.
- The delta holds no new yield and no new state read.
- Anything else is a note unless the new diff reopens it.

Evidence to check, not to trust: direct run on the candidate, 24 files and 138 tests pass (the runner-assembly tests, the four pin files, `dormant-listing-*`, `composite-runner`, `container-status`, `coverage/daemon`, `remote-prune-start`, `step-reading`, `busy-start`, `deferred-keying`, `runner-idle`, `key-format`, `version-sensitive`, `install-sh`, the two package tests); lint, typecheck, build with no drift, `check:version` ok. Candidate CI: run . Squeal's background results can be wrong today: run test files directly, `timeout 900 pnpm exec vitest run --maxWorkers=2 <explicit paths>`, one run at a time; no full suite.

The benchmark: row 011-482's notes on the board. A second pair (the candidate before the repair against its own base, `wt-3`, five runs each) is running; the repair changes two lines of option building and cannot move it.

The first line of your last message is `PASS f37a5020f06770a9d562b6df3383318329cda7a8` or `FAIL f37a5020f06770a9d562b6df3383318329cda7a8`.
