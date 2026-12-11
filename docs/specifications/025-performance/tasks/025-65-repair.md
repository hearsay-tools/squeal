# Row 025-65, repair: the touch lasts until its walk succeeds

Review `reviews/025-w20.md` failed candidate `cand/025-65` (`7a9deaabb1`) with two proven blockers. This is a coordinator repair on the candidate (process step 6, first-round fail). Read the review in full: its reproductions are your first tests.

## What failed

- **B1.** The start commits a touched path's new stat (`keying.ts`, `WorktreeKeys.reconcile`), then keeps the touch only in memory (`startTouched`). A baseline clears the whole set even when the walk failed, and a dormant start that closes without a baseline drops it at exit. The next start sees no touch, walks 0 times and reads the old pass current.
- **B2.** `dormantLookup` (`bootstrap.ts`) checks `listTrust` and attaches stored packages before `keys.reconcileRuntime`. A same-byte touch that the runtime reconciliation finds, on a git-ignored or runtime-staged path, comes too late. The file is keyed from its stored records and reads current before the wake.

## The rule (unchanged, now durable)

A touched path (`touchedUnchanged`, the one predicate) makes every stored record that names it unproven **until a walk of each test file whose list names it succeeds**. A failed walk, a dormant start, a normal close and a crash at any point before that success all leave the touch in force for the next start.

## Mechanism

Preferred: **do not persist a touched path's new stat until the touch is answered.** The start's reconciliation updates the in-memory stat cache as today, but the stored stat row for a touched path keeps its old value. After the baseline's walks, persist the new stat for each touched path whose naming files all walked without failure, and keep the old stat for the rest. A dormant start persists none. The next start then finds the same touch again from the store, with no new table and no state that can drift. Check every writer of stored stats (`commitBatch`, `flushStatsAhead`, the stat-only slices of spec 024 D5, any later batch in the same process) so none writes the new stat early.

If that cannot hold (say so, with the writer that breaks it), use the review's alternative instead: retire the affected proof records durably in the same transaction as the stat update. Note that package views and list walks are keyed by project and path, not worktree, so retiring them costs other worktrees a walk too. Do not build both.

For B2: after the runtime reconciliation and before `dormantLookup` keys or settles anything, the files whose stored lists name any start-touched path (including paths found only by the runtime reconciliation, and readers that are not runtime-selected) are left unknown, with their walk owed to the wake. Use the same predicate as the baseline (`namesStartTouched`); do not add another.

## Owns

As in `tasks/025-65.md`: `src/core/scheduler/keying.ts`, `bootstrap.ts`, `proven-walks.ts`, `batch.ts`, `src/core/revision/reconcile.ts` (the stat write), `src/core/store/` stat-cache persistence and their tests. Peer coordinator acd4db1a owns `src/core/daemon/ensure.ts`, `src/cli/daemon.ts`, `src/cli/store-process.ts`, `src/core/store-process/spawn.ts` and `src/core/env/`. Ask before anything else.

## Done when

- The review's B1 reproductions (failed walk, then a normal start; dormant start and close, then a normal start) and B2 reproductions (same-byte touch found by runtime reconciliation; the raced-package case against its control) are permanent tests. Each fails on `7a9deaabb1` and passes after.
- New tests: a failed late walk (`walkTouchedLate`) keeps the touch; two test files share one touched path and only one walk succeeds, so the next start walks the other; a crash (the process ends without its close) between the start's reconciliation and its walk leaves the touch for the next start.
- Still true: a no-change restart walks zero; a touched path nobody's list names walks none and is persisted at once; all tests from the first round (`start-touch*.test.ts`, `stored-packages*.test.ts`, the 025-49 and 025-59 tests, `borrowed-list-deferred.test.ts`, `touched.test.ts`, `test/keys/key-format.test.ts`, `test/version-sensitive.test.ts`) pass.
- No store schema or key-format change unless you must; if you must, say why.
- Notes: append to `tasks/025-65-notes.md` which mechanism you used and every stored-stat writer you checked.
- Read "For every worker row" in `tasks/wave-17.md`; it applies. Run direct vitest only with explicit paths and `timeout 900`; run new and touched tests on Node 22.19 too. No build, no measurement.
