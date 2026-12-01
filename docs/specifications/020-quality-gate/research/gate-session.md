# Gate session: one sequence in the core, two entry points

Design for card 4 of the architecture review of 2026-11-30 (`specifications/011-core/research/architecture-review-2026-11-30.md`, task 8e9f68fe). Recounted on main at `0643830d53` (0.1.689) on 2026-11-30 by coordinator ff9429e9 (lane C). Terms: `GLOSSARY.md` (Gate session, Gate event; Keep, Run evidence), and module, interface, seam, adapter, depth, leverage, locality as in the `codebase-design` skill. Rows 020-69 to 020-74.

Authority: the human, 2026-11-30, to task 8e9f68fe: "manage / orchestrate implementing all Strong cards ... land things on my behalf until all Strong cases are improved." The card is a restructuring: no stderr or stdout line, exit code, JSON field, budget or timing rule, kept result or key changes. The calls below touch only our own code, tests and helpers.

## Problem

Two CLI drivers assemble a gate run by hand (read in source code at `0643830d53`):

| Driver | Where | Used by |
|---|---|---|
| `gate` | `src/cli/code-gate.ts:173-264` | `squeal code --base <ref>` |
| `runGateFiles`, `gateFiles` | `src/cli/code-gate-files.ts:160-236` | proof's child only (`src/cli/proof-run.ts:136` `runInChild`, served by `status-at-run-child.ts:95`) |

Each resolves a commit and loads the base policy (`loadBasePolicy`), resolves the scope (`resolveScope`), opens the stored durations (`storedDurations`), builds a `CollectOptions` literal and calls `collectWithStores` (`src/cli/code-gate-stored.ts`), then keeps and closes. The order the pieces must run in is written in comments.

### Recount (2026-11-30)

No commit touched `src/cli/code-gate*.ts` or `src/core/code/gate/` since the review's base `0a6ea3b7bc`. Counted again, by grep and by a read-only inventory:

| Count | Value |
|---|---|
| `CollectOptions` members (`src/core/code/gate/collect.ts`) | 26, of them 14 functions |
| Where the 26 belong | 5 are the driver's ask (`tests`, `budgetSeconds`, `adapters`, `narrow`, `rerun`); 8 are progress (`note`, `output`, `selected`, `estimated`, `ended`, `decided`, `overran`, `teardown`); 2 are test seams (`hostLoad`, `chunkFiles`); 11 the session can find itself (`inputs`, `children`, `prepares`, `excluded`, `scope`, `durations`, `observed`, `stored`, `leftOutStored`, `ran`, `keepLog`) |
| Ordering rules that live in comments | 8, in 7 files (table below) |
| Of those, rules a test would catch if the order were swapped | 7; none for rule 5 (`prepare` after the print: the prepare tests use `toContain`) |
| Tests that look like an order pin and are not | `test/code/gate/collect-prerun.test.ts:130,187,225`: "told" and "run" go into two arrays joined afterwards, so told always reads first |
| Lines the files-only run forwards (`squeal: ...` notes) | pinned by no test: `prove()` defaults to `--json`, which drops them |
| Main store opens per `squeal code --base` run | 3 (`code-gate-durations.ts:42` read-only; `core/code/gate/stored.ts:293-311` read-only; `keep-pass.ts:154` for each write pass), and the run log's (`code-gate-log.ts:133`) |
| Core tests that import `src/cli` for the gate | 3 (`test/code/gate/collect-fixture.ts`: `ADAPTERS`; `narrow-parity.test.ts`: `storedDurations`; `narrow.test.ts`: the argument parser and the report text) |
| First-round review blockers since 2026-11-15 from this assembly | 5 (023 wave-1 B2, wave-11 B1, wave-13 B2, 0.1.598 B1, 026 0.1.625 B1) |

Corrections to the card's text: `status --at --run` no longer reaches the files-only run (it asks the daemons since row 023-40c), so its only caller is proof's child; and the two drivers differ in two moments that are easy to lose, both listed under "The moments".

The eight ordering rules:

