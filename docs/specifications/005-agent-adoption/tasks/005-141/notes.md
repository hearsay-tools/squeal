# 005-141 notes: the own-edit count said once per message

Worker `c9ebf985`, wave 37, coordinator `a446ff39`. Pure formatting change: no store, lock, scheduler, hook or delivery-state path touched, so no benchmark run.

## What changed

- `src/core/delivery/header.ts`: `newsLine` returns `string | null` and takes `caughtUp` and `sawEdit` in `told` (also on `headerParts`). A new `editLineCounts(own, told)` decides when the edit line below carries the same count, so the header leaves `ownCountText` out:
  - `caughtUp` set;
  - `editsLate.kind === "owed"` and `unknown === 0`;
  - `sawEdit` set, `owed === files` and `unknown === 0`.
  With the count left out, the line is `Revision N (changed ...):<tail>` when a dormant, delay or daemon tail exists, `Revision N (changed ...).` with paths and no tail, and `null` (no line) with neither. `showsOwnCount` is unchanged.
- `src/core/delivery/content-title.ts`: a first edit whose files all ran (`ownEdits.owed === 0`) titles `your edit affects N test files`, not `queued`.
- `evals/lib/squeal-text.mjs`: `OWN` still parses first; when it does not match, `editLineCounts` reads the caught-up line (`[0, 0, unknown]`), the owed late line (`[owed, 0, 0]`) and the saw-edit line (`[queued, 0, 0]`). A header with neither still gives `pending: null`.

## Decisions

- **Narrowed contract point 1 (coordinator reply to request `751e64ce`, option a).** The colon tail and the dropped bare `Revision N.` line apply only when the own count is left to the edit line. A header with no own count at all (`own === undefined`) keeps `Revision N (changed ...).<tail>` as before. Widening it to that case failed 25 tests, 23 of them in 8 files outside this row's ownership (`test/delivery/{collapse,format,counts-owed}`, `test/status/{feed-late,group-texts-golden,group-lines,died}`, `test/harness/late-heartbeat`); the narrow form failed 2, both in owned `edits.test.ts`.
- **Saw-edit regex.** The brief's `^Squeal saw your edit (?:and queued|, which affects)` cannot match `Squeal saw your edit, which affects` (no space before the comma). Used `^Squeal saw your edit(?: and queued|, which affects) (\d+) test files?;`. Tested by the `noTestsAtEdit` round trip.

## Tests

- New in `test/delivery/repeated-facts.test.ts` ("the own count, said once per message"): caught up once (with and without unknown), bare revision line dropped, late once and kept with `unknown > 0` or `unread`, saw-edit once when none ran, kept when some, all or unknown ran.
- `test/delivery/titles.test.ts`: saw-edit with `owed === 0` titles `affects`.
- `test/evals/own-count.test.ts`: round trips of real `formatDelta` output for late (`unknown` 0 and 1), caught up (`unknown` 0 and 1, and the one-file form with no paths), saw-edit (`owed === files`, `noTestsAtEdit`, `owed === 0`) and a pre-005-141 caught-up message.
- Adjusted expectations, `test/delivery/edits.test.ts`: the first-edit header ends `Revision 1 (changed src/a.ts).` with no count; the "Stop's full header" test reads the first delivery's count from the saw-edit line (`SAW`) instead of the header (`NOT_RUN`).

## Commands and results

- `pnpm install --frozen-lockfile`: exit 0.
- Red first: `timeout 600 pnpm exec vitest run test/evals/own-count.test.ts test/delivery/titles.test.ts test/delivery/repeated-facts.test.ts`: 6 failed, 28 passed.
- Every test file that renders or parses a header (121 paths from `grep -rlE "formatDelta|headerParts|headerLines|newsLine|squealEvidence" test`, 113 run as test files): `timeout 900 pnpm exec vitest run <those paths>`: 113 files, 1721 tests passed.
- `pnpm run lint`: exit 0 (3 warnings and 2 infos in untouched files). `pnpm run typecheck`: exit 0.
- `squeal status --wait 60000 <changed paths>`: no verdict within 60 s; 1187 of 1230 selected files still queued behind other work (the change selects 1230 files, over the move-up limit). Unknown; the direct run above covers the header readers.
