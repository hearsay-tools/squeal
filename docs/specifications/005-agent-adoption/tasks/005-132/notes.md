# Row 005-132: tell-rule pins and mutation proofs

Wave 33 of spec 005 (`../tasks/wave-33.md`), against `../research/told-facts.md` at `b4f1e640a4`. No file under `src/`, `plugins/` or `evals/` changed.

## New test files

| File | Cases | Rules pinned |
|---|---|---|
| `test/delivery/order-rules-tell.test.ts` | 4 | 4B, 6 (at `createDelivery`), 16 (holds half at `D:321`), 39 (A, B, C) |
| `test/delivery/order-rules-tell-waiter.test.ts` | 4 | 7, 8 (waiter half), 41 (at `createDelivery`), 79 |
| `test/delivery/order-rules-tell-stop.test.ts` | 2 | 14 (at `createDelivery`), 15 (at `createDelivery`, merge hold and daemon down) |
| `test/delivery/order-rules-tell-header.test.ts` | 2 | 45 (two groups, one changes kind), 47 |

Total: 12 new cases across 4 files, all passing on the unchanged source.

Note on rule 16: dropping both `liveness ?` guards (`D:320` and `D:321`) failed `test/delivery/liveness.test.ts`, while dropping only the holds guard (`D:321`) still passed `test/delivery/hold-told.test.ts`. Adding `rule 16 (holds half): peek and waiter do not read or consume hold changes` in `test/delivery/order-rules-tell.test.ts` pins `D:321` on its own.

Note on rule 78: removing `promptTurn(store, consumer)` at `D:520` fails `test/delivery/stop-holds.test.ts` as expected; moving it after `deliver(...)` still passes all 5 cases of `test/delivery/stop-holds.test.ts`, matching the design file's note that moving 78 is equivalent today.

## Mutation proofs (rules 1 to 49, 78 and 79)

Each mutation was applied alone in a detached scratch worktree (`node_modules/.bin/vitest run`), then reverted before the next. `D:` is `src/core/delivery/delivery.ts`, `SN:` `src/core/delivery/stop-news.ts`, `PV:` `src/core/presence/views.ts`.

