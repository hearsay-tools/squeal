# Wave 137 (row 011-476): the verdict module, with the CLI's functions delegating to it. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 66d49005, lane V). Design: `research/verdict.md` ("The module", "Decisions" 3 and 5, "State reads, before and after"). Starts from row 011-475's head: its pins under `test/verdict/` are your safety net. Terms: `GLOSSARY.md`, section "Verdict".

Shape: slice. Harder row. Nothing a user sees changes: no text, exit code or JSON value of a pinned case moves, but for the two cases named under "The one allowed change". Do not edit `docs/`, `package.json`, `plugins/*/dist`, `evals/`, `src/cli/wait/decide.ts`, `src/cli/wait/table.ts` (but an import line), `src/core/state/file-class.ts`, `src/core/commit-side/`, `src/cli/checks.ts`, `src/cli/run-group-base-verdicts.ts`, `src/cli/status-at-*.ts`. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <changed path>...`; a direct run only as `timeout 600 pnpm exec vitest run <explicit paths>`. Finish with `pnpm run lint` and `pnpm run typecheck`. Files stay under about 300 lines.

Outcome: `src/core/verdict/` decides a file's class and word, a set's counts and failures, and the result word and code; `readClasses`, `readVerdict`, `verdictCode`, `selectionResult` and `resultCode` in `src/cli/verdict.ts` keep their signatures and call it; `standingsOf` takes each file's class and word from it. No caller of those functions changes in this row.

Read: `src/cli/verdict.ts` (all), `src/core/status/standing.ts:136-260, 378-408, 507-518`, `src/core/state/file-class.ts` (`classOf`, `FileStates`, `WorktreeStates`), `src/cli/listing-hold.ts`, `src/cli/wait/synced.ts` (`passReached`), `test/verdict/` (all of it).

## The interface (a lead; keep the exported names, fill the bodies)

```ts
// src/core/types/verdict.ts: types only
export interface FileClasses { ... }            // moved from src/cli/verdict.ts, unchanged
export interface FileVerdict extends FileClasses { readonly failures: CheckCounts }  // moved, unchanged
export type NamedVerdict = "pass" | "fail" | "skip";                                  // moved from standing.ts
export type SelectionWord = ...; export type NoVerdictReason = ...; export type SelectionResult = ...; // moved, unchanged

export interface FileAnswer {
  readonly testFile: TestFileRef;
  readonly state: FileClass;
  readonly verdict?: NamedVerdict;              // with current or stale
}
export interface FileRead {
  readonly testFile: TestFileRef;
  readonly row: TestFileKeyRecord | undefined;  // undefined: the worktree does not list it
  readonly checks: StatesTally | undefined;     // FileStates.checks: never a global setup's
  readonly leftOut?: true;                      // answered, not counted (left for a pause)
}
export interface Reading {
  readonly revision: RevisionNumber;
  readonly listingPending: boolean;             // header.runnerPartPending === true
  readonly awaitingInstall: boolean;            // header.awaitingInstall === true
  readonly whole: boolean;                      // every listed file (files was null)
  readonly fixed: boolean;
  readonly closuresMayChange?: boolean;         // read only when the listing is pending, the set fixed and not whole
  readonly files: readonly FileRead[];          // unique by testFileId, in the caller's order (whole: the key rows' order)
}
export interface FullReading extends Reading {
  /** Failing test and file-level states at the counted files' paths, counted. */
  readonly failing: { readonly tests: number; readonly testFiles: number };
  /** Failed global setups that count for this set (the counted files' projects; any project when whole). */
  readonly failedSetups: number;
}
export interface ReadEnd {
  readonly outcome: "settled" | "focused" | "unmatched" | "slow" | "no-daemon" | "on-hold" | "timeout";
  readonly passReached: boolean;                // read only at "timeout"
  readonly lapsed?: boolean; readonly lapseCovered?: boolean; readonly focusFailed?: boolean;
  readonly unmatched: number; readonly notRun: number; readonly pendingDiscovery?: number;
}
export interface Verdict {
  readonly files: readonly FileAnswer[];        // every file of the reading, leftOut included
  readonly counts: FileVerdict;                 // the files not leftOut
  readonly gap: "unlisted" | "pending" | "not-current" | null;
  readonly result: SelectionResult;
  readonly code: 0 | 1 | 3;
}