| # | Rule | Written at | A test fails if swapped |
|---|---|---|---|
| 1 | the stores and the parts are read before the selection is printed | `collect.ts:287` (review 0.1.432 B2) | yes |
| 2 | what the budget leaves out is decided before the print | `collect.ts:294` (review 0.1.483 B1) | yes |
| 3 | `stored()` tells the keeper what to expect before a run reports (`ran`) | `collect.ts:200`, `stored.ts:181` | yes |
| 4 | the selection is told before the estimate, which leads with the selection's whole projects | `src/cli/code-gate-prerun.ts:123-139` (a `let` shared by two callbacks) | yes |
| 5 | a `prepare` runs after the selection is told | `steps.ts:56` | no |
| 6 | the keep runs after the report is out (D17.5) | `src/cli/code-gate.ts:142,250` | yes |
| 7 | the stores are keyed with the adapters the run opens | `src/cli/code-gate-stored.ts:99-107` | yes |
| 8 | `process.env` is the call's environment for every step | `src/cli/code-gate-files.ts:179` | yes |

## Decisions (coordinator ff9429e9, 2026-11-30)

Three interfaces were designed in parallel by read-only designers (design-it-twice): one entry point that takes the report as a callback and keeps after it; a session walked through typed stages (opened, ran, reported, kept); and two entry points over one sequence, shaped from the two drivers. A fourth reader made the test inventory. All three agreed on: the stream carries data and the CLI words it; the estimate event carries the whole projects, so no driver holds state between two events; `collectWithStores`, the durations reader, the environment hold, the run log keeper and the run timer move to the core; the runner adapters stay a value the CLI gives (the core imports no runner, row 016-36); one read-only open of the main store comes last and alone, because it moves a read.

1. **Two entry points over one sequence.** `gateAtBase(ask, listen, report)` for `squeal code --base` and `gateFilesAt(ask, listen)` for the files-only run, both thin over one internal `runSession`.
   - Why two: the asks differ in kind, not in a flag. The base run has a changed set, a scope with groups, parts, a selection and an estimate, a run log, and keeps after its report. The files-only run has none of those, may not store, holds the environment, and keeps before it returns. One entry point with an ask of two kinds would return a union and hand every driver the other's events.
   - Each entry point has its own closed event union. This is behaviour, not tidiness: a files-only run that registered `selected` would compute the selection summary, which reads closures inside its budget.
   - Rejected: typed stage handles. They make order a type, but a driver sees four objects where it needs one call, a stale handle is still only a runtime error, and the stages a driver could act between are one (the report).
   - Rejected: one entry point that keeps after the report callback. It needs the `--json` child to send its report from inside the callback (`runAsChild` sends after the gate returns today, `src/cli/code-gate-relaunch.ts:177-186`): a moved moment in the path D17.5 protects.
2. **Rule 6 as a type, without moving a moment.** `gateAtBase` calls the driver's `report` itself, after the runs and with everything it needs to evaluate, and only then returns `{ reported, keep }`. A keep exists only once the report callback has returned, so "keep after the report" cannot be written the other way round. The driver still schedules `keep` where it does today (after the child's send), so no moment moves. When `report` throws, the session keeps and then rethrows, as the `finally` of `codeGateCommand` does today.
3. **One ordered stream, checked in one place.** `listen` is called synchronously with events from a closed union. A small `orderedStream` in the session ranks the kinds and throws the first time a ranked kind goes backwards. Rules 4 and 5 are that ranking; rules 1 and 2 are the session's own sequence, with the fit handed to the function that tells the selection, so the print cannot exist without it.
4. **The collector narrows.** `CollectOptions` stops being the kit both drivers assemble: the eight progress callbacks become one `tell`; `stored`, `leftOutStored` and `ran` become one `sources` value that only the store opener builds (rule 3: a `ran` without its `stored` cannot be written); the policy-derived members are found by the session. No file under `src/cli` imports `CollectOptions`.
5. **Pins first, through the commands.** Row 020-69 adds tests only and passes on the unchanged source. This lane's card 3 had 3 of 4 candidates fail a first review on a moment that moved (an order, a second store read, a second clock read), each time where no pin held it.
6. **One read-only open of the main store is the last row, alone.** It merges two opens that happen moments apart and classify a busy or half-created store by different rules. If its pins cannot hold as they are, the row stops and becomes a proposed row for the human.
   - Stopped before dispatch, 2026-12-01 (row 020-74 is now `proposed`). Both opens call the same `readOnlyOrWhy` (`src/core/store/open.ts`), so the two differ only in their moment: the durations reader opens first, the stored lookup a moment later, after the version, the worktree policy and the parts are read. A store that is missing, half-created (schema 0, its creator has not migrated it yet) or locked at one of the two moments and readable at the other gives today a run whose estimate and whose stored results disagree; with one open both follow the first moment. That is a read of state that moves, which this card's reviews treated as a blocker three times (review 0.1.696 and its two re-reviews), and here a command can reach it: a daemon creating or locking the store as the gate starts. So a pin of "a busy and a half-created main store read as today" cannot hold for the window between the two moments, by construction. The count "main store opens per base run" stays 3 and the log's.
