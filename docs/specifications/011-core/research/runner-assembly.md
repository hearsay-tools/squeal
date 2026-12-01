# Runner assembly: the daemon's runners built by one module

Design for the "Runner-set assembly" piece of the architecture recount of 2026-12-01 (`architecture-recount-2026-12-01.md`, task 8e9f68fe). Recounted on main at `938f095ba0` (0.1.710) on 2026-12-01 by coordinator 61e10b47 (lane R). Terms: `GLOSSARY.md` (Runner assembly; Lane, Runner kind, Runner wake), and module, interface, seam, adapter, depth, leverage, locality as in the `codebase-design` skill. Rows 011-480 to 011-483.

Authority: the human, 2026-12-01, to task 8e9f68fe: "Build as before", with the size "one module for the runner assembly inside `Daemon.#run`", the loop, the code and lint passes and the dormant listing's own adapters left as they are. The piece is a restructuring: no daemon log line, note, status text, moment a runner opens or outcome of a failed start changes. The calls below touch only our own code, tests and helpers.

## Problem

`Daemon.#run` (`src/core/daemon/daemon.ts:918-1492`) is 575 lines. Lines 970 to 1271 build every runner the daemon runs with, as statements of one method that write five private fields on the way: the runner gate, Vitest's instances and its three runners, the remote, the process host and the container route, the dormant listing, one runner set per listed kind, the Vitest lanes over the remote, the composite runner with four wrappers, and the opening of runners at start. Nine private methods and two exported functions of the same file exist only for that range. The order of the statements is the only thing that holds six rules, three of which came from a review blocker.

### Recount (2026-12-01, read in source code and counted with git)

| Count | Value |
|---|---|
| `Daemon.#run` | 575 lines (918-1492); the assembly 302 of them (970-1271) |
| `daemon.ts` | 2,104 lines |
| Commits to `daemon.ts` since 2026-11-15 | 58, of them 23 fixes; 27 and 10 inside 970-1271 (`git log -L`) |
| Fields the range writes | 5: `#runner`, `#vitest`, `#remoteLane`, `#listing`, `#reconcileContainers` |
| Private methods only the range calls | 9: `#hostIdleMs`, `#containerWiring`, `#processHost`, `#commitClosures`, `#optimizerOff`, `#remoteSummary`, `#dormantListing`, `#listingOption`, `#adoptRemote`; and the functions `openedAtStart` and `activeContainerProjects` |
| `import(` calls in `#run` | 31: 23 in the first batch (11 of them for the assembly alone), 7 one after another inside the range, 1 for the shared CI reader; the code pass's counter is a 32nd, in a callback |
| Builds of a Vitest runner | 3 (`createRecoveringRunner` at 1017, 1058, 1071); spreads of the shared Vitest options 3 (1006, 1156, 1223) |
| Test files that start a daemon | 72 (29 under `test/daemon`); none can pass a runner in |
| Tests that import from `daemon.ts` anything but `startDaemon` | 1: `test/daemon/start-opens.test.ts` (`openedAtStart`) |
| Words the range writes (notes and log lines) that a test asserts | 1 of about 14: the note on a Vitest below the root (`test/daemon/composite-runner.test.ts:360`) |
| Clock reads in the range | 1 direct (`recordVerifiedMachine(..., this.#now())`, 1131, at a remote connect) and one per note (`#note`); none inside a scheduler step, so `test/scheduler/step-reading.test.ts` sees none of them |

The recount file's numbers hold. One correction: the daemon's `#run` is not in Squeal's list of functions over complexity 20 (`squeal code`), so "back to 20" is not a count of this piece.

### The six order rules, and what holds each today

Checked by a read-only reader who counted a test only when breaking the order would fail one of its assertions (2026-12-01).

