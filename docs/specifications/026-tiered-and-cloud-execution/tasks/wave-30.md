# Spec 026 Wave 30: card 1, slice 3: fallback in one place (rows `026-83`, `026-84`)

Card 1 of the architecture review of 2026-11-30 (`specifications/011-core/research/architecture-review-2026-11-30.md`). Approved: the human, 2026-11-30, task 8e9f68fe (implement all Strong cards). The contract is `research/run-placement.md` (decisions 1 to 4, "The interface", slice 3): read it whole before any edit. Coordinator b5be8b17. The rows run one after the other, one worker each: W2 starts from W1's integrated commit. One candidate holds both.

Rules for every worker:

- You are new to this repository. Read `CLAUDE.md`, `docs/styleguide.md`, `GLOSSARY.md` ("Run placement", "Run host", "Not-run reason") and the design file first. Then read `src/core/runner-host/remote/lane.ts` whole before you edit it.
- This is a restructuring with no output difference at all: no sentence, log line, note, report, exit code or permit count changes.
- **No promise hop moves.** A reviewer will count the awaits between a remote outcome and what follows it, with probes that substitute the old source. Where today's code awaits a function's promise, the new code awaits the same promise, passed by reference: never wrap a call in a new `async` function or arrow, never add `await` or `.then`, never turn a synchronous call into an asynchronous one. Where today's code awaits only in one branch, the port answers `Promise | null` and the caller awaits only the promise. The order of synchronous statements (counters, `tell()`, log lines, reads of `options.whenLost`) stays as it is; in particular `options.whenLost` is read at each use, after the pool's answer where it is read after it today.
- Change no existing test assertion, delete no existing test and edit no existing test file. The 44 test files that run the real lane (`test/runner-host/remote/lane*.test.ts`, `pool-router*.test.ts`, `daemon-lane*.test.ts`, `test/scheduler/remote-lost*.test.ts`, `remote-permits.test.ts`, `test/e2e/remote-lane.test.ts`, `test/daemon/runner-traits-chain.test.ts` and the rest of `test/runner-host/remote/`) are the pin: they pass unchanged.
- Do not edit `docs/`. Do not run `pnpm run build` and do not commit `plugins/*/dist`. Key-format stays green without a raise (`timeout 300 pnpm exec vitest run test/keys/key-format.test.ts`); if it fails, stop and tell the coordinator which line it names.
- Tests: Squeal runs the affected tests in the background as you edit. Before you finish, read `squeal status --wait 60000 <changed paths>` once and report what is still pending as pending. Never run the full suite (no bare `pnpm test`, no `vitest run` without paths, no `squeal run --all`). A direct run gets explicit paths and a timeout: `timeout 900 pnpm exec vitest run <paths>`.
- Finish with `pnpm run lint` and `pnpm run typecheck`, both clean, and commit on your branch. Your last message lists: the commits, the commands you ran with their results, the counts your row names (give the `grep` you used), each decision the brief did not settle, and each type you changed.
- No test reads the real home directory or reaches a real remote machine.

## The code today (`lane.ts`, line numbers at 0.1.701)

Inside `withRemoteLane`:

