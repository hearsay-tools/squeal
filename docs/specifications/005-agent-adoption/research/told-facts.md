# Told facts: one list of per-session rows

Design for the "told facts" piece of the architecture recount of 2026-12-01 (`specifications/011-core/research/architecture-recount-2026-12-01.md`, task 8e9f68fe, lane T, coordinator 8690bf64). Recounted on main at `b4f1e640a4` (0.1.706) on 2026-12-01. Terms: `GLOSSARY.md` (Session row, Told fact, Parked registration, added with this file), and module, interface, seam, adapter, depth, leverage, locality as in the `codebase-design` skill.

Authority: the human, 2026-12-01, to task 8e9f68fe. "Q4 Sizes: Larger for told facts and hooks": one list of kinds that telling, registering and forgetting all walk. "Q5 Deny: Yes, denied once more": ending a session clears everything it was told. "Q2 Outcome: Build as before": the coordinator approves rows that change nothing a user or agent sees. The meta keys stay: no store migration. ADR 0003 stays as it is.

## Problem

A session (a consumer: session id and agent id, in one worktree) has 21 rows of its own in the store's `meta` table, one JSON object per worktree and row name, keyed by `"<session>\n<agent>"`. 19 are read and written through `src/core/delivery/slots.ts`; two have their own writer (`registeredLeft`, `registeredKeys`). Each row has its own file with its key, its parser, its "changed" check and its write. Three hand-written lists decide a row's life:

| List | Where | Rows it names |
|---|---|---|
| the tell sequence | `delivery.ts:251-427` `deliver` | 12 read or written |
| registration | `register.ts:43-163` `registerNow`, `tellAtRegistration`, `seedRegistered` | 19 written, kept on purpose or cleared |
| the end of a session | `expiry.ts:174-216` `drop`, `forget`; `registered.ts` `park` | 12 cleared, 2 of them parked first, 1 more cleared only by `park` |

A row that one list misses is not an error anywhere. Nine rows are in no end list. They go only when another session of the worktree next writes the same row, because `writeSlot` drops the slots of sessions no longer registered at every write.

### Recount (2026-12-01, read in source code by two read-only inventories; nothing run)

| Count | Value |
|---|---|
| Per-session meta rows | 21 (19 through `writeSlot`, 2 with their own writer) |
| Rows the end of a session clears (`forget`) | 12 |
| Rows no end path touches | 9: `groupTiersTold`, `commitTold`, `testCommandDenied`, `stopWait`, `registrationOwed`, `viewMark`, `registeredLeft`, `registeredKeys`, and `registered` on the 12 hour expiry (only `park` clears it) |
| Of those, rows where a user can see it | 1 in ordinary use (`testCommandDenied`); 1 in a corner (`commitTold`, below) |
| Call sites in `src`: `readSlot`, `writeSlot`, `readAll`, `slot(` | 23, 26, 10, 30 |
| Key functions for per-session rows | 21, in 17 files |
| Files in `src` outside `src/core/delivery` that read or write a row's state | 17 |
| Test files that import a per-row file | 99 |
| Order rules in the three lists | 79 entries (49 tell, 20 registration, 8 end, 2 in the wrappers) |
| Of those, with a test that fails when the rule is broken (read, not run) | 62 |
| With no such test | 10 (rules 4B, 7, 8A, 39B, 39C, 47, 53, 59 in half, 76, 79) and one gap inside a pinned rule (45) |
| Where a swap cannot change behaviour today | 7 (rules 11, 12, 19, 27, 44, 56, and the move of 78) |
| Pinned only through a hook or daemon test, none at `createDelivery` | 12 |
| Commits to `src/core/delivery` since 2026-11-15 | 65, of them 21 fixes, 8 about the life of one told fact (recount file) |

Corrections to the recount file: `forget` clears 12 rows, not 11 (it counted `edits` and `editsLate` as one). The commit line has one visible corner (below); the recount said none.

### The rows

