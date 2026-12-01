# Told facts: one list of per-session rows

Design for the "told facts" piece of the architecture recount of 2026-12-01 (`specifications/011-core/research/architecture-recount-2026-12-01.md`, task 8e9f68fe, lane T, coordinator 8690bf64). Recounted on main at `b4f1e640a4` (0.1.706) on 2026-12-01. Terms: `GLOSSARY.md` (Session row, Told fact, added with this file), and module, interface, seam, adapter, depth, leverage, locality as in the `codebase-design` skill.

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