7. **Notes stay text.** The core already words its notes (`note(text)`); making them data is another card. They pass through the stream as `note`.

## The module

`src/core/code/gate/session.ts` is the entry file (types and the two entry points); bodies beside it. No barrel. It never imports `src/cli`.

```ts
export interface GateRunners {
  readonly gate: GateAdapters;        // the runs' adapters
  readonly keying: GateKeying;        // `with-stores.ts`: the keying adapters and the observed suffix, the CLI's `GATE_KEYING`
}
export interface BaseAsk {
  readonly root: AbsolutePath; readonly ref: string;
  readonly paths: readonly RelativePath[]; readonly tests: readonly RelativePath[];
  readonly groups: readonly string[]; readonly narrow: boolean;
  readonly parts: readonly NamedPart[];              // read by the CLI before, so its setup errors keep their order
  readonly budgetSeconds: number; readonly rerunStoredFailures: boolean;
  readonly env: () => NodeJS.ProcessEnv;             // a reader: see "Injected values" below
  readonly rerunCommand: () => (seconds: number) => string; // a builder; its words reach the JSON report
  readonly runners: GateRunners; readonly seams?: () => { hostLoad?: () => HostLoad; chunkFiles?: number };
}
export interface FilesAsk {
  readonly root: AbsolutePath; readonly files: readonly RelativePath[]; readonly budgetSeconds: number;
  readonly env?: NodeJS.ProcessEnv; readonly tempDir?: AbsolutePath;
  readonly store: boolean; readonly rerunFailures: boolean;
  readonly hears?: ReadonlySet<FilesEvent["kind"]>;  // the kinds the listener owns; absent, all
  readonly runners: GateRunners; readonly seams?: () => { hostLoad?: () => HostLoad; chunkFiles?: number };
}

export type GateEvent =
  | { kind: "policy-problem"; commit: string; text: string }
  | { kind: "note"; text: string }
  | { kind: "selected"; summary: SelectionSummary; changed: ChangedSet }
  | { kind: "estimated"; estimates: readonly RunEstimate[]; leftSeconds: number; budget: BudgetTold;
      wholeProjects: readonly WholeProject[] }
  | { kind: "prepare-output"; text: string }
  | { kind: "overran"; file: Overrun }
  | { kind: "teardown"; files: readonly RelativePath[] }
  | { kind: "run-ended"; files: readonly { ref: TestFileRef; evidence: TestFileEvidence }[] }
  | { kind: "keep-decided"; so: KeepDecided };
export type BaseEvent = Extract<GateEvent, { kind: "policy-problem" | "note" | "selected" | "estimated" | "prepare-output" | "overran" | "teardown" }>;
export type FilesEvent = Extract<GateEvent, { kind: "policy-problem" | "note" | "prepare-output" | "run-ended" | "keep-decided" }>;

export interface BaseRun {
  readonly changed: ChangedSet; readonly policy: BasePolicy; readonly evidence: Evidence;
  readonly runMs: Partial<Record<GateRunner, number>>; readonly logRetention: LogRetention | null;
}
export type BaseOutcome<R> =
  | { readonly refused: string; readonly usage: boolean }
  | { readonly reported: R; keep(): Promise<void> };
export interface FilesRun {
  readonly evidence: Evidence; readonly kept?: readonly KeptAt[]; readonly notKept?: ReadonlyMap<string, string>;
}

export function gateAtBase<R>(ask: BaseAsk, listen: (e: BaseEvent) => void, report: (run: BaseRun) => R): Promise<BaseOutcome<R>>;
export function gateFilesAt(ask: FilesAsk, listen: (e: FilesEvent) => void): Promise<FilesRun>;
```

