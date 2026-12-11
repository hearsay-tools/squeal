# Wave 17 repair: review FAIL on `cand/025-w17` (B1, B2, S1)

Findings: `reviews/025-w17.md` (candidate `95d5c2747c`). Two repair workers on the candidate branch, disjoint files. Both proofs must fail closed: when a fact cannot be proven, the start takes no shortcut and walks, as before Wave 17. Read the 'For every worker row' section of `tasks/wave-17.md`; it applies. Copy the reviewer's probe fixtures (the B1 and B2 reproductions and their controls, described in the findings) into permanent regression tests; each must fail on `95d5c2747c` and pass after your change.

## R1 (025-58, B2; opus high): a directory's view tells a file from a directory

- Owns `src/core/scheduler/walk-view.ts` and its tests (`walk-view-listing`, `own-walk-listing`).
- The view of a listing path must change whenever a walk of that directory could change: a name added or removed, and an entry's kind (file, directory, symlink and what it resolves to, absent). Hash each name with its kind as the walk would read it. Where a kind cannot be read, give `undefined` (no view, the file is walked).
- Raise `VIEW_ENCODING` so records written by the names-only view certify nothing.
- Regression: the reviewer's B2 case (empty `data/item.ts` directory replaced by a file of that name; `src/gone.ts` absent so the list rule alone does not prove the list), its control, and a symlink case.

## R2 (025-59, B1 and S1; opus high): stored packages are used only when this worktree's view proves the walk's inputs

- Owns `src/core/store/list-packages.ts`, `src/core/scheduler/revision.ts`, `src/core/scheduler/bootstrap.ts` and their tests. Calls `walkViews` (`walk-view.ts`) but does not change it (R1 does).
- Rule: the packages a walk found are a function of the listed files' bytes, the project environment and the install. So store with each package list the own-walk view of its list at write time (`walkViews`, the same view `recordOwnWalks` records: environment, whole installed fingerprint, each listed path's hash). A start attaches stored packages only when the view of the current stored list here equals the stored view. No view here (undefined), no table, a different list or a different view: the list keys without packages (whole fingerprint), as before Wave 17. A key built from unproven packages never proves them.
- This replaces the writer/time/paths identity (S1): with the view binding, which write put the row there no longer matters. Drop the identity columns or keep them unused; say which. If you find packages depend on anything outside the view (a config file not in the list, a resolver input), stop and report it to the coordinator before building.
- Keep: the write in the same transaction as the list; additive store (no `user_version` raise); the four start paths (`baseline`, `deferredStart`, `keepDeferred`, `dormantLookup`) through one function.
- Regressions: the reviewer's B1 case (main imports `ext` and `ext2`, the other worktree imports only `ext`, then main's direct `ext2` moves to v2) and its control; S1's equal-tuple walkless replacement; another worktree with equal bytes still reuses the packages with zero walks; the existing 025-59 tests still pass.

## After both

The coordinator stacks R1 and R2 on the candidate, rebuilds, runs the gate and asks the same reviewer for a narrow re-review of B1, B2 and S1.
