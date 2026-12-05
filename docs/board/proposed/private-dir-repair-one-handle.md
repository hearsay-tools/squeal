# private-dir-repair-one-handle the 0700 repair of a private directory checks and changes it through one open directory handle

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| private-dir-repair-one-handle `preparePrivateDir` reads a directory's owner and type by path, then sets its mode by path; a directory under a parent another member of the user's primary group can write in could be swapped between the two calls | proposed (coordinator 6fc140f9, 2026-12-05, from review `specifications/011-core/reviews/wave-150.md` N1, plausible, nonblocking; awaits the human) | Spec 011 C9, `src/core/daemon/paths.ts` `preparePrivateDir` (row 011-488, `gh-363`). The top-level `/tmp/squeal-<uid>` in a sticky `/tmp` cannot be swapped by another user, and parents Squeal makes are 0700; the remaining case is an existing parent writable by the user's primary group. The mode is then set on the swapped entry's target before `checkPrivateDir` refuses it. No swap was reproduced. Optional hardening: open the directory without following links, check owner, type and mode on that handle and set 0700 on it, for the create branch too. | A test that swaps the entry between the check and the mode change leaves the swapped-in target's mode unchanged; the 011-488 tests still pass |