| # | Rule | Written at | Held today by |
|---|---|---|---|
| 1 | the runner gate exists before the remote, whose `onBound` calls it, and is told of the remote right after | 973, 1137, 1143 (spec 026 D14.2, D21.3) | nothing. `onBound` is a closure, so no compile error either; `test/daemon/dormant-listing-daemon.test.ts:32` would notice a gate never told of the remote, not a changed order |
| 2 | the daemon holds the remote from the statement after its creation, and an exit that began earlier aborts its acquire at once | 1141, 1928-1931, 1948 (review 0.1.623 B1) | nothing. The repair was checked with a throwaway script (026 `reviews/0.1.623-r2.md`); `test/runner-host/remote/daemon-lane-exit.test.ts` holds the remote's own half, with no daemon |
| 3 | the remote before the listed sets, the Vitest lanes, the listing and the composite | 1144, 1155, 1188, 1217, 1247 | the type check (each takes the remote as a value) |
| 4 | the container route before the listed sets | 1148, 1179 (spec 027 D5; review 0.1.643 B1) | the type check for the value; nothing for its effects (the status row cleared, orphaned containers reaped) |
| 5 | runners open before the coverage writer is made | 989-991, 1261-1291 (spec 015 D8) | nothing; and nothing outside the daemon can tell the two orders apart, since every caller reaches the writer through `this.#coverage?.` and no run happens before the loop |
| 6 | a fresh daemon's Vitest stays closed until the install is there | 1263, 2091 (task 001-113) | nothing at this place. `test/daemon/install-wait.test.ts` starts the daemon through the CLI, which always gives a runner host, so Vitest is hosted and the install is never read here; `start-opens.test.ts` only passes "installed" |

Rule 6 as coded covers Vitest only: with no runner host, the listed kinds' runners open at start whether or not the install is there (2093-2094). That is kept and pinned as it is.

## Decisions (coordinator 61e10b47, 2026-12-01)

Three interfaces were designed in parallel by read-only designers (design-it-twice): the smallest interface, with an abort signal for the exit and one `close`; a live value for the daemon's whole life, with a verb per later use; and one shaped from the tests, with two replaceable parts and a third entry through `DaemonOptions`. All three arrived at the same outline: an entry that returns at once with one value the daemon keeps in one field, and a promise on it that is the only way to the loop's runner, the gate and the coverage provider. They differed on how the exit reaches the remote, on the parts a test may replace, and on whether the module's imports become static.

1. **One synchronous entry, one handle, one promise.** `assembleRunners(host, parts?)` returns a `RunnerAssembly` before anything is built and never throws; the build runs behind it. The daemon keeps the handle in one field in place of five.
   - Why not one value returned at the end, as the piece's first sketch had it: the exit calls the remote's `beginExit` as its first statement, before it waits for the start (rule 2), so the daemon must reach the remote while the build still runs; and when an open fails, the shutdown must close the composite that was built (today `#runner` is set at 1260, before the opens are awaited at 1261).
   - Read in source: nothing else reaches the runners that early. Every request waits for the start (`src/core/daemon/running.ts:44`; `requestRemoteSleep`, `daemon.ts:1652`), and a policy reload comes only from the loop (1388), made after the opens.
2. **Verbs, not members.** The handle offers `beginExit`, `retryVitest`, `sleepRemote`, `reconcileContainers`, `closeRunner` and `idleListing`. Each does what `?.` on the null field does today until its part exists, and takes effect from the statement that writes the field today. The daemon no longer knows which part exists when.
   - Rejected: an `AbortSignal` for the exit (two designs). The remote's `beginExit` would run in an abort listener, where a throw becomes an uncaught exception instead of a rejected exit, and its order against the listing's own abort listeners would be a new rule. A method call in the place of today's method call moves nothing.
   - `closeRunner` and `idleListing` stay two verbs, so the shutdown keeps its two named steps and their log texts (`shutdown: runner.close failed`, `shutdown: dormant listing failed`).
3. **Rule 5 as a type.** The loop's runner, the runner gate, the listing's call and the coverage provider exist only as the value `opened` resolves to, after the opens settled. The coverage writer needs the provider (`skip`), so it cannot be written before the opens. The handle itself has no member that yields them.
4. **Every await stays where it is.** The module statically imports what the first batch loads for the assembly today (it is itself one entry of that batch), and keeps each later `await import(...)` of the range at its place, in its order. Two designers proposed static imports throughout, which would let the build run from the gate to the container route without yielding; each named the cost: seven points at which a stop can begin, and at which the note on a Vitest below the root can be written before the remote's notes, would go. Those are moments. In the shipped bundle each of these awaits is a microtask; in the `tsc` build and under Vitest it is a module load. Nothing is gained for a user by removing them, so the move keeps them.
5. **Tests reach the module directly, through two replaceable parts.** `AssemblyParts` has `vitest` (a Vitest instance in this process; default `createVitestAdapter`, the seam `vitestInstances` already has as its third argument) and `remote` (default `createDaemonRemote`; a fake has five members, and `test/cli/proof-dormant-kit.ts` already builds one). Both have two adapters, production's and a test's, so both are real seams. The listed sets' makers, the container route, the listing, the composite and the install read are not parameters: a fake remote's `wrap` sees each listed runner built, a seeded status row shows the container route ran, and a temporary directory decides the install.
   - No runner option on `DaemonOptions`. It would widen `startDaemon` for 72 files that do not need it, and a daemon given whole runners would exercise none of the six rules. The daemon's own half of rule 2 (the exit's first statement) is pinned through the real remote's existing fixture instead (row 011-481).
