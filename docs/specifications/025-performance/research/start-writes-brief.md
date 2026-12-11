# Research brief: a cheaper dormant-start clear (025-60) and what holds `serving` (025-61)

Approved by the human on 2026-12-11 ("Try a cheaper write first", "Trace the wait first"). One `/researcher`, one boat.dev sandbox for both questions. Read-only on the product: findings and throwaway probes, no product change.

Evidence: `research/restart-profile.md` (Q1 (b1), Q3) and `research/restart-profile-after.md`. On the dormant start with listing (0.1.785: 9.78 s to `serving`), `deferredStart` (`src/core/scheduler/bootstrap.ts`) turns every check `current` to `stale` and every key to null in one transaction: 48,324 rows, 2.2 s, `Ledger.#refresh` (`src/core/scheduler/ledger.ts`), most of it the statement run with the states-marker triggers (`src/core/store/write-markers.ts`, a `meta` upsert per row). The listing turns them back. Readers of earlier releases read these rows (`tasks/025-51-notes.md`), so the meaning stays. Separately, `serving` waits for `dormantLookup` in 8 of 9 restarts (inferred scheduler lock).

Owns: `research/start-writes.md` and files under `research/probes/start-writes/`. Budget: about 2 hours, one `default` sandbox, under $0.15.

## Questions

1. **025-60, the clear's cost.** Split the 2.2 s: rows per table, time in the statements, in the triggers, in index upkeep, in the per-row loop in JavaScript. Measure on a copy of the filled store.
2. **025-60, cheaper writes.** At least two with the same rows at the end (for example one set-based `UPDATE` per table, the marker written once per transaction instead of per row if every reader of every release still sees the change, fewer index writes). Time each on the same store copy, and state for each whether any reader of this or an earlier release could see a different state at any moment. Recommend one, or none.
3. **025-61, the wait.** Trace what `loop.start` waits on while `dormantLookup` runs (a lock, a promise, the main thread), with marks or an async trace. What answering before the lookup would change: status during the lookup, hook writes, the first named wait. Estimate time to first answer.

## Method and limits

- Reuse `research/probes/restart-profile/` and `research/probes/restart-profile-after/` (sandbox layout, marks, the fake dormant stack, `verified-machine.ts`), on Squeal 0.1.785 or newer main.
- Only on a boat.dev sandbox (`~/projects/notes/topics/boat-dev.md`); delete it when done, record its id and hours. Never on this host.
- No home paths, host names, session records or other projects' names in the findings (`pnpm run check:private`; read your diff).
- Stop condition: a wrong verdict found on the way is a defect: report it to the coordinator at once.

## Output

Findings tagged `verified by experiment`, `read in source code` or `inferred`, numbers first. Commit on your branch. Final message: the clear's cost split, the cheaper write to build (or none) with its saving and reader safety, and what holds `serving`.

Use /researcher.