Order of events (`note` may come at any point):

```
base:  policy-problem*  [selected]  [estimated]  (prepare-output | overran | teardown)*   then report(run), then the outcome; keep(): note*
files: policy-problem*  (prepare-output | run-ended | keep-decided)*                       then the result (kept inside the call)
```

Corrected 2026-11-30 (row 020-72): `keying` is the whole `GateKeying` value. The first text gave only the adapters' function, and the worker filled the suffix with an empty string. The coordinator first took that for a change of the stores' keys; the worker's pin showed it was not one: the suffix is read only where `--parts` are compared with the gate's environment (`parts-environment.ts`), and a files-only run has no parts, so its keys were the same (the Vitest adapter carries the suffix in its own version). The whole value is passed all the same, so the core holds no made-up keying value when the base run, which does read parts, uses the same type.

Invariants a caller must know:

- `listen` is synchronous and never awaited. A throw from it travels exactly as a throw from the callback it replaces did: swallowed on `run-ended`, as `lanes.ts` does today; inside the collector, the collector's own handling; while a policy problem is told, rethrown. The session adds no handling of its own (corrected 2026-11-30: the first text said "any other throw rejects the run", and row 020-71's first pass built a recorder and an extra keep for it, which the old driver never had).
- `gateAtBase` resolves `refused` for a base ref that does not resolve (usage false), a scope error (usage true), a collector usage error (usage true) and any other collector setup error (usage false), each with today's text; other git errors reject, as today. The stores are closed before a refusal.
- `keep()` is called once, after the report is out; it never throws, and its notes reach `listen`. Until it is called the stores stay open.
- `gateFilesAt` holds `ask.env` as `process.env` from before the base policy is read until after the keep, rejects with today's texts (`runGateFiles: env sets ...`, one call with its own environment at a time), and keeps before it resolves.
- Each entry point emits exactly the events its driver has callbacks for today.

### Where each rule lives

| # | As code |
|---|---|
| 1 | the session's sequence (today's `collect.ts:288` before `:299`), with `sources` supplied by the session, not by a caller |
| 2 | the function that tells the selection takes the fit's result, not a predicate over it |
| 3 | `sources` (the lookup, the left-out lookup and `ran`) is one value only the store opener builds |
| 4 | `estimated` carries `wholeProjects`; `orderedStream` ranks `selected` before `estimated` |
| 5 | `orderedStream` ranks `prepare-output` after `estimated`; a pin holds it (none does today) |
| 6 | `gateAtBase` returns `keep` only after `report` ran; `gateFilesAt` keeps before it resolves |
| 7 | one function opens the adapters and the stores and returns both from one list |
| 8 | `gateFilesAt` wraps the whole sequence, the keep included, in the environment hold; the sequence reads no `process.env` of its own |

### The drivers after

