# Spec 026 Wave 29: card 1, slice 2: the remote's standing is a value (rows `026-81`, `026-82`)

Card 1 of the architecture review of 2026-11-30 (`specifications/011-core/research/architecture-review-2026-11-30.md`). Approved: the human, 2026-11-30, task 8e9f68fe (implement all Strong cards). The contract is `research/run-placement.md` (decision 5 and slice 2): read it whole before any edit. Coordinator b5be8b17. The rows run one after the other, one worker each: W2 starts from W1's integrated commit. W1 started from slice 1's candidate (`cand/0.1.701`); slice 1 has landed since (0.1.701), and W2 starts from main with W1's commits on it.

Rules for every worker:

- You are new to this repository. Read `CLAUDE.md`, `docs/styleguide.md`, `GLOSSARY.md` ("Not-run reason", "Run placement") and the design file first. Then read the files your row names before you edit them.
- This is a restructuring. No sentence a user or an agent reads changes, byte for byte: the summary line, every status line built from it, hook text, notes, exit codes and the JSON form of `status --json` stay as they are. If your row cannot hold without such a change, stop and ask the coordinator before you change it.
- Test first: the failing test your row names comes before its code.
- Change no existing test assertion and delete no existing test. A new assertion goes beside the old ones. A test fake that must take a new optional argument may gain it; name each such edit.
- Do not edit `docs/`. Do not run `pnpm run build` and do not commit `plugins/*/dist`. No key-format change: `timeout 300 pnpm exec vitest run test/keys/key-format.test.ts` stays green without a raise; `src/core/notes.ts` does not change. If the test fails, stop and tell the coordinator which line it names.
- Statement budgets: `test/harness/work-per-call.test.ts` and `test/cli/daemon-writes.test.ts` pass with no limit raised and no expected count changed. If a count would rise, stop and report the numbers before you change anything else.
- Tests: Squeal runs the affected tests in the background as you edit. Before you finish, read `squeal status --wait 60000 <changed paths>` once and report what is still pending as pending. Never run the full suite (no bare `pnpm test`, no `vitest run` without paths, no `squeal run --all`). A direct run gets explicit paths and a timeout: `timeout 600 pnpm exec vitest run <paths>`.
- Finish with `pnpm run lint` and `pnpm run typecheck`, both clean, and commit on your branch. Your last message lists: the commits, the commands you ran with their results, the counts your row names (give the `grep` you used), each decision the brief did not settle, and each type you changed.
- No test reads the real home directory or reaches a real remote machine.

## Background for both rows

