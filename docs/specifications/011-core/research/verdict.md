# Verdict: one answer to "do these test files pass now"

Design for the "Verdict" piece of the architecture recount of 2026-12-01 (`architecture-recount-2026-12-01.md`), lane V, coordinator 66d49005. Recounted on main at `b4f1e640a4`; the two disagreements the recount marked "inferred" were reproduced by tests, and their frequency counted in this host's two stores. Two read-only designers then drew the interface two ways and the coordinator picked. Terms: `GLOSSARY.md` (Verdict, File class, Standing; Wait, Wait outcome, Current side), module, interface, seam, depth and locality as in the `codebase-design` skill. Rows 011-475 to 011-479 and 023-107; row 023-104 closes.

The human, 2026-12-01 (task 8e9f68fe): "Build as before"; one answer to "does this file pass now" for the named wait and the snapshot, one rule for global setups. The choices below are the coordinator's, each with its reason, except the four marked as the human's.

## Problem

`squeal status <path>...` and `squeal status --wait <ms> <path>...` answer for each selected test file (its class, its word) and for the set (counts, failures, a result word, a reason, an exit code). The two answers are made in two places from the same rows:

| Answer | Where | Rule |
|---|---|---|
| Each file's class and word | core, `standingsOf` and `verdictOf`, `src/core/status/standing.ts:209,513` | `classOf(row, states.all)` |
| The set's counts | CLI, `tally`, `src/cli/verdict.ts:175` | `classOf(row, states.all)` again |
| The set's failures | CLI, `readVerdict`, `verdict.ts:121` | failing states at a selected path, and failed global setups by project |
| The result word, its reason, the code | CLI, `selectionResult`, `resultCode`, `verdictCode`, `classReason`, `verdict.ts:215-350` | D1's order |
| A file whose asked run the daemon has not taken | CLI, `heldAsFiles` and `heldAsVerdict`, `src/cli/status-wait-ask.ts:265,282` | rewrites the file's entry, and corrects the counts by arithmetic |

Nothing makes the two agree but the same call written twice. The recount's cost: 93 commits and 39 fixes since 2026-11-15 in these files, about 9 first-round review findings.

### Recount at `b4f1e640a4`

| Count | Now |
|---|---|
| `src/cli/verdict.ts` | 419 lines, 16 importers under `src/`, 13 test files |
| Functions in the CLI that compute a class, a count, a word or a code for a status wait | 9: `tally`, `readClasses`, `readVerdict`, `verdictCode`, `selectionResult`, `resultCode`, `classReason`, `heldAsFiles`, `heldAsVerdict` |
| Places that class a file for a status wait | 7: `standing.ts:202,209,401`, `verdict.ts:188`, `status-wait-ask.ts:137,170`, `status-wait-settled.ts:113` |
| Of them, from `.all` or a list that holds a global setup's state | 7 |
| A table test of the result word | one, of `selectionResult` alone (`test/cli/selection-result.test.ts`), which takes a hand-built set |
| A test that a file's entry and the set's counts agree | none |

### What was reproduced