- `runHere` (`:1033`): a run here in a named log directory; takes the local permits back (`permits.back`) when the run gave them away; sets `opened`.
- `runDirect` (`:1050`): a run that never goes remote.
- `instead` (`:1065`): what the policy does with a tier the remote cannot take: asks the pool (`options.poolFull`), then reads `options.whenLost`; `local` runs here; else counts the files not run (`leftNotRun`), tells status (`tell`), and builds the not-run report (full pool, refused with the lane's `why`, or unreachable).
- `remoteTier` (`:1090`): counts the run (`remoteRuns`), waits for a host (`ready`), runs there (`remoteRun`), reconnects once (`droppedOnce`, `reconnectOnce`), then dispatches on the outcome: `null` to `instead`, `partial` to `kept`, `refused` to `instead`, `cancelled` returned, `lost` to `lostTier`, else `kept`.
- `lostTier` (`:1164`): a lost attempt: under `local` and not cancelled, `instead`; under `not-run`, counted and told; the lost report stands.
- `kept` (`:1181`): a proven remote report: resets the counters, applies the guard (`route.guard`), hands on coverage records, runs here the guard's files (and the refused ones under `local`), merges, and under `not-run` adds the refused files' reason (`withRemoteRefused`).
- the returned adapter's `run` (`:1378-1404`): refreshes the repository, waits or starts a connect before the split, splits the files (`route.split`), and runs the here part, the there part or both, merged.

## W1: row `026-83`. Shape: **slice** (a regroup in place). Use /worker.

**Outcome.** The decision code above (`instead`, `lostTier`, `kept`, the dispatch at the end of `remoteTier`, and the adapter's `run`) reads the lane's state only through three objects built once in `withRemoteLane`; nothing else changes.

**Seam.** Three literals, defined after the functions they refer to:

```ts
/** This machine, as the decisions see it. */
const local = {            // name it so it does not clash with the existing `here` adapter
  direct: runDirect,       // by reference
  run: runHere,            // by reference: the only `permits.back`
};
/** The remote, as the decisions see it. */
const there = {
  refresh: refreshRepository,                       // by reference
  /** What `run` awaits before its split; `null`: nothing. */
  beforeSplit: (run: RunOptions): Promise<unknown> | null => ...,   // today's `:1380-1389`, not async
  /** Ready, run, reconnect once: today's chain in `remoteTier` up to its `.finally`; not async. */
  run: (files, run): Promise<RemoteOutcome | null> => ...,
  /** The reason a reachable remote refused, from the lane's state; `null`: not refused. */
  refusal: (): string | null => (state.kind === "down" && state.refused ? why : null),
  /** A proven report was kept: the counters reset. */
  kept: (): void => { failures = 0; notRun = 0; },
  /** `count` files left not run, and status told. */
  leftNotRun: (count: number): void => { leftNotRun(count); tell(); },
};
/** The fallback policy, read at each use (D20.8). */
const policy = {
  whenLost: (): WhenLost => options.whenLost,
  full: options.poolFull,                           // the option itself, or undefined
};
```

The names and exact members are yours to adjust to the code; the rule is that after the row the five pieces of decision code name none of `state`, `why`, `failures`, `notRun`, `remoteRuns`, `opened`, `closed` or `options.` (they use `target`, `route`, `local`, `there`, `policy`, a `log` function, a `coverage` function, and the pure helpers `merge`, `deferredTo`, `withoutFiles`, `recordsWithout` and the not-placed builders). `remoteRuns++`, `activity()`, `ready`, `remoteRun`, `droppedOnce` and `reconnectOnce` stay where they are, inside what becomes `there.run`; `remoteTier` keeps only `const report = await there.run(testFiles, run)` and the dispatch.

First edit: none in tests. This row adds no test and changes none; the real-lane files are its proof. Before you edit, write down (in your notes, not in the repository) for each `await` in the five pieces which promise it awaits; after the edit each awaits the same promise.

**Rules.**
- `instead` reads the policy after the pool's answer, as today: `const full = ...await policy.full()...; if (policy.whenLost() === "local") ...`.
- In `kept`, `there.kept()` runs first, where `failures = 0; notRun = 0;` run today; `there.leftNotRun(n)` runs where `leftNotRun(n); tell();` run today.
- In `run`, the split still happens after the optional wait; `there.beforeSplit(run)` is called exactly once and awaited only when it answers a promise.
- `lostTier` stays synchronous (it returns a report or `instead`'s promise).

**Owns:** `src/core/runner-host/remote/lane.ts` only.

**Done when** `instead`, `lostTier`, `kept`, the dispatch of `remoteTier` and the adapter's `run` name none of the identifiers above (show the `grep` over the function bodies); `git diff --stat` names `lane.ts` alone; `timeout 900 pnpm exec vitest run test/runner-host/remote test/scheduler/remote-lost.test.ts test/scheduler/remote-lost-request.test.ts test/scheduler/remote-permits.test.ts test/daemon/runner-traits-chain.test.ts` passes; lint and typecheck are clean.

## W2: row `026-84`. Shape: **slice** (a move). Harder row. Use /worker.

**Outcome.** The decision code is one module on the scheduler's side with a table test at its own interface; the lane builds it and hands it the two sides.

**Seam.** New `src/core/types/placement.ts` (types only: the local side, the remote side with `RemoteOutcome`, the policy, the ports) and `src/core/scheduler/placement/placement.ts`:

```ts
export function createRunPlacement(ports: PlacementPorts): {
  /** `RunnerAdapter["run"]` of a lane: routed, run there, brought back here, or left not run. */
  run(files: readonly TestFileRef[], run: RunOptions): Promise<RunReport>;
};
```

`instead`, `lostTier`, `kept`, `remoteTier`'s dispatch and the adapter's `run` body move there as W1 left them, statement for statement; `lane.ts` builds the placement once from its three literals, `target`, `route` (`split` and `guard`), the coverage hand-on and `options.log`, and its adapter's `run` is `placement.run`. The module imports types, `src/core/not-run.ts`, `not-placed.ts`, and the pure helpers it needs (`merge` from `daemon/composite-runner.ts` if the import boundaries allow it, else handed in as a port: check `test/runners/boundaries.test.ts` and any import-boundary test first, and say what you chose); it imports nothing from `runner-host/`. `WhenLost` is declared in `runner-host/remote/settings.ts`, a file another lane is editing: do not move or edit it; `types/placement.ts` writes the policy's two values out (`"local" | "not-run"`, as `src/core/types/not-run.ts` does). `RemoteOutcome` and the helpers `deferredTo`, `withoutFiles`, `recordsWithout` move with their users or are handed in; a helper the lane still uses stays exported from one place only.

First edit: `test/scheduler/placement/placement.test.ts`, a table over two fake sides, failing because the module does not exist. One named row per rule, each asserting which files ran here and in which log directory, the report (the not-run reason included), the count handed to `leftNotRun`, whether `kept()` ran, and the coverage handed on:

| Row | Remote outcome | Policy and state | Expected |
|---|---|---|---|
| `not-this-tier` | (none: the route sends nothing there) | any | `local.direct` |
| `all-there-ran` | a report | any | kept; the report |
| `mixed-first` | route splits | any | here part in `repository`, then the there part; merged `[here, remote]` |
| `mixed-stopped` | route splits; the run's `stop` aborted after the here part | any | the here report alone |
| `mixed-setup-failed` | route splits; the here part has a `startupFailure` | any | the here report with the there files deferred |
| `unavailable-local` | `null` | `local`, pool not full | runs here in `here` |
| `unavailable-full` | `null` | `not-run`, pool full | `pool-full` report; counted |
| `unavailable-refused` | `null` | `not-run`, `refusal()` a reason | `remote-refused` report; counted |
| `unavailable-unreachable` | `null` | `not-run`, no refusal | `remote-unreachable` report; counted |
| `refused` | `{ refused }` | `local` / `not-run` | here / `remote-refused` with that reason; the pool is not asked |
| `cancelled` | `{ cancelled }` | any | that report |
| `lost-local` | `{ lost }` | `local`, not cancelled | as `unavailable-*` (the pool is asked: K11 when it is full) |
| `lost-local-cancelled` | `{ lost }` | `local`, the run cancelled | the lost report; not counted |
| `lost-not-run` | `{ lost }` | `not-run` | the lost report; counted |
| `kept-guard` | a report with guard files | any | guard files run here in `here`; merged `[remote, here]`; coverage without them |
| `kept-setup-failed` | a report with `startupFailure` | any | that report with guard and refused files deferred |
| `kept-refused-local` | `{ partial, refused, files }` | `local` | refused files run here; merged |
| `kept-refused-not-run` | `{ partial, refused, files }` | `not-run` | the report with `remote-refused` added; counted |
| `policy-read-after-pool` | `null` | the policy changes while the pool answers | the later policy decides |

Each row must fail when its rule is changed: for each, say in your notes which one-line change of `placement.ts` you tried and that the row failed.

**Rules.** The move adds no hop: `placement.run` is the old adapter `run` body; the lane passes its literals by reference. No rule stays behind in `lane.ts`: after the row `lane.ts` compares `options.whenLost` only where it words the lane's state line and where it decides to wait for a connect (`there.run`, `there.beforeSplit`), and where `droppedOnce` and `lostReport` read it (rows 026-85 and later); say which comparisons remain and why.

**Owns:** the two new source files, the new test, `lane.ts`.

**Done when** `grep -c 'whenLost ===' src/core/runner-host/remote/lane.ts` is at most 5, each named in your notes (10 at 0.1.700; the design's target of at most 1 is reached after row 026-85 and the remote host's own waits are counted there); `instead`, `lostTier` and `kept` are gone from `lane.ts`; the table has every row above and each fails under its mutation; no existing test file changed (`git diff --stat` shows none under `test/` but the new file); the real-lane set of W1 passes with `test/scheduler/placement`; key-format with no raise; lint and typecheck are clean.

## W3: row `026-85`. Shape: **slice** (small). Use /worker.

Added 2026-12-01: slice 4's one row rides in this candidate, since it is small and edits the same two places.

**Outcome.** The limits of the three "run it there again" rules are one table beside the placement, and the remote adapter's loops read it; the loops themselves do not move.

**Read.** `research/run-placement.md`, decision 2 and slice 4. In `src/core/runner-host/remote/lane.ts`: the proof retry's loop (`remoteRun`, `let counted = 0; do { ... } while (remaining.length > 0 && counted < 2)`), the late-grant loop (`admittedRun`, `for (let late = 1; ; late++)` with `if (late >= LATE_RUNS)` and the constant `LATE_RUNS = 3` near the top of the file, also used in the message `... went back before the run came, ${LATE_RUNS} times`), and the one reconnect (`droppedOnce`, `reconnectOnce`, called once per tier from `there.run`).

**Seam.** New `src/core/scheduler/placement/retry.ts` (it imports nothing from `runner-host/`):

```ts
/** How many times a tier may run there for each cause before the cause stands. */
export const RETRY = { differs: 2, late: 3, dropped: 1 } as const;
/** May a tier run there again for `cause` after `done` tries of it? */
export function again(cause: keyof typeof RETRY, done: number): boolean { return done < RETRY[cause]; }
```

`lane.ts`: `counted < 2` becomes `again("differs", counted)`; `late >= LATE_RUNS` becomes `!again("late", late)`; the message takes `RETRY.late`; `LATE_RUNS` goes; `droppedOnce` gains `again("dropped", 0) &&` as its first condition, so setting the limit to 0 stops the reconnect. First edit: `test/scheduler/placement/retry.test.ts`, the table's three values and `again` at each boundary, failing because the module does not exist.

**Rules.** No loop, await, statement order or message changes: each edit replaces one expression by an equal one. No existing test changes.

**Owns:** the new file and its test, the three expressions and the constant in `lane.ts`.

**Done when** `grep -c 'LATE_RUNS' src/core/runner-host/remote/lane.ts` is 0 and `grep -c 'counted < 2' src/core/runner-host/remote/lane.ts` is 0; for each of the three limits, your notes name one existing test file that fails when `RETRY`'s value is set to 0 (try it, restore it); `timeout 900 pnpm exec vitest run test/runner-host/remote test/scheduler/placement test/scheduler/remote-lost.test.ts test/scheduler/remote-permits.test.ts` passes; lint and typecheck are clean.

## Candidate and review

One candidate for the three rows, cut after slice 2 has landed. Reviewer: `--backend codex --model gpt-6.1-sol --effort high`, pinned to the candidate's SHA, told to read row 026-84 as a move against row 026-83's result, to probe the order of a remote outcome and its fallback against the base with the base's source substituted (hops, the policy read after the pool's answer, `remoteRuns` spanning the reconnect), to mutate each table row, and to confirm no real-lane test file changed. Benchmark (`docs/process.md` step 6c): `@scheduler`, the release the candidate starts from against the candidate, on boat.dev.