```ts
// squeal code --base (src/cli/code-gate.ts): parse, root, paths, exceptions and parts as today, then
const outcome = await gateAtBase(ask, baseWords(io.stderr, teardowns), (run) => {
  teardowns.tell(run.evidence.testFiles, io.stderr);
  const report = evaluate(run.changed, run.evidence, run.policy, versions(), times(run.runMs), exceptions);
  io.stdout(...); afterVerdict(report.runs, run.logRetention, io, ...);
  return EXIT[report.verdict];
});
if ("refused" in outcome) return fail(outcome.refused, outcome.usage);
afterReport.push(outcome.keep);
return outcome.reported;

// the files-only run (src/cli/code-gate-files.ts)
const run = await gateFilesAt(ask, (e) => {
  if (e.kind === "policy-problem" || e.kind === "note") options.note?.(e.text);
  else if (e.kind === "prepare-output") options.output?.(e.text);
  else record?.(e);                                   // the completion record, today's progressHooks
});
return answerOf(run, budgetSeconds);
```

`baseWords` is a words file (`src/cli/code-gate-told.ts`): one exhaustive switch from a `BaseEvent` to today's stderr text (`preRunText`, `wholeProjectText` with `estimateText`, `overrunText`, the `squeal code: ` prefix).

## The moments (what row 020-69 pins)

For `squeal code --base`, in order: the report fd and the parent pid from the environment; `cwd`; the worktree root; the exceptions file; the parts directories; `mergeBase`; the base policy; print its problems; `changedFunctions`; the scope (a usage error prints and exits here); the durations store opens read-only; the rerun command reads the environment; with `--parts`, the worktree policy for the allowlist, then the unusable-part notes; the worktree policy, the version, the main and code stores open read-only, the merge hold; the budget's clock starts; the temp folder; the worktree policy's problems print; the adapters open, with their notes; the selection; the stored lookup (keys, results, the "stores were not read" note once); the host load; the durations; the fit's clock; print the selection, the closure notes, the whole-project and estimate lines; the runs (prepare output, overruns, run failures, early keep passes); the run log; the left-out lookup; the adapters close; print the read counts; the durations store closes; a setup error prints; the teardown lines; `createdAt`; the status command twice; the report on stdout; the after-verdict lines; the child sends its report; the keep with its lines; the exit code.

For the files-only run: the environment copied; the worktree policy's allowlist compared with it (may throw); the environment held; `mergeBase HEAD` and the base policy; its problems through `note`; the scope (may throw); the durations store opens; with `store` off the runs alone; otherwise the stores open, the runs as above without selection, estimate, overruns, teardown or log, with `run-ended` and `keep-decided` writing the completion record; the read count; the keep with its notes; the kept and not-kept sets; the durations store closes; the environment restored.

Two differences between the drivers the pins must hold: the base run closes the durations store before its report and the files-only run after its keep; the base run reads an environment object it is given and never swaps `process.env`, the files-only run swaps it.

### Injected values (added 2026-12-01, after review 0.1.696 failed twice)

