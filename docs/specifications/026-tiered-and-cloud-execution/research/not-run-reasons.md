# Not-run reasons: one closed set, one writer of the words

Design for card 2 of the architecture review of 2026-11-30 (`specifications/011-core/research/architecture-review-2026-11-30.md`), lane A, coordinator b5be8b17. Recounted on main at `e853f65bdf` (0.1.680) on 2026-11-30. Terms: `GLOSSARY.md` (Not-run reason; Request, Admission), module, interface, seam and locality as in the `codebase-design` skill. Rows 026-72 to 026-74 (landed in 0.1.687); proposed rows 026-75 to 026-77; follow-up row 026-79.

The human, 2026-11-30 (task 8e9f68fe): implement all Strong cards. The choices below are the coordinator's, each with its reason; none changes what a user or an agent reads.

## Problem

When a background run or a planning call does not happen (the remote is lost, refused the run, its pool is full, no pool is bound, a container target is not available), the code that knows why writes an English sentence. The sentence is the only record. Later readers find the cause again by matching the sentence.

Read in source code at `e853f65bdf`; nothing was run.

### The writers

The run report has one reason field, `RunReport.failure: string | null` (`src/core/types/runner.ts:526`). The scheduler copies it onto every file the run left `unknown` (`src/core/scheduler/record-tier.ts:356-368`). A planning call that fails throws an `Error`; its message becomes `runner <subject> failed: <message>` (`src/core/scheduler/context.ts:73-87`) and then the file's `blocked` reason (`src/core/scheduler/failures.ts:56`).

| # | Where | Situation | Text |
|---|---|---|---|
| 1 | `remote/lane.ts:1102` `instead` | the remote was not reached before the run | `remote T unreachable; not run here (whenLost "not-run")` |
| 2 | `remote/lane.ts:1010-1022` `lostReport` | the remote was lost during the run | `remote T unreachable during the run of N files (why); not run here (whenLost "not-run"); waits retry once T reconnects or run squeal retry`; under `whenLost: "local"` only `remote T unreachable during the run of N files` |
| 3 | `remote/lane.ts:1106` `refusedText`, used by `instead` and by `kept` (`:1235`) | the remote refused the run (proof, disk, environment) | `remote T refused (why); not run here (whenLost "not-run")` |
| 4 | `remote/lane.ts:1093` `instead` with `remote/pool-router.ts:303,306` `fullNow` | the bound pool is full at a later reach (D20.8) | `remote T unreachable: pool P full 2/2 (whenFull "not-run"); not run here`, or `... full 2/2, waiting for lease (whenFull "wait"); not run here` |
| 5 | `remote/pool-router.ts:438,446,582` `unbound`, `notRun` | a run while no pool is bound | `remote <the stack's summary line>; not run here` |
| 6 | `remote/pool-router.ts:450` `unbound` | a planning call while no pool is bound | `remote <the stack's summary line>; not planned here` |
| 7 | `remote/lane-planning.ts:84` with `lane.ts:1334-1339` `why` | a planning call the remote cannot take under `whenLost: "not-run"` | `remote T not connected (why); not planned here (whenLost "not-run")`, `remote T refused: why; ...`, `remote T unreachable since <ISO> (why); ...` |
| 8 | `remote/lane-planning.ts:64,81` | a planning call after the lane closed | `remote T: its lane closed; not planned here` |
| 9 | `container/runner.ts:406,409`, `daemon/container-guard.ts:141` | a container target that is not available | the container's note |
| 10 | `remote/admission.ts:315` `notStarted` | a run cancelled while it waited for permits | `cancelled while it waited for permits` |

Six places build the run report of a run that did not start, each by hand: `lane.ts:298` (`NOT_RUN`) and `:1012` (`lostReport`), `pool-router.ts:582` (`notRun`), `admission.ts:315` (`notStarted`), `container/runner.ts:431` and `daemon/container-guard.ts:216` (two copies of `unavailableReport`).

### The readers

