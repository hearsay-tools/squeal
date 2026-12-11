# Wave 17: the start costs Wave 15 left (rows 025-58 to 025-61)

Inputs: `research/restart-profile-after.md` (the re-measurement after 0.1.785) and `research/start-recheck-misses.md` (row 025-53). Spec 025 D21 to D24. Decided by the human 2026-12-11. Rows 025-58 and 025-59 run in parallel, one worker each, on disjoint files; 025-60 and 025-61 are one researcher on one boat.dev sandbox (`research/start-writes-brief.md`). Row 025-52 waits for 025-61.

## For every worker row

- Read `docs/vision.md`, `docs/styleguide.md`, spec 025 D13, D21 and D22, `tasks/025-49-notes.md` and `reviews/0.1.785.md` (its B1: the own-walk proof once let an old pass read current after a package change). Test first.
- No user-visible change other than speed. A list or result proven by these rows must be one a walk here would give: name the "another worktree", "another branch", "a package change" and "an edit while the walk runs" cases as tests.
- Universal mechanisms only: no repository, runner, directory or file named in product code (the human, 2026-12-11).
- No measurement on this host and no boat.dev; the coordinator measures the candidate. Count walks, misses and rows written in tests.
- Never `pnpm run build` in your worktree. Verify with `pnpm run lint`, `pnpm run typecheck`, `pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts`, your tests and the 025-49 tests (`test/scheduler/own-walk-*.test.ts`, `review-785-probe.test.ts`), each with `timeout 600`; and the Node 22.19 floor for the new tests. Do not wait for Squeal's full affected queue; candidate CI runs the full suite. Kill any vitest you started.
- If you need a file another row owns, ask the coordinator.
- Final message: commits, tests added, decisions the spec did not settle, any type, store-schema or key-format change.

## 025-58 (shape: slice; opus high): a list naming a not-yet-listed directory has a view

Outcome: the 13 files still walked at every normal start (`restart-profile-after.md`, "Why the 13 files are still walked") are proven after one unchanged walk.

- Seam: `walkViews` in `src/core/scheduler/walk-view.ts` returns `undefined` for a listed directory path (`listedDirectory(path) !== null`) the stat cache has not listed. Lead: read that listing as the key's own listing test does (the same function, on demand), so the view equals what the key will hold; keep `undefined` only where the key itself could not read it.
- Owns: `walk-view.ts`, `proven-walks.ts` and their tests. Leave `revision.ts`, `keying.ts`, `key-index.ts`, `src/core/store/**`, `bootstrap.ts` (025-59 and others).
- Done when (tests, on a generic fixture): a list naming an unlisted directory is proven at the second no-change start; adding or removing an entry in that directory forces a walk; a directory that is a file here, or absent, reads as the key reads it.

## 025-59 (shape: slice; opus high): a stored closure carries its packages (was row 026-69)

Outcome: the key from a stored closure equals the walked key where packages are keyed per test file, so the 211 first-lookup misses and their recheck walks go.

- Read row 025-59 on the board, `research/start-recheck-misses.md` (Q5: fix A, and why a packages hash or a walk-derived list does not work) and spec 026 `research/dormant-local-listing.md`, "Follow-up: why stored closures miss".
- Seam: the `test_files` row (`src/core/store/repos/test-files.ts`), where a walk's closure is stored (`storeClosures`, `src/core/scheduler/revision.ts`) and where a stored closure is keyed (`WorktreeKeys`, `keying.ts`: `#dependencies...of(runner.packages)`, whole fingerprint when packages are absent). Store the walk's package list in the same row and transaction as its list; a stored closure with packages is keyed by them, one without (older rows, other runners) as today.
- Owns: `test-files.ts`, a store migration if needed, `revision.ts`, `keying.ts`, `key-index.ts`, `src/core/store/list-walks.ts`, and their tests. Leave `walk-view.ts` and `proven-walks.ts` (025-58).
- Done when (tests): a no-change restart's first lookup hits for a file keyed by its own packages, with no recheck walk; a package list from another worktree's walk follows the 011-487 and 025-49 rules; a lockfile or install change re-keys; `key-format.test.ts` passes or `KEY_FORMAT_VERSION` is raised with its pin; an earlier release opening the store still reads it.

Use /worker.