The daemon writes one summary line per worktree for its remote (`remoteSummary` meta row, `src/core/status/remote-status.ts:28-51`). Two writers build the line: a lane's `summarize` (`src/core/runner-host/remote/daemon-lane.ts:419-444`: a dormant line, an idle-release line, or `remoteSummaryLine(input)` from `summary.ts`) and a stack's `summarize` (`pool-router.ts:176-190`: `stackSummaryLine(state, names, passed)` or a dormant line with a machine; for a bound remote pool the stack's line wraps the pool's own line). Both go through `say(line, REMOTE_SUMMARY_TOPIC)` (`daemon-lane.ts:306-314`, which skips a line equal to the topic's last), which the daemon routes to `#remoteSummary` (`src/core/daemon/daemon.ts:1094-1101, 1859-1869`).

Readers then take facts back out of the line with patterns: `remoteDormant`, `unboundNotRun`, `leaseWaitOf`, `dormantNotRun`, `dormantUnlisted` (`remote-status.ts:92-170`), `nextCheckOf` (`summary.ts:128-134`), and in the CLI `summaryState` with `SUMMARY_STATE` and `PLANNING_REMOTE` (`src/cli/remote-outage-text.ts:77-79, 123, 411-425`).

The design: the writers also hand over the facts as a value; the daemon stores the value in a row of its own, written with the summary row; the value names the line it describes; a reader uses the value only when its `line` equals the summary row's text, and otherwise reads the line with today's patterns, which move into one function. An older daemon that writes only the line therefore leaves no stale value.

```ts
// src/core/runner-host/remote/summary.ts (types and pure functions only, as today)
export interface RemoteFacts {
  readonly line: string;              // the summary line these facts describe
  readonly remote: string | null;     // what precedes ": <state>" in a lane's line
  readonly state: RemoteState | null;
  readonly reason: string | null;
  readonly nextCheck: { readonly at: string; readonly force: boolean } | null;
  readonly planningRemote: boolean;
  readonly dormant: boolean;
  readonly leaseWait: string | null;  // what leaseWaitOf answers: "local 2/2, lan-1 unreachable"
  readonly noPoolFree: string | null; // what unboundNotRun's second pattern captures
  readonly idleReleased: boolean;
  readonly pool?: string;             // the bound pool, when the writer knows it
}
export function laneFacts(input: SummaryInput): RemoteFacts;      // facts of remoteSummaryLine(input)
export function stackFacts(state: StackState, pools: string, passed: readonly string[]): RemoteFacts;
/** `stored` when it is a facts value whose `line` is `line`; else what the line says. The one reader of summary text. */
export function storedFacts(stored: unknown, line: string): RemoteFacts;
```

A member the code shows to be wrong or missing is the worker's to adjust; say so in the notes.

## W1: row `026-81`. Shape: **slice**. Harder row. Use /worker.

**Outcome.** The summary's facts are written as a value beside the line, and the core's status readers take them from the value; every line and every status output is byte-equal.

**Read.** The background's files whole: `summary.ts`, `remote-status.ts`, `daemon-lane.ts:290-460`, `pool-router.ts:150-320`, `daemon.ts:1085-1110, 1855-1875`. The callers: `src/core/state/header.ts:155-170`, `src/core/status/standing.ts:170-185`, `src/core/status/unknown-files.ts:115-125`, `src/core/commit-side/daemon-store.ts:165-175`, `src/cli/named-listing.ts:95-106`, `src/cli/wait/listing.ts:42`, `src/cli/wait/unbound.ts:28`, `src/cli/retry.ts:192`, `src/cli/retry-unlisted.ts:106`.

**Seam.**
1. `summary.ts`: `RemoteFacts`, `laneFacts`, `stackFacts`, `storedFacts`. `storedFacts(undefined, line)` holds today's patterns (`remoteDormant`'s, `leaseWaitOf`'s, `unboundNotRun`'s second, `NEXT_CHECK`, and the state and planning patterns you copy from `remote-outage-text.ts:77-79`; do not edit that CLI file, row 026-82 does). The dormant line and the idle-release line get a facts builder each beside their line builder (`dormantLine` in `dormant-line.ts`; find `idleReleasedLine`).
2. Writers: a lane's and a stack's `summarize` pass the facts with the line. The summary callback and `say` gain an optional second argument for the summary topic; `sayOf` still skips a line equal to the last one. A stack bound to a remote pool builds its facts from the pool's facts and its own wrapping.
3. Store: `writeRemoteSummary(store, worktreeId, text, facts?)` writes the facts row with the summary row (no facts or an empty text: the facts row is deleted). `readRemoteFacts(store, worktreeId): RemoteFacts | undefined` reads the summary row and the facts row and answers `storedFacts(parsed, line)`; `undefined` when there is no summary line.
4. Readers: `remoteDormant`, `leaseWaitOf`, `unboundNotRun`, `dormantNotRun`, `dormantUnlisted` take `RemoteFacts | undefined` and read members; the callers above pass `readRemoteFacts(...)` where they pass `readRemoteSummary(...)` today. `readRemoteSummary` stays for the callers that print the line.

First edit: a table test in `test/runner-host/remote/summary.test.ts` (additions): for every line shape the two writers can produce (a lane in each `RemoteState`, with and without a reason, a machine, a next disk check with and without the forced form, planning local and remote, a proven time; the dormant line with and without a machine; the idle-release line; each `StackState` kind, with and without passed pools, a bound remote pool wrapping each lane shape), `storedFacts(undefined, line)` deep-equals the facts the builder gives for the same input. It fails because the functions do not exist. Then a store test: after a summary write, `readRemoteFacts(...).line` equals `readRemoteSummary(...)`; after an older writer's `writeRemoteSummary(store, id, otherLine)` with no facts, the reader answers what the new line says, not the old value.

