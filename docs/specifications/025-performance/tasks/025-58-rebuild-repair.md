# Row 025-58 rebuild, repair: every directory a listing resolves through

Review `reviews/025-58-r3.md` failed candidate `cand/025-58r3` (`1577b2b476`) with one proven blocker, B1. During a walk, an intermediate directory (`a/b` for listing `a/b/data/`) is moved aside, a replacement or a symlink stands in for it while the walk reads `a/b/data`, and the original is restored. The recorded identity of `a/b/data/` is unchanged, so the next start proves the record and reads an old pass current. This is the open point the worker named. Coordinator repair on the candidate (process step 6, first failing review of the rebuild).

## The rule (one, extended)

A listing depends on every directory its path resolves through. The snapshot records, for each listed directory, the identity (mtime, ctime, inode) of **every component from the worktree root down to it**: `./`, `a/`, `a/b/`, `a/b/data/`. A component whose identity moved since the snapshot recorded it, or whose read was within the racy window, is touched, and so is every listing below it: their records are deleted, as for the listed directory itself. Replacing or renaming a component changes the entries of its parent, so the parent's identity moves even when everything is restored. Components are shared between listings; record each once.

Cost to state in the notes: a change to the entries of any recorded component (for example an editor's atomic save of a file at the worktree root) makes the lists under it walk once more at the next start; a no-change restart still reads the snapshot once, runs no lookup query and deletes nothing.

## Also

- Raise `VIEW_ENCODING` to `/7` so no `/6` record certifies anything after this repair.
- Keep: pending directories never stamp a view; per-worktree rows; deletion in the reconciliation's transaction; the prune deletion and its validity case.

## Start from and owns

Start at `1577b2b476` (leave its bundle commit alone; no build). Owns as in `tasks/025-58-rebuild.md`, plus `src/core/store/listing-views.ts`.

## Done when

- Both B1 variants of `025-58-r3.md` (temporary plain directory, temporary symlink) are permanent tests that fail on `1577b2b476` and pass after; each next start matches its deleted-package control.
- New tests: the same swap one level higher (`a/` itself, recorded through `./`); a component changed while the daemon is down walks exactly the lists below it; an atomic save at the root walks the listed lists once, then zero.
- All tests from the rebuild (`listing-*.test.ts`, `listing-views.test.ts`, `own-walk-listing`, `walk-view-listing`), the 025-65 tests, `test/keys/key-format.test.ts`, `test/version-sensitive.test.ts` and the validity folder pass.
- Append to `tasks/025-58-notes.md`: the chain rule, the cost, `/7`.
- Read "For every worker row" in `tasks/wave-17.md`; it applies. Direct vitest only with explicit paths and `timeout 900`; new and touched tests on Node 22.19 too.
