# Wave 153: a newly added included test stays outside runner inventory (row 011-493)

Coordinator 14e13252. Row 011-493 (was gh-161, holds gh-252). The human approved the fix on 2026-12-06 through task db598f09.

## R1: diagnose the live 0.1.759 case (research)

**Outcome.** One findings file, `docs/specifications/011-core/research/issue-161-live.md`, that names the code path by which `packages/web/src/components/use-swipe-to-close.test.tsx` stayed out of the listing from revision 3 to revision 8, with a reproduction that fails on current main.

**Shape.** Research. Read-only on product code. Use /researcher.

**Evidence (read-only, never write, start or wake anything there).**
- Daemon log: `~/projects/cezar/.git/squeal/logs/daemon-4b7450710ac28641.log` (worktree id `4b7450710ac28641`, daemon pid 3750537, 19:27:55Z to 20:31:37Z on 2026-12-05). Look at 19:30 to 19:40: `CI results: database is locked`, `the store was busy ... the runner part of revision 2`, the reconnect `tree of 5441 files, 0 sent`.
- Agent transcript: `~/projects/cezar/.ai/squawk/runs/b3f598d5-7053-482e-a35c-9b847ebb147e.ndjson`, events 77 to 135 (the `squeal status --wait`, `squeal run tests`, `squeal status --full` outputs). Quote only short excerpts; never commit the transcript.
- Store: `~/projects/cezar/.git/squeal/store.sqlite` (4.6 GB, live, shared by other worktrees). Query only with a read-only URI (`file:...?mode=ro`); do not copy it. Rows for worktree `4b7450710ac28641`: revisions, refined revision, runner-part state, listed test files of the `web` Vitest project. `reference-squeal-store-forensics` in the agent memory describes the tables.
- The worktree is gone; its project config is in the cezar repository at the commit the log names (`git -C ~/projects/cezar show <sha>:packages/web/vitest.config.ts` etc.).

**Questions.** (1) Did the revision-3 add reach the runner part at all (watcher event, `stale.ts` path match, `clearSpecificationsCache`), and under `planning: "remote"` where does listing happen (spec 026 D8.3, `src/core/runner-host/remote/`, `src/core/daemon/runner-assembly/listing.ts`, `dormant-listing.ts`)? (2) Which file did the count rise 2294 to 2295 for, and why not this one? (3) Did the busy store (`runner part of revision 2` delayed 17.5 s) or the reconnect drop or overwrite the revision-3 listing, so later revisions never re-list it? (4) Is a stale Vitest `testFilesList` or a remote-side cache the holder? Tag every finding as `docs/process.md` requires.

**Reproduction.** A failing Vitest test in this repository (draft it under `research/probes/issue-161-live/`, named so the fix worker can move it into `test/`), smallest seam that shows the add never listed. Say which conditions it needs (remote planning, dormant start, busy store, a run in flight).

**Done when.** The findings file names the cause with evidence, or the ranked hypotheses with what rules each in or out; the probe test fails on main for the stated reason; a proposed fix seam (file, first edit) and whether it changes any spec decision. `pnpm run check:private` passes on the diff (no home paths; write `~`). Bounded to about 90 minutes. Run tests with `--maxWorkers=2` and a `timeout 600`.

**Owns.** `docs/specifications/011-core/research/issue-161-live.md`, `docs/specifications/011-core/research/probes/issue-161-live/`. Leave the board, specs and `src/` alone.

R1 landed in `9b63a34dff`: `research/issue-161-live.md`. Defect A (a missed listing is never retried) is proven. Defect B (why the remote listing missed the file) is not proven. The human chose all three relisting triggers on 2026-12-06. See 011 C4 and C14 and 026 D8.3, each "amended 2026-12-06".

## W1: list again when the listing lacks an included file (fix)

**Outcome.** An included test file that one listing missed is listed at the next change to it, the next named request for it, or the next new remote host. Two daemon log lines record each remote invalidate and each remote listing.

**Shape.** Slice. Test first. Use /worker.