6. **Pins first, through `startDaemon` and `openedAtStart`.** Rows 011-480 and 011-481 add tests only and pass on the unchanged source: the module cannot be tested before it exists, so they pin what a daemon shows from outside. The module's own order tests come with the move (row 011-482), each written against the rule it holds. Seventeen candidates of the seven cards were reviewed and eleven failed their first review on a moment no test held.
7. **One function for the three Vitest runners, as its own row after the move.** The three builds differ in five values (the lane, the workers, the words of a failure, whether a recovery is noted, whether the instance closes when idle). Row 011-483 first pins those five per build through the module, then folds the builds into one function and the two spreads of the shared options that the daemon's own instances use into one. The listing's spread stays its own (spec 026 D27: hosts of its own; its notes go to the log).
8. **The nine methods and two functions move with the range.** Each has no caller outside it. `#note` stays in the daemon and comes in through the host with its four arguments, so every call keeps its shape.
9. **Name.** "Runner set" is taken: `src/core/daemon/runner-set.ts` is the live runners of one listed kind. The module is the runner assembly, `src/core/daemon/runner-assembly/`.

## The module

`src/core/daemon/runner-assembly/assemble.ts` is the entry file (types and `assembleRunners`); bodies beside it, no barrel, each file under about 300 lines: `vitest.ts` (instances, the host idle time, the provider and its note, the shared options, the runners, the note on a Vitest below the root, the lanes over the remote), `remote.ts` (the remote's options, its summary rows, adoption), `containers.ts` (the container route, `activeContainerProjects`), `listing.ts` (the dormant listing's wiring), `listed.ts` (the process host, a commit daemon's closures, the listed sets), `opens.ts` (`openedAtStart`, unchanged). `daemon.ts` reaches it through one `import("./runner-assembly/assemble.js")` in `#run`'s first batch and through `import type`.

```ts
/** What the assembly reaches in its daemon: facts read once, functions read at each use. */
export interface AssemblyHost {
  readonly opened: Pick<OpenedDaemon, "root" | "worktreeId" | "store" | "commonDir" | "scratch">;
  readonly options: Pick<DaemonOptions, "runnerHost" | "ownsProcess" | "env" | "hostIdleMs">;
  readonly version: string;
  readonly policy: () => Policy;                       // the live policy
  readonly now: () => EpochMs;
  readonly log: (line: string) => void;
  readonly note: (text: string, stopped?: StoppedProcesses, exitOf?: string, topic?: string) => void;
  readonly exiting: () => boolean;                     // `#exit !== null`, read once, at adoption
  readonly listingExit: AbortSignal;
  readonly children: EscapedChildren;
  readonly atRun: AtRunRequests;
  readonly runGroups: RunRecord;
  readonly trackRuns: (runner: RunnerAdapter) => RunnerAdapter;   // `#idleGc.track`
  readonly commit: Pick<CommitStart, "closures"> | null;
  // The two forward references: null until `#run` makes them, read at each call.
  readonly coverage: () => Pick<CoverageWriter, "collected" | "recordMapped"> | null;
  readonly scheduler: () => Pick<DaemonLoop["scheduler"], "provenObserved" | "requeueUnknown"> | null;
}

/** The two seams a test replaces; the daemon passes none. */
export interface AssemblyParts {
  readonly vitest?: (options: VitestAdapterOptions) => Promise<RunnerAdapter>;
  readonly remote?: (options: DaemonRemoteOptions) => DaemonRemote | null;
}

export interface OpenedRunners {
  /** Spread into `createDaemonLoop`'s options. */
  readonly loop: { readonly runner: RunnerAdapter; readonly runnerGate: RunnerGate;
                   readonly dormantListing?: DormantListingCall };
  /** Squeal's coverage provider, which the coverage writer skips; `null`, none beside the code. */
  readonly provider: AbsolutePath | null;
}