**Rules.**
- The statement budget is the row's main risk. Today `status` reads the summary row and the pool row (`remote-status.ts:85-87`); with `pool` in the facts it may read the summary row and the facts row and skip the pool row when the facts name the pool. Where a caller reads only the summary row today, it now reads two rows: measure with `test/harness/work-per-call.test.ts` after each reader you move, and stop and report if a count rises.
- The daemon writes the two rows in one store call path (`#remoteSummary`); a failed write logs as today. No new write moment: the facts are written exactly when the line is.
- `status --json` does not carry the facts.
- `src/core/scheduler/runner-gate.ts` has its own `remoteDormant()` (the gate's state): it is not a reader of the summary; leave it.
- Leave `src/cli/remote-outage-text.ts`, the lane notes and `laneNoteOutage` alone (row 026-82).

**Owns:** `summary.ts`, `remote-status.ts`, the two `summarize` functions and the summary callback's signature in `daemon-lane.ts` and `pool-router.ts`, `#remoteSummary` and the note routing in `daemon.ts`, the nine callers above, their tests (additions), and a test fake that needs the new optional argument.

**Done when** the regex and prefix reads of the summary line in `remote-status.ts` are gone (`grep -nE '\.test\(summary\)|\.exec\(\s*summary|exec\(summary' src/core/status/remote-status.ts` finds nothing) and live only in `storedFacts`; the table test covers every shape above; the two budget tests pass unchanged; `status --json` is byte-equal in its existing test; these pass with no assertion changed: `timeout 900 pnpm exec vitest run test/runner-host/remote test/status test/delivery/header-dormant.test.ts test/cli/dormant-unlisted.test.ts test/cli/lease-wait-unlisted.test.ts test/cli/named-dormant-selection.test.ts test/cli/named-lease-wait.test.ts test/scheduler/lease-wait-listed.test.ts test/scheduler/lease-wait-router.test.ts test/harness/work-per-call.test.ts test/cli/daemon-writes.test.ts test/cli/remote-outage-diagnostics.test.ts` (give the real path where one differs); lint and typecheck are clean.

## W2: row `026-82`. Shape: **slice**. Use /worker.

**Outcome.** The CLI's outage text reads the facts, and a lane note that says a remote went down carries that as a value; the text printed is byte-equal.

**Read.** `src/cli/remote-outage-text.ts` whole; row 026-81's `RemoteFacts` and `readRemoteFacts`; how a listing note carries `notRun` (`src/core/types/scheduler.ts` `DaemonNote`, `readStatusDaemonNotes` in `remote-status.ts`); the lane's state line (`src/core/runner-host/remote/lane.ts`, `tell` and the `status` option, about `:475-483`).

**Seam.** (1) `summaryState` and its callers (`remote-outage-text.ts:90, 228, 348`) take `RemoteFacts`; `SUMMARY_STATE`, `PLANNING_REMOTE` and the CLI's use of `nextCheckOf` go, since `storedFacts` already reads a line without a value. The wait result that carries the summary line (`wait.result.remote`, `:348`) keeps the line and reads its facts through `storedFacts(undefined, line)` unless the result can carry the value without changing `status --json`. (2) A lane note written when a remote goes down or is refused carries `laneDown?: { remote: string; state: "unreachable" | "refused"; why: string; since: string | null; then: "local" | "not-run" }` beside its text, stored and read back the way `notRun` is on a listing note (through `readStatusDaemonNotes`, not through `src/core/notes.ts`, which must not change); `laneNoteOutage` uses the value and runs its pattern only on a note without one. First edit: cases in `test/cli/remote-outage-diagnostics.test.ts` (additions) where the facts and the note value say an outage that the text alone would not match, failing until the readers use the values.

**The row's one output difference (named here and in the row's Done-when on the board).** Today's pattern cuts a state's reason at the first `)` that a `;` follows: for the line `agent37 box: refused (its tree stayed different at a (x); b.ts); background runs of vitest; ...` it reads the reason `its tree stayed different at a (x`. The value holds the whole reason, so the outage text prints `its tree stayed different at a (x); b.ts`. That is the correction this slice is for (a fact read from text was read wrong); it applies only to a summary written with its value. Add this case to your tests with both readings written out. Any other difference between a value and what the pattern reads from its line is not expected: stop and report it.

**Rules.** The note's text does not change. If carrying `laneDown` needs a change to `src/core/notes.ts` or raises the key-format alarm, leave the lane note as it is, do part (1), and say so; the coordinator decides.

**Owns:** `src/cli/remote-outage-text.ts`, the `laneDown` member and its writer and reader, `test/cli/remote-outage-*.test.ts` and `test/cli/remote-lost-asked.test.ts`, `remote-refused-selection.test.ts`, `proof-dormant-outage.test.ts` (additions).

**Done when** `grep -cE 'SUMMARY_STATE|PLANNING_REMOTE|nextCheckOf' src/cli/*.ts src/cli/**/*.ts` gives 0 for every file; `laneNoteOutage`'s pattern is reached only for a note without the value (a test); the 14 existing tests of `test/cli/remote-outage-diagnostics.test.ts` pass unchanged; `status --json` byte-equal; key-format with no raise; `timeout 900 pnpm exec vitest run test/cli/remote-outage-diagnostics.test.ts test/cli/remote-outage-retry.test.ts test/cli/remote-lost-asked.test.ts test/cli/remote-refused-selection.test.ts test/cli/proof-dormant-outage.test.ts test/status test/harness/work-per-call.test.ts` passes (give the real path where one differs); lint and typecheck are clean.

