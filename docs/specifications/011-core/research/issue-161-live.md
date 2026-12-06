# Research 011-493: a newly added included test stayed unlisted (live 0.1.759 case)

Brief: `tasks/wave-153.md` R1. Researcher session 785bd5c9, 2026-12-06. Code read at HEAD 6fb3c8323d (0.1.760; the listing, lane and refinement code named below is unchanged from 0.1.759). Vitest 5.0.3 as installed here.

**Verdict.** Two defects, one proven and one not. (A) Proven: once one listing misses a file, the scheduler never asks the runner again until another add, delete, recreate or failed listing. Edits of the missed file, edits of other files, the commit and a fresh remote host do not count. This kept the file out from revision 5 through revision 15. (B) Not proven: why the remote's listing missed the file in the first place. The ranked hypotheses are below. The evidence that survives (log, transcript, store) cannot tell them apart, because the store rows for this worktree are gone and the remote machine was released.

## Answers

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Did the revision-3 add reach the runner part, and where is listing done under `planning: "remote"`? | Yes, the core recorded revision 3 as an add (the CLI said "revision 3, which adds it"), so `fetchRunnerPart` lists (`structural`). Under remote planning, `testFiles` is `remotePlanning` (`lane-planning.ts`): it sends the queued invalidations (`sendPending`), then calls the remote Vitest adapter's `testFiles`, i.e. `vitest.globTestSpecifications()` on the remote tree. The dormant listing (`dormant-listing.ts`, local adapters) ran only at 19:27:59Z (2294 files), before the add. Whether the add's bytes and its `clearSpecificationsCache` reached the remote instance that answered is not determined (see B). | read in source code (0.1.760); log and transcript read |
| 2 | Which file did the count 2294 → 2295 rise for? | `packages/web/e2e/phone-sheet-swipe.e2e.ts`, written at 19:33:53Z (revision 4). The browser group went from 121 to 122 test files at the same time ("121 on request" → "122 on request"). The store's only `test_files` row this worktree wrote is that e2e file (project `e2e`). | transcript and store read (read-only) |
| 3 | Did the busy store or the reconnect drop or overwrite the revision-3 listing? | No evidence of it. No "could not apply revision" line, no lane `down` line, and no reconnect between 19:31Z and 19:36:49Z. The 17.5 s busy store held revision 2's runner part, not revision 3's. The 19:36:49Z connect sent 0 files, so by then the remote tree held the test file's bytes. Revision 3's runner part was still pending at 19:33:22Z (131 s). Its listing was applied by 19:34:26Z (revision 5), and that listing held the e2e file but not the unit test. | daemon log, CLI log read |
| 4 | Is a stale Vitest `testFilesList` or a remote-side cache the holder? | For the first miss: possible, not proven (B2). For the persistence: no. The holder is the core's ledger, which is never re-listed (A). A fresh remote host at 19:58Z would have globbed afresh, but nothing asked it to list. | read in source code; probe run |

## A. Why the file stayed out after the first miss (verified by experiment)

`fetchRunnerPart` (`src/core/scheduler/refinement.ts`) lists only when `structural || recreated.size > 0 || ledger.listingFailed || retrying`. In the live case, every revision after 5 changed existing files. The agent edited the test file itself at 19:57:53Z, which is a `change`. It committed at 19:36:07Z, and a commit adds no file. The remote lane slept at 19:55:27Z and reconnected at 19:58Z with a new runner host. A connect sends the whole tree (`lane.ts` `connect`, "tree of 5441 files, 1 sent") but reports nothing to the scheduler, so no listing follows. The store confirms it: none of the 63 runs this worktree recorded (revisions 2 to 15) names `use-swipe-to-close.test.tsx`, and no `checks` or `test_files` row exists for it.

Probe `research/probes/issue-161-live/unlisted-add-stays-unlisted.test.ts` uses the real scheduler and the real Vitest adapter. It takes the one missed answer as given (a `testFiles` wrapper drops the added file once). Then it lets the runner list the file again, edits `src/strings.ts`, and edits the missed file. Its output on HEAD:

```
AssertionError: expected { listsAfterAdd: +0, listed: false } to deeply equal { listsAfterAdd: Any<Number>, …(1) }
-   "listed": true,
+   "listed": false,
    "listsAfterAdd": 0,
```

Conditions it needs: none of remote planning, dormancy, a busy store or a run in flight. It needs only one listing that lacks an included file on disk. Remote planning is what produced that listing live.

## B. Why the remote's listing lacked the file (ranked hypotheses)

The fact to explain: the listing applied by revision 5 held the e2e file added at revision 4 and lacked the unit test added at revision 3, both in the same Vitest instance (`web` and `e2e` are projects of one root config at d1a283c8). Two facts rule out the simplest causes. Revision 4's `invalidateStructural` calls `clearSpecificationsCache()` with no argument, which nulls every project's `testFilesList` (Vitest 5.0.3 `index.DpLw24bj.js`, `clearSpecificationsCache`). And the next glob saw the e2e file. So at that glob, the unit test was either not on the remote disk or not globbed by that instance.

