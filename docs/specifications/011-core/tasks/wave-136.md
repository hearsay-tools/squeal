# Wave 136 (row 011-475): pins for the verdict of a named wait and snapshot. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 66d49005, lane V). Design: `research/verdict.md` (read all of it: "Problem", "The module", "State reads, before and after"). Spec: 005 D1, D2; 011 C15. Terms: `GLOSSARY.md`, section "Verdict".

Shape: slice, tests only. No file under `src/`, `evals/`, `docs/`, `plugins/` or `package.json` changes. Do not run `pnpm run build`. No full suite: read `squeal status --wait 60000 <each test file you wrote>`; a direct run only as `timeout 300 pnpm exec vitest run <explicit paths>`, never without the timeout. Finish with `pnpm run lint` and `pnpm run typecheck`. Files stay under about 300 lines; split a table by theme when it grows past that.

Why: rows 011-476 to 011-478 move the code that decides a named wait's answer into a core module. Every later row must leave your pins green without editing an expected value. So every expected value is a literal you wrote after running today's code, never a value computed by the function under test, and a value that looks wrong today is pinned as it is and marked `// CORNER:` with one line saying why.

## What exists

- The functions being pinned: `readClasses`, `readVerdict`, `verdictCode`, `selectionResult`, `resultCode` (`src/cli/verdict.ts`); `readNamedFiles` (`src/core/status/standing.ts`); `heldAsFiles`, `heldAsVerdict` (`src/cli/status-wait-ask.ts:265-290`); the readers `namedSnapshot` (`src/cli/wait/snapshot.ts`) and `waitForNamed` (`src/cli/status-wait-paths.ts`); the renderers `namedText` (`src/cli/status-wait-lines.ts`) and `printNamed` (`src/cli/named-print.ts`).
- Fixtures to reuse, not copy: `test/cli/status-wait-fixture.ts` (`repoWith`, `key`, `fail`, `A`, `B`, `C`, `NOW`, `ref`), `test/status/helpers.ts` (`state`, `check`, `fileCheck`), `test/store/helpers.ts` (`result`), `test/cli/status-wait-ask-fixture.ts` (a stale file whose run a wait asks: `inheritedStale`, `take`, `pass`, the wait's options).
- Patterns: `test/cli/named-unlisted-verdict.test.ts` (a named wait and a snapshot on a seeded store with a stand-in sync; `unlistedRepo` seeds a pending listing), `test/cli/status-wait-ask.test.ts:159-175` (a request the daemon has not taken), `test/cli/named-snapshot-reads.test.ts:26-50` (counting store calls behind `withStatusStore`), `test/cli/selection-paths.test.ts:229-231` (reading a verdict line back with the evals' parser, `squealEvidence`).
- Two probes of the coordinator, in your worktree as untracked files or attached: `test/cli/verdict-setup-recount.test.ts` and `test/cli/verdict-at-recount.test.ts`. Their cases become rows of your table (the first) and a file of their own with literal assertions (the second, `test/verdict/at-current-side.test.ts`); then delete the two probe files. If they are not in your worktree, write the cases from the design's "What was reproduced".

## Deliver

### 1. `test/verdict/cases.ts` and `test/verdict/today.test.ts`: the table

A case is a plain value: how to seed the store (a function over `repoWith`'s `{ repo, store }`), the selected files, those held (default all), `fixed`, and the wait's facts (`outcome`, `unmatched`, `notRun`, and for an untaken file the asked run). Its expected answer, all literals:

```ts
interface Expected {
  readonly files: readonly { path: string; state: string; verdict?: string; standing?: string }[]; // standing: its `kind` only
  readonly counts: string;                 // JSON.stringify of the FileVerdict, so key order is pinned
  readonly pollCounts: string;             // JSON.stringify of readClasses' value on the same store
  readonly result: string;                 // "pass", "fail" or "none: <reason>"
  readonly code: 0 | 1 | 3;
}
```

`test/verdict/today.ts` is the adapter: one function `today(case)` that seeds the store and composes today's functions exactly as `readOnce` (`src/cli/wait/snapshot.ts:108-171`) and the last read of the named wait (`src/cli/wait/named.ts:240-262`) do: `buildSnapshotWithReads`, then `readVerdict(store, id, held, fixed, reads)`, `heldAsVerdict`, `readNamedFiles(..., reads)`, `heldAsFiles`, `selectionResult`, `resultCode`, and `readClasses` for `pollCounts`. Row 011-476 adds a second adapter over the new module and runs the same cases, so `today.test.ts` must reach the functions only through `today()`.

Cases, at least these; add one when you find a branch of the nine functions that none covers:

| # | Case |
|---|---|
| 1 | every selected file current and passing |
| 2 | a current failing test; a second file passing |
| 3 | a file-level check failing (`fileCheck`): "test file that did not load" |
| 4 | one file pending (queued); one pending (running) |
| 5 | one file stale with a last word of pass; one stale with a last word of fail |
| 6 | one file unknown: keyed, no check; one not listed (no key row); one listed without a key |
| 7 | a file whose checks are all skips: current, word `skip`, the set passes |
| 8 | a failed global setup of the selected files' project at the setup file's path (the probe): exit 1, `setups: 1`, each file `current`, `pass` |
| 9 | a failed global setup of another project: not counted for these files |
| 10 | whole worktree (`files` null, as `readVerdict(store, id)`): the same failed setup counts whatever its project |
| 11 | CORNER: a failed global setup's state at a listed, selected test file's path (the probe's second case): today counts it twice |
| 12 | CORNER: a passing global setup's state with validity `pending` at a listed test file's path: today the file's class reads `pending` |
| 13 | the listing pending (`unlistedRepo`): a fixed selection whose closures it cannot change; one it may change; a set that is not fixed |
| 14 | an install awaited: `unlisted` whatever the set (seed it as `test/status` tests of `awaitingInstall` do; if no test seeds it in under 20 lines, say so and leave the case out) |
| 15 | a stale file whose asked run the daemon has not taken: its entry reads pending with the standing `asked`; the counts move one from stale to pending |
| 16 | CORNER: as 15, but the file reads unknown at the same key at the read (its states replaced by one with validity `unknown`): pin the counts today's arithmetic gives, the negative one included |
| 17 | CORNER: as 15, but the untaken file is not among the held files: pin today's counts |
| 18 | a slow file left for a pause: answered in `files`, not counted |
| 19 | an empty selection |
| 20 | the result word for each `outcome` of `SelectionRead` on a set that is otherwise passing: `no-daemon`, `on-hold`, `slow`, `focused` with and without a failed check, `unmatched`, `timeout` with the pass stored and not stored, `lapsed` with and without `lapseCovered` |

### 2. `test/verdict/lines.test.ts`: the real formatters

For cases 1, 2, 4, 5, 8 and 15, through `namedSnapshot` (15: `waitForNamed`, as `status-wait-ask.test.ts:159` does): the literal last line of `namedText(...)`, the literal `selection` member that `printNamed` with `json: true` writes (its `code`, `result`, `reason`, `verdict` and each file's `state` and `verdict`), the exit code it returns, and for each line that gives a verdict, what `squealEvidence` reads back from the text (its selected files and its failures).

### 3. `test/verdict/read-moments.test.ts`: the store calls

Wrap the store every status read opens (the `vi.mock` of `src/core/status/open.js` in `named-snapshot-reads.test.ts`) so that each call of `knownStates.list`, `testFileKeys.list`, `revisions.range`, `worktrees.get` and `results.byKey` is recorded as `"<method> whole"` or `"<method> files:<n>"`, in order. Pin the recorded sequence as a literal array for: (a) a snapshot of two current files; (b) a snapshot with the listing pending and a fixed selection; (c) a named wait whose first read is undecided (one file queued) and whose second read ends it: the sequence of the poll and the sequence of the last read, separately. If a sequence is not stable from run to run, find out which call varies and say so; do not sort it.

## Owns

`test/verdict/**` (new). Deletes the two probe files. Leave alone every existing test and fixture: import them. If a fixture lacks what a case needs, write the helper in `test/verdict/` and say so.

## Done when

- `timeout 300 pnpm exec vitest run test/verdict` passes, on the development Node and on the floor (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 300 pnpm exec vitest run test/verdict`).
- `git diff --stat <base>..HEAD` lists files under `test/verdict/` and the two deleted probes only.
- Every case of the table above is there or named in your final message with the reason it is not.
- Lint and typecheck pass.

Final message: the cases by number with the result word each pins; every `CORNER` with today's literal value; the recorded call sequences; anything today's code does that the design's "Problem" section does not say; the checks with their real output.