## Candidate and review

One candidate for both rows, cut after slice 1 has landed. Reviewer: `--backend codex --model gpt-6.1-sol --effort high`, pinned to the candidate's SHA, told to check that every status output and the summary line are byte-equal, that the bridge table covers every line shape the writers produce (a shape it misses is a blocker), that a line written without a value is never read through a stale value, and the statement budgets. Benchmark (`docs/process.md` step 6c): `@scheduler` and `@hooks`, the release the candidate starts from against the candidate, on boat.dev.

## Repair after `reviews/0.1.702.md` (FAIL B1, B2, B3). Shape: **repair**. Use /worker.

This section replaces the seams of W1 and W2 above where they differ: nothing is stored, and the row's "one output difference" is withdrawn.

Coordinator b5be8b17. You start from the candidate `6d9ad33827` (main 0.1.701 plus rows 026-81 and 026-82 and a bundles commit). The base to compare with is the release tag `squeal--v0.1.701`.

### Why

The review of this candidate proved that a stored value of the summary's facts reads differently from the line in several cases: a reason holding `);`, a reason that spans lines (the base pattern then finds no state at all), a reason holding `; planning remote;` (the base flips its planning bit), and a lane note's value that keeps terminal colour codes which the note's text has had stripped. It also proved the patterns still run on a row that has a value. Storing what the writer knows therefore changes what a user reads wherever today's patterns misread the line. That is a product decision for the human (it becomes a proposed row), not part of a restructuring.

### Decision: one reader of the summary line, no stored value

The slice is cut down to this: **every reader takes the remote's facts from one function that reads the summary line, beside the code that writes the line.** Nothing is stored beside the line. Output is byte-equal to the base by construction, with no exception.

### What to do

1. **Remove the stored value and its plumbing.** The `remoteFacts` meta row (`WORKTREE_META_ROWS` in `src/core/types/store.ts`, `remoteFactsMetaKey`, `parseJson`, the `facts` argument of `writeRemoteSummary`), the `facts` argument threaded through `summary`, `say`, `note`, `#remoteSummary`, `PoolContext.summary`, and the `facts` member of `StackState`'s `remote` kind; and the fact builders `laneFacts`, `stackFacts`, `dormantFacts`, `idleReleasedFacts`, `baseFacts`. `remoteSummaryLine`, `stackSummaryLine`, `dormantLine`, `idleReleasedLine` and both `summarize` functions return to their base bodies: take them from `git show squeal--v0.1.701:<path>`.
2. **Remove `laneDown` entirely** (the `LaneDown` type and `DaemonNote.laneDown`, its writer in `lane.ts` `tell`, the forwarding in `daemon-lane.ts` and `daemon.ts`, `storedNoteExtras` and `laneDownOf` in `remote-status.ts`, `omitNoteValues` in `status-json.ts`, and the `remoteFacts` threading through `standing.ts`, `status/snapshot.ts`, `cli/wait/named-types.ts`, `named.ts`, `snapshot.ts`). `laneNoteOutage` takes the note's text and reads it with the base pattern, as on the base.
3. **These files must equal the base exactly after the repair:** `src/core/runner-host/remote/daemon-lane.ts`, `pool-router.ts`, `dormant-line.ts`, `lane.ts`, `src/core/daemon/daemon.ts`, `src/core/types/store.ts`, `src/core/types/scheduler.ts`, `src/cli/status-json.ts`, `src/core/status/standing.ts`, `src/core/status/snapshot.ts`, `src/cli/wait/named-types.ts`, `src/cli/wait/named.ts`, `src/cli/wait/snapshot.ts`. Check each with `git diff squeal--v0.1.701 -- <path>` (empty).
4. **Keep, in `src/core/runner-host/remote/summary.ts`:** the type `RemoteFacts` (members `line`, `remote`, `state`, `reason`, `nextCheck`, `planningRemote`, `dormant`, `leaseWait`, `noPoolFree`, `idleReleased`; no `pool`) and one function `summaryFacts(line: string): RemoteFacts`, the one reader of a summary line. It holds the base's patterns unchanged: the state and planning patterns as `src/cli/remote-outage-text.ts` has them at the base (`SUMMARY_STATE`, `PLANNING_REMOTE`), the dormant, lease-wait and no-pool-free patterns as `src/core/status/remote-status.ts` has them at the base, `NEXT_CHECK` as it is, and the idle-release prefix. It answers for every line exactly what the base's readers answer, misreadings included.
5. **Readers.** In `src/core/status/remote-status.ts`: `readRemoteFacts(store, worktreeId): RemoteFacts | undefined` makes one read of the summary row and answers `summaryFacts(line)`; `remoteOf` reads the summary row and the pool row as on the base (no other read); `remoteDormant`, `leaseWaitOf`, `unboundNotRun`, `dormantNotRun`, `dormantUnlisted` take `RemoteFacts | undefined` and read members; `remoteLines` keeps the base's prefix test (use the shared prefix constant, no pattern). A caller that holds only a line calls `summaryFacts(line)`. In `src/cli/remote-outage-text.ts`: `summaryState` and its callers take `RemoteFacts`; `SUMMARY_STATE`, `PLANNING_REMOTE` and the CLI's use of `nextCheckOf` stay gone; a caller with a line (`s.remote`, `wait.result.remote`) calls `summaryFacts`. The other callers (`state/header.ts`, `status/unknown-files.ts`, `commit-side/daemon-store.ts`, `cli/named-listing.ts`, `cli/wait/listing.ts`, `cli/wait/unbound.ts`, `cli/retry.ts`, `cli/retry-unlisted.ts`) pass facts as they do on the candidate.
6. **Statement counts equal the base everywhere**, also with a remote configured: no reader makes a read the base does not make. `test/harness/work-per-call.test.ts` and `test/cli/daemon-writes.test.ts` pass unchanged.
7. **Tests.** Against the base, the test diff must be additions only (plus merged import lines) in existing files; new test files are yours to reshape. Remove the candidate's tests of the stored value, the staleness cases and `laneDown`. Keep or write: a table in `test/runner-host/remote/summary.test.ts` (additions) that pins `summaryFacts(line)` with the expected facts written out for every line shape the writers produce (each lane state with and without reason, a machine, the next disk check in both forms, planning local and remote, a proven time; the dormant line with and without a machine; the idle-release line; every stack state with and without passed pools; a bound remote pool wrapping a lane line), **and the misreadings pinned as today's behaviour** with a comment naming proposed row 026-93: a reason holding `);` is cut at it; a reason spanning lines gives no state; a reason holding `; planning remote;` under local planning reads planning remote; and any other misreading you find while writing the table. Each reader of `remote-status.ts` gets a case through `summaryFacts`.