| Reader | Matches | Reads | Decides |
|---|---|---|---|
| `scheduler/outage-recovery.ts:31` `isRemoteOutageReason` | `/\bremote \S+ (?:unreachable\|refused)\b/` | a file's `unknownReason` and `blocked` in the ledger | which files the remote's recovery queues again (`daemon.ts:1137`), and which blocked files a request asks the runner for again (`scheduler.ts:1374-1376`) |
| `remote/summary.ts:217` `isLeaseWaitReason` | the substring `waiting for lease` | a file's `unknownReason` | which files a lease claim queues again (`scheduler.ts:942`) |
| `status/next-step.ts:71` `LOST_REMOTE` | `/\bremote \S+ (?:unreachable\|refused)\b.*\(whenLost "not-run"\)/` | the stored reason of a file whose cause is `runner` | the next step `retry` in place of `run --all` |
| `cli/remote-outage-text.ts:391` `reasonOutage` | the substring `whenLost "not-run"`, then one of two regexes | a file's stored reason, the listing failure, a listing note | the outage a named wait, `retry` and `proof` name, in 10 CLI files |
| `cli/remote-outage-text.ts:426,446` `laneNoteOutage`, `summaryState` | two regexes | the lane's status note and the remote's summary line | the same outage's reason and time, and whether the remote reads healthy again |

Counted: 10 writing places in 5 files, 6 hand-built reports, 3 reason predicates in the core with 11 references in `src/`, 10 calls of `reasonOutage` in `src/cli`, and 5 test files that name a predicate. `FileState.unknownReason` exists only to be matched: its one reader is `outage-recovery.ts:121-123`.

### What the matching has cost

