# Row 005-137: telling walks the list

Wave 35 of spec 005 (`../wave-35.md`), against `../../research/told-facts.md`. Based on `4e77253540`.

## Summary

- `src/core/delivery/session-rows/at-tell.ts`: gave `Heard`, `Carried`, `Silent`, and `Spoken` non-exported `unique symbol` brands, fields, and exported builders (`heard`, `carried`, `touched`).
- `src/core/delivery/session-rows/tell-walk.ts`: implemented `tellHeard`, `tellGated` (`Gated`, `NOTHING_GATED`), `readNews` (`News`, `NO_NEWS`), `tellSilent`, `tellSpoken`, and `tellHeader` (`HeaderTold`).
- `src/core/delivery/session-rows/row.ts`: made `tell` required on `SessionRow` and `OwnRow` (only those two lines changed).
- Added `tell` directly above the closing `})` of all 21 row values without altering any other line of any row value.
- `src/core/delivery/delivery.ts`: switched `deliver`'s transaction and its imports to the walk passes; left every other method (`endTurn`, `startTurn`, `peek`, `waitForDelta`, `deliverIdle`) and the read-only precheck untouched.
- `test/delivery/session-rows/tell-walk.test.ts`: pins the literal pass lists for every tell pass, tests a third gated row naming an action at Stop, and verifies compile-time brand rejection for all four moments.

## Per-row `tell` declarations (21 rows in `SESSION_ROWS` order)

1. `livenessTold` (`liveness.ts`): `gated` (`probe` reads presence, `told()`, forgets overdue rest; `actsAtStop`; `next` writes `toldOf(change)`; `part` returns `{ liveness }`).
2. `revisionTold` (`liveness.ts`): `header` (`from: "live"`, `changed: () => null`, `records: "spoken"`, `next` writes `header.revision`).
3. `slowTierTold` (`slow-told.ts`): `header` (`from: "shown"`, `changed` compares `slowTierState` to `told()`, `records: "changed-or-stop"`, `next` writes state or `CLEAR`, `part` returns `{ slowTierChanged: true }`).
4. `groupTiersTold` (`slow-told.ts`): `header` (`from: "shown"`, `changed` diffs `groupKind` per group against `toldKinds(told())`, `records: "changed-or-stop"`, `next` writes `groupTiersState` or `CLEAR`, `part` returns `{ groupTiersChanged }`).
5. `commitTold` (`commit-told.ts`): `news` (`probe` reads commit line, `told()`, `toldId`, policy, returning `{ news }` or `{ silently }` with a second `toldId` read matching `commitNews` -> `tellCommit`; `next` calls `toldId`; `part` returns `{ commitChanged: true }`).
6. `countsOwed` (`counts-owed.ts`): `header` (`from: "shown"`, `changed` returns `true` when listed and `told()`, `records: "changed"`, `next: () => CLEAR`, `part` reads worktree root and policy after the clear and returns `{ countsOwed: { lookupOnly } }`).
7. `holdTold` (`hold-told.ts`): `gated` (`probe` reads worktree, liveness, keyed holds, then `told()`; `actsAtStop: holdActsAtStop`; `next` maps holds or `CLEAR`; `part` returns `{ holds: holdChanges(change, shown) }`).
8. `turn` (`turn.ts`): `state` (`heard`: idle -> `IN_TURN` else `KEEP`; `silent`: `at.trim` or `KEEP`; `spoken`: `at.idle` -> `IN_TURN` else `KEEP`).
9. `harnessProcess` (`harness-process.ts`): `outside` (`writer: "registration"`).
10. `consumerVersion` (`consumer-version.ts`): `outside` (`writer: "registration"`).
11. `edits` (`edits.ts`): `hand` (`step: "notes"`).
12. `editsLate` (`late.ts`): `hand` (`step: "notes"`).
13. `uncoveredTold` (`uncovered.ts`): `outside` (`writer: "the hook after an edit"`).
14. `registrationOwed` (`registration-owed.ts`): `outside` (`writer: "registrationSent"`).
15. `stopWait` (`src/core/slow/stop-wait.ts`): `outside` (`writer: "the waiting Stop entry"`).
16. `leaving` (`leaving.ts`): `state` (`heard`: `at.stop ? KEEP : CLEAR`).
17. `viewMark` (`view-mark.ts`): `hand` (`step: "plan"`).
18. `registered` (`registered.ts`): `outside` (`writer: "registration take-up"`).
19. `registeredLeft` (`registered.ts`): `outside` (`writer: "park and take-up"`).
20. `registeredKeys` (`src/core/state/before-edits.ts`): `outside` (`writer: "registration take-up"`).
21. `testCommandDenied` (`test-command-denied.ts`): `outside` (`writer: "the hook before a tool call"`).

