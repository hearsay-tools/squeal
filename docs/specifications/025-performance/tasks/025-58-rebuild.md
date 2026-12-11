# Row 025-58, rebuild on row 025-65's rule

The human (2026-12-11): "Folder fix: Rebuild on the new rule". Row 025-65 shipped in 0.1.796: a start that finds a path touched (stat moved, same bytes; `touchedUnchanged`) deletes every stored record naming it in the transaction that writes its new stat (`src/core/store/forget-lists.ts`, `WorktreeKeys.forgetTouched`), and this start walks again or leaves unknown every file whose list named it. Row 025-58's last candidate (`cand/025-58r2`, `9aba28c96b`) failed review `reviews/025-58-r2.md` B1: equal before and after views certified a walk that read a directory entry in an intermediate state. This rebuild replaces that before/after rule with 025-65's rule, so one rule owns both files and directories.

## What 025-58 is for

On Squeal's own repository a normal start still walks the same 13 test files every time (5.0 to 5.2 s of 9.4 s, `research/restart-profile-wave18.md`): their stored lists name a directory the stat cache has not listed, so no own-walk record proves them. 025-58 gives such a directory a view (its entries, fail-closed at any symlink, unambiguous encoding) so this worktree's own walk can prove the list at the next start.

## The rule

A stored record whose list names a directory listing depends on every entry of that directory and on the directory itself. So:

1. **A touched entry is a touch on the directory.** When a start's reconciliation finds a path touched, `forgetTouched` also deletes the records whose lists name any ancestor directory of that path as a listing. Use the same lookup and the same transaction; do not add another notion of touched.
2. **A directory's own change identity is recorded.** The directory view stores, beside its entries, each listed directory's stat identity (mtime, ctime, inode; the fields `sameStat` compares for files). At a start, a listed directory whose identity moved while its entries are the same is touched: its records are deleted like a file's. An entry created and removed, or a file swapped for a directory and back, moves the directory's identity even though the entries end the same.
3. **No before/after certification.** Remove the round-2 before/after rule (`unchangedView`, `walkBefore` from `746600691c`) and publish views as 025-65 publishes file records: the next start's touch check is what guards them.

## Start from

Main `20a515b25a` (0.1.796 plus docs). Cherry-pick the redo `d1e9341035` from `cand/025-58r2` (fail-closed directory view at any symlink, JSON-hex encoding, its tests) and resolve it against 0.1.796; do not take `746600691c`. Read `reviews/025-w17.md` B2, `025-w17-r2.md` B2 and B3, `025-w18.md` B1 and `025-58-r2.md` B1: each reproduction becomes a permanent test.

## Owns

`src/core/scheduler/walk-view.ts`, `listing-view.ts`, `revision.ts`, `refinement.ts`, `keying.ts`, `bootstrap.ts`, `proven-walks.ts`, `src/core/store/forget-lists.ts`, `list-packages.ts`, `list-walks.ts` and their tests. Peer coordinators: ee5e5c6c's Wave 38 owns `src/core/scheduler/runner-wake-open.ts`, `runner-work.ts` and the store-process stop path; acd4db1a owns `src/core/daemon/ensure.ts`, `src/cli/daemon.ts`, `src/cli/store-process.ts`, `src/core/store-process/spawn.ts`, `src/core/env/`. Ask before anything else.

## Done when

- Every earlier directory reproduction passes as a test: intermediate symlink, encoding collision, entry kind, package views after a directory change during the walk, and `025-58-r2.md` B1 (file, empty directory during the walk, file again; then restart). Each next start matches its deleted-records control.
- New tests: an entry created and removed while the daemon is down (entries equal, directory identity moved) makes the next start walk exactly the files whose lists name that directory; a touched file inside a listed directory does the same; the same edits with a batch applied before the stop still pass; a second worktree walks the shared file once, then zero.
- The 13-file case: an unchanged plain directory is proven at the second no-change start (zero walks), and a no-change restart issues no deletion and no lookup query.
- All 025-65 tests (`start-touch*.test.ts`, `forget-naming.test.ts`), the 025-59 and 025-49 tests, `test/keys/key-format.test.ts` and `test/version-sensitive.test.ts` pass. Raise `VIEW_ENCODING` if stored views change meaning, and say why.
- Notes in `tasks/025-58-notes.md` (append): how each rule part is implemented, what was removed, open points.
- Read "For every worker row" in `tasks/wave-17.md`; it applies. Run direct vitest only with explicit paths and `timeout 900`; run new and touched tests on Node 22.19 too. No build, no measurement.
