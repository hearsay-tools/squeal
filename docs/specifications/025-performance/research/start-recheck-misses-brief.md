# Research brief: why the same 211 test files miss the first lookup at every start

Approved by the human on 2026-12-11 (row 025-53: one researcher on boat.dev, about 1 to 2 h, under $0.20 of sandbox time). One `/researcher`. Read-only on the product: findings and throwaway probes, no product change.

Evidence: `research/restart-profile.md` (Q1, candidate 7, open questions). On a no-change normal start of Squeal's own repository (0.1.783, 2,731 test files, store filled by one full run), 211 files miss the start's first lookup and hit on the recheck, at every restart: the recheck walks them through the runner (801 ms, ELU 0.14). The same files miss in the dormant start's `dormantLookup`. The lookup that misses runs in `baseline` (`src/core/scheduler/bootstrap.ts`); the recheck is `unprovenWalks` (`src/core/scheduler/proven-walks.ts`) then `resolveClosures` (`src/core/scheduler/revision.ts`).

Owns: `research/start-recheck-misses.md` and files under `research/probes/start-recheck-misses/`. Budget: about 2 hours, one `default` sandbox.

## Questions

1. **Which files, and why they miss.** List the 211 (stable across restarts?) and for each the reason the first lookup misses: no result at the key, the key differs from the stored result's key (which input: environment, packages, an absent path, a runtime file, a listing path), or a list not proven (`listTrust`). Group by reason with counts.
2. **Why the recheck hits.** What the recheck changes so the same file then hits: a re-key after the walk, a key input read later, the stat cache, runtime reconciliation.
3. **Provenance.** Could any of these hits, or the first-lookup key, let a result read current that a walk would make stale? Test the suspicious group with a change the key should see.
4. **Overlaps.** Is any group the cause row 026-69 names (a stored closure without its packages) or the one row 025-49 fixes (runtime-only absent paths)? Say which misses remain after both.
5. **Fix options**, each with its saving on this probe and its risk; the one you would build.

## Method and limits

- Reuse `research/probes/restart-profile/` (restart.sh, instrument.py, marks.patch, fullrun.sh; its README gives the sandbox layout). Add a mark or log line that names each first-lookup miss and its reason; keep it in your probe patch, never in `src/`.
- Run only on a boat.dev sandbox (`~/projects/notes/topics/boat-dev.md`; `boat` CLI). Delete the sandbox when done and record its id and hours. Never run a daemon or the suite on this host.
- No home paths, host names, session records or other projects' names in the findings (`pnpm run check:private`; read your diff).
- Stop condition: a wrong verdict found on the way is a defect: report it to the coordinator at once with the case.

## Output

Findings tagged `verified by experiment`, `read in source code` or `inferred`, numbers first, then method. Commit on your branch. Final message: the cause with its counts, any provenance risk, and the fix to build.

Use /researcher.