A read of a value the caller injects is a moment too, not only a read of the process. The 0.1.694 base driver took `io.env ?? process.env` after the base policy was read and the durations store opened; the first build of row 020-71 took it while it built the ask, before the session ran. A caller that changes the environment in between (the review's probe did so from the first policy warning) got another rerun command in stderr and in `budget.rerun.command`. The first repair moved the command's build and left the reference early; the re-review proved that half too. So the ask carries readers the session calls at the old place, and the pins log every such read in the ordered log.

Every read, in both drivers, at 0.1.694 and in the candidate (taken from a run of the pins on each):

| Value | 0.1.694 | Candidate | Pin |
|---|---|---|---|
| `io.cwd` (base) | first, before the worktree root | the same | `code-gate-moments.test.ts`, "the injected values" |
| `io.env` for the stores (base) | after the base policy's problems print and the durations store opens; never on a refusal before | `BaseAsk.env()`, called by the session at that place | the same pin; "a scope usage error: takes the working directory and nothing else" |
| `io.env` for the rerun command, then the session marker in it (base) | next, as the collector's options are built | `BaseAsk.rerunCommand()`, called there | the same two pins |
| `io.hostLoad`, `io.chunkFiles` (base) | last of the collector's options, before the adapters open | `BaseAsk.seams()`, called there (the first build read them with the ask) | the same two pins |
| `io.now` (base) | at the report, after the adapters close | the same | "the injected values" |
| `io.env` for the report's two commands (base) | before the report's first line, and after its last | the same | "the injected values" |
| `io.stderr` (base) | read at each note, policy problem and overrun line; taken once, as the options are built, for the selection, the estimate and a `prepare`'s output | read at each line for every kind (the first build took it once, before the session) | none: a difference only if the caller replaces `io.stderr` between the options and one of those three prints |
| the call's `env`, `tempDir` (files) | copied first, before the policy's allowlist is read | the same | `code-gate-files-moments.test.ts`, "the call's environment and seams" |
| the call's `hostLoad`, `chunkFiles` (files) | among the collector's options, after the checkout's policy is read | `FilesAsk.seams()`, called there (the first build read them before the environment hold) | the same pin |
| the call's `root`, `files`, `budgetSeconds`, `adapters`, `store`, `rerunFailures`, `note`, `output`, `progress` (files) | read as the old body reached each | read once, when the call starts | none: plain arguments of one call; no state of the process or the host stands behind them |

The rule for briefs (process step 6, "what a first review catches"): a row that moves a driver lists every read of an injected value (`io.env`, `io.cwd`, `io.now`, a seam that stands for host state) as its own moment, beside the reads of the stores, the clock and the process, and its pin logs each one.

## Tests: replace, don't layer

- New, row 020-69: `test/cli/code-gate-moments.test.ts` (one log, through `codeGateCommand`: every stderr line, each fake-adapter call, the report, the keep, in order, for a plain run, parts with an unusable part, a stores hit, a `prepare`, an overrun, a policy problem, a scope error, a setup error); `test/cli/code-gate-files-moments.test.ts` (through `runGateFiles`: the notes, the record writes and the adapter calls, each with the `process.env` it saw, with `store` on and off); the three cases of `collect-prerun.test.ts` that mean to pin "told before the run" rewritten onto one shared log; a pin of rule 5.
- New, later rows: `test/code/gate/session-events.test.ts` (the kinds and their order for both entry points; a ranked kind out of order throws); `@ts-expect-error` rows for an event the other entry point owns.
- Moved: `test/code/gate/narrow-parity.test.ts` reads the durations from the core; `narrow.test.ts`, which tests the CLI's parser and words, moves to `test/cli/`; `collect-fixture.ts` takes its adapters from where the CLI's table lives after row 020-70.
- Deleted once the session's tests cover them, each named in the row's notes: the cases of `test/cli/code-gate-prerun-text.test.ts` that call `preRunOptions`.
- Stay, unchanged: every test through `codeGateCommand`, `code()`, `gate()`, the real CLI, `prove()` and `runGateFiles`. A row that must edit one reports it before the edit.

## Counts that must move

| Count | Now | Target | Row |
|---|---|---|---|
| Ordering rules held only by a comment | 8 (1 with no test) | 0: each is structure or a named pin | 020-69 (pins), 020-73 (structure) |
| `CollectOptions` members; functions among them | 26; 14 | at most 17; at most 6 | 020-73 |
| Files under `src/cli` that import `CollectOptions` or call `collectWithStores`, `loadBasePolicy`, `resolveScope`, `storedDurations` for a gate run | 2 drivers (`code-gate.ts`, `code-gate-files.ts`) | 0 | 020-71, 020-72 |
| `src/cli/code-gate-stored.ts`, `code-gate-durations.ts`, `code-gate-files-env.ts` | 3 files | moved to the core; the CLI keeps only the runners' table | 020-70 |
| Driver state shared between two callbacks (`let whole`, `code-gate-prerun.ts`) | 1 | 0 | 020-73 |
| Core tests that import `src/cli` for the gate | 3 | 0 | 020-70 |
| Main store opens per base run | 3, and the log's | unchanged: row 020-74 is `proposed`, not built (decision 6) | 020-74 |
| Order pins that do not pin; rules with no pin | 3 cases; rule 5 | 0; 0 | 020-69 |

## Not in scope

- The keep cluster behind `Keeper` (`keep*.ts`), `ci/reuse.ts`, `scheduler/daemon-keying.ts`, `ci/parts.ts`, `gate/evaluate.ts`, `gate/report.ts`: called, not changed.
- The relaunch of `--json` (`code-gate-relaunch.ts`, `runAsChild`) and the moment the child sends its report.
- Notes as data.
- `status-at-call-run.ts:224` and `status-at-next.ts:66`, which open the durations for an estimate without a gate run: their import line moves, nothing else.
- Any key, store format or report field.

## Rows (spec 020; approved: the human, 2026-11-30, task 8e9f68fe: implement all Strong cards)

1. **020-69, pins: both drivers' order.** Tests only; no file under `src/` changes. Done when: the two moments files hold, as one ordered log each, the lines and calls listed under "The moments" for the cases named under "Tests"; the three `collect-prerun.test.ts` cases use one shared log and fail when the order is swapped (shown once by swapping it locally, then restored); rule 5 has a pin; every new test passes on the unchanged source three times in a row.
2. **020-70, the gate's pieces move to the core.** After 020-69. A move: `collectWithStores` and `storedFiles` (taking the keying adapters as a parameter), the durations reader, the environment hold, the run log keeper and the run timer go under `src/core/code/gate/`; the CLI keeps the runners' table. Done when: `code-gate-stored.ts`, `code-gate-durations.ts` and `code-gate-files-env.ts` are gone from `src/cli`; the moved bodies are identical but for import paths and the one parameter; no test under `test/code/gate` imports `src/cli`; the pins and every gate test pass with import lines changed only.
3. **020-71, `squeal code --base` on `gateAtBase`.** After 020-70. Done when: `session.ts` holds the types and `gateAtBase`; `gate()` in `code-gate.ts` makes one call and words the stream through `code-gate-told.ts`; `code-gate.ts` calls none of `collectWithStores`, `loadBasePolicy`, `resolveScope`, `storedDurations`; `keep` is returned only after `report` ran; `test/code/gate/session-events.test.ts` pins the base entry's events and order; the pins and every `code-gate-*` test pass unchanged.
4. **020-72, the files-only run on `gateFilesAt`.** After 020-70; beside 020-71 (no shared driver file). Done when: `runGateFiles` makes one call; the environment hold wraps the sequence and the keep; `code-gate-files.ts` calls none of the four functions above; the files entry's events and order are pinned; the files pins, `code-gate-files*.test.ts` and the proof tests that reach a run pass unchanged.
5. **020-73, one sequence and a narrower collector.** After 020-71 and 020-72. Done when: both entry points run one `runSession`; `CollectOptions` has at most 17 members, one `tell` and one `sources` among them, and no file under `src/cli` imports it; `orderedStream` throws on a ranked kind out of order, with a test; `estimated` carries `wholeProjects` and `preRunOptions` and `estimateOptions` are gone; the selection is told from the fit's result; every pin passes unchanged.
6. **020-74, one read-only open of the main store.** After 020-73; its own candidate. Done when: the durations, the observed sets, the lookup and the left-out lookup share one read-only handle opened at today's first open; three pins pass on the old code and the new (the code store at another schema with the main store readable still names stored durations; a missing main store is created by the keeper; `store` off still reads durations); a busy and a half-created main store read as today. If a pin cannot hold, the row stops and becomes a proposed row.

## Process

- Workers: `--backend antigravity --model gemini-4-neon --effort high`, `/worker`. Reviewers: `--backend codex --model gpt-6.1-sol --effort high`, pinned to the candidate's SHA, told to compare both commands' output and moments before and after with their own probe, and to check the counts.
- Candidates: 020-69 with 020-70; 020-71 with 020-72; 020-73; 020-74. No benchmark is owed: the daemon, store format, scheduler, hooks and delivery do not change (020-74 changes when the gate opens a store it already opens; its pins are its evidence).
- Lanes: no other lane works in these files. Row 020-70 changes import lines in `src/cli/status-at-call-run.ts`, `status-at-next.ts`, `status-at.ts`, `status-at-commit-run.ts` and `proof.ts`; it starts after card 3's last candidate has landed.