Five blockers: 026 reviews `0.1.637.md` B1 (a channel loss wrote a sentence the recovery's regex did not match, so its files never healed) and B3 (the CLI's regex did not accept that wave's longer sentence), `0.1.674.md` B1 and B2 (a later wait did not reach the recovery; a held run read "pending"), `0.1.676.md` B3. 12 commits, 7 fixes, in the week of 2026-11-23.

The sentence is changed on its way: the report merge prefixes each part (`vitest: ...`) and joins parts with `; ` (`daemon/report-merge.ts:66`); a planning failure is wrapped as `runner closure of X failed: ...`; `lane.ts:1237` appends a refusal to another failure. Every regex is unanchored so that it survives this.

### The pool-full case

Writer 4 words a full pool as `remote T unreachable: ...`, so `isRemoteOutageReason` matches it, under both `whenFull: "wait"` and `"not-run"`. This is intended: `test/runner-host/remote/pool-router-full.test.ts:77-78` asserts it, with the comment "The files heal once the lane is ready again (row 026-30's re-queue)". The behaviour is right and stays. What is wrong is how it is reached: a full pool is called unreachable so that a regex written for outages picks it up. After this card the rule is one line that names the kind. The sentence itself stays as it is; rewording it is proposed row 026-77.

## The module

One module, **the not-run reason**, owns the closed set, the report of a run that did not start, and every sentence.

- `src/core/types/not-run.ts`: the closed set, a type and nothing else, so `types/runner.ts` can name it.
- `src/core/not-run.ts`: everything else, one file, no barrel (row 015-110).

### The closed set

A discriminated union. Each kind carries what its sentence names and what a reader asks, and no more.

| Kind | Carries | Writers above |
|---|---|---|
| `remote-unreachable` | the remote | 1 |
| `remote-lost` | the remote, the number of files, why, the policy (`not-run` or `local`) | 2 |
| `remote-refused` | the remote, why | 3 |
| `pool-full` | the remote, the pool with its counts, `whenFull` (`wait` or `not-run`) | 4 |
| `unbound` | the stack's summary line, whether the stack waits for a lease, whether a run or a planning call met it | 5, 6 |
| `not-planned` | the remote, its state (`not connected`, `refused`, `unreachable`), why, since when for `unreachable` | 7 |
| `lane-closed` | the remote | 8 |
| `container` | the container's note | 9 |
| `cancelled` | nothing | 10 |
| `several` | the reasons of a run's parts, in the parts' order, when more than one part did not run (rule 2) | a merged report |

The worker fixes the member names. A sub-text that another module renders (the stack's summary line, a pool's counts, a container's note, a host's own error) is carried as text: the set closes the reasons, not every word inside one.

### The interface

```ts
// src/core/not-run.ts
/** The report of a run that did not start: no file completed, `failure` the reason's sentence, `notRun` the reason. */
export function notRunReport(reason: NotRunReason): RunReport;
/** The one place a not-run sentence is written. */
export function notRunText(reason: NotRunReason): string;
/** A planning call that did not happen; its message is `notRunText(reason)`. */
export class NotRunError extends Error { readonly notRun: NotRunReason; }
/** The reason an error carries, through any wrapper that keeps it; `null` for any other error. */
export function notRunOf(error: unknown): NotRunReason | null;

/** The remote's recovery queues the files again. */
export function healsOnRecovery(reason: NotRunReason): boolean;
/** A lease claim queues the files again. */
export function healsOnLease(reason: NotRunReason): boolean;
/** The remote outage that holds the files under `whenLost: "not-run"`: remote, state, why, since; `null` for any other reason. */
export function outageOf(reason: NotRunReason): Outage | null;

/** The reason of a run whose parts gave these reasons: none, the one, or `several` (rule 2). */
export function mergedNotRun(reasons: readonly (NotRunReason | undefined)[]): NotRunReason | undefined;
/** The reason a stored record holds: its stored value when this reader knows it, else what the sentence of a record from before 0.1.684 says (decision 7). */
export function storedNotRun(stored: unknown, sentence: string): NotRunReason | undefined;
```

`RunReport` gains one optional member, `notRun?: NotRunReason`. Absent means the run started, or an older runner host wrote the report.

Nine functions and one type (seven as designed; `mergedNotRun` and `storedNotRun` came with the repair of review `reviews/0.1.684.md`). A caller learns nothing about wording, and a reader learns nothing about regexes. The three questions are the only places that list kinds:

- `healsOnRecovery`: `remote-unreachable`, `remote-lost`, `remote-refused`, `pool-full`, and `not-planned` whose state is `unreachable` or `refused`. This is what the regex matches today, kind by kind.
- `healsOnLease`: `pool-full` under `whenFull: "wait"`, and `unbound` while the stack waits for a lease.
- `outageOf`: `remote-unreachable`, `remote-lost` under `not-run`, `remote-refused`, and `not-planned` in all three states. This is what `reasonOutage` accepts today.

### Rules the module keeps

1. **A not-run report's sentence is rendered from its reason.** `notRunReport(reason).failure === notRunText(reason)`. `end` follows the kind: `completed` for `cancelled` (as `notStarted` has it today, so the scheduler queues the files again), `crashed` for every other kind.
2. **A merge keeps the sentence as today and every part's reason.** The report merge joins the parts' sentences as it does now. Its rule for `notRun` is `mergedNotRun`: no reason when no part has one, the one reason when one part has one, else the kind `several` with the parts' reasons in order. Each question answers for any of them (`healsOnRecovery` and `healsOnLease`: some part; `outageOf`: the first part's that names one), which is what a match somewhere in the joined sentence answered. The lane's `kept` (a part refused, the rest run) merges the same way.
   Amended 2026-11-30 (review `reviews/0.1.684.md` B2, accepted): the rule first chose one reason, recovery before lease before the first. A report of a refusal and a full pool that waits then lost the lease answer, and in the other order the outage. One reason cannot hold three independent answers.
   One line a user reads differs, and is accepted (review `reviews/0.1.684-r2.md` R1): for a merged report of a refusal followed by a full pool, 0.1.680's pattern was greedy and printed, as the outage's reason in the `Remote:` line, the refusal's reason run on into the next part's sentence (`remote box refused (disk full); not run here (whenLost "not-run"); node-test: remote box unreachable: pool lan-1 full 2/2, waiting for lease (whenFull "wait"); nothing runs here ...`). It now reads `remote box refused (disk full); nothing runs here ...`. In the other order both read the same. This is the text reader's defect, which the card removes.
3. **A timeout drops the reason, as it drops the sentence.** `record-tier.ts:358` prefers the timeout's reason over the report's; the value follows the sentence it belongs to.
4. **An error keeps its reason through wrappers.** Where a layer between the lane and `tryRunner` builds a new `Error` from a caught one, it carries the reason over. `composite-flights.ts:104` (a run that threw) puts `notRunOf(error)` on the report it builds.
5. **Nothing recognises a reason from a sentence a current release wrote.** No reader in `src/` matches a not-run sentence after row 026-74, except the module's own reader of records that a release before 0.1.684 stored (decision 7).

