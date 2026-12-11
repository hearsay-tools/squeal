# Wave 18: the dormant start's write and its first answer (rows 025-62 and 025-52)

Input: `research/start-writes.md` (rows 025-60 and 025-61). Decided by the human 2026-12-11: "Build the upsert", and for row 025-52 "Build it with the guard". Spec 025 D25 and D16. The two rows run in parallel, one worker each, on disjoint files.

## For every worker row

- Read `docs/vision.md`, `docs/styleguide.md`, spec 025 D16, D23 to D25, and `research/start-writes.md` in full. Test first.
- No verdict may change: what `status`, hooks and named waits report must be what they report today, only sooner.
- No measurement on this host and no boat.dev; the coordinator measures the candidate. Count statements, order and waits in tests.
- Never `pnpm run build` in your worktree. Verify with `pnpm run lint`, `pnpm run typecheck`, `pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts test/harness/work-per-call.test.ts`, your tests and the tests of the files you change, each with `timeout 600`; and the Node 22.19 floor for your new tests. Do not wait for Squeal's full affected queue. Kill any vitest you started.
- If you need a file another row owns, ask the coordinator.
- Final message: commits, tests added, decisions the spec did not settle, any type, store-schema or key-format change.

## 025-62 (shape: slice; opus medium): the states write is an upsert

- Seam: `upsertMany` in `src/core/store/repos/states.ts` writes `INSERT OR REPLACE INTO known_states`. Write `INSERT ... ON CONFLICT (worktree_id, check_id) DO UPDATE SET ...` with the same columns, so every row, trigger effect, birth mark and the states marker end exactly as today. The findings measured the clear at 2.05 s and the upsert at 0.58 s (`research/start-writes.md`, 025-60), with equal digests.
- Owns: `states.ts` and its tests; `test/harness/work-per-call.test.ts` only if a statement count changes (it should not; a raise needs the measured excess and a comment).
- Done when (tests): for a store holding rows, today's write and the upsert leave equal `known_states` rows, equal marker rows and an equal states marker (a digest test, as the research's `variants.ts`); a conflict with every column changed, a new row, and a row whose key goes to null; an earlier release's reader sees the same rows; the trigger set is unchanged. Nothing reads `known_states` by rowid: confirm by search and say so.

## 025-52 (shape: slice; opus high): the daemon answers before the dormant lookup ends, with the scan mark after the start pass

- Chain (findings, verified by a lock trace): `Feed.start` awaits its first reconcile (`src/core/watcher/change-feed.ts`); the batch goes to `scheduler.handleBatch` (`src/core/daemon-loop/index.ts`), which needs the scheduler lock (`src/core/scheduler/scheduler.ts`); "applying the dormant listing" holds it for the whole lookup (`src/core/scheduler/dormant-listing.ts`). Every request but hold and resume awaits the start (`src/core/daemon/running.ts`).
- Change: the start returns (and the daemon serves) without waiting for the start pass to go through the lock. The research's estimate build did this in `Feed.start` and served at 5.0 s instead of 9.5 s, the lookup ending as before.
- The guard: `markScanned` (`src/core/daemon/daemon.ts` `#run`) must stay after the start pass is applied, since a session registered after the mark is told "none of the files changed here" (`scannedDaemon`, `src/core/delivery/registered.ts`). Write it when the start pass's batch has gone through the scheduler, not when `loop.start` returns.
- Survey every request that awaited the start (`#gate().starting`) and every reader of "the start pass is in": state which relied on the start pass and how each still gets it (an await of the start pass where it matters, or none needed). Name each in the final message.
- Owns: `change-feed.ts`, `daemon-loop/index.ts`, `daemon.ts` (`#run`), `running.ts`, `registered.ts` and their tests. Leave `scheduler.ts`, `dormant-listing.ts`, `bootstrap.ts` and `src/core/store/**`; ask if you need them.
- Related: approved row gh-291 (focused requests held behind startup) shares this path; do not take its scope, but say what this change does to it.
- Done when (tests, with a scheduler whose lock is held by a slow dormant apply):
  - the daemon answers a request while the lookup still holds the lock;
  - an edit made during the start, then a session registering in the window before the start pass is applied: the session is not told "none of the files changed here", and once the pass is applied it is;
  - two sessions registering at once in that window, and one before and one after the pass;
  - a named wait started in the window returns the verdict it returns today;
  - a start pass that fails or the daemon stopping in the window leaves no scan mark;
  - plain status and hooks unchanged; `test/scheduler/step-reading.test.ts` (clock readers by frame) passes or is updated with a reason.

Use /worker.