1. **Most likely: revision 3's invalidation (its tree write and its cache drop) did not reach the remote instance that answered the listing.** The file's bytes then arrived later by another route: a `change`-kind resend from a run's blob proof (`compared` → `resend`, kind `change`), or the 19:36:49Z connect. Neither of those clears the listing cache. In favour: 126 e2e and guard files declare `packages/web/src/**` as inputs, so their runs' proofs cover this file. The 19:36:49Z connect sent 0 files, so the bytes were already there by then. Revision 3's part was still pending at 19:33:22Z for an unexplained 131 s. Against: no lane `down` or `connect` line between 19:31Z and 19:34Z, and the queue keeps an add over a later change (row 011-486, in 0.1.744 and later). What decides it: a daemon log line per remote invalidate (paths, kinds, written or not) and per remote listing (count, instance). Neither exists today.
2. **A listing raced the add on the remote.** Vitest's `globAllTestFiles` assigns `testFilesList` after an awaited crawl. A crawl that read `src/components` before the write and finished after the clear caches a list without the file. Inside one Squeal Vitest adapter this cannot happen: `testFiles`, `affected` and `invalidate` are all `#part` calls, chained one at a time (`gate.ts` `part`), and the run lane does not glob. It stays open only if two adapters share one remote tree, for example the three lanes that connected at 19:28:48Z to 19:28:51Z. Not determined, because the remote host's layout per lane was not read to the end within the time bound.
3. **Ruled out: the core skipped the listing, or applied it and dropped the file.** The CLI named revision 3 as the one that adds the file. The count rose with the next listing. `applyListing` adds every listed ref it does not hold. The rule that a deferred member keeps its files out (`CompositeGate`, `listsInFull`) applies only while a runner is shut. The remote was woken at 19:28:20Z and never goes dormant again (`dormant.ts`). The cezar policy defers only the manual `browser` group, which does not shut the Vitest member.

## Recommendation and fix seam

- **Fix A first: it removes the symptom whatever B turns out to be.** The runner reports a relist when a changed path matches its test globs but is missing from its current listing. In Vitest, that is `project.matchesTestGlob(abs)` and not `project._isCachedTestFile(abs)`, checked after the remote host writes the bytes. The adapter then drops its specifications cache. `fetchRunnerPart` lists when any member asks. File and first edit: `src/runners/vitest/stale.ts`, `invalidateStructural`. Add the check for `change` paths next to the existing `structural` filter. Then add a `relist` field to `InvalidateResult` (`src/core/types/runner.ts`) and read it in `refinement.ts` (`lists`). In the live case, the 19:57:53Z edit would have listed the file. A second, smaller edit: a remote lane's connect after the first reports its projects recreated at the next invalidate, so a fresh host's listing is read (`lane.ts`, `compareFirst`).
- **For B: instrument before guessing.** Add one daemon log line per remote invalidate (paths, kinds, bytes written) and one per remote listing (count by project), so the next live case decides between B1 and B2.
- **Spec decisions this touches:** spec 001 D5 lists after an add, a delete, a recreate or a failed listing; Fix A adds "a change to a path the runner's globs match that its listing lacks". The `InvalidateResult` shape is the runner interface (011 C14), so changing it needs a spec update. Spec 026 D8.3 does not say that a reconnect relists, and the second edit would add that.

## Open questions

- Which remote host instance answered the revision-5 listing, and whether lanes share a tree (decides B2). Read `connect.ts` and `tree-owner.ts` to the end, or log it.
- Why revision 3's runner part took more than 131 s with no run in flight from 19:31:37Z to 19:34:16Z.

## Sources

- Daemon log `~/projects/cezar/.git/squeal/logs/daemon-4b7450710ac28641.log`, lines at 19:27:59Z, 19:30:57Z, 19:36:48Z to 19:36:50Z, 19:55:27Z and 19:57:58Z to 19:58:03Z; CLI log `cli-4b7450710ac28641.log` (status at 19:33:22Z: 126 s, sync settle 78 s).
- Agent transcript run b3f598d5, events 74, 78, 79, 92, 98, 102, 121, 144 and 437 (excerpts only; not committed).
- Store `~/projects/cezar/.git/squeal/store.sqlite`, opened read-only: `runs` (63 rows, revisions 2 to 15), `test_files`, `checks` and `request_covered_files`. This worktree's `revisions` and `test_file_keys` rows are gone.
- Cezar config at d1a283c8: `vitest.config.ts` (`projects`), `packages/web/vitest.config.ts` (`include: ['src/**/*.test.{ts,tsx}']`), `squeal.config.json` (`browser` group, `at: manual`).
- Squeal source at 6fb3c8323d: `src/core/scheduler/refinement.ts`, `runner-work.ts`, `superseded.ts`, `revision.ts` (`applyListing`); `src/core/runner-host/remote/lane.ts`, `lane-planning.ts`, `connect.ts`, `tree.ts`, `pool-router.ts`, `dormant.ts`; `src/core/daemon/composite-gate.ts`; `src/runners/vitest/adapter.ts`, `stale.ts`, `gate.ts`.
- Vitest 5.0.3 `dist/chunks/index.DpLw24bj.js`: `globAllTestFiles`, `clearSpecificationsCache`, `VitestSpecifications.globTestSpecifications`.