### What stays outside

- The remote's summary line and the lane's status notes, with the CLI's `summaryState` and `laneNoteOutage` and the regexes in `status/remote-status.ts`. They read the remote's state, not a failure. The remote's state as a value belongs to card 1 (run placement holds a run's grant and route from start to end, so it knows that state); card 1's design takes it up. `remote-outage-text.ts` keeps these two patterns until then.
- `timedOutReason`, a runner's own crash text, and the reasons of `otherMachine` files (`record-tier.ts:370-377`): they are not "not run".
- `UnknownCause` (row 011-27). It says what advances an unknown file as status needs it and is already in `status --json`. The not-run reason is a second, finer fact beside it; folding one into the other would change JSON values.
- Card 1's fallback, retry and permits. This card only names why a run did not happen.

## Decisions (coordinator b5be8b17, 2026-11-30)

1. **A value on the report, not one codec for the sentence.** Rejected: one module that both writes and parses the sentence, round-trip tested. It gives one place for the wording, but the reason would still be inferred from text that the merge, the wrappers and the timeout rewrite, which is the mechanism of 0.1.637 B1 and B3. The styleguide's rule decides it: "Record a fact where it is known; never infer it later".
2. **Move first, then one row per reader** (the pattern of `specifications/011-core/research/request-intake.md`, decision 2). Row 026-72 moves every writer behind the module and changes no sentence; a review can then tell a move mistake from an intended change.
3. **The sentences do not change, byte for byte.** The existing tests that assert them (17 files assert `whenLost "not-run")`, 14 `not run here`, 12 `not planned here`, 11 `waiting for lease`) pass unchanged in all three rows.
4. **One accident is dropped.** Today an `unbound` sentence can match the outage regex when a pool's own reason inside it happens to contain `remote X unreachable`. No test or spec line asks for it. `healsOnRecovery` answers `false` for `unbound`. Row 026-73's notes name it.
5. **`not connected` stays out of the recovery and out of the `retry` next step.** The two core regexes require `unreachable` or `refused`, so a file blocked while its deferred lane was not yet connected is not asked again by the remote's recovery; the CLI's parser accepts all three states. The card keeps both readings, each as a named line in one question. Whether the first is a defect is proposed row 026-76.
6. **`status --json` does not change.** The CLI can read the reason only if the stored record and the status snapshot carry it. Row 026-74 stores it and puts it on the snapshot, and the snapshot's JSON form leaves it out, from one function that the three print sites share (`src/cli/main.ts:571`, `status-wait.ts:178,192`, `named-print.ts:296`). Showing it is a product change, the human's to take: proposed row 026-75. Deleting the leave-out is then that row's whole edit.
7. **A record of an older release is read from its sentence, in the module, and nowhere else.** A record a daemon before 0.1.684 wrote has a sentence and no value, and it stands while its file stays unknown at the same key, also across an upgrade. `storedNotRun(stored, sentence)` gives every stored-record reader (the unknown-files record, the unknown-run record, a failed listing's note) the stored value when it knows its kind, else the reason the old sentence names: the outage of a run or of a planning call under `whenLost: "not-run"`, which is what the CLI's parser of 0.1.680 recognised. So an upgrade changes nothing for such a file: the `Remote:` line, the `retry` next step, and a named wait's join of a stored request and its acknowledgment all read as before.
   Amended 2026-11-30 (review `reviews/0.1.684.md` B1, accepted). The first decision kept no reader of old sentences and accepted a missing outage hint. The review proved more than a missing line: a named wait no longer joined a stored request or took the daemon's acknowledgment (two waits: one tell and a timeout, where 0.1.680 gave two tells and two settled waits), and the next step read `run --all --wait` for `retry`. Rejected: joining on the cause `runner` alone, without the sentence (it would join requests of files a remote outage does not hold, a new behaviour). Why this is not the parser the card removes: it reads only what releases before 0.1.684 wrote, whose wording no longer changes; every reason written since carries its value; the module's table reads each old sentence back to the reason that wrote it. It goes when no such record can stand, which a later row decides.
   Limit (review `reviews/0.1.684-r2.md` R2): the reader cannot tell a record's age. It falls back to the sentence for any record that holds no value it knows, also one a current daemon wrote for a failure that is not a not-run reason. Such a sentence (a timeout, a crash text, a merge of those) does not match; a crash text that quotes a not-run sentence would, as it did for 0.1.680's parser. Row 026-79 makes a current record say "no reason" explicitly, so only a record without the member is read from its sentence.
8. **The reason is stored beside every stored sentence of a file.** Status reads a file's reason from the worktree's unknown-files record (the newest 256 files) and, past that sample, from the file's known state, whose summary is the sentence. So row 026-74 writes the reason into both the unknown-files record and the unknown-run record (one per unknown file, not capped, `store/repos/unknown-runs.ts`), and `unknownReasons` answers it from the entry, else from the file's unknown-run record whose reason is that summary. A named file past the sample keeps its outage, as today. Both are JSON rows in `meta`: no schema change, no key change.
9. **The listing failure carries its reason on its note.** A failed `testFiles` call blocks nothing; it leaves a daemon note. Row 026-74 puts the reason on that note (one optional member), and `listingFailed` gets it from there.
10. **Location.** `src/core/not-run.ts`, beside `notes.ts` and `run-log.ts`: its writers are in `runner-host/`, its readers in `scheduler/`, `status/` and `src/cli`, and it belongs to none of them.
11. **Proof's recovery sentence on a checkout's failure detail is gone** (2026-11-30, at the rebase onto 0.1.682). `sideOutageText` appended it when the detail held a not-run sentence. No producer of that detail writes one: git's checkout error, the install's command and exit, `--without`'s own errors, the fixed texts of `proof-green-rows.ts`; a remote's planning rejection is not turned into that detail. Review `reviews/0.1.684.md` tried to refute it and found no path. Card 3's two W19 pins follow.
12. **The key-relevant bundle stays as released where it can.** `readDaemonNotes` (`src/core/notes.ts`) keeps its emitted code; status reads the notes row once and adds each note's reason beside it (`readStatusDaemonNotes`; review B4: a second read took `status` from 70 to 71 SQL statements). The unknown-run record's write did change, so the key-validity harness records an unknown run beside the states, as the ledger does, and `test/keys/key-format.test.ts` passes with no raise.

## Tests

Replace, don't layer.

- **New, row 026-72:** `test/not-run/reason.test.ts`, one table at the module's interface. For each kind and each variant: the sentence, written out in the test as it is today; the report (`end`, no completed file, `failure`, `notRun`); the three questions' answers. One row per merge case (two parts with different kinds; a refused part beside a run part). A type test: a `switch` over the kinds without a `default` compiles, so a new kind fails typecheck in every question.
- **Bridge, rows 026-72 and 026-73 only:** the table also asserts that today's predicates over each rendered sentence answer what the questions answer, except decision 4's case, named. It proves the move changed no decision. Each bridge column is deleted in the row that deletes its predicate.
- **Move to the value:** `pool-router-full.test.ts:78`, `pool-router-wait.test.ts` (3 references), `lane-reconnect.test.ts` (9), `test/scheduler/remote-lost-request.test.ts` (3) assert `healsOnRecovery(report.notRun)` or `healsOnLease(...)` in row 026-73. `test/cli/remote-outage-diagnostics.test.ts` and `remote-refused-selection.test.ts` give `outageOf` evidence as reasons in row 026-74.
- **Deleted in row 026-74:** the cases of `remote-outage-diagnostics.test.ts` that only feed `reasonOutage` a sentence (9 references). The worker names each in its notes.
- **Stay:** every test of what a lost, refused or full remote does and prints, unchanged.

## Counts that must move

| Count | At `e853f65bdf` | After 026-72 | After 026-73 | After 026-74 |
|---|---|---|---|---|
| Places that write a not-run sentence | 10, in 5 files | 1 (`notRunText`) | 1 | 1 |
| Hand-built reports of a run that did not start | 6 | 1 (`notRunReport`) | 1 | 1 |
| Core predicates over a reason's sentence (`isRemoteOutageReason`, `isLeaseWaitReason`) | 2, 11 references | 2 | 0 | 0 |
| `FileState.unknownReason` (a sentence kept to be matched) | 1 member | 1 | 0, the reason in its place | 0 |
| `LOST_REMOTE` in `status/next-step.ts` | 1 | 1 | 1 | 0 |
| Regexes over a reason in `cli/remote-outage-text.ts` (`reasonOutage`) | 2, 10 calls | 2 | 2 | 0 |
| Regexes over the summary line and the lane note there | 2 | 2 | 2 | 2 (card 1) |
| Readers of a sentence a release before 0.1.684 stored | n/a | 0 | 0 | 1, in the module (`storedNotRun`, decision 7) |
| Sentences changed | | 0 | 0 | 0 |

## Rows (spec 026; approved, the human, 2026-11-30, task 8e9f68fe: implement all Strong cards)

1. **026-72, the not-run reason: one closed set, one report, one writer of the words; nothing a reader does changes.** Done when: the set, the report, the sentence, the error and the three questions are in `src/core/types/not-run.ts` and `src/core/not-run.ts`; writers 1 to 10 build their report or error through it, and the six hand-built reports are gone; `RunReport.notRun` has a merge rule (rule 2) and reaches the scheduler through the runner-host proxy and the remote lane unchanged; the pool router hands the lane a full pool as a value; `test/not-run/reason.test.ts` holds the table and its bridge columns; every existing test passes unchanged; no sentence changes.
2. **026-73, the scheduler reads the reason.** After 026-72. Done when: a file's `unknown` and `blocked` state in the ledger carries the reason, and `FileState.unknownReason` is gone; `tryRunner` hands the error's reason to its failure callback, and `block` records it; `record-tier` records `report.notRun` except for a timeout; the outage recovery and `Scheduler.requeueUnknown` take a question over the reason, `healsOnRecovery` at `daemon.ts:1137` and `scheduler.ts:1374-1376`, `healsOnLease` at `scheduler.ts:942`; `isRemoteOutageReason` (with its re-export in `remote/daemon-lane.ts:247`) and `isLeaseWaitReason` are deleted; the four test files above assert the reason; decision 4's dropped case is named in the notes.
3. **026-74, the stored record, status and the CLI read the reason.** After 026-73. Done when: the unknown-files record, the unknown-run record and a failed listing's note store the reason (decisions 8 and 9), each as an optional member an older reader ignores; the status snapshot carries it beside each reason, and its JSON form, made by one function, leaves it out, so `status --json` of a worktree with a lost remote is byte for byte what it was (a test compares it); `status/next-step.ts` asks `outageOf` and has no `LOST_REMOTE`; `cli/remote-outage-text.ts` has no `reasonOutage` and takes reasons as values in `OutageEvidence`; a call that only fed it a fixed text is removed with the proof that it never matched (`proof-green.ts:230`, `proof-side.ts:209`); a named file past the 256-file sample still names its outage (a test); decision 7 is in `status.md`; no sentence, exit code or key changes.

Proposed, separate, awaiting the human (`docs/board/proposed/`):

- **026-75** `status --json` names the not-run reason as a value beside each reason.
- **026-76** a file blocked while its deferred remote was not connected is not asked again when the remote recovers (read in source code; a reproduction is its first step).
- **026-77** a full pool's reason says `remote T unreachable: pool P full ...`: the pool is not unreachable.

## Process

Product code in `src/`. One worker per row, in order: each row edits what the one before it made. One candidate for the card, reviewed before main (`docs/process.md` steps 5 and 6); the reviewer checks the counts above, not only the tests. Rows 026-73 and 026-74 change scheduler recording and status, so the candidate gets the benchmark comparison of step 6c: `@scheduler` and `@hooks` against `squeal--v0.1.680`.

Shared files (the evidence file's last table): row 026-73 edits two lines of `daemon/daemon.ts` (`:1099`, `:1137`) and two of `remote/daemon-lane.ts` (`:9`, `:247`). Lane B (card 10, coordinator eca68fd1) is told before dispatch; its runner-name maps are not touched.