export interface RunnerAssembly {
  /** Settles once every runner that opens at start did; rejects with the build's or an open's error. */
  readonly opened: Promise<OpenedRunners>;
  beginExit(): void;
  retryVitest(): void;
  sleepRemote(): Promise<RemoteSleepOutcome> | undefined;   // undefined: no remote
  reconcileContainers(policy: Policy): void;
  closeRunner(): Promise<void> | undefined;
  idleListing(): Promise<void> | undefined;
}

export function assembleRunners(host: AssemblyHost, parts?: AssemblyParts): RunnerAssembly;
```

Invariants:

- `assembleRunners` returns before its first statement of the build runs past an await, and never throws: an error of the build rejects `opened`, which `#run` awaits inside its `try`, so a failed start still ends in `#startFailed` with the same text.
- A verb acts on its part from the statement that writes the field today: the remote at 1141, the container reconcile at 525, the listing at 1155, the Vitest runner and the composite at 1259-1260. Before that it does nothing and returns `undefined`.
- When the build throws after the remote exists, `beginExit` still reaches the remote and `closeRunner` does nothing. As today, nothing then releases the remote's machine: only the composite's close does (`withRemoteRelease`). Kept, and listed under "Found, not changed".
- When an open rejects (`awaitsInstall` can; `RecoveringRunner.open` cannot), the composite is already held, so the shutdown's `closeRunner` closes it and releases the remote, as today.
- One yield is new and cannot be avoided: `await runners.opened` in `#run` resumes one turn of the microtask queue after the opens settled, where today the stop check follows the opens' own await. No timer, socket or file read can run in that turn. Inside the build no yield is added: every `await` of the sequence is one of today's, and the functions the build calls between them are synchronous (pinned by `test/daemon/runner-assembly/yields.test.ts`).

The call site:

```ts
// #run, after the first batch (which now holds import("./runner-assembly/assemble.js"))
const runners = assembleRunners(this.#assemblyHost());
this.#runners = runners;                                   // one field for five
const { loop: forLoop, provider } = await runners.opened;  // was 970-1270
if (this.#phase === "stopping" || this.#stopRequested) return;
// ... the coverage writer (skip: (path) => path === provider), the passes ...
const loop = createDaemonLoop({ root, worktreeId, store, ...forLoop, /* ... */ });

// #shutdown, first statement:      this.#runners?.beginExit();
// its steps:                       () => this.#runners?.closeRunner()    () => this.#runners?.idleListing()
// #reloadPolicy:                   this.#runners?.reconcileContainers(policy);
// requestFullSuite:                this.#runners?.retryVitest();
// requestRemoteSleep:              (await this.#runners?.sleepRemote()) ?? { kind: "none", reason: "..." }
```

### The rules as code

| # | Mechanism | Test (row 011-482, `test/daemon/runner-assembly/`) |
|---|---|---|
| 1 | one function makes the remote; it takes the gate as an argument, gives `onBound`, and tells the gate of the remote before it returns | the fake remote calls `onBound()` while it is made and nothing throws; a later `onBound()` is heard by a listener on `opened.loop.runnerGate`; `remoteDormant()` follows the fake's dormancy |
| 2 | the same function stores the remote for `beginExit`, then reads `host.exiting()` and calls `beginExit` when it is true, with no await between | with `exiting` true: `beginExit` is recorded before the fake's `wrap` is first called; with it false and a Vitest open held: `assembly.beginExit()` reaches the fake once while `opened` is pending; before the remote exists it does nothing. The daemon's half: row 011-481 |
| 3 | the listing, the listed sets, the Vitest lanes and the composite each take the value only that function returns | the fake's `wrap` sees a node:test runner and Vitest's; `closeRunner()` calls its `release` once; with no remote `opened.loop` has no `dormantListing` |
| 4 | the listed sets take the value only the container route's function returns | a stale container summary seeded in the store reads empty when the fake's `wrap` is first called |
| 5 | the provider, the runner and the gate exist only in `opened`'s value | while a fake Vitest's creation is held, `opened` is unsettled; released, it settles; `// @ts-expect-error` on `assembly.provider` |
| 6 | the opens are made in the module, which reads the gate's `shut("vitest")` before the install | a root with declared dependencies and none installed: the fake Vitest is never created by the time `opened` settles; with an install: once. `start-opens.test.ts` (row 011-480) holds the install read, and that a deferred Vitest never reads it |