**Read.** 011 C4 and C14 (each "amended 2026-12-06"), 026 D8.3, `research/issue-161-live.md`.

**Seams and first edits.**
1. `src/runners/vitest/stale.ts` `invalidateStructural`: for `change` and `touch` paths, set `relist` when `project.matchesTestGlob(abs)` is true (which honours excludes) and `project._isCachedTestFile(abs)` is false, then clear that project's specifications cache. Add the optional `relist?: boolean` to `InvalidateResult` in `src/core/types/runner.ts`. In `src/core/scheduler/refinement.ts` `fetchRunnerPart`, list when any member returns it. Composite and remote wrappers must pass it through: `lane.ts` merges at about line 1319.
2. Named path. When a named wait or `squeal run tests` names a path that no listed file matches, the daemon queues a runner part for the newest revision. That part carries the path as a `touch`, so step 1's check decides. Allow at most one per path per revision. The CLI then answers from that listing. The lead seam is `src/cli/named-discovery.ts` / `src/cli/wait/named.ts` and the daemon request that already promotes named files. A path the globs exclude must keep today's answer, exit code and text.
3. `src/core/runner-host/remote/lane.ts` `compareFirst` / `connect`: a connect that starts a new runner host reports its projects recreated to the scheduler. Add one log line per remote invalidate (paths, kinds, bytes) and one per remote listing (count per project) in `lane-planning.ts`.

**Tests (done when).**
- Move the probe `research/probes/issue-161-live/unlisted-add-stays-unlisted.test.ts` into `test/` and make it pass.
- A named wait on a missed file lists it and returns the file's own verdict.
- An excluded file triggers no relisting on change or on a named request.
- A remote reconnect lists again.
- The existing tests for `test/scheduler/`, `test/runners/vitest/`, `test/core/runner-host/remote/` and named status stay green.

Report `squeal status --wait 60000 <changed paths>`, plus lint and typecheck. Do not run the build in the worker tree. If you add store calls on a hook path, run `test/harness/work-per-call.test.ts`. Run vitest with `timeout 900` and `--maxWorkers=2`.

**Owns.** The files above and their tests. Leave alone: the board, the specs, the plugin bundles and `package.json`. Ask before editing `lane.ts` beyond `compareFirst`/`connect` and the merge; another coordinator's row may touch it.

## W1.5: repair review 0.1.767 B1 and B2 (repair)

**Outcome.** Named discovery waits for its own listing, also when another wait reserved it, and it never replaces the runner instance for a path the runner reads at start.

**Shape.** Repair on the candidate `e54feca981` (with the review commit on top). Test first. Use /worker.

**Read.** `reviews/0.1.767-011-493.md`: B1, B2 and "Inputs for the repair wave". It has both reproductions and the fix guidance. 011 C4 case (2), C14.

**B1 seam.** `src/core/scheduler/named-relist.ts` and `scheduler.ts` `#relistNamed`, around line 1002. Register one completion promise per path and revision under the scheduler lock. Later waits join it and await it outside the lock. Keep the budget of one attempt per path per revision.

**B2 seam.** Ask the runner which paths may be discovered, through a runner-owned check that uses the same read-once classification as `src/runners/vitest/touched.ts` `sortTouched`. Alternatively, make a discovery request unable to enter touch or recreate handling. Genuine disk touches keep their current behaviour. Record a new adapter operation, if you add one, in your final message for C14.

**Done when.**
- B1: a regression holds the listing. A simultaneous pair and a second wait arriving during the listing both stay pending, then both see its answer, with exactly one touch and one listing.
- B2: the config-load counter regression stays at 1 for `package.json`. `tsconfig` and environment inputs are not sent either. A narrow-run control covers the same.
- The W1 tests and the review's passing controls stay green.
- Squeal status, lint and typecheck are clean, and the touched tests pass on Node 22.19.

**Owns.** The named-discovery files, the Vitest adapter's discovery check and their tests. Leave alone: the board, the specs, the bundles, `package.json` and the review file.