// src/core/verdict/decide.ts: pure. Imports no store, no clock, no policy, nothing from node:.
export function fileAnswer(row: TestFileKeyRecord | undefined, checks?: StatesTally): Pick<FileAnswer, "state" | "verdict">;
export function countsOf(reading: Reading): FileClasses;
export function verdictOf(reading: FullReading, end?: ReadEnd): Verdict;      // default end: settled, passReached, no paths
export function resultOf(counts: FileVerdict, end: ReadEnd): SelectionResult; // today's selectionResult order
export function gapOf(counts: FileClasses): Verdict["gap"];                    // today's classReason
export function codeOf(counts: FileVerdict): 0 | 1 | 3;                        // today's verdictCode
export function resultCode(result: SelectionResult): 0 | 1 | 3;

// src/core/verdict/reads.ts: each function is one moment of reading
export function readSelected(store: Store, worktreeId: WorktreeId, files: readonly TestFileRef[] | null, fixed?: boolean): Reading;
export function readCounted(store: Store, worktreeId: WorktreeId, files?: readonly TestFileRef[] | null, fixed?: boolean): FullReading;
export function readingOf(store: Store, worktreeId: WorktreeId, rows: Pick<WorktreeReads, "states" | "keys" | "header">,
  files: readonly TestFileRef[] | null, fixed: boolean, leftOut?: ReadonlySet<string>): FullReading;