"Fresh" is a registration of a session not registered before; "still" one of a session still registered (a start whose earlier end Squeal never saw). "End" is `drop` (a session end, the daemon's three drops); "12 h" is the expiry that forgets without parking.

| Row | File | Value; absent reads as | Tell sequence | Fresh | Still | End | 12 h |
|---|---|---|---|---|---|---|---|
| `livenessTold` | `liveness.ts` | `ToldLiveness`; `alive` | read; written when a change is told | written | written | cleared | cleared |
| `revisionTold` | `liveness.ts` | number; none | read by the header; written when a delivery speaks | written | written | cleared | cleared |
| `slowTierTold` | `slow-told.ts` | string; changed | read; written at Stop or when changed | written | written | cleared | cleared |
| `groupTiersTold` | `slow-told.ts` | string; every group changed | read; written at Stop or when changed | written | written | untouched | untouched |
| `commitTold` | `commit-told.ts` | commit, or `commit+`; not told | read; written when told, or silently when the policy shows no groups | written when the header has a commit line | same | untouched | untouched |
| `countsOwed` | `counts-owed.ts` | `true`; not owed | read and cleared when paid | written | written | cleared | cleared |
| `holdTold` | `hold-told.ts` | `[{id, ended}]`; none | read; written when a change is told | written | written | cleared | cleared |
| `edits` | `edits.ts` | `{since, said}`; no notes | read; written when the count moves or the first-edit line is said | from the parked value, else the header's revision | kept | parked, then cleared | cleared |
| `editsLate` | `late.ts` | number or `{ended}`; none | read and written | untouched | ended when the registration reports a failure the view did not hold | cleared | cleared |
| `viewMark` | `view-mark.ts` | `{mark, at}`; none | read; written when a never-told pass is left out | written or cleared | same | untouched | untouched |
| `turn` (with `stopHolds`) | `turn.ts` | turn state; idle, waiting for nothing | read; written (start, trim) | written | written | cleared | cleared |
| `leaving` | `leaving.ts` | `{at}`; not leaving | cleared when heard from, not at Stop | cleared | cleared | cleared | cleared |
| `uncoveredTold` | `uncovered.ts` | paths; none | not in it (the hook after an edit writes it) | from the parked value | kept | parked, then cleared | cleared |
| `testCommandDenied` | `test-command-denied.ts` | revision; not denied | not in it (the hook before a tool call writes it) | untouched | untouched | untouched | untouched |
| `stopWait` | `src/core/slow/stop-wait.ts` | `{registeredAt, <harness>: version}`; unmarked | not in it (the waiting Stop entry writes it) | cleared | cleared | untouched | untouched |
| `registrationOwed` | `registration-owed.ts` | `{primer}`; nothing owed | not in it (`registrationSent` clears it) | written or cleared | same | untouched | untouched |
| `harnessProcess` | `harness-process.ts` | process; none | not in it | written | written | cleared | cleared |
| `consumerVersion` | `consumer-version.ts` | string; none | not in it | written | written | cleared | cleared |
| `registered` | `registered.ts` | number or `{since, gaps, scanned?, head?}`; none | read (attribution, code) | from the parked value, else new | kept | parked, then cleared | untouched |
| `registeredLeft` | `registered.ts` | the parked registration, kept 12 hours | not in it | taken up and removed | untouched | written | untouched |
| `registeredKeys` | `src/core/state/before-edits.ts` | `{snapshots, slots}` | read (attribution) | new snapshot, or the parked one | untouched | untouched | untouched |

Outside the meta rows, and outside this piece: the `consumers` and `consumer_views` tables (every registration deletes and seeds them); the code store's and the lint store's own per-session marks (their files, specs 015 and 017; three of the code store's survive a resume on purpose, rows 015-36 and 015-84; the daemon's drops never clear them, the hook's sweep does); the waiter lock files; the hook's session-root files.

### What a user can see of the nine untouched rows

- **`testCommandDenied`: yes.** With `testCommand.denyWhenCurrent`, a session that ended and came back under the same id is not stopped again, unless another session of the worktree was stopped in between (that write drops the ended session's mark). No test crosses an end and a registration (`test/harness/test-command-deny.test.ts:96` is the nearest). The file's comment says an unregistered session "loses it with its other slots"; nothing does that.
- **`commitTold`: one corner.** A session was told commit report X and ended. It comes back while `squeal.config.json` has no `checks` key, so its registration writes no commit mark. The key is added before the session's first tool call or prompt. With the surviving mark, X stays silent. With the mark cleared at the end, X is news once, as it is for a new session in the same moment today. Every other path either rewrites the mark at registration or marks the report told silently at the first boundary.
- **`groupTiersTold`, `stopWait`, `registrationOwed`, `viewMark`, `registered`, `registeredKeys`: no.** Each registration writes or clears them before any read, or the read checks the registration.
- `registeredLeft` is the parked registration. It outlives the session by design, for 12 hours.

### The order rules

Read from the three functions and their history by a read-only audit; "pin" is the test judged to fail when the rule is broken, by reading its body, not by running it. Row 005-131 proves each by breaking the rule. `D:` is `delivery.ts`, `R:` `register.ts`, `E:` `expiry.ts`, lines at `b4f1e640a4`. cD: the test calls `createDelivery` or the expiry functions directly; H: only a hook or daemon test.

The tell sequence:

| # | Rule | Where | From | Pin |
|---|---|---|---|---|
| 1 | the waiter's read-only precheck returns with nothing to say, so it takes no write lock | D:278-292 | 001-414, 001-178 | `idle-scope.test.ts:99`, `idle-cost.test.ts:65` cD |
| 2 | a waiter that owes nothing reads no state | D:281-282 | 001-414 | `idle-cost.test.ts:73,87` cD |
| 3 | an unregistered consumer gets null before any write | D:298 | 001 D6, D9 | `delivery.test.ts:246`, `liveness.test.ts:150` cD |
| 4 | the `atRevision` gate comes before every write (A: the gate exists; B: it is before the turn start and the leaving clear) | D:299 | 001-295 | A `turn.test.ts:166`, `late-paths.test.ts:144` cD; **B none** |
| 5 | a heard-from idle consumer is put in a turn even when nothing is delivered | D:300 | 001-89, 001-93 | `turn.test.ts:86` cD |
| 6 | a heard-from delivery that is not a Stop clears the leaving mark; a Stop keeps it | D:302 | 001-416, review 001-423 B1 | `subagent-leaving.test.ts:113,125` H |
| 7 | the waiter's turn is read again inside the transaction; no longer idle is silent | D:269-270, 305 | 001-85 | **none** (needs a prompt between the precheck and the transaction) |
| 8 | the waiter plans and trims on every state; a marked consumer that is not the waiter plans on the states it can be told | D:188-190 | 024 D2 | B `narrow-delivery.test.ts:187` cD; **A (the waiter half) none** |
| 9 | every state is read only when the delivery speaks | D:304, 352, 380 | 024 D2 | `narrow-delivery.test.ts:187` cD |
| 10 | an unrestricted delivery leaves out the passes never told and records the store's birth mark | D:307-314 | 005-113, 005-106 | `listing-seed.test.ts:97,127,145,194` cD |
| 11 | a restricted delivery keeps every write and records no mark | D:313 | 005-113 | none; equivalent today |
| 12 | the view is read once, before the removals and writes | D:307-314 | 005-113 | none; equivalent today |
| 13 | at Stop with no transition, a liveness or hold change that names no action is not told and stays untold | D:317-325 | 011-215 | `hold-changes.test.ts:226` cD; `stop-liveness-news.test.ts:133,139,197` H |
| 14 | beside a transition, a Stop tells the liveness or hold change too | D:318 | 011-215 | `stop-liveness-news.test.ts:207` H |
| 15 | a merge hold's start or a daemon down names an action and is told at Stop | `stop-news.ts:17-30` | 011-215 | `stop-news.test.ts:60` (the helper); `stop-liveness-news.test.ts:187` H |
| 16 | liveness and holds are read only on deliveries that carry liveness, never on a peek or the waiter | D:320-321 | review wave 3 S2 | `liveness.test.ts:131` cD |
| 17 | a heartbeat under a minute late is no news | `presence/views.ts` `newsChange` | 005-91 (a) | `late-heartbeat.test.ts:130` H |
| 18 | `commonDir` reaches `livenessChange` and `readLiveHeader` | D:288, 320, 351 | 005-108, 005-115 | `starting-no-row.test.ts:28,86` H |
| 19 | liveness and holds are recorded as told before the live header reads the told liveness | D:324-325 before 348 | unnamed | none; equivalent today (re-check if `withToldStart` changes) |
| 20 | a liveness or hold change alone makes the delivery speak | D:326, 346 | review wave 3 S2, 011-73 | `liveness.test.ts:105`, `hold-told.test.ts:50` cD |
| 21 | lint news is read at every delivery that carries liveness, Stop included | D:330 | 017-23 | `lint/wiring/stop-code.test.ts:70`, `stop.test.ts:119,134` cD |
| 22 | lint news is acknowledged only after the delivery commits | D:294, 330, 426 | 017-10 | `lint/wiring/delivery.test.ts:83` cD |
| 23 | a code change at Stop is told only beside other news; at another boundary alone too | D:335 | 015 D6, D7 | `stop-code.test.ts:84,96`, `code/delivery/cross-summary.test.ts:191` cD |
| 24 | a code change rides beside lint news at Stop | D:335 | 017-23 | `stop-code.test.ts:70` cD |
| 25 | test news makes the code part count the functions told over | D:338 | 015-27 | `cross-summary.test.ts:113-174` cD |
| 26 | the known-failure count beside code or lint is read from the delivery's states | D:423 | 015-27 | `cross-summary.test.ts:191` cD |
| 27 | the untested line's loaders are read only when one is told | D:340 | 015-65 | none; a cost rule |
| 28 | the report's transaction stays open until the hook hands the text over | D:296, 341, 426 | 011-288 | `hand-off.test.ts:154,169` H |
| 29 | a commit report not yet told is news by itself at a boundary | D:345-346 | 019-16 | `commit-update.test.ts:91` cD |
| 30 | and at Stop too, not repeated | D:345 | 019-38 | `commit-update.test.ts:102,117` cD |
| 31 | the commit is recorded as told when the delivery speaks | D:388 | 019-16 | `commit-update.test.ts:91,102` cD |
| 32 | the live header is read once, so its "changed since" is read before the new told revision is written | D:348-358, 374 | 005-97, 001-89 | `changed.test.ts:47` cD |
| 33 | the live header is read lazily: only where late may be said or news goes out | D:348, 363 | 005-97, 024 D2 | `narrow-delivery.test.ts:187` cD |
| 34 | late and caught up are said only at a tool boundary that is not a Stop | D:363, 507 | 005-97 | `late.test.ts:92`, `late-paths.test.ts:99-132` cD |
| 35 | a peek's news header counts the agent's own files, says no first-edit line and records none | D:580 | review 0.1.534 B2 | `edits.test.ts:438` cD |
| 36 | edit notes are read on every delivery that carries liveness, even without other news | D:579 | 001-223, 001-224 | `edits.test.ts:112` cD |
| 37 | the first-edit line delivers alone only where liveness is carried and it is not a Stop | D:366 | 001-224 | `edits.test.ts:185` cD |
| 38 | a delivered new failure says no late or caught up and ends the late state on every path | D:366, 393 | 005-97, review 0.1.530 B1 | `late-paths.test.ts:44-84`, `late.test.ts:207` cD |
| 39 | a consumer heard from is touched even when nothing is delivered (A); the last delivery time moves only on a delivery (C); the waiter's empty polls count for neither (B) | D:368 | 001 D10, 001-89 | A `narrow-delivery.test.ts:198` cD; **B, C none** |
| 40 | a waiter poll that delivers nothing writes its trimmed turn | D:370 | 001-89 | `idle-scope.test.ts:130` cD |
| 41 | a waiter delivery starts a turn | D:373 | 001-85 | `harness/turn.test.ts:79` H; `delivery.test.ts:575` cD (likely) |
| 42 | the told revision is recorded only when the delivery speaks | D:369-374 | 001-89 | `changed.test.ts:74` cD |
| 43 | whether the slow tier changed is read before it is recorded | D:383-384 | 001-407 | `slow-told.test.ts:110,120` cD |
| 44 | a Stop always records the slow tier and the group lines | D:384, 387 | 001-407, 019-16 | none; equivalent today except for an undefined tier at a Stop |
| 45 | which groups changed is read before they are recorded, one group at a time | D:386-387, 418 | 019-16, review 0.1.527 B1, 005-91 (b) | `group-told.test.ts:107,155,173`, `group-requested.test.ts:126,138` cD; **no test has two groups where one changes** |
| 46 | the owed counts are paid once, before the edit notes are recorded | D:390 | 011-205 | `counts-owed.test.ts:101-147` cD |
| 47 | a delivery that pays the owed counts does not acknowledge the agent's own count | D:390-392 | 011-205, review 0.1.534 B1 | **none** |
| 48 | a Stop's full header does not acknowledge the agent's own count | D:392 | review 0.1.534 B1, 005-93 | `edits.test.ts:412` cD |
| 49 | the first-edit line is left out of the message that carries the edit's result, yet recorded as said | D:391-403, 422 | 001-396 | `edits-confirmation.test.ts:202` cD |

Registration:

| # | Rule | Where | From | Pin |
|---|---|---|---|---|
| 50 | whether the consumer is registered is read before `consumers.register` deletes the row; a still-registered one keeps its registration revision and edit state | R:53, 56, 87 | review wave 10b B1, 005-100 | `edits-registered-again.test.ts:93-132`, `registered.test.ts:74` cD |
| 51 | what the consumer was told is read before the views are deleted; only a new failure ends the late state | R:55-56, 67 | review 0.1.538 B1 | `late-paths.test.ts:237` cD |
| 52 | a still-registered consumer's registration that reports a new failure ends its late state | R:67 | review 0.1.538 B1 | `late-paths.test.ts:218` cD |
| 53 | every registration writes or clears the owed registration text | R:57 | 005-98 | **none** |
| 54 | every registration forgets the Stop-wait mark | R:59 | review wave 13ba B1 | `stop-slow-wait.test.ts:219` H |
| 55 | every registration clears the leaving mark | R:61 | review 001-423 B1 | `subagent-renewed.test.ts:63` H |
| 56 | the view is seeded from the states the text is made from | R:63-79 | 005-103 | none; equivalent inside one transaction (`view-seed-served.test.ts:25` pins `seedView`) |
| 57 | the registration seeds only the rows that are not pass and records or clears the mark | R:69-71 | 005-106 | `view-mark.test.ts:70,87,182` cD |
| 58 | a registration after a spawn is told "starting" | R:73, 78 | 001-156 | `starting-daemon.test.ts:63,85` H |
| 59 | a slow or stopped start the registration said is recorded as told | R:120-127 | 005-108, 005-111 | `starting-second-session.test.ts:22,67` H; **the stopped half none** |
| 60 | the registration records the told revision | R:128 | 001-89 | `changed.test.ts:47,74` cD |
| 61 | and the slow tier and the group lines | R:129-130 | 001-407, 019-16 | `slow-told.test.ts:103`, `group-told.test.ts:107` cD |
| 62 | and marks the current commit report told | R:131 | 019-16 | `group-told.test.ts:196` cD |
| 63 | and that the full counts are owed while files are unlisted | R:132 | 011-205 | `counts-owed.test.ts:101,116` cD |
| 64 | and the current holds | R:133 | 011-73 | `hold-told.test.ts:89` cD (likely) |
| 65 | a scanned daemon is recorded only for a registration at a session start with a live daemon | R:152-155 | review wave 10d S2 | `registered.test.ts:207` cD |
| 66 | the parked registration is taken up before the edit state starts; a resumed count goes on | R:153, 160 | 005-100 | `edits-registered-again.test.ts:102-120` cD |
| 67 | a resumed session told the first-edit line is not told it again | R:160 | review wave 13u B2 | `edits.test.ts:329,337` cD |
| 68 | a resumed session's uncovered paths are not told again | R:162 | review wave 13as B2 | `uncovered-edit-repair.test.ts:126` H |
| 69 | a registration in a turn starts the turn in the same transaction; otherwise it writes idle | R:88-89 | 001-89 | `turn.test.ts:46,54` cD |

The end of a session, and the wrappers:

| # | Rule | Where | From | Pin |
|---|---|---|---|---|
| 70 | `drop` parks the edit state and the uncovered paths before they are cleared | E:175-180 | reviews 13u B2, 13as B2, 005-100 | `edits-registered-again.test.ts:102,112`, `edits.test.ts:329-381` cD |
| 71 | the park is written before the edit state's prune reads the parked revisions | E:175, 180 | 005-100 | `edits.test.ts:381` cD (likely) |
| 72 | the 12 hour expiry forgets the rows and stamps the departure | E:62-69 | review wave 12 S1 | `delivery/harness-process.test.ts:194` cD |
| 73 | the waiterless expiry checks idleness again in the removing transaction | E:79-80 | 001-47 | `expiry.test.ts:111` cD |
| 74 | the waiter lock is removed only for a consumer removed | E:84-85 | 001-47 | `expiry.test.ts:111` cD |
| 75 | `dropGoneHarnesses` compares the recorded process again in the removing transaction | E:126-127 | 001-122 | `delivery/harness-process.test.ts:174` cD |
| 76 | `dropLeft` reads the leaving mark again in the removing transaction | E:159 | 001-416 | **none** |
| 77 | `drop` stamps the departure | E:181 | 001-122 | `subagent-leaving.test.ts:55`, `daemon/leaving-timers.test.ts:31` H |
| 78 | a prompt resets the Stop hold count before its delivery | D:520-521 | 019-14 | `stop-holds.test.ts:56` cD |
| 79 | the waiter's poll reads the change marker before the delivery and keeps its own write's marker only when no other connection committed | D:448-455 | 001-178 | **none** for the race |

Found beside them: the precheck's `livenessChange` and `holdsChange` (D:286-289) are never reached with `liveness` on, since only the waiter calls without `heardFrom` and it carries no liveness; one clock reading (`at`, D:303) serves the whole transaction and no test has a clock that moves inside a delivery.

## Decisions (coordinator 8690bf64, 2026-12-01)

Three interfaces were designed in parallel by read-only designers (design-it-twice), each from this file's evidence: a list of plain records that three generic walkers interpret; order as types, where each step takes a value only the step before it can build; and the common change first, where an ordinary told fact is one declaration and the odd kinds keep hand-written steps. All three agreed on: one list for all 21 rows, session state included; the storage functions typed by row, over the unchanged `slots.ts` rule; registration as a few ordered phases; one end walk for the drop and the 12 hour expiry, with the park written before any clear; every per-row function that code outside the folder calls keeps its name and file; no cache of a row or of the consumer list, because it would move reads; a recorded trace of store and clock calls as the pin for whatever stays statement order.

1. **One list, session state included.** `SESSION_ROWS` holds all 21 rows. A second list for session state would be a second place to miss a row: registration and the end treat a told fact and a state row alike (clear, park or rewrite), and registration interleaves them (`leaving` and `stopWait` before the told facts, `turn` after). What differs is one field: how telling treats the row.
2. **Each row states itself once, in its own file**: its name (the meta key is built from it), how a stored value is read (`parse`, every released shape included), how it is written (`stored`, `merge`, `clear`), what a registration does (`registration`), what telling does (`tell`, with what "changed" means), what the end does (`end`). The three fields are required, so a row cannot be listed without them. Rejected: declarations that only call today's per-row functions (the row would not state its read and its write, and the 49 scattered `readSlot` and `writeSlot` calls would stay).
3. **One list order serves every pass.** The order below reproduces today's statement order in each registration phase, each tell pass and the end, so no read or write moves. A test pins the rows each pass visits, in order.
4. **Telling walks the list in passes; two steps stay hand-written and are named in the list.** Taken from the record design: a row declares how it is told as one of four shapes (`state`, `gated`, `news`, `header`) and one generic step per shape reads, compares, then records, so a row's author cannot put the write before the read. Taken from the common-change design: the two steps that are not a shape stay functions, and their rows say so (`hand: "plan"` for the view mark, which is one decision with the view's writes; `hand: "notes"` for the edit state and the late state, which need the other rows' news, the lazily read header and the header pass's result). Rejected: a `notes` shape with one user (one adapter is a hypothetical seam), and lint and code as list entries (they hold no row in this store).
5. **Cross-row rules are values only one function builds.** Taken from the typed design, but as branded values, not as 25 classes: a tell step that needs liveness takes a `Carried`, which exists only on a delivery that carries liveness; a record that happens "when the delivery speaks" takes a `Spoken`, which only the touch returns; the edit notes are recorded with the header pass's result; a registration step takes its phase's value, each built from the one before; an end clear takes a `Departure`, which exists only after the park is written. Rejected: typing the pre-decision part of the tell sequence (the gates, the plan, the touch) as a ladder of classes: it is statement order inside one function either way, and the trace holds it.
6. **Pins first (wave 33), then the storage, then the three walks, then the visible change alone.** The rows that restructure change no trace of a store or clock call. The one row that changes what a user sees changes only the end's trace and one registration step, and is reviewed by itself.
7. **Storage keeps `writeSlot`'s rule as it is**: every write lists the registered consumers and drops the slots of the others. Reading the consumers once per end would save reads; it is a performance change and not this piece.
8. **The dead clause stays.** The waiter's precheck reads liveness and holds only with `liveness` on, which the waiter never has (`delivery.ts:286-289`). Removing it changes nothing today; it is noted, not done here.
9. **A conditional clear is the presence read and the row's ordinary write** (2026-12-01, after review `told-end` B1). Resetting a stored deny at a session start reads the row, then writes it the way every row is written, which lists the registered consumers and reads the row again. Rejected: clearing from the one read with no listing. It would be a second way to write a per-session row, one that drops no slot of a session that is gone, for a saving of one read and one listing in a registration that already makes dozens of store calls, and only when a session denied in its last run starts again.

## The module

`src/core/delivery/session-rows/`: `row.ts` (the row type, `defineRow`), `io.ts` (the storage), `list.ts` (`SESSION_ROWS`), and per walk one file of its declaration type with its moments and their one builder each (`at-registration.ts`, `at-tell.ts`, `at-end.ts`) and one of the walk (`register-walk.ts`, `tell-walk.ts`, `end-walk.ts`). No barrel. Three files per walk, so rows 005-135 to 005-137 own disjoint files (amended 2026-12-01, before dispatch: the first text had one `moments.ts`). Each row's value stays in its own file (`liveness.ts`, `turn.ts`, `src/core/slow/stop-wait.ts`, `src/core/state/before-edits.ts`, ...), beside the functions outside callers use, which become one line over the row.

```ts
// row.ts
export const CLEAR: unique symbol;      // remove this session's slot, the way the row's `clear` says
export const KEEP: unique symbol;       // write nothing
export type Next<V> = V | typeof CLEAR | typeof KEEP;
type Step<At, V> = (at: At, current: () => V) => Next<V>;   // `current` reads the slot, only when called

export interface SessionRow<V, C = never> {
  readonly name: SessionRowName;                  // a WORKTREE_META_ROWS key marked `session: true`
  readonly key: (worktreeId: WorktreeId) => string;   // the row's own `*MetaKey` function: the registry test wants each key built in its owner file
  readonly parse: (stored: unknown) => V;         // absent, unreadable and every released shape
  readonly stored: (value: V) => unknown;         // the JSON written, byte-equal with today's
  readonly merge?: (next: unknown, previous: unknown) => unknown;  // the write reads the slot first (`turn` keeps its Stop hold count)
  readonly clear: "write" | "if-present";         // CLEAR writes always, or only when the slot exists
  readonly registration: AtRegistration<V>;
  readonly tell: AtTell<V, C>;
  readonly end: AtEnd<V>;
}

export type AtRegistration<V> =
  | { readonly at: "opened";  readonly next: Step<Opened, V> }    // after `consumers.register`
  | { readonly at: "stated";  readonly next: Step<Stated, V> }    // the states are read; a still-registered session's told view is known
  | { readonly at: "seeded";  readonly next: Step<Seeded, V> }    // the view is seeded
  | { readonly at: "headed";  readonly next: Step<Headed, V> }    // the registration's header is read
  | { readonly at: "resumed"; readonly next: Step<Resumed, V> }   // only for a session not registered before, after the take-up
  | { readonly at: "closing"; readonly next: Step<Closing, V> }
  | { readonly at: "take-up" }                                    // written by the take-up itself
  | { readonly kept: string };                                    // no registration touches it: why

export type AtTell<V, C> =
  | { readonly as: "state";                       // session state the sequence moves (`turn`, `leaving`)
      readonly heard?: Step<Heard, V>; readonly silent?: Step<Silent, V>; readonly spoken?: Step<Spoken, V> }
  | { readonly as: "gated";                       // read with liveness; at a Stop told only beside a transition or an action
      readonly probe: (at: Carried, told: () => V) => C | null;
      readonly actsAtStop: (change: C) => boolean;
      readonly next: (change: C) => Next<V>;      // recorded at once, when told
      readonly part: (change: C, shown: StatusHeader) => Partial<Delta> }
  | { readonly as: "news";                        // news by itself; recorded when the delivery speaks
      readonly probe: (at: Carried, told: () => V) => { readonly news: C } | { readonly silently: Next<V> } | null;
      readonly next: (news: C, at: Spoken) => Next<V>;
      readonly part: (news: C) => Partial<Delta> }
  | { readonly as: "header";                      // a value of the delivered header
      readonly from: "live" | "shown";            // the live header, or the annotated one a delivery shows
      readonly changed: (header: StatusHeader, told: () => V) => C | null;
      readonly records: "spoken" | "changed" | "changed-or-stop";
      readonly next: (header: StatusHeader) => Next<V>;
      readonly part?: (change: C, at: Spoken) => Partial<Delta> }   // computed after the record
  | { readonly as: "hand"; readonly step: "plan" | "notes" }
  | { readonly as: "outside"; readonly writer: string };            // hook code or registration writes it: who

export type AtEnd<V> =
  | { readonly clears: true;
      readonly parks?: (value: V) => Partial<Resumed>;              // read before the park is written
      readonly then?: (store: Store, worktreeId: WorktreeId) => void }  // after its clear and its companions' (the re-key prune)
  | { readonly with: SessionRowName }                               // cleared by that row's step, right after it
  | { readonly park: "itself" | "moved-into" | "kept-beside"; readonly why: string };

export interface OwnRow { /* a row with its own JSON shape: name, registration "take-up", tell "outside", end `park`,
  holds(store, worktreeId, slotName): boolean, forget?(store, worktreeId, slotName): void */ }
export function defineRow<V, C = never>(row: SessionRow<V, C>): SessionRow<V, C>;   // checks a row value where it is written
export type ListedRow = SessionRow<any, any> | OwnRow;   // the one `any`: the list holds rows of different value types, and a walk hands a row's value only to that row's own functions
export function defineOwnRow(row: OwnRow): ListedRow;

// io.ts: the only caller of `readSlot` and `writeSlot`. `readStored` and `writeStored` pass the raw value, for the few functions
// whose sequence of slot reads the parsed value cannot keep (`countStopHold`, `promptTurn`, `readStopHolds`); only a row's own file calls them.
export function readRow<V>(store: Store, consumer: Consumer, row: SessionRow<V, unknown>): V;
export function writeRow<V>(store: Store, consumer: Consumer, row: SessionRow<V, unknown>, next: Next<V>): void;

// the three walks
export function registerRows(at: Opened | Stated | Seeded | Headed | Resumed | Closing): void;   // register-walk.ts
export function tellHeard(at: Heard): void;                                                      // tell-walk.ts
export function tellGated(at: Carried, with: { readonly transitions: boolean }): Gated;
export function readNews(at: Carried): News;
export function tellSilent(at: Silent): void;
export function tellSpoken(at: Spoken): void;
export function tellHeader(at: Spoken, live: () => StatusHeader, annotate: (live: StatusHeader) => Annotated, news: News): HeaderTold;
export function endRows(at: Departure): void;                                                    // end-walk.ts
```

The list, in this order (the order of each pass is its rows in this order):

| # | Row | Registration | Tell | End |
|---|---|---|---|---|
| 1 | `livenessTold` | headed | gated | clears |
| 2 | `revisionTold` | headed | header, from live, records when spoken | clears |
| 3 | `slowTierTold` | headed | header, from shown, changed or Stop | clears |
| 4 | `groupTiersTold` | headed | header, from shown, changed or Stop | clears (new) |
| 5 | `commitTold` | headed | news | clears (new) |
| 6 | `countsOwed` | headed | header, from shown, changed | clears |
| 7 | `holdTold` | headed | gated | clears |
| 8 | `turn` | closing | state: heard, silent, spoken | clears |
| 9 | `harnessProcess` | closing | outside | clears |
| 10 | `consumerVersion` | closing | outside | clears |
| 11 | `edits` | resumed | hand: notes | clears; parks `said`, `editsSince`; then the re-key prune |
| 12 | `editsLate` | stated | hand: notes | with `edits` |
| 13 | `uncoveredTold` | resumed | outside (the hook after an edit) | clears; parks `uncovered` |
| 14 | `registrationOwed` | opened | outside (`registrationSent`) | clears (new) |
| 15 | `stopWait` | opened | outside (the waiting Stop entry) | clears (new) |
| 16 | `leaving` | opened | state: heard | clears |
| 17 | `viewMark` | seeded | hand: plan | clears (new) |
| 18 | `registered` | take-up | outside | park: moved into it at a drop; left at the 12 hour expiry, as today (amended 2026-12-01, below) |
| 19 | `registeredLeft` | take-up | outside | park: itself; expires after 12 hours |
| 20 | `registeredKeys` | take-up | outside | park: kept beside it at a drop; cleared at the 12 hour expiry (new) |
| 21 | `testCommandDenied` | kept, until row 005-138: opened, cleared at a session start | outside (the hook before a tool call) | clears (new) |

Invariants a caller must know:

- Every walk runs inside its caller's one transaction (`deliver`, `registerNow`, `drop`, the expiry). A moment value never leaves it.
- A walk visits rows in list order and reads nothing a step does not read itself. `current` and `told` are thunks: a step that does not call them reads no slot, so every read today's short-circuits skip is still skipped.
- `parse`, `stored`, `changed` and `actsAtStop` do not write. A `probe` may read the store; it writes nothing, except what today's does (the liveness probe forgets an overdue rest, a row of the worktree, not of the session).
- The walks add no error mode: a step that throws aborts the transaction, as today.
- `writeRow` is `writeSlot`: it lists the registered consumers at every write and drops the slots of the others.

### The moments

Each is an interface with a brand no other file can name, and one function that builds it (`moments.ts`). Only the walk's caller holds one.

| Moment | Built by | Exists |
|---|---|---|
| `Heard` | `heard(...)` | after the registered check and the revision check, for a consumer heard from |
| `Carried` | `carried(...)` | only on a delivery that carries liveness (a tool boundary, a Stop, a prompt) |
| `Silent`, `Spoken` | `touched(...)`, which does the `consumers.touch` | after the decision to speak; one or the other |
| `Opened` | `opened(...)` | after `consumers.register`; carries `still`, read before it |
| `Stated`, `Seeded`, `Headed`, `Closing` | each from the one before | in that order |
| `Resumed` | `takeUp(...)` in `registered.ts` | only for a session not registered before, after the parked registration is taken up |
| `Departure` | `departed(...)` after the park and the unregister, or `expired(...)` | after the park is written, or with none at the 12 hour expiry |

### The three sequences afterwards

```ts
// deliver's transaction (the read-only precheck before it is unchanged)
if (store.consumers.get(consumer) === null) return null;
if (!atLatest(consumer, atRevision)) return null;
if (heardFrom) tellHeard(heard(store, consumer, { stop }));          // turn, leaving
const at = now();
const { states, all } = deliveryStates(store, consumer, idle);
const selection = select(states);
if (selection === "silent") return null;
const view = store.views.list(consumer);
const delta = plan(consumer, states, at, selection.only, view);
store.views.removeMany(consumer, delta.removals);
store.views.writeMany(consumer, markedWrites(...));                  // hand: plan (viewMark)
const lit = carried(store, consumer, { liveness, at, stop, commonDir: options.commonDir });
const gated = lit === null ? NOTHING_GATED : tellGated(lit, { transitions: delta.entries.length > 0 });  // liveness, holds
const tests = delta.entries.length > 0 || gated.told;
// lint, then code: outside the list, as today
const news = lit === null ? NO_NEWS : readNews(lit);                 // commit
const any = tests || code !== null || lint !== null || news.any;
const live = once(() => withTold(readLiveHeader(...), toldLiveness(store, consumer), at));
const notes = ownNotes(...);                                         // hand: notes (edits, editsLate)
const told = editTold(notes, delta.entries, liveness && !stop);
const outcome = touched(store, consumer, { at, heardFrom, delivered: any || told.speaks, idle, stop, trim: selection.trim });
if (outcome.silent) { tellSilent(outcome); return null; }            // turn: the waiter's trim
tellSpoken(outcome);                                                 // turn: the waiter's delivery starts a turn
const header = tellHeader(outcome, live, (h) => annotate(store, consumer, delta.entries, h, all()), news);
                                                                     // revision; annotate; slow tier, groups, commit, counts
tellEdits(store, consumer, notes, { shown: showsOwnCount(header.shown, stop ? "full" : "news", header.parts), failed: told.failed });
return { ..., ...gated.parts(header.shown), ...header.parts, ...told.parts(sawEdit), ...sideParts(code, lint, states) };

// registerNow's transaction
const at = now();
const still = store.consumers.get(consumer) !== null;
const toldView = still ? store.views.list(consumer) : null;
store.consumers.register(consumer, at);
const o = opened(store, consumer, { at, still, ask });  registerRows(o);          // registrationOwed, stopWait, leaving
const { states, seed } = statesToSeed(store, consumer.worktreeId);
const s = stated(o, states, toldView);                  registerRows(s);          // editsLate
const { rows, mark } = registrationSeed(store, seed);   seedView(store, consumer, rows, at);
const d = seeded(s, mark);                              registerRows(d);          // viewMark
const h = headed(d, /* the header, as today */);        registerRows(h);          // the seven header rows
if (!still) registerRows(takeUp(h, options));                                     // registered and the park; edits, uncoveredTold
registerRows(closing(h, options));                                                // turn, harnessProcess, consumerVersion
// registerCode, registerLint and the payload as today

// expiry.ts
export function drop(store, consumer, at) {
  endRows(departed(store, consumer, at));        // reads what the rows park, parks, unregisters; then every row's end
  store.meta.set(departedMetaKey(consumer.worktreeId), String(at));
}
// the 12 hour expiry: endRows(expired(store, consumer)) and the stamp. `forget`, `tellAtRegistration` and `seedRegistered` go.
```

### Where each rule lives

| Rules | As code |
|---|---|
| 3, 4 | `Heard` is built only after both checks; the heard pass takes one |
| 5, 6, 40, 41, 69 | `turn` and `leaving` state their steps at `heard`, `silent`, `spoken` and `closing`; the walk runs each at its moment |
| 13, 14, 15 | one gate in `tellGated` over every gated row's `actsAtStop`; a new gated row joins it without an edit |
| 16, 18, 29 | `Carried` exists only with liveness and carries `commonDir`; gated and news probes take one |
| 19, 20 | `tellGated` records before it returns; its result feeds "is there news" |
| 30, 31 | a news row is probed once and recorded in the header pass, which takes a `Spoken` |
| 32, 42 | `revisionTold` is a header row from the live header, recorded when spoken: the header pass reads the live header, then writes |
| 39 | `touched` is the one place that touches; it returns `Silent` or `Spoken` |
| 43, 44, 45 | the header step calls `changed` before it writes; `records: "changed-or-stop"` |
| 46, 47, 48 | `tellEdits` takes the header pass's result (the shown header and the parts paid), which only `tellHeader` returns |
| 50, 51, 52 | `still` and the told view are read before `opened` can be built; `editsLate` states its step at `stated` |
| 53, 54, 55, 57, 58 to 64 | the row's phase; every registration runs every phase |
| 65, 66, 67, 68 | `Resumed` comes only from `takeUp`; `edits` and `uncoveredTold` state their step at `resumed` |
| 70, 71 | `Departure` is built after the park; `edits` states the prune as its `then` |
| 72 | the 12 hour expiry and the drop share `endRows` |
| pass order | a test pins the rows each pass visits |

Still statement order inside one function, held by the traces of row 005-131 and the pins of rows 005-132 and 005-133: 1, 2 and 79 (the precheck and the waiter's poll); 7 to 12 (the selection, the plan, the view's writes); 17 (inside `newsChange`); 21 to 28 (lint, code and the hand-off); 33 to 38 and 49 (the lazy header and the edit notes); 56 (the states read once); 73 to 77 (the expiry's rechecks and the stamp); 78.

## What stays outside

- The code store's and the lint store's per-session marks (specs 015 and 017), the waiter lock files, the hook's session-root files, the `consumers` and `consumer_views` tables.
- `deliveryStates`, `select`, `plan`, `annotate`, the lint and code parts, the hand-off (`startHold`, `settle`), `deliverIdle`.
- The hooks: `deny.ts`, `uncovered-edit.ts`, `stop-slow.ts`, `stop-decide.ts`, `owed.ts` keep calling `testCommandDenied`, `tellUncovered`, `recordStopWait`, `stopWaitRuns`, `owedRegistration` by name.
- `slots.ts` and the meta keys: unchanged.

## Tests

- Wave 33 adds the pins: the store trace of every delivery kind (005-131), a proven pin for each order rule (005-132, 005-133), the life of each row at four moments, the deny across an end and a second start, the commit mark after a resume.
- New with the list: `test/delivery/session-rows/list.test.ts` (every `session: true` row of the registry is listed once and the reverse; each parked field is claimed by one row; the rows each pass visits, in order) and `completeness.test.ts`: two sessions are given a value in every row through the public paths; one ends; its slot name may then appear in no `meta` row of the worktree, searched at any depth and under every prefix, except the rows whose end says `park`; after the 12 hour expiry in none at all. A source scan fails on `writeSlot` outside `io.ts` and on a file that builds a slot name itself outside the listed readers (`lane-reads.ts`, `registered.ts`, `before-edits.ts`, `harness-process.ts`, `consumer-version.ts`, `leaving.ts`).
- The 99 test files that import a per-row file do not change: the functions keep their names. None is deleted. Row 005-138 flips three cases wave 33 wrote as today's behaviour and empties `LEFT_AT_END`.

## Rows

| Row | Wave | What moves | Byte-equal |
|---|---|---|---|
| 005-131, 005-132, 005-133 | 33 | tests only | no file under `src/` |
| 005-134 the row type, the storage and the list | 34 | `row.ts` with `name`, `parse`, `stored`, `merge`, `clear`; `io.ts`; `list.ts`; one row value per row; the per-row functions over `readRow` and `writeRow`; `session: true` in the registry; `list.test.ts` | every trace, payload and `meta` row of wave 33 |
| 005-135 the end walks the list | 35 | the `end` field for 21 rows; `end-walk.ts`; `Departure`; `forget` goes. The rows no end path touches today say `left: "row 005-138"` | the same |
| 005-136 registration walks the list | 35 | the `registration` field; `register-walk.ts`; the phase moments; `takeUp`; `tellAtRegistration` and `seedRegistered` go | the same |
| 005-137 telling walks the list | 35 | the `tell` field; `tell-walk.ts`; `Heard`, `Carried`, `Silent`, `Spoken`; `deliver`'s transaction as above | the same; the hook cells of the benchmark are compared before review (`docs/process.md` step 6c) |
| 005-138 the end clears every row; a session start resets the deny | 36 | the nine `left` ends become real; `testCommandDenied` is cleared at a registration at a session start; `completeness.test.ts`; spec 005 D8 and `status.md` | everything except the end's trace (the added clears, each at its list place) and the one registration step |

Rows 005-135 to 005-137 run in parallel from row 005-134's commit and each adds one field to every row value; the coordinator joins the three by keeping every side's lines. Row 005-134 follows lane H's row 011-471, which changes the parameter of two functions in `src/core/slow/stop-wait.ts`; lane T edits only that file's row functions (agreed with coordinator 4d1edd02, 2026-12-01).

## Counts that must move

| Count | Before | Target |
|---|---|---|
| Hand-written lists that name rows (`deliver`'s per-row calls, `tellAtRegistration` with `seedRegistered`, `forget`) | 3 | 0 |
| Rows no end path touches | 9 | 0 undeclared: the parked registration and the key snapshot beside it stay for 12 hours by their declared `park`, and the registration revision stays at the 12 hour expiry by its declared reason (the Stop of a returning session reads it) |
| `writeSlot` call sites outside the storage file | 26 | 0 |
| `readSlot` call sites outside the storage file and the listed readers | 23 | 0 |
| Order rules with no test that fails when broken | 10, and one gap | 0 |
| Order rules carried by a declared field, a pass or a value one function builds | 0 | 47 of 79 (the table above); the other 32 stay statement order inside one function, each under a trace or a pin |
| Files edited to add an ordinary told fact (a header value told when it changed) | 4: its file, `delivery.ts`, `register.ts`, `expiry.ts` | 2: its file and the list, beside the payload field and its wording |
| Test files changed because a per-row function moved | | 0 of 99 |
| Store or clock calls added to a silent tool boundary, a delivery or a registration | | 0 until row 005-138; then one read at a registration at a session start |

## What a user sees after row 005-138

Decided by the human, 2026-12-01 (task 8e9f68fe): "Q5 Deny: Yes, denied once more" and "Q6 Restart: Yes, every session start".

1. With `testCommand.denyWhenCurrent`, the deny is once per run of a session: a session that ended and came back, and a session that starts again (a new run, a resume, a clear that keeps the id), is stopped once more. A compaction does not start a run. The deny's text does not change.
2. What a session that comes back within 12 hours keeps is what the parked registration names, as before: where its changes start, that the first-edit line was said, the uncovered paths it was told, where its own count starts. Nothing else of what it was told outlives its end.
3. One corner follows from the end clearing the commit mark: a session told a commit report ends, comes back while `squeal.config.json` has no `checks` key, and the key is added before its first tool call or prompt. It then reads that report once more, as a new session in that moment does today.
4. Amended 2026-12-01, before it was built: a session silent for 12 hours still leaves its registration revision behind, as today. Row 005-138's worker checked the Stop path first, as this point asked, and found a reader: the Stop of a session the expiry removed reads that row before it registers again (`src/harness/shared/stop.ts` `readTree`, `no-edit.ts`), and from it concludes that nothing changed since the session registered, so the Stop does not hold the session for open required checks. Clearing the row at the expiry would turn that Stop into one that holds (`test/harness/stop-expired-registered.test.ts` pins today's answer). That would be a second change a user sees, which nobody decided, so the expiry leaves the row: its end says so and names its reader, the session's next registration rewrites it, and the next write of the row by another session drops it. The key snapshot beside it is cleared at the expiry: nothing reads it before a registration.

## Outcome (2026-12-01)

Built in four waves and landed as three candidates: 0.1.728 (`fab6e05938`: rows 005-134 and 005-139), 0.1.729 (`1ae4b850c9`: rows 005-135 to 005-137 and 005-140), both released in 0.1.731, and 0.1.733 (`ce6f9b4994`: row 005-138), released as 0.1.733. Wave 33 (rows 005-131 to 005-133, tests only) landed first at `37adb7a160`. Workers ran on Neon at high effort; no worker failed a row twice. Four reviews: the tests-only wave passed; each of the three product candidates failed its first review and passed after one repair.

| Count | Before | After, on main at `ce6f9b4994` |
|---|---|---|
| Hand-written lists that name rows | 3 (`deliver`'s per-row calls, `tellAtRegistration` with `seedRegistered`, `forget`) | 0: `registerRows`, the tell passes and `endRows` walk `SESSION_ROWS`; `deliver` names two hand steps (the view mark with the view's writes; the edit notes) |
| Rows no end path touches | 9 | 0 undeclared. Six are cleared at every end. The parked registration stays 12 hours; the key snapshot stays beside it at a drop and is cleared at the 12 hour expiry; the registration revision stays at the 12 hour expiry, by a declared reason (the Stop of a returning session reads it) |
| `writeSlot` and `readSlot` call sites outside the storage file | 26 and 23 | 0 and 0 (a source scan fails on one) |
| Order rules with no test that fails when broken | 10, and one gap | 0: each of the 79 was broken once in a scratch copy and a named test failed (`tasks/005-132/notes.md`, `tasks/005-133/notes.md`); three older tests that passed with their rule broken got a new test beside them |
| Order rules carried by a declared field, a pass or a value one function builds | 0 | 47 of 79, as designed; the rest are statement order under a trace or a pin |
| `register.ts`, `expiry.ts`, `delivery.ts` | 174, 221, 581 lines | 88, 189, 578 lines; `src/core/delivery/session-rows/` is new: 9 files, 955 lines |
| Test files changed because a per-row function moved | | 0 of the 99; one existing test was reshaped by the decided change (`test/harness/test-command-listing.test.ts` started a session before every call) |
| New test files | | 28: the store traces of every delivery kind (repo calls, statements outside them, both clocks), the stored text of every row through a session's life, the life table, the pass orders, the completeness test, the option reads |

What a user sees: the two points of "What a user sees after row 005-138", points 1 and 3. Nothing else an agent is told changed; the traces and the byte tests held that through every rebase.

What the reviews found, each a moment or a byte no test held before it:

- 0.1.712 (row 005-134): two presence checks decided by a parsed value, and a stored object rebuilt with its keys in another order. The tests then compared stored rows only after parsing them; row 005-140 pins their text.
- 0.1.715 (rows 005-135 to 005-137): three reads of injected options at other moments (a reader called off its options object, `commonDir` on a delivery without liveness, the four registration options inside the transaction). The traces see store calls, not option reads; `option-reads.test.ts` counts them.
- `told-end` (row 005-138): the cost of resetting a stored deny was stated as one read and is the read and the row's ordinary write (decision 9). And before it was built, the row's own check found that clearing the registration revision at the 12 hour expiry would change a Stop.

Not reached, and why:

- The registration revision is not cleared at the 12 hour expiry: it would turn a Stop that does not hold into one that holds (point 4 above). Making the Stop read after the registration would remove the reader; that is a change in `src/harness/shared/stop.ts` nobody asked for.
- The view mark and the edit and late notes stay hand steps of `deliver`, named in the list (decision 4). The order rules 33 to 38 and 49 are still statement order there.
- Every write of a row still lists the registered consumers (decisions 7 and 9). At a session's end that is now up to six more listings; `test/harness/work-per-call.test.ts` counts 79 statements against 69.
- The benchmark does not time the end of a session: its sessions never end inside the measured phase. Three pairs of the hook cells and a second pair of the full-load cell showed no change that held in a second pair (`tasks/005-134/notes.md`, `005-137`, `005-138`); the cost of the added clears where sessions end often on a shared store is counted, not timed.
- The code store's and the lint store's per-session marks are outside the list, as designed.
- A note of review 0.1.712's addendum stands unprofiled: equal store traces do not rule out CPU cost in the row parsers (the stop-wait row's parser builds an object per read).

