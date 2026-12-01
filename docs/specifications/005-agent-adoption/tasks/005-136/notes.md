# Row 005-136 notes: registration walks the list

## Summary

Replaced `tellAtRegistration`, `seedRegistered`, and the inline `reportsNewFailure` in `src/core/delivery/register.ts` with a phase-by-phase walk over `SESSION_ROWS`:

- `src/core/delivery/session-rows/at-registration.ts`: `AtRegistration<V>`, the six branded phase moments (`Opened`, `Stated`, `Seeded`, `Headed`, `Resumed`, `Closing`), their five builders (`opened`, `stated`, `seeded`, `headed`, `closing`), and `reportsNewFailure`.
- `src/core/delivery/registered.ts`: `RESUMED_MOMENT` (unexported `unique symbol`), `ResumedBrand`, and `takeUp(headed, options)` (the sole builder of `Resumed`).
- `src/core/delivery/session-rows/register-walk.ts`: `registerRows(at)` walking `SESSION_ROWS` in list order and writing each matching phase step through `writeRow`.
- `src/core/delivery/session-rows/row.ts`: made `registration` required on `SessionRow` and `OwnRow` (only the two `registration` lines changed).
- Added `registration` directly above the closing `})` of all 21 row values (moving the registration liveness helper `registrationLiveness` into `src/core/delivery/liveness.ts`).
- `src/core/delivery/register.ts`: `registerNow` builds each moment and calls `registerRows`; `tellAtRegistration` and `seedRegistered` are removed.
- `test/delivery/session-rows/register-walk.test.ts`: pins the literal row list of every phase and pins `options.harnessProcess` (called once after `turn` and before `consumerVersion`) and `options.root` / `HEAD` (read once between `holdTold` and `registeredLeft` for fresh sessions, never for still-registered sessions).

## Row declarations (all 21 rows, in `SESSION_ROWS` order)

1. `livenessTold`: `at: "headed"` (`registrationLiveness(header, told)` moved from `register.ts:120-127` into `liveness.ts`, returning `CLEAR` when `null`).
2. `revisionTold`: `at: "headed"` (`header.revision`).
3. `slowTierTold`: `at: "headed"` (`slowTierState(header.slowTier) ?? CLEAR`).
4. `groupTiersTold`: `at: "headed"` (`groupTiersState(header.groupTiers) ?? CLEAR`).
5. `commitTold`: `at: "headed"` (`KEEP` when `header.commitLine === undefined`, else `toldId(store, consumer.worktreeId, header.commitLine)`).
6. `countsOwed`: `at: "headed"` (`owed(header) ? true : CLEAR`).
7. `holdTold`: `at: "headed"` (maps `heldNow(store, consumer.worktreeId, at)` to `ToldHold[]`, returning `CLEAR` when empty).
8. `turn`: `at: "closing"` (`options.inTurn === true ? IN_TURN : CLEAR`).
9. `harnessProcess`: `at: "closing"` (`harnessProcess?.() ?? CLEAR`, calling the callback lazily at its list position).
10. `consumerVersion`: `at: "closing"` (`squealVersion ?? CLEAR`).
11. `edits`: `at: "resumed"` (`{ since: resumed?.editsSince ?? header.revision, said: resumed?.said === true }`).
12. `editsLate`: `at: "stated"` (`KEEP` unless `reportsNewFailure` and `typeof current() === "number"`, else `{ ended: store.revisions.latest(consumer.worktreeId)?.number ?? 0 }`).
13. `uncoveredTold`: `at: "resumed"` (`KEEP` when `resumed === null`, else `resumed.uncovered.length > 0 ? resumed.uncovered : CLEAR`).
14. `registrationOwed`: `at: "opened"` (`options.owesText === undefined ? CLEAR : { primer: options.owesText.primer }`).
15. `stopWait`: `at: "opened"` (`CLEAR`).
16. `leaving`: `at: "opened"` (`CLEAR`).
17. `viewMark`: `at: "seeded"` (`mark === null ? CLEAR : { mark, at }`).
18. `registered`: `at: "take-up"`.
19. `registeredLeft`: `at: "take-up"` (`OwnRow`).
20. `registeredKeys`: `at: "take-up"` (`OwnRow`).
21. `testCommandDenied`: `kept: "a deny holds until the session ends"`.

## Design type adjustments

- **`Resumed` brand ownership (`registered.ts` vs `at-registration.ts`)**: `registered.ts` already exports `export interface Resumed` (`{ said, uncovered, editsSince }`, kept unchanged for existing callers). To guarantee only `takeUp` in `registered.ts` can construct the `Resumed` phase moment without a cast and without introducing a runtime import cycle, `registered.ts` keeps the unexported `const RESUMED_MOMENT: unique symbol` and exports `ResumedBrand`, which `at-registration.ts` imports type-only for `export interface Resumed extends RegistrationBase, ResumedBrand`. `tsc -p tsconfig.build.json --emitDeclarationOnly` passes cleanly with this split, and constructing `Opened`, `Resumed`, or `Closing` outside their builders fails with `TS2741`.
- **`Closing` carries `harnessProcess` as the callback**: `closing(h, options)` stores the optional `harnessProcess` function (without calling it) and `squealVersion`, so `harnessProcessRow.registration.next` calls `options.harnessProcess?.()` after `turn` and before `consumerVersion`.
- **`OwnRow.registration` required**: dropped `?` on `registration` in both `SessionRow` and `OwnRow` in `src/core/delivery/session-rows/row.ts` (touching no `tell` or `end` lines).

## What traces do not catch

- `options.harnessProcess()` and `HEAD` under `options.root`: not visible to store/clock traces; pinned by `test/delivery/session-rows/register-walk.test.ts` (written and verified passing on unchanged `register.ts` before refactoring). `takeUp` reads `options.root` before `scannedDaemon` and calls `registrationHead(root)` after `scannedDaemon`, matching `register.ts` before the refactor.
- `registerCode(options.code, consumer, at)` and `registerLint(options.lint, consumer, at)`: touch separate stores outside the traced store; remain in `registerNow` directly after `registerRows(closing(h, options))` and before the returned payload.
- `options.commonDir` passed to `readLiveHeader`: stays in `registerNow` at the same point.
- `test/harness/plugin.test.ts` reports expected bundle drift (`cli/front-desk.mjs`) because wave 35 workers do not run `pnpm run build`; coordinator rebuilds bundles when joining the wave.
