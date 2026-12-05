# Wave 150: a private directory's missing parent is made 0700, and one of the user's own whose mode alone is wrong is repaired (row 011-488, `gh-363`)

Coordinator `6fc140f9`. Approved by the human 2026-12-05 (task `6101d763`: "Ok, get this fix landed for everyone"; on a `/tmp/squeal-<uid>` already 0755 or 0775, "Repair it").

## F1: finish (coordinator's hands)

The draft `7fd3a8b79` (task 6101d763) cherry-picked onto main, the spec amended, bundles rebuilt. No worker.

## Review

Use `/reviewer`. Shape: **review**, pinned to the candidate SHA the coordinator names.

**Outcome.** PASS or FAIL for row 011-488 on its candidate range.

**Read.** Issue #363; spec 011 C1 (the socket directory outside `XDG_RUNTIME_DIR`) and C9 (`/tmp/squeal-<uid>`), both amended in the range; `src/core/daemon/paths.ts` (`preparePrivateDir`, `repairablePrivateDir`, `checkPrivateDir`) and its callers (`src/harness/shared/session-root.ts`, the socket and temp directory callers).

**Check.** That a missing parent is 0700 under umask 002 and 022; that the repair touches only a real directory the user owns whose mode alone is wrong, never a symlink, another user's directory or a world-writable one, and that a group-writable one is repaired only when its group is the user's primary gid; whether the `lstat` then `chmod` sequence opens a race that matters in a sticky `/tmp` or in a group-writable parent; that `testProcessEnv`'s private `XDG_RUNTIME_DIR` keeps tests off the real `/tmp/squeal-<uid>` without hiding a test that names its own; that the spec and code use one wording.

**Done when.** Findings file `specifications/011-core/reviews/wave-150.md` committed on the review branch, with blockers proven by a test or a reproduction.
