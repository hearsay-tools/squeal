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

## Benchmark, `@hooks` pair (process step 6c; coordinator, 2026-12-01)

`bench/boat-run.sh --ref 349dc8c31e --ref . --cells @hooks` on one boat.dev sandbox (4 vCPU): main at 0.1.710 against this row's candidate as first built (`4e77253540`, labelled 0.1.712), three runs per cell and version, cells alternated. Results: `bench/results/2026-12-01-0.1.710-vs-0.1.712-default-AMD-EPYC/`. The repair after review 0.1.712 (two presence checks, four identity functions) came after the run started and was not measured again: it adds no call.

Correctness: PASS in all 18 runs.

| Cell | Score, base to candidate (range of three runs) | The tool's reading |
|---|---|---|
| ref (1 worktree) | 92 (87 to 94) to 94 (92 to 97) | +3, noise |
| wt-3 (3 worktrees) | 89 (87 to 94) to 83 (79 to 87) | -7, noise |
| stress (6 worktrees, full load) | 65 (62 to 68) to 62 (49 to 68) | -3, noise |

No cell is near the 15 points that call for a second pair. The hook before each tool call, median per run, in the order the runs ended:

| Cell | Base 0.1.710 | Candidate |
|---|---|---|
| ref | 54 ms mean (46 to 67) | 48 ms mean (41 to 61) |
| wt-3 | 53, 48, 46 ms | 90, 73, 46 ms |
| stress | 126, 146, 109 ms | 97, 296, 96 ms |

Read plainly: not a confirmed change in either direction. In `wt-3` two of the candidate's three runs were slower than every base run (the first two of that cell; the third equals the base's best), which is a large difference on three runs and is not explained by this row: the traces show the same store calls and statements in the same order as before it. In `stress` two of the candidate's three runs were faster than every base run and the third was an outlier that also took twice the wall time of the others (30 minutes against 15). In `ref` the candidate was faster. The next pair of this piece (the three walks against this candidate) measures `wt-3` again.
