# Row 005-134 notes: the row type, the storage and the list

## Design type adjustments

1. **`SessionRow` and `OwnRow` literal-name parameter (`N extends SessionRowName = SessionRowName`)**: Added an optional third type parameter `N` to `SessionRow<V, C = never, N extends SessionRowName = SessionRowName>` (and `N` to `OwnRow<N extends SessionRowName = SessionRowName>`) with `defineRow<V, C = never, const N extends SessionRowName = SessionRowName>` and `defineOwnRow<const N extends SessionRowName>` returning `OwnRow<N>`. Without preserving the literal `name` type, `(typeof SESSION_ROWS)[number]["name"]` widens to `SessionRowName` and the compile-time exhaustiveness check in `list.ts` cannot name a missing row.
2. **`io.ts` `readRow` / `writeRow` / `readStored` / `writeStored` generic `<V, C>`**: `AtTell<V, C>` uses `C` in both covariant (`probe`, `changed`) and contravariant (`actsAtStop`, `next`, `part`) positions, making `SessionRow<V, C>` invariant in `C`. A row with default `C` is not assignable to `SessionRow<V, unknown>` when `C` is concrete, so the storage functions take `<V, C>(..., row: SessionRow<V, C>, ...)`.
3. **`SessionRow` and `defineRow` default `C = unknown` instead of `C = never`**: Under `exactOptionalPropertyTypes: true` and strict function types, `AtTell<V, never>` contains `(change: never) => ...` members and `any` is not assignable to `never`, so `SessionRow<V, never>` fails assignment to `ListedRow` (`SessionRow<any, any, SessionRowName>`). Defaulting `C = unknown` keeps `AtTell<V, C>` unchanged, preserves type inference for rows that declare `tell`, and lets every row satisfy `ListedRow`.
4. **Moment interfaces (`at-registration.ts`, `at-tell.ts`, `at-end.ts`)**: Plain interfaces each carry a single discriminant field (`phase` / `moment`) rather than empty `{}` interfaces so Biome's linter passes cleanly; rows 005-135 through 005-137 own and replace them with their branded moments.

## Per-session rows (21)

| Row | File | `parse` (absent reads as) | `clear` | `readStored` / `writeStored` |
|---|---|---|---|---|
| `livenessTold` | `src/core/delivery/liveness.ts` | `readTold` (`"alive"`) | `"write"` | none |
| `revisionTold` | `src/core/delivery/liveness.ts` | `number \| null` (`null`) | `"write"` | none |
| `slowTierTold` | `src/core/delivery/slow-told.ts` | `string \| null` (`null`) | `"write"` | none |
| `groupTiersTold` | `src/core/delivery/slow-told.ts` | `string \| null` (`null`, every group changed) | `"write"` | none |
| `commitTold` | `src/core/delivery/commit-told.ts` | `string \| null` (`null`) | `"if-present"` | none |
| `countsOwed` | `src/core/delivery/counts-owed.ts` | `stored === true` (`false`) | `"write"` | none |
| `holdTold` | `src/core/delivery/hold-told.ts` | valid `{ id, ended }[]` (`[]`) | `"write"` | none |
| `turn` | `src/core/delivery/turn.ts` | `parse` (`START_IDLE`); `merge` keeps stored `stopHolds` | `"write"` | `readStopHolds` (`readStored`), `countStopHold` (`writeStored`), `promptTurn` (`writeStored`): `stopHolds` is not part of `TurnState` and `promptTurn` must clear `stopHolds` without triggering `merge`, keeping today's exact read/write sequence |
| `harnessProcess` | `src/core/delivery/harness-process.ts` | `toHarness(stored) ?? null` (`null`) | `"write"` | none (`recordedHarnesses` keeps `readAll`) |
| `consumerVersion` | `src/core/delivery/consumer-version.ts` | `string \| null` (`null`) | `"write"` | none (`otherSessionVersions` keeps `readAll`) |
| `edits` | `src/core/delivery/edits.ts` | `{ since, said } \| null` (`null`) | `"write"` | none (`prune` keeps `readAll`) |
| `editsLate` | `src/core/delivery/late.ts` | `number \| { ended } \| null` (`null`) | `"write"` | none |
| `uncoveredTold` | `src/core/delivery/uncovered.ts` | `string[]` (`[]`) | `"if-present"` | none |
| `registrationOwed` | `src/core/delivery/registration-owed.ts` | `{ primer } \| null` (`null`) | `"if-present"` | none |
| `stopWait` | `src/core/slow/stop-wait.ts` | `{ registeredAt, [harness]: version } \| null` (`null`) | `"write"` | none |
| `leaving` | `src/core/delivery/leaving.ts` | `{ at } \| null` (`null`) | `"if-present"` | none (`leavingMarks` keeps `readAll`) |
| `viewMark` | `src/core/delivery/view-mark.ts` | `{ mark, at } \| null` (`null`) | `"if-present"` | none |
| `registered` | `src/core/delivery/registered.ts` | `toRegistration` (`null`) | `"if-present"` | none (`registeredSlots` keeps `readAll`) |
| `registeredLeft` | `src/core/delivery/registered.ts` | own writer (`defineOwnRow`, `holds` via `readAll`) | n/a | own writer (`writeParked`) |
| `registeredKeys` | `src/core/state/before-edits.ts` | own writer (`defineOwnRow`, `holds` via `read(store, worktreeId).slots`) | n/a | own writer (`recordRegisteredKeys`) |
| `testCommandDenied` | `src/core/delivery/test-command-denied.ts` | `number \| null` (`null`) | `"if-present"` | none |

## Repair after review 0.1.712 (coordinator, 2026-12-01)

Review `../../reviews/0.1.712.md` FAIL, B1 and B2. Both are about a stored value the parser of a row does not read, or a value a writer was handed in another key order: nothing a released writer emits today, and a difference all the same.

- B1: `isLeaving` and `testCommandDenied` ask again whether the slot is present (`readStored(...) !== undefined`), as before the row: any stored value is a mark, also one this release cannot read. Two more raw reads beside `turn`'s three; each is one slot read, as before.
- B2: `viewMarkRow.stored` hands the value on as given. The same change in `editsRow`, `registrationOwedRow` and `leavingRow`, which rebuilt their object too: their callers build the object in the rebuilt order today, so no trace or byte differed, but the row's contract is the bytes of the writer.
- `registeredRow.stored` (the bare-number form of `stored()`), `countsOwedRow.stored` and `holdToldRow.stored` are today's expressions moved, not rebuilt objects.
- Pins: `test/delivery/session-rows/stored-as-given.test.ts`, four cases, each failing on the candidate before the repair.