## State reads, before and after

Each read keeps its statement order and the awaits around it. The move changes where the code is, not when it runs.

| Moment | Today | After |
|---|---|---|
| the user's `runner.hostIdleMinutes` (`loadUserConfig`) | once, in `#hostIdleMs` (984), after the Vitest instances | the same statement, in `vitest.ts` |
| the coverage provider (`coverageProvider()`), `coverageOn(policy)` and the missing-provider note | 992-995 | the same |
| `runsVitest(root, policy)` | 1016, and again inside each listing (1900) | both kept; the listing's is not replaced by the first answer |
| the manifests below the root (`readVitestBelowRoot`), then the newest note of its topic | started at 1035, before the remote's imports; its note may land before or after the remote's | the same statement, before the same awaits |
| `remote.json` and the rest of the remote's creation | 1088, after three awaited imports | the same, after the same three |
| `#exit !== null` | 1930, the statement after the remote's creation | `host.exiting()`, the same statement |
| the container summary row cleared, consents read, the bundle found, containers reaped | 1148 (`#containerWiring`) | the same statement, in `containers.ts` |
| the remote's stack for the listing (`remoteStackOf`) | 1892, after the listing's four imports | the same |
| each listed kind's projects (the sets build their runners at once) | 1188, after `process-runners.js` is imported | the same |
| the gate's `shut("vitest")`, then `awaitsInstall(root)`, then the opens | 1262-1268 | the same order, in `assemble.ts` |
| the daemon's clock | 1131 (a verified machine) and each note | `host.now`, at the same calls |
| the loop's `dormantListing` option | read from `#listing` at 1383 | carried in `opened`'s value; the listing is not written between the two |

Injected values: `options.env` reaches the remote (1109), `#hostIdleMs`, `consentFor`, `remoteStackOf` and the listing's permit directory exactly as today, through `host.options.env`; `host.now` is the daemon's `#now`, never `Date.now`.

## What stays outside