Probes `test/cli/verdict-setup-recount.test.ts` and `test/cli/verdict-at-recount.test.ts` (kept as row 011-475's first cases).

| Claim of the recount | Found |
|---|---|
| A failed global setup outside the selection fails the set while each file reads pass | True. `squeal status src/b.test.ts` exits 1 with `Named test files at revision 4: 1 known failure: 1 global setup; 1 test file, each with a current result.`; the file's entry reads `current`, `pass`. The named form does not print the setup's error; plain `squeal status` does |
| The header's counts and the verdict count a global setup differently | Not in a store a project reaches. A setup's state sits at the setup file's path (`src/core/scheduler/setup.ts:94`), which is no listed test file, so `.all` and `.checks` are equal for every listed file. Both count the failed setup as a known failure and neither as a test file. They differ only when a global setup file is itself a listed test file: one failure then reads `2 known failures: 1 test file that did not load, 1 global setup` |
| `status --at`'s current side reads a queued file with results at its key as pass | True, with a live daemon: `src/a.test.ts: fail -> pass (...; now: run in worktree wt-other)`, exit 0, where `squeal status src/a.test.ts` reads pending, exit 3 |
| It reads a file with only skipped tests as pass | True, on both sides: the commit side reads its records by the same rule |

How often, counted on 2026-12-01 in the stores of this host's two repositories: no global setup failure in 476,292 recorded transitions since mid-October; with 10 live daemons and 11,611 listed files, 108 queued and none with a result at its key (1,130 such rows belong to worktrees with no live daemon, where `status --at` keys the working tree itself and reads no row); 0 of 77,580 current files with only skips.

### The human's decisions, 2026-12-01 (task 8e9f68fe, through the orchestrator)

1. A failed global setup: "Yes, keep and print the error". Exit 1 and every line stay; the named form also prints the failed setup's block where it gives exit 1, with an additive JSON field. Its own row after the restructuring (011-479). The rule "a global setup's result is never counted as a test file's" stands.
2. A file queued while results for the same code exist: "Yes, keep it". `status --at` keeps its own question, which results exist for this code. The rule is written into spec 023 D3 and the glossary, and row 023-104 closes as decided.
3. A file whose tests are all skipped: "Yes, pass with the note". Pass stays on both sides of `status --at`, with "(every test skipped)" added (023-107): an agent that skips a failing test reads `fail -> pass` today.
4. The counts of a file whose asked run the daemon has not taken: "Yes, count each file once". Each selected file is classed once, so a count is never negative (decision 6 below).

## Two designs

Each designer got the same brief and one constraint.

| | A: one read | B: reading apart from deciding |
|---|---|---|
| Interface | `answerFor(store, worktree, selected, moment)` returns files, counts and word; `countsFor` for the poll; `judgeSet` for a set that already crossed the wait engine's tables | a pure `verdictOf(reading, end)`; three small reads beside it that build the reading at the moments callers read today |
| Where a state read happens | inside `answerFor`, chosen by whether the caller passed rows | in a read function the caller names: the poll's, the run wait's, or none (from the snapshot's rows) |
| Table test | over seeded stores | values in, values out; no store, no fake daemon |
| What crosses the seam | the wait's outcome and eight facts as a fourth parameter | the same facts as one value, beside a reading the caller does not open |
| Riskiest part | the wide fourth parameter; the store read is implicit in an optional member | the reading's type is part of the interface |

Chosen: **B**, with A's row order. Eleven of the seventeen candidates of the cards of 2026-11-30 failed their first review on a moment that moved where no test held it. In B each read is a function with a name, called on the line where the read happens today, and the decision cannot read at all. A's one entry point is smaller, and it hides exactly the thing reviews keep finding. From A: the functions of `src/cli/verdict.ts` first delegate to the module, so the module lands before any caller moves.

## The module

`src/core/verdict/`, types in `src/core/types/verdict.ts`. Core imports nothing from `src/cli`.

It owns:
- the class and word of one test file, from its own test and file checks (`FileStates.checks`); a global setup's state is never a test file's;
- a file whose asked run the daemon has not taken: pending, on its own request;
- the set's counts, its failures (the failed global setups of the counted files' projects among them) and whether the listing holds it (`unlisted`);
- the class that leaves the set without a verdict, the result word, its one reason and the exit code.

```ts
// src/core/types/verdict.ts
export interface FileClasses { /* revision, testFiles, byClass, unlisted: moved unchanged */ }
export interface FileVerdict extends FileClasses { readonly failures: CheckCounts } // moved unchanged
export type NamedVerdict = "pass" | "fail" | "skip";                               // moved unchanged
export type SelectionWord, NoVerdictReason, SelectionResult;                       // moved unchanged

/** One test file's answer. */
export interface FileAnswer {
  readonly testFile: TestFileRef;
  readonly state: FileClass;
  readonly verdict?: NamedVerdict;   // with current or stale
  readonly asked?: true;             // pending on its own request, not yet taken
}

/** The whole answer for a set of test files at one read. */
export interface Verdict {
  readonly files: readonly FileAnswer[];   // every file of the reading, in its order
  readonly counts: FileVerdict;            // the counted files; the payload's `verdict`
  readonly gap: "unlisted" | "pending" | "not-current" | null;
  readonly result: SelectionResult;
  readonly code: 0 | 1 | 3;
}

/** What one read found; built only by the reads below (and by a table test). */
export interface Reading { /* revision, the listing and install facts, fixed, each file's row and counted checks */ }
export interface FullReading extends Reading { /* the failing states by file, the failed setups' projects */ }

/** What the wait knows that no row holds. */
export interface ReadEnd {
  readonly outcome: "settled" | "focused" | "unmatched" | "slow" | "no-daemon" | "on-hold" | "timeout";
  readonly passReached: boolean;           // the wait engine's sync rule, already applied
  readonly untaken?: readonly string[];    // testFileIds
  readonly lapsed?: boolean; readonly lapseCovered?: boolean; readonly focusFailed?: boolean;
  readonly unmatched: number; readonly notRun: number; readonly pendingDiscovery?: number;
}

// src/core/verdict/decide.ts: pure and total
export function fileAnswer(row: TestFileKeyRecord | undefined, checks?: StatesTally): Pick<FileAnswer, "state" | "verdict">;
export function countsOf(reading: Reading): FileClasses;                 // a poll's counts
export function verdictOf(reading: FullReading, end?: ReadEnd): Verdict; // default: settled, no paths
export function gapOf(counts: FileClasses): Verdict["gap"];              // for a set that crossed the wait engine's tables
export function codeOf(counts: FileVerdict): 0 | 1 | 3;

// src/core/verdict/reads.ts: each read is one moment
export function readSelected(store, worktreeId, files: readonly TestFileRef[] | null, fixed?: boolean): Reading;
export function readCounted(store, worktreeId, files?: readonly TestFileRef[] | null, fixed?: boolean): FullReading;
export function readingOf(store, worktreeId, rows: Pick<WorktreeReads, "states" | "keys" | "header">,
  files: readonly TestFileRef[], fixed: boolean, leftOut?: ReadonlySet<string>): FullReading;
```

What a caller must know beyond the types:
- `verdictOf` decides in this order: each file by `fileAnswer`; an untaken file becomes pending; the files not left out are counted; the listing; the failures; the gap; then the result in `selectionResult`'s order of today; then the code. `counts` keeps today's key order, so its JSON is byte-equal.
- `readSelected` is the poll's read (task 011-42): the given files' states and key rows and the header, never the worktree's. `readCounted` reads the worktree's states by SQL (spec 025 D11). `readingOf` reads no state, key row or header: the rows are the snapshot's (rows 011-411, 011-421). Each reads `listingMayChangeClosures` only when the listing is pending and the set is fixed and named, as today.
- A file left for a pause (task 004-78) is answered in `files` and not counted.
- Errors: none of its own; a store error passes through.

Outside, and why:

| What | Stays in | Why |
|---|---|---|
| `passReached`, `SyncState`, `unsynced`, `selectionPartial`, `withPartial`, `fixedSelection` | the CLI | the sync rule is the wait engine's one rule (row 011-331); the others read `NamedPath`. The caller hands `fixed` and `passReached` in |
| Why a file without a verdict waits | `src/core/status/standing.ts` | it reads the policy, the runs and the claims. It takes each file's class and word from this module and computes neither |
| `NamedWaitPayload` | `src/cli/named-print.ts` | its other fields are the CLI's; its `verdict` field is the core's `FileVerdict` |
| `noVerdictText`, `failuresText`, `gapText`, `holdOfWait` | `src/cli/verdict.ts` | words, and a hold; they decide no class |
| The wait engine's tables | `src/cli/wait/` | they decide a wait's outcome; of the module they import two types |
| The header's counts, `squeal checks`, a group run's verdicts, the commit side, `status --at` | as they are | the human's size; `status --at` by decision 2 |

The deletion test: without the module the class rule, the setup rule, the untaken rewrite and the reason order are again in `standing.ts`, `verdict.ts`, `status-wait-ask.ts` and `status-wait-paths.ts`.

## Decisions

1. **The module is named for the term, `verdict`.** The glossary already says what a wait outcome is not: "the pass or fail of the files". "Standing" keeps its meaning in the code, why a file without a verdict waits, and gets a glossary entry that says so.
2. **`FileVerdict` and `NamedWaitPayload` keep their shapes and names.** `FileVerdict` moves to `src/core/types/verdict.ts`; `NamedWaitPayload` stays where the payload is built. `PAYLOAD_SCHEMA_VERSION` stays 1.
3. **One rule for global setups, the human's: a file's class and word come from `.checks`.** The seven places of the recount read it from the module. This changes one store no project reaches (a global setup file that is a listed test file): its failure reads `1 known failure: 1 global setup`.
4. **The result is decided at the read, not at print time.** `NamedWaitEnded` carries the `Verdict`; `namedResult`, `printNamed` and the verdict lines render it. Every input is fixed at the read already; the hand-built waits of the tests build theirs with `verdictOf`.
5. **The decision is pure; a read is a named function.** See "Two designs".
6. **An untaken asked file is classed once: pending** (the human, 2026-12-01, "Yes, count each file once"). Today `heldAsVerdict` subtracts the class the file had when the wait asked. When that class changed since, or the file is not among the counted ones, the counts come out impossible (`stale: -1`; pinned by cases 16 and 17 of `test/verdict/cases-waits.ts`). After row 011-477 such a file counts as pending and nothing else, and it is counted even when it was left for a pause, since the wait holds for it: the result word, the reason and the code of both cases stay. One difference is left, read in source and not pinned: an asked file that is no longer selected at the read (its path stopped being a listed test file during the wait) is ignored, where today it still adds one to pending; at a deadline with another selected file stale or unknown, the reason then reads `not-current` where it read `pending`. The exit code is 3 either way.
7. **The pins go through the real formatters.** `evals/lib/squeal-text.mjs` parses the verdict lines, so row 011-475 pins `namedText`'s and `printNamed`'s output for each case, and reads each verdict line back with the evals' parser.

## State reads, before and after

| Read today | After |
|---|---|
| A poll: `knownStates.list(id, files)`, `testFileKeys.list(id, files)`, `readHeaderOf` (`readClasses`; a second time for the held files when one is left for a pause) | inside `readSelected`, called from the same lines, the same store calls in the same order |
| The last read's `buildSnapshotWithReads(store, root, now)` | unchanged, in the caller |
| `readVerdict` with the snapshot's rows: no state read, key rows filtered, header reused | `readingOf`, on the same line; no read |
| `readVerdict` without them (run waits, `squeal setup`): `readWorktreeStates`, the files' key rows, `readHeaderOf` | inside `readCounted`, at the same sites |
| `listingMayChangeClosures` | inside each read, under the same condition; its answer is in the reading |
| The standing at `min(now, deadline - 1)` with the reduced rows (review 0.1.578 B3) | the same line and arguments; it classes nothing |
| `asks.untaken`, `asks.holding` | unchanged, before the verdict, in the same transaction; only the ids go in |
| `sync.current()`, once per read (row 011-234) | unchanged; `passReached` is applied to that one value after the reading |
| `holdOfWait`, `pauseOnlyIds` | unchanged |

Pinned today by `test/cli/named-snapshot-reads.test.ts`, `test/cli/verdict-empty.test.ts` and `test/presence/reads.test.ts`; row 011-475 adds the poll's read count.

## Tests

- Move to the module's interface (`test/verdict/`): the table of `test/cli/selection-result.test.ts`; `test/cli/verdict-empty.test.ts`; the direct `readVerdict`, `readClasses` and `verdictCode` calls of `test/status/not-current.test.ts`, `test/status/snapshot-aggregation.test.ts`, `test/runners/vitest/setup-failure.test.ts`, `test/cli/warmup.test.ts` and `test/cli/named-snapshot-reads.test.ts`.
- Deleted once the table holds their cases: the store-seeded permutations of class and failure in those files.
- Stay: the command-level halves of `selection-result.test.ts`, `named-unlisted-verdict.test.ts`, `named-partial-selection.test.ts`, `wait/synced.test.ts`, `wait/table.test.ts`, `wait/lines.test.ts`, and the tests that assert an exit code on these commands.
- New: the untaken rewrite has no unit test today; the table's untaken rows are its first. One test that each file's entry and the set's counts agree is not needed: they come from one pass.

## Rows

| Row | What | Visible |
|---|---|---|
| 011-475 | Pins, tests only: a table of readings with the whole expected answer, run through a test-side adapter over today's functions; the real formatters' lines and the evals' parser; the read counts of the poll and the last read; the corners as today prints them | no |
| 011-476 | The module: the types, `decide.ts`, `reads.ts`, `listing-hold.ts` moved; the functions of `src/cli/verdict.ts` delegate, so no caller changes; the table runs against the module | no |
| 011-477 | The named wait, the snapshot and the standing read the module; `heldAsFiles` and `heldAsVerdict` go; the result is decided at the read. After decision 6 | no, but decision 6's corner |
| 011-478 | The run waits, `squeal run`, `squeal setup` and the remaining class sites read the module; the computing functions leave `src/cli/verdict.ts`; tests move | no |
| 011-479 | The named form prints a failed global setup's block where it gives exit 1; an additive JSON field | yes: the human's decision 1 |
| 023-107 | "(every test skipped)" beside a pass on either side of `status --at` | yes: the human's decision 3 |

Candidates: 011-475 and 011-476 with 023-106; then 011-477 and 011-478; then 011-479 and 023-107.

## Counts that must move

| Count | Before | Target |
|---|---|---|
| Functions in `src/cli` that compute a class, a count, a word or a code for a status wait | 9 | 0 |
| Places outside `src/core/verdict/` that class a file for a status wait | 7 | 0 |
| Readers of a file's class from `.all` | 7 | 0 |
| `src/cli/verdict.ts` | 419 lines | about 150: words, the selection's helpers, `holdOfWait` |
| Cases of the answer a table holds with no store | 0 | every row of today's `selectionResult` table, each class, the setup rule, the untaken rewrite |
| Text, exit code or JSON value that differs on the pinned cases | | 0, but the corner of decision 3 and, if the human chooses so, of decision 6 |

## Not in scope

- `squeal checks` and a group run's verdicts: the human's size.
- `status --at`'s current side: decision 2. It shares no code with the module after this; its rule is one sentence in spec 023 D3.
- The edit form of `status --wait` beyond its one class site: its outcome and code are the wait engine's.
- A partly skipped file reads pass everywhere. That is the wider form of decision 3's gap and was not put to the human as a change.
