# Row 005-135 notes: the end of a session walks the list

## Design type adjustments

1. **`AtEnd<V>.parks` returns `Partial<Resumed>` from `registered.ts`, not `at-registration.ts`**: Row 005-134's placeholder `at-end.ts` imported `Resumed` from `./at-registration.js` (the registration phase moment `{ phase: "resumed" }`), colliding by name with `Resumed` in `../registered.js` (the parked payload `{ said, uncovered, editsSince }` that `park` accepts). `at-end.ts` now imports `Resumed` from `../registered.js` so `parks` types the parked fields directly without coupling to `at-registration.ts`.
2. **`AtEnd<V>.after` instead of `then`**: Biome's `lint/suspicious/noThenProperty` forbids defining a `then` property on a plain object (JS thenable hazard with `await` and dynamic `import`). The optional post-clear hook on `clears: true` is named `after` in `at-end.ts`, `edits.ts`, and `end-walk.ts`.
3. **Temporary `{ readonly left: string }` variant on `AtEnd<V>`**: Added as specified for this row so the seven rows no end path touches today (`groupTiersTold`, `commitTold`, `registrationOwed`, `stopWait`, `viewMark`, `registeredKeys`, `testCommandDenied`) declare `left: "row 005-138"` and `endRows` skips them. Row 005-138 removes this variant.
4. **`Departure` brand and fields**: `at-end.ts` declares a module-private `const DEPARTURE: unique symbol = Symbol("session-row:departure")`, included on `Departure` alongside `moment: "departure"`, `kind: "drop" | "expire"`, `store`, and `consumer`. Only `departed` and `expired` build a `Departure`; `end-walk.test.ts` pins with `@ts-expect-error` that another file cannot construct one without a cast.
5. **Optional `rows` parameter on `collectParked`, `departed`, and `endRows`**: Defaults to `SESSION_ROWS`. Production callers in `expiry.ts` omit it; `end-walk.test.ts` passes a synthetic list with a duplicate `parks` claim to verify that `collectParked` / `departed` throws naming the field and both rows.

## Per-row `end` declarations (21)

| # | Row | File | `end` declaration |
|---|---|---|---|
| 1 | `livenessTold` | `src/core/delivery/liveness.ts` | `{ clears: true }` (`clear: "write"`) |
| 2 | `revisionTold` | `src/core/delivery/liveness.ts` | `{ clears: true }` (`clear: "write"`) |
| 3 | `slowTierTold` | `src/core/delivery/slow-told.ts` | `{ clears: true }` (`clear: "write"`) |
| 4 | `groupTiersTold` | `src/core/delivery/slow-told.ts` | `{ left: "row 005-138" }` |
| 5 | `commitTold` | `src/core/delivery/commit-told.ts` | `{ left: "row 005-138" }` |
| 6 | `countsOwed` | `src/core/delivery/counts-owed.ts` | `{ clears: true }` (`clear: "write"`) |
| 7 | `holdTold` | `src/core/delivery/hold-told.ts` | `{ clears: true }` (`clear: "write"`) |
| 8 | `turn` | `src/core/delivery/turn.ts` | `{ clears: true }` (`clear: "write"`) |
| 9 | `harnessProcess` | `src/core/delivery/harness-process.ts` | `{ clears: true }` (`clear: "write"`) |
| 10 | `consumerVersion` | `src/core/delivery/consumer-version.ts` | `{ clears: true }` (`clear: "write"`) |
| 11 | `edits` | `src/core/delivery/edits.ts` | `{ clears: true, parks: (value) => ({ said: value?.said === true, editsSince: value?.since ?? null }), after: prune }` |
| 12 | `editsLate` | `src/core/delivery/late.ts` | `{ with: "edits" }` |
| 13 | `uncoveredTold` | `src/core/delivery/uncovered.ts` | `{ clears: true, parks: (value) => ({ uncovered: value }) }` (`clear: "if-present"`) |
| 14 | `registrationOwed` | `src/core/delivery/registration-owed.ts` | `{ left: "row 005-138" }` |
| 15 | `stopWait` | `src/core/slow/stop-wait.ts` | `{ left: "row 005-138" }` |
| 16 | `leaving` | `src/core/delivery/leaving.ts` | `{ clears: true }` (`clear: "if-present"`) |
| 17 | `viewMark` | `src/core/delivery/view-mark.ts` | `{ left: "row 005-138" }` |
| 18 | `registered` | `src/core/delivery/registered.ts` | `{ park: "moved-into", why: "park moves it into registeredLeft at a drop; left at the 12 hour expiry until row 005-138" }` |
| 19 | `registeredLeft` | `src/core/delivery/registered.ts` | `{ park: "itself", why: "the parked registration; outlives the session for 12 hours" }` |
| 20 | `registeredKeys` | `src/core/state/before-edits.ts` | `{ left: "row 005-138" }` |
| 21 | `testCommandDenied` | `src/core/delivery/test-command-denied.ts` | `{ left: "row 005-138" }` |

## Notes for row 005-138 and review

- **What the traces do not catch**:
  - `endRows` skips `park` variants for both `kind: "drop"` and `kind: "expire"` today; row 005-138 will use `at.kind === "expire"` to clear `park: "moved-into"` (`registered`) and `park: "kept-beside"` (`registeredKeys`, via `OwnRow.forget`), and will flip the remaining `left: "row 005-138"` rows to `clears: true` (or `park: "kept-beside"` for `registeredKeys`).
  - A row declaring `{ with: <name> }` whose target is not a `{ clears: true }` row would be skipped silently by `endRows`; today only `editsLate` uses `with: "edits"`.
  - Per-row helpers no longer called by `expiry.ts` (`editsToPark`, `forgetEdits`, `forgetLate`, `forgetCounts`, etc.) remain exported in their own files as instructed; row 005-138 deletes uncalled ones.
  - `dropGoneHarnesses`, `dropLeft`, and `expireConsumers`'s waiterless loop still call `drop` with their outer reads, in-transaction rechecks, and waiter lock removals untouched.