| Rule | Mutation (one-line diff) | Test file and title | Result |
|---|---|---|---|
| 1 | `D:278` `- if (!heardFrom) {` `+ if (!heardFrom && false) {` | `test/delivery/idle-scope.test.ts` :: `reads only the owed files' states and view entries per poll` | fails as expected |
| 2 | `D:281` `- idle ? owedScope(...)` `+ idle && false ? owedScope(...)` | `test/delivery/idle-cost.test.ts` :: `reads no known state while it owes nothing, however often another connection commits (task 001-414)` | fails as expected |
| 3 | `D:298` `- if (store.consumers.get(consumer) === null) return null;` `+ if (false && ...) return null;` | `test/delivery/delivery.test.ts` :: `returns null and writes nothing for an unregistered consumer` | fails as expected |
| 4 | A: `D:299` `- if (!atLatest(...)) return null;` `+ if (false && !atLatest(...)) return null;`; B: move `D:299` after `D:302` (`markLeaving`) | A: `test/delivery/turn.test.ts` :: `delivers at a tool boundary only at the revision asked for (001-295, 13am B2)`; B: `test/delivery/order-rules-tell.test.ts` :: `rule 4B: stale atRevision gate runs before startTurn and clearing leaving` | fails as expected (A and B) |
| 5 | `D:300` move `if (heardFrom && readTurn(...).turn === "idle") startTurn(...)` to after `if (!delivered)` (`D:372`) | `test/delivery/turn.test.ts` :: `puts an idle consumer heard from in a turn, by a tool boundary or a peek (S2)` | fails as expected |
| 6 | `D:302` `- if (heardFrom && !stop)` `+ if (heardFrom)` (and `+ if (false && ...)`) | `test/delivery/order-rules-tell.test.ts` :: `rule 6: non-Stop heard-from delivery clears leaving; Stop and waiter keep it` | fails as expected (both) |
| 7 | `D:305` reuse precheck's `selection` (`preSelection ?? select(states)`) instead of calling `select(states)` inside the transaction | `test/delivery/order-rules-tell-waiter.test.ts` :: `rule 7: waiter delivers nothing when a turn starts between precheck and transaction` | fails as expected |
| 8 | A: `D:189` `- idle ? null : trustedMark(...)` `+ trustedMark(...)`; B: `+ null` | A: `test/delivery/order-rules-tell-waiter.test.ts` :: `rule 8A: waiter trim sees a pending pass of an owed file though consumer holds a trusted mark`; B: `test/delivery/narrow-delivery.test.ts` :: `reads no full state list while nothing is told` | fails as expected (A and B) |
| 9 | `D:304` add `all();` after `const { states, all } = deliveryStates(...)` | `test/delivery/narrow-delivery.test.ts` :: `reads no full state list while nothing is told` | fails as expected |
| 10 | `D:313` `- markedWrites(store, consumer, ..., delta)` `+ delta.writes` | `test/delivery/listing-seed.test.ts` :: `writes the rows that are not pass and the store's high mark, not one row per state` | fails as expected |
| 11 | `D:313` `- restricted: selection.only !== null` `+ restricted: false` (marked equivalent) | `test/delivery/listing-seed.test.ts` (all cases) | still passes (equivalent today) |
| 12 | `D:313` `- view,` `+ view: store.views.list(consumer),` after `removeMany` (marked equivalent) | `test/delivery/listing-seed.test.ts` (all cases) | still passes (equivalent today) |
| 13 | `D:318` `- { stop, transitions: ... }` `+ { stop: false, transitions: ... }` | `test/delivery/hold-changes.test.ts` :: `row 011-215: a command hold's change first seen at Stop waits for the next boundary, which tells it once` | fails as expected |
| 14 | `D:318` `- transitions: delta.entries.length > 0` `+ transitions: false` | `test/delivery/order-rules-tell-stop.test.ts` :: `rule 14: beside a transition, Stop tells a non-action command hold and liveness recovery too` | fails as expected |
| 15 | `SN:28` `- return change.started.some(...)` `+ return false;` and `SN:19` `- return live.state === "down" || ...` `+ return false;` | `test/delivery/order-rules-tell-stop.test.ts` :: `rule 15: a merge hold start or daemon down names an action and is told at Stop without transitions` | fails as expected (both) |
| 16 | `D:320` drop `liveness ?` on `livenessChange`; `D:321` drop `liveness ?` on `holdsChange` | `D:320`: `test/delivery/liveness.test.ts` :: `is left for the next tool boundary by a PreToolUse peek and the idle waiter`; `D:321`: `test/delivery/order-rules-tell.test.ts` :: `rule 16 (holds half): peek and waiter do not read or consume hold changes` | fails as expected (both) |
| 17 | `PV:88` `- if (shortLate(live)) return ...` `+ if (false && shortLate(live)) return ...` | `test/harness/late-heartbeat.test.ts` :: `sends nothing alone, nor its recovery` | fails as expected |
| 18 | `D:320` `- options.commonDir` `+ undefined`; `D:351` `- commonDir: options.commonDir` `+ commonDir: undefined` | `D:320`: `test/harness/starting-no-row.test.ts` :: `says once that a daemon is still starting, and since when, never what starts one`; `D:351`: `test/harness/starting-no-row.test.ts` :: `is not told as no daemon running, and no boundary spawns a second daemon` | fails as expected (both) |
| 19 | `D:324-325` move `tellLiveness` and `tellHolds` to after `annotate(...)` (`D:381`) (marked equivalent) | `test/delivery/liveness.test.ts` (all 8 cases) | still passes (equivalent today) |
| 20 | `D:326` `- const tests = delta.entries.length > 0 \|\| changed !== null \|\| holds !== null;` `+ const tests = delta.entries.length > 0;` (and holds-only drop) | `test/delivery/liveness.test.ts` :: `is delivered once per consumer, alone if nothing else changed`; `test/delivery/hold-told.test.ts` :: `3: one line at the start and no FAIL, nothing next, one \`validating again\` line at the end` | fails as expected (both) |
| 21 | `D:330` `- liveness ? readLintNews(...)` `+ liveness && !stop ? readLintNews(...)` | `test/lint/wiring/stop.test.ts` :: `tells a lint change alone once, and the Stop after it is not held` | fails as expected |
| 22 | `D:330` add `acknowledged(options.lint, consumer, lintRead.read);` right after `readLintNews` | `test/lint/wiring/delivery.test.ts` :: `tells news again when the delivery that read it fails before it commits` | fails as expected |
| 23 | `D:335` replace `!stop` with `true`, then with `false` | `true`: `test/lint/wiring/stop-code.test.ts` :: `still tells nothing at a Stop whose only change is code's`; `false`: `test/code/delivery/cross-summary.test.ts` :: `ends with the test line while tests fail, and not with none` | fails as expected (both) |
| 24 | `D:335` `- (tests \|\| lint !== null \|\| !stop)` `+ (tests \|\| !stop)` | `test/lint/wiring/stop-code.test.ts` :: `tells a code change beside a Stop's lint news, both once` | fails as expected |
| 25 | `D:338` `- toldOver: delta.entries.length > 0,` `+ toldOver: false,` | `test/code/delivery/cross-summary.test.ts` :: `ends a recovery with the line while a told FAIL is over, and not once it passes` | fails as expected |
| 26 | `D:423` `- ...sideParts(code, lint, states),` `+ ...sideParts(code, lint, []),` | `test/code/delivery/cross-summary.test.ts` :: `ends with the test line while tests fail, and not with none` | fails as expected |
| 27 | `D:340` call `loaderCounts(store, consumer.worktreeId)` eagerly before `tellCode` (marked equivalent) | `test/code/delivery/cross-summary.test.ts` (all 12 cases) | still passes (equivalent today) |
| 28 | `D:296` `- const hold = startHold(options.prepare);` `+ const hold = startHold(undefined);` | `test/harness/hand-off.test.ts` :: `rolls the report back at its bound, with no kill, and the next boundary tells it` | fails as expected |
| 29 | `D:346` `- ... \|\| commit !== undefined;` `+ const news = tests \|\| code !== null \|\| lint !== null;` | `test/delivery/commit-update.test.ts` :: `tells the report, then its update, each once` | fails as expected |
| 30 | `D:345` `- liveness ? commitNews(...)` `+ liveness && !stop ? commitNews(...)` | `test/delivery/commit-update.test.ts` :: `a Stop tells the report, then its update, each once; a later Stop or boundary does not (019-38)` | fails as expected |
| 31 | `D:388` `- if (commit !== undefined) tellCommit(...)` `+ if (false && commit !== undefined) tellCommit(...)` | `test/delivery/commit-update.test.ts` :: `tells the report, then its update, each once` | fails as expected |
| 32 | `D:348` `- const live = once(() => ...);` `+ const live = () => ...;` | `test/delivery/changed.test.ts` :: `names every revision's paths since the last report, each once` | fails as expected |
| 33 | `D:358` add `live();` after `const live = once(...)` | `test/delivery/narrow-delivery.test.ts` :: `reads no full state list while nothing is told` | fails as expected |
| 34 | `D:507` `- boundary: !stop,` `+ boundary: true,` | `test/delivery/late.test.ts` :: `is never said at Stop, and waits for the next tool boundary` | fails as expected |
| 35 | `D:580` `- countOnly: !liveness && !idle,` `+ countOnly: false,` | `test/delivery/edits.test.ts` :: `says a file of an earlier edit has not run, with no first-edit line` | fails as expected |
| 36 | `D:579` `- if (!liveness && !news) return null;` `+ if (!news) return null;` | `test/delivery/edits.test.ts` :: `says once that Squeal saw it and how many test files it queued` | fails as expected |
| 37 | `D:366` `- editTold(notes, delta.entries, liveness && !stop)` `+ editTold(notes, delta.entries, liveness)` | `test/delivery/edits.test.ts` :: `never delivers on its own at a Stop, and rides on a Stop's other news` | fails as expected |
| 38 | `D:393` `- failed: told.failed,` `+ failed: false,` | `test/delivery/late-paths.test.ts` :: `at Stop: no caught-up follows once the owed file ran` | fails as expected |
| 39 | A: `D:368` `if (delivered) touch(...)`; B: unconditional `touch(...)`; C: `touch(..., true)` and `touch(..., false)` | `test/delivery/order-rules-tell.test.ts` :: `rule 39: empty waiter poll moves neither time; silent boundary moves lastSeenAt; delivery moves both` | fails as expected (all 4) |
| 40 | `D:370` `- if (selection.trim !== null) writeTurn(...)` `+ if (false && ...) writeTurn(...)` | `test/delivery/idle-scope.test.ts` :: `stops owing a file whose result landed quiet, then reads no state` | fails as expected |
| 41 | `D:373` `- if (idle) startTurn(store, consumer);` `+ if (false && idle) startTurn(store, consumer);` | `test/delivery/order-rules-tell-waiter.test.ts` :: `rule 41: waiter delivery starts a turn` | fails as expected |
| 42 | `D:374` move `tellRevision(store, consumer, live().revision);` above `if (!delivered)` (`D:369`) | `test/delivery/changed.test.ts` :: `does not count a tool boundary that delivered nothing as a report` | fails as expected |
| 43 | `D:383-384` call `tellSlowTier(...)` before `const slowChanged = slowTierChanged(...)` | `test/delivery/slow-told.test.ts` :: `is carried once when the slow tier changes, then left out again` | fails as expected |
| 44 | `D:384,387` drop `stop \|\|` on `tellSlowTier` and `tellGroupTiers` (marked equivalent) | `test/delivery/slow-told.test.ts` (5 cases); `test/delivery/group-told.test.ts` (8 cases) | still passes (equivalent today) |
| 45 | `D:386-387` write `tellGroupTiers` before `changedGroups`; also return all group names when any changes | `test/delivery/order-rules-tell-header.test.ts` :: `rule 45: two groups, one changes kind: only that group is named, and the next delivery names none` | fails as expected (both) |
| 46 | `D:390` `- const countsOwed = payCounts(store, consumer, header);` `+ const countsOwed = {};` | `test/delivery/counts-owed.test.ts` :: `go once to a consumer registered before the listing, in its first news delivery` | fails as expected |
| 47 | `D:392` `- showsOwnCount(header, stop ? "full" : "news", countsOwed)` `+ showsOwnCount(header, stop ? "full" : "news", {})` | `test/delivery/order-rules-tell-header.test.ts` :: `rule 47: a delivery that pays owed counts leaves edits.since unmoved so the next news carries the own count` | fails as expected |
| 48 | `D:392` `- showsOwnCount(header, stop ? "full" : "news", countsOwed)` `+ showsOwnCount(header, "news", countsOwed)` | `test/delivery/edits.test.ts` :: `a Stop's full header leaves the count for the next news, which says it once` | fails as expected |
| 49 | `D:422` `- ...told.parts(sawEdit),` `+ ...told.parts(notes?.sawEdit),` | `test/delivery/edits-confirmation.test.ts` :: `is left out with nothing pending, and spent: the next edit does not say it` | fails as expected |
| 78 | `D:520` remove `promptTurn(store, consumer);` (moving it after `deliver` still passes) | `test/delivery/stop-holds.test.ts` :: `a prompt starts a turn with none, and leaves another consumer's count` | fails as expected (drop); still passes (move) |
| 79 | `D:455` `- after !== null && after.others === before.others ? after : before` `+ after ?? before` and `+ before` | `test/delivery/order-rules-tell-waiter.test.ts` :: `rule 79: concurrent second-connection commit during empty poll is seen next poll; without one, next poll reads only the change marker` | fails as expected (both) |