## Design fit and type notes

- `AtTell<V, C>` in `at-tell.ts` fit all 21 rows without any change to its union branches or field types.
- `Silent` and `Spoken` include a boolean discriminant `silent: true | false` alongside `moment: "silent" | "spoken"` so `if (outcome.silent)` narrows directly as in the design sketch (`told-facts.md:346`).
- `tell-walk.ts` adds an optional trailing `rows: readonly ListedRow[] = SESSION_ROWS` parameter to each walk function so `tell-walk.test.ts` can exercise `tellGated` with a custom 3-row list without module mocking.
- `commitToldRow.tell.probe` calls `toldId(at.store, at.consumer.worktreeId, line)` in the `{ silently: ... }` return branch, matching `commitNews` calling `tellCommit` (which reads the commit report a second time before writing). Skipping that call would drop one `meta.get` from the store trace on a silent commit mark.
- `HeaderTold` exposes `{ entries, shown, stillFailing, parts }` (`entries` and `stillFailing` typed from `Annotated` in `attribution.ts`). `showsOwnCount(header.shown, stop ? "full" : "news", header.parts)` typechecks directly under `exactOptionalPropertyTypes: true`.
- Coordinator note (`890d1753ba` rebase rules): no `stored` line or `isLeaving` / `testCommandDenied` body was touched; `leavingRow.tell.heard` returns `CLEAR` under `clear: "if-present"` without parsing slot presence; no `tell` step rebuilds an existing object.

## What the traces do not catch

- `options.code`, `options.lint`, `options.prepare`, and `options.commonDir` forwarding: traces do not record calls to those injected readers. Checked by reading `delivery.ts` and running `test/harness/starting-no-row.test.ts`, `test/harness/hand-off.test.ts`, `test/lint/wiring/*.test.ts`, and `test/code/delivery/cross-summary.test.ts`.
- Read-only precheck dead clause (`delivery.ts:286-289`, `livenessChange` and `holdsChange` under `!heardFrom`): left unchanged per Decision 8 of `told-facts.md`.
- Plugin bundle freshness (`test/harness/plugin.test.ts`) fails until the coordinator joins wave 35 and runs `pnpm run build` on the candidate.
- Benchmark `@hooks` pair runs on the coordinator's joined candidate (`../wave-35.md`), not on this unbuilt worker branch.

## Benchmark, `@hooks` pair (process step 6c; coordinator, 2026-12-01)

`bench/boat-run.sh --ref 890d1753ba --ref . --cells @hooks` on one boat.dev sandbox (4 vCPU): the candidate of rows 005-134 and 005-139 (labelled 0.1.712) against the three walks as first built (`83d5cfbec0`, labelled 0.1.715), three runs per cell and version, cells alternated. Results: `bench/results/2026-12-01-0.1.712-vs-0.1.715-default-AMD-EPYC/`. The repair after review 0.1.715 (three option reads back at their old moments) came after the run started and was not measured again: it removes reads.

Correctness: PASS in all 18 runs.

| Cell | Score, base to candidate (range of three runs) | The tool's reading |
|---|---|---|
| ref (1 worktree) | 84 (80 to 87) to 88 (87 to 92) | +5, noise |
| wt-3 (3 worktrees) | 84 (77 to 87) to 88 (87 to 89) | +4, noise |
| stress (6 worktrees, full load) | 67 (66 to 71) to 70 (66 to 73) | +3, noise |

The hook before each tool call, median per run:

| Cell | Base (the per-session rows) | Candidate (the walks) |
|---|---|---|
| ref | 37, 37, 35 ms | 34, 36, 56 ms |
| wt-3 | 41, 46, 44 ms | 41, 49, 40 ms |
| stress | 89, 101, 105 ms | 96, 93, 99 ms |

Read plainly: no change that three runs can show, in any cell. This pair also answers the open point of the pair before it (`tasks/005-134/notes.md`): there, two of three `wt-3` runs of the per-session-rows build read 90 and 73 ms against 46 to 53 ms for main; here the same build reads 41 to 46 ms in the same cell on another sandbox. The slow runs did not come back, so they were that sandbox's run-to-run spread and not the row.

One raw metric moved outside its ranges, found by the reviewer's addendum: in `wt-3` the store process's peak memory read 212, 212 and 210 MiB for the base and 258, 226 and 223 MiB for the walks (+12%, the ranges do not overlap). No cause is known: the walks send the store process the same writes with the same bytes (`test/delivery/session-rows-bytes*.test.ts`, the traces). It is recorded here as an observation on three runs; the pair of row 005-138 has the walks build as its base and reads that number again.
