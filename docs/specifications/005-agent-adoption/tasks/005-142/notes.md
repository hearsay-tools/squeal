# Row 005-142: notes

Close an open late state when a news header already told the agent every affected file ran. Wave 37 brief, baseline `060579a886` (lane T, `cand/0.1.715`).

## Change

- `src/core/delivery/delivery.ts`: `deliver` passes `feedLate: lateOf(header.shown.daemon) !== undefined` to `tellEdits`, from the header `tellHeader` already returned. `lateOf` is the pure one in `src/core/status/feed-late.ts` (not `edits.ts`'s private `lateOf`).
- `src/core/delivery/edits.ts`: new exported type `EditsShown { shown, failed, feedLate }` replaces the inline `{ shown, failed }` on `EditNotes.tell`, `recordNotes` and `tellEdits` (additive field; both callers are in `delivery.ts`). In `recordNotes`:

  ```ts
  const done = counted && own.owed.length === 0 && shown;
  const shownAll = done && !failed && lateOpen && lateness === null && !feedLate;
  if (shownAll) forgetLate(store, consumer);
  const ended = !lateOpen || lateness?.caughtUp !== undefined || shownAll || failed;
  const move = done && ended;
  ```

  `lateness === null` means a delivery off a tool boundary (`lateOf` in `edits.ts` returns `lateness: null` exactly when `boundary === null`); at a boundary the existing caught-up path closes the state. `lateOpen` is true only for a numeric slot, so an `{ ended }` slot is never cleared by this path.
- `late.ts`: unchanged.

## Paths (read in code, pinned in `test/delivery/late-paths.test.ts`)

| Path | `shown` | Result |
|---|---|---|
| `startTurn` with a commit report, owed file ran (the screenshot) | true | closed, `since` moved, next boundary `null` (new test) |
| `startTurn` / `peek` / `waitForDelta` with a recovery | true | closed, `since` moved, next boundary `null` (three tests changed from `lateOpen() === true` + `CAUGHT`) |
| Stop with a recovery | false (full header) | open, next boundary `CAUGHT` (unchanged test) |
| `startTurn` owing the full counts (`countsOwed`) | false | open, next boundary `CAUGHT` (new test) |
| `startTurn` with the change feed late | true | open (new test; mutation: dropping `!feedLate` fails only this test) |
| `startTurn` with another edited file still owed | true | open, header says `has not run` (new test) |
| any path delivering a new failure | any | `endLate` writes `{ ended }`, unchanged (five unchanged tests) |
| silent `startTurn` / `peek` / `waitForDelta` | n/a | returns `null` before `tellEdits`; unchanged |

Moved tests: the three "a recovery by peek or the turn start / by peek / from the idle waiter keeps it" tests left the `other news keeps the caught-up notice owed` group for a new `news that showed all affected files ran closes the late state (row 005-142)` group, with inverted assertions. The countsOwed case writes the row with `writeRow(store, C1, countsOwedRow, true)`; the commit case uses its own root with a `checks` policy (group `unit` at `edit`), since `commitNews` shows a report only when `groupTextsShown`.

## Store work

No new read outside a write. `feedLate` comes from the header already in memory. On the closing delivery only (open late state, off a boundary, all shown run), it now does two writes: `editsLate` `CLEAR` through `writeRow` (whose `writeSlot` lists consumers and reads the row to merge slots, as every row write does), and the `edits` row's `since` plus `prune`. Both are the writes the next boundary's caught-up delivery did before; that boundary now reads the late slot, finds none open, and stays silent, so the sequence does the same writes once, earlier. No trace or byte-pin test covers this path: `test/delivery/trace-*.test.ts` and `test/delivery/session-rows*.test.ts` all pass unchanged, so no trace or byte line changed.

## Checks run

- Red first: the five new and changed closing tests failed at `lateOpen()` (`expected true to be false`) before the implementation.
- `timeout 600 pnpm exec vitest run test/delivery/late-paths.test.ts`: 23 passed.
- `timeout 600 pnpm exec vitest run test/delivery/late*.test.ts test/delivery/edits*.test.ts`: 10 files, 109 passed.
- `timeout 600 pnpm exec vitest run test/delivery/trace-*.test.ts test/delivery/session-rows*.test.ts`: 10 files, 124 passed, no expectation changed.
- `timeout 600 pnpm exec vitest run test/delivery/titles.test.ts test/evals/own-count.test.ts test/scheduler/later-discharge-wait.test.ts test/scheduler/moves-retention.test.ts test/scheduler/rekeyed-moves.test.ts test/delivery/counts-owed.test.ts test/delivery/own-count*.test.ts test/delivery/news-header.test.ts` (other tests naming late or caught up): 7 files, 62 passed.
- `pnpm run lint`: clean (3 warnings, 2 infos, none in the changed files: `biome check` on them reports nothing). `pnpm run typecheck`: clean.
- `squeal status --wait 280000 src/core/delivery/edits.ts src/core/delivery/delivery.ts test/delivery/late-paths.test.ts` at revision 5: 604 current and passing, 302 still pending at the deadline (the edit selects 906 test files). Four failures, all the bundle-drift check, expected since the brief forbids `pnpm run build` and leaves `plugins/*/dist/` alone; the candidate's build commit clears them: `test/harness/plugin.test.ts > bundles > are committed exactly as npm run build produces them` (`post-tool-batch.mjs`), `test/harness/pi/package.test.ts` (`worker.mjs`), `test/harness/opencode/package.test.ts` (`hooks/after.mjs`), `test/harness/codex/packaging/runtime.test.ts` (`interrupt.mjs`). No other failure.

No build, no full suite, no Node 22.19 run (no runtime, process or filesystem behaviour changed). Benchmark (process step 6c, delivery area) not run by this worker: the brief's rules list the checks and leave out the benchmark; the coordinator decides.

## For the reviewer

- With 005-141 landed, the closing delivery's header says the count once; this row only stops the next `PostToolBatch` from saying it again.
- `src/core/delivery/delivery.ts` `deliver`'s transaction callback is still over the complexity threshold (27, unchanged by this row: the added argument has no branch).