### Rules

- No sentence a user or an agent reads changes, byte for byte, with no exception; `status --json` and the named-wait JSON are byte-equal.
- Do not edit `docs/`, `src/core/notes.ts`, or `plugins/` (the committed bundles will not match your source: the coordinator rebuilds them; the bundle tests fail in your tree for that reason alone). Do not run `pnpm run build`.
- Key-format stays green without a raise (`timeout 300 pnpm exec vitest run test/keys/key-format.test.ts`).
- Never run the full suite; a direct run gets explicit paths and a timeout (`timeout 900 pnpm exec vitest run <paths>`). Before you finish, read `squeal status --wait 60000 <changed paths>` once and report what is still pending as pending.
- Finish with `pnpm run lint` and `pnpm run typecheck` clean, and commit on your branch (one or two commits).

### Done when

- `git diff squeal--v0.1.701 --stat -- src` names only: `src/core/runner-host/remote/summary.ts`, `src/core/status/remote-status.ts`, `src/cli/remote-outage-text.ts`, and the eight caller files of step 5 (list what it names; say why for any other).
- `grep -rnE 'SUMMARY_STATE|PLANNING_REMOTE|NEXT_CHECK|waiting for lease: \(|no pool free \\\(' src/core src/cli` finds the patterns in `summary.ts` only; `grep -rn 'laneDown\|remoteFacts\|storedFacts\|RemoteSummaryInput' src` finds nothing.
- `timeout 900 pnpm exec vitest run test/runner-host/remote test/status test/cli/remote-outage-diagnostics.test.ts test/cli/remote-outage-retry.test.ts test/cli/remote-lost-asked.test.ts test/cli/remote-refused-selection.test.ts test/cli/proof-dormant-outage.test.ts test/cli/named-dormant-selection.test.ts test/cli/named-lease-wait.test.ts test/cli/dormant-unlisted.test.ts test/cli/lease-wait-unlisted.test.ts test/delivery/header-dormant.test.ts test/scheduler/lease-wait-listed.test.ts test/scheduler/lease-wait-router.test.ts test/harness/work-per-call.test.ts test/cli/daemon-writes.test.ts test/keys/key-format.test.ts` passes.
- Your last message lists the commits, the commands with their results, the two greps' output, and the files `git diff squeal--v0.1.701 --stat -- src test` names.