```

`WorktreeReads` is exported by `src/core/status/standing.ts`; if importing it from `src/core/verdict/` makes a cycle, move that one interface to `src/core/types/verdict.ts` and import it back.

## Each state read is a moment: keep it where it is

`test/verdict/read-moments.test.ts` pins the store calls of a snapshot, a poll and a last read. It must pass with no edit. So:

| Today, in `src/cli/verdict.ts` | In the module |
|---|---|
| `readClasses`: `store.knownStates.list(worktreeId, only)`, then `store.testFileKeys.list(worktreeId, only)`, then `readHeaderOf(store, worktreeId, states, keys)` inside `tally` | `readSelected`: the same three calls in the same order |
| `readVerdict` without `reads`: `readWorktreeStates(store, worktreeId)`, then `store.testFileKeys.list(worktreeId, files ?? undefined)`, then `readHeaderOf` | `readCounted`: the same three in the same order |
| `readVerdict` with `reads`: no state read; `keysOf(reads.keys, files)`; `reads.header` used, `readHeaderOf` not called | `readingOf`: reads no state, key row or header |
| `listingMayChangeClosures(store, worktreeId, header.revision, header.refinedRevision, rows)`: called only when `header.runnerPartPending === true` and `fixed` and `files !== null` | in each of the three reads, under the same condition, after the header; its answer goes into `closuresMayChange` |

What row 011-475 found, which you copy as it is:
- A failing state counts in `failures` whatever its validity: a stale failing test is in `failures.tests` (case 5, marked CORNER). Copy the rule; do not filter by validity.
- A snapshot with the listing pending and a fixed selection calls `revisions.range` twice (pin (b)): once in the poll's read, once in the read from the snapshot's rows. So `readingOf` asks `listingMayChangeClosures` itself, under the same condition; do not pass the first answer along.
- `Expected` has `verdictCode`: it is `codeOf(counts)`; `code` is `resultCode(result)`.

`decide.ts` reads nothing. `unlisted` is `(listingPending && (!fixed || whole || closuresMayChange)) || awaitingInstall`.

## Steps, each its own commit

1. **Types and the move.** Create `src/core/types/verdict.ts` with the moved types (delete them where they were; `src/cli/verdict.ts` and `src/core/status/standing.ts` re-export them with `export type { ... } from` for this row only, so no importer changes; say so in a comment naming row 011-478, which removes the re-exports). `git mv src/cli/listing-hold.ts src/core/verdict/listing-hold.ts` and fix its importers' import lines. Typecheck.
2. **`decide.ts`, test first.** `test/verdict/decide.test.ts`: a table of hand-built `FullReading` values (write a small builder in the test folder) with the whole expected `Verdict`; it imports no store and no fixture that opens one. Rows: each class; the word order fail, pass, skip; a stale file keeps its word; counts key order (`JSON.stringify`); `unlisted` for each combination of `listingPending`, `fixed`, `whole`, `closuresMayChange`, `awaitingInstall`; failures and setups (`setups` present only above zero, after `tests` and `testFiles`); `leftOut`; every row of the `selectionResult` table of `test/cli/selection-result.test.ts:58-155` as a `ReadEnd`. Then the bodies, copied rule for rule from `tally`, `readVerdict`, `selectionResult`, `classReason`, `verdictCode`, `resultCode` and standing's `verdictOf`.
3. **`reads.ts`**, as the table above says.
4. **Delegate.** In `src/cli/verdict.ts`: `readClasses` returns `countsOf(readSelected(...))`; `readVerdict` returns `verdictOf(reads === undefined ? readCounted(...) : readingOf(...)).counts`; `verdictCode` is `codeOf`; `selectionResult(read)` returns `resultOf(read.verdict, { ...the read's facts, passReached: !unsynced(read.sync, read.verdict.revision, read.snapshot) })`; `resultCode` is the module's. Delete `tally`, `keysOf`, `classReason` and `failureCount` there if nothing else in the file uses them (`noVerdictText` uses `classReason`: it reads `gapOf`). In `src/core/status/standing.ts`: the per-file tally reads `states.files.get(id)?.checks` (not `.all`), and the file's `state` and `verdict` come from `fileAnswer(row, own)`; its local `verdictOf` goes. `facts.notCurrent` classes by `fileAnswer` too.
5. **The second adapter.** `test/verdict/module.ts`: as `today.ts`, but over `readingOf`, `readSelected`, `verdictOf` and `countsOf` directly (the untaken rewrite stays `heldAsFiles` and `heldAsVerdict` in both adapters: row 011-477 moves it). `test/verdict/module.test.ts` runs every case of `cases.ts` through it with the same expected values.

## The one allowed change

A file's class and word now come from its own test and file checks; a global setup's state is never a test file's (the human, 2026-12-01). In every store a project reaches this changes nothing. It changes the two `CORNER` cases of `cases.ts` where a global setup's state sits at a listed test file's path (the failed one counted twice; the pending one that made the file pending). Edit those two expected values, in their own commit, each with a comment `// 011-476: a global setup's result is never a test file's (design decision 3)`. If any other expected value under `test/verdict/` or in an existing test needs an edit to pass, stop and report it: that is a finding, not a fix.

## Owns

`src/core/types/verdict.ts`, `src/core/verdict/**` (new), `src/cli/verdict.ts`, `src/core/status/standing.ts` (the lines named), import lines of `listing-hold`'s importers, `test/verdict/decide.test.ts`, `test/verdict/module.ts`, `test/verdict/module.test.ts`, the two expected values. Leave alone: `src/cli/status-wait-ask.ts`, `src/cli/wait/**` (but an import line), `src/cli/named-print.ts`, `src/cli/status-wait-paths.ts`, `src/cli/status-wait-lines.ts`, every other existing test.

## Done when

- `timeout 600 pnpm exec vitest run test/verdict` passes with `read-moments.test.ts`, `lines.test.ts` and `today.test.ts` unedited but for the two expected values.
- `timeout 600 pnpm exec vitest run test/cli/selection-result.test.ts test/cli/verdict-empty.test.ts test/cli/named-unlisted-verdict.test.ts test/cli/named-snapshot-reads.test.ts test/cli/named-partial-selection.test.ts test/cli/status-wait-ask.test.ts test/cli/wait test/status test/runners/vitest/setup-failure.test.ts` passes with no edit to those files; the same on the floor Node for `test/verdict` (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`).
- `grep -rn "cli/" src/core/verdict src/core/types/verdict.ts` finds no import; `src/core/verdict/decide.ts` imports only types and `classOf`.
- `squeal status --wait 60000 src/core/verdict/decide.ts src/core/verdict/reads.ts src/cli/verdict.ts src/core/status/standing.ts` reports no failure; report pending or unknown files as such.
- Lint and typecheck pass.

Final message: each new file with its line count and exports; for each of the four reads in the table, the function that makes it now; the two edited expected values, before and after; every other test you had to touch and why (expected: none); the checks with their real output.
