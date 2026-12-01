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