- The coverage writer, the code and lint passes, the loop, the shared CI reader and the ready steps stay in `#run` (the human's size).
- The dormant listing's own adapters (`src/core/daemon/dormant-listing.ts`): spec 026 D27 wants hosts of its own.
- The gate's and the CI export's runner builders (`src/core/code/gate/runners.ts`, `src/cli/code-gate-runners.ts`, `src/cli/ci-export.ts`): their rules differ from the daemon's on purpose (020 D15; row 020-75).
- `src/core/types/runner-kinds.ts` and `src/core/daemon/process-runners.ts`, which the assembly only calls.
- The always-needed imports inside the range stay awaited one after another (decision 4).

## Tests

- New, tests only, before the move: `test/daemon/start-opens.test.ts` grows the install cases; `test/daemon/assembly-start.test.ts` (a fresh daemon's Vitest, the words of a Vitest that could not start and of one that recovered, the container lines of a daemon whose runner host is no bundle, a stale container summary gone at ready); `test/daemon/static-imports.test.ts` (what `src/cli/main.ts` reaches without an `import()`); `test/daemon/assembly-exit-remote.test.ts` (a stop while the remote's acquire is in flight).
- New with the module: `test/daemon/runner-assembly/` (the table above, with a fake host over a real store).
- Moved: `start-opens.test.ts` imports `openedAtStart` from `runner-assembly/opens.js`. No assertion changes.
- Deleted: none. The 23 files that test assembly parts directly keep their subjects, which do not move.

## Rows

| Row | What | Depends on |
|---|---|---|
| 011-480 | pins of the start's opens, the range's words and what a command loads; tests only | none |
| 011-481 | pin of an exit that reaches the remote during the start; tests only | none |
| 011-482 | the module: the range and its helpers move behind `assembleRunners`; the order tests | 011-480, 011-481 |
| 011-483 | one function for the three Vitest runners and one for their shared options, pinned first | 011-482 |

One candidate, one review. Before the review, the benchmark's `@quick` group paired with the latest release (`docs/process.md` step 6c): `cmd.start.main`, `cmd.status.p95`, `res.daemonRss.max`.

## Counts that must move

| Count | Now | Target |
|---|---|---|
| `Daemon.#run` lines | 575 | at most 290 |
| `daemon.ts` lines | 2,104 | at most 1,650 |
| Fields the assembly writes in `Daemon` | 5 | 1 |
| Private methods of `Daemon` only the assembly calls | 9 | 0 |
| `import(` calls in `#run` | 31 | at most 15 |
| Static imports of `daemon.ts` that load a module (not `import type`) | counted by row 011-480's test | no new one; those only the range used are gone |
| Order rules held by a test or a type | 2 of 6 (types) | 6 of 6 |
| Words of the range a test asserts | 1 | at least 5 |
| `createRecoveringRunner` calls for Vitest in the daemon | 3 | 1 |
| Spreads of the shared Vitest options | 3 | 2 (the daemon's own instances; the listing's) |

## Found, not changed

- A build that throws after the remote exists leaves the remote's machine unreleased: `beginExit` reaches it, and only the composite's close releases. Today's behaviour; a fix changes what a failed start does, so it is the human's to decide.
- Rule 6 covers Vitest only: with no runner host, node:test, pytest and Jest runners open at start before an install (2093-2094). In the shipped daemon every runner is hosted, so the path is reached only by a daemon a test starts.

## Outcome, 2026-12-01

Landed as 0.1.731 at `85c592aecc` (rows 011-480 to 011-483), built by one worker on Neon at high effort in three sittings, reviewed twice: `reviews/0.1.718.md` FAIL on one finding, `reviews/0.1.718-r2.md` PASS.

| Count | Before | After | Target |
|---|---:|---:|---|
| `Daemon.#run` lines | 575 | 255 | at most 290 |
| `daemon.ts` lines | 2,104 | 1,538 | at most 1,650 |
| Fields the assembly writes in `Daemon` | 5 | 1 | 1 |
| Private methods of `Daemon` only the assembly calls | 9 | 0 | 0 |
| `import(` calls in `#run` | 31 | 15 | at most 15 |
| Static imports of `daemon.ts` that load a module | 65 | 56 | no new one |
| Order rules held by a test or a type | 2 of 6 | 6 of 6 | 6 of 6 |
| Words of the range a test asserts | 1 | at least 7 | at least 5 |
| `createRecoveringRunner` calls for Vitest in the daemon | 3 | 1 | 1 |
| Spreads of the shared Vitest options | 3 | 2 | 2 |

The module is seven files and 872 lines; its tests are five files under `test/daemon/runner-assembly/` and four pin files beside them, 30 tests.

Three moments moved in the work and were caught before main, each where no test held it until then:

- The move made two helpers `async` (the remote's creation, the listed sets), which added a turn of the microtask queue after each. Found by the coordinator's read of the diff; pinned by `yields.test.ts`.
- The fold of the three Vitest builds passed the workers of a remote start as a value, so the policy was read before the lane's mark. Found by the first review; pinned by `remote-start-order.test.ts`.
- The pins of rows 011-480 and 011-481 were written first and bit under every mutation named for them; review 0.1.623 B1 (an exit must abort the remote's acquire) has its first committed test on the daemon's side.

What the first row found that the design had assumed otherwise: the runner gate, the recovering runner, the daemon's Vitest options and the Vitest adapter's entry are already loaded by every `squeal` command (through `src/cli/run.ts`, `src/core/status/snapshot.ts` and `src/cli/ci-export.ts`), so "only loaded inside `#run`" held for fewer modules than the recount said. `test/daemon/static-imports.test.ts` pins the ones for which it holds.

The benchmark (row 011-482's notes; `bench/results/2026-12-01-0.1.714-vs-0.1.718-default-AMD-EPYC/` and `2026-12-01-0.1.717-vs-0.1.718-default-AMD-EPYC/`): `squeal status` did not move. In the three-worktree cell the daemon's peak memory and `squeal start` read higher for the candidate in both pairs (medians 370 against 402 MiB and 814 against 990 ms at three runs; 384 against 413 MiB and 497 against 582 ms at five runs against the candidate's own base), with overlapping ranges in the second pair and no difference in the one-worktree cell. Not confirmed, and no mechanism was found in the change; the next weekly run compares 0.1.729 with 0.1.731 or later on every cell.

Not reached, on purpose: the later imports of the range stay awaited one after another inside the module (decision 4); the dormant listing keeps its own adapters and its own spread of the Vitest options.
