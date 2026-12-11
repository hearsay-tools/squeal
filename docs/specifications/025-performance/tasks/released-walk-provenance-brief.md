# Check: does released code trust a walk whose inputs changed and were restored while it ran?

Raised by review `reviews/025-58-r2.md` (B1) on an unreleased candidate: equal before and after views certified a walk that read an intermediate state of a directory entry. Question for released code (main `f2ff4f02be` = 0.1.793 candidate content; tags `squeal--v0.1.791`, `squeal--v0.1.785`):

1. A listed source file's content changes while the runner collects a test file's imports (its closure walk), and is restored to its original bytes before the walk's results are stored, so the stat cache holds the original hash before and after. At the next start, are these trusted without a new walk: the stored package list (row 025-59, `src/core/store/list-packages.ts`, `revision.ts` `storeClosures`), and the stored list with its own-walk record (row 025-49, `walk-view.ts` `ownWalksOf`)? If trusted, does a stored pass then read current while a fresh walk keys differently?
2. Which guards apply: the scheduler lock during the startup walk (`scheduler.ts`), `bindWalks` and `ledger.refineChanges` in refinement and retry (`fresh-walks.ts`), the change feed's events for the edit and the restore, the mtime change the restore leaves. Does any of them reject or later invalidate the walk's records?
3. Each walk path separately: startup `resolveClosures`, refinement `applyRunnerPart`, retry `storeRunnerRetry`.

Method: read the source first; then one deterministic test per path that changes and restores the file inside the runner's awaited closure callback (as the 025-58-r2 probe does for a directory), with a control that deletes only the stored proof records. Throwaway tests; no product change. Run on Node 26; boat.dev only if the host is busy.

Output: `research/released-walk-provenance.md`, each answer tagged `verified by experiment` or `read in source code`, with file and line references; per path: affected or not affected. Commit on your branch.
