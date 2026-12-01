# Wave 142 (row 011-482): the runner assembly module. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 61e10b47, lane R). Design: `research/runner-assembly.md`. Read all of it; "The module", "The rules as code" and "State reads, before and after" are your contract. Term: `GLOSSARY.md`, "Runner assembly".

Shape: slice, a restructuring. Nothing a user or agent sees changes: no log line, note, status text, moment a runner opens, or outcome of a failed start. You move code; you do not improve it. Where the code today looks odd, it moves as it is.

## What you own

- New: `src/core/daemon/runner-assembly/` (`assemble.ts` is the entry; bodies beside it as the design names them: `vitest.ts`, `remote.ts`, `containers.ts`, `listing.ts`, `listed.ts`, `opens.ts`; no barrel file; each file under about 300 lines).
- `src/core/daemon/daemon.ts`.
- New: `test/daemon/runner-assembly/` (the order tests and their fake host).
- Two existing tests, one kind of edit each: `test/daemon/start-opens.test.ts` (only the import path of `openedAtStart`, now `../../src/core/daemon/runner-assembly/opens.js`); `test/daemon/static-imports.test.ts` (only removals from `DAEMON_STATIC_IMPORTS`; no entry is added and `UNREACHED_FROM_MAIN` is not edited).

Leave alone: `src/core/daemon/process-runners.ts`, `dormant-listing.ts`, `dormant-listing-wiring.ts`, `runner.ts`, `composite-runner.ts`, `src/core/types/runner-kinds.ts`, `src/core/runner-host/**`, `src/core/code/gate/**`, `src/cli/**`, every other test, `docs/`, `plugins/`, `package.json`. Do not run `pnpm run build`.

## The move

Source: `daemon.ts` lines 970 to 1271 of `Daemon.#run`; the private methods `#hostIdleMs`, `#containerWiring`, `#processHost`, `#commitClosures`, `#optimizerOff`, `#remoteSummary`, `#dormantListing`, `#listingOption`, `#adoptRemote`; the functions `openedAtStart` and `activeContainerProjects`. `#note` stays in the daemon.

1. First edit: write the types of the design's "The module" into `runner-assembly/assemble.ts` exactly (`AssemblyHost`, `AssemblyParts`, `OpenedRunners`, `RunnerAssembly`, `assembleRunners`). `import type` from `daemon.ts` is allowed (`DaemonOptions`); no value import from `daemon.ts`.
2. `assembleRunners(host, parts = {})` returns the handle at once and never throws. Inside, one `async` build function holds the statements of 970 to 1270 in today's order; its promise is `opened`. A throw of the build rejects `opened`.
3. The handle's verbs read slots the build writes. Each slot is written at the statement that writes the field today, not earlier and not later:
   - the remote: where `this.#adoptRemote(remote)` is (1141). The same function then reads `host.exiting()` and, when true, calls `remote?.beginExit()`, as `#adoptRemote` does. Then `runnerGate.attachRemote(remote)`. No await between creating the remote and these three.
   - the container reconcile: where `this.#reconcileContainers = ...` is (525). Until then it does nothing.
   - the listing: where `this.#listing = await ...` is (1155).
   - the Vitest runner, then the composite: where 1259 and 1260 are, before the opens are read.
   - Verbs: `beginExit()` is `remote?.beginExit()`; `retryVitest()` is `vitest?.retry()`; `sleepRemote()` returns `remote?.sleepRemote()`; `reconcileContainers(policy)` calls the slot; `closeRunner()` returns `runner?.close()`; `idleListing()` returns `listing?.idle()`.
4. `opened` resolves, after the `Promise.all` of 1261-1270 settled, to `{ loop: { runner, runnerGate, ...listingOption }, provider }`, where `listingOption` is what `#listingOption()` returns today.
5. `parts.vitest ?? createVitestAdapter` goes where `createVitestAdapter` is passed to `vitestInstances` (980). `parts.remote ?? createDaemonRemote` goes where `createDaemonRemote` is called (1088). Nothing else is a parameter.

### Imports: every await stays

- The eleven modules the first batch of `#run` loads for the range alone become static imports of the module's files: `runners/vitest/index.js`, `runners/vitest/version.js`, `runners/vitest/traits.js`, `./node-test-runners.js`, `./pytest-runners.js`, `./jest-runners.js`, `./runner.js`, `./vitest-options.js`, `./composite-runner.js`, `./slow-instance.js`, `../scheduler/install.js`. So may `../code/coverage/runtime.js` (the daemon keeps its own `import()` of it for `mainStoreResultKey`) and anything `daemon.ts` imports statically today.
- Each later `await import(...)` of the range stays an `await import(...)` at the same place in the same order: `../store/paths.js` (970), `../scheduler/runner-gate.js` (972), `../runner-host/vitest-host.js` (977), `../runner-host/remote/daemon-lane.js` (1083), `../not-run.js` (1086), `../runner-host/remote/machine-record.js` (1087), the four of the dormant listing in one `Promise.all` and only with a remote (1884-1890), `./process-runners.js` (1169), and the container manager's inside the container route (501). Do not turn any of them into a static import, and do not merge two of them into one `Promise.all`.
- In `daemon.ts`: the first batch loses those eleven entries and gains `import("./runner-assembly/assemble.js")`. `storePaths` is still needed at the loop's `runsDir`: add it to the existing static import of `../store/paths.js` (line 46). Remove every static import `daemon.ts` no longer uses. Add no static import that loads a module; `import type` is free.

### The daemon's side

```ts
const runners = assembleRunners(this.#assemblyHost());
this.#runners = runners;
const { loop: forLoop, provider } = await runners.opened;
if (this.#phase === "stopping" || this.#stopRequested) return;
```

- One field `#runners: RunnerAssembly | null = null` replaces `#runner`, `#vitest`, `#remoteLane`, `#listing`, `#reconcileContainers`.
- `#shutdown`: its first statement becomes `this.#runners?.beginExit();`; the steps `"runner.close"` and `"dormant listing"` keep their names and order and call `closeRunner()` and `idleListing()`.
- `#reloadPolicy`: `this.#runners?.reconcileContainers(policy);`. `requestFullSuite`: `this.#runners?.retryVitest();`. `requestRemoteSleep`: `(await this.#runners?.sleepRemote()) ?? { kind: "none", reason: ... }` with the reason's text unchanged.
- The loop gets `...forLoop` in place of `runner`, `runnerGate` and `...this.#listingOption()`; the coverage writer's `skip` reads `provider`.
- `#assemblyHost()` builds the host. `exiting: () => this.#exit !== null`; `coverage: () => this.#coverage`; `scheduler: () => this.#loop?.scheduler ?? null`; `note: (text, stopped, exitOf, topic) => this.#note(text, stopped, exitOf, topic)`; `trackRuns: (runner) => this.#idleGc.track(runner)`; `policy: () => this.#policy`; `now: this.#now`; `log: this.#log`; `commit: this.#commitStart`.

## Each moment, to keep and to report

For each line of the design's "State reads, before and after", your last message gives the new `file:line` and the statement before and after it. The ones a move loses most easily:

- `loadUserConfig` (in `#hostIdleMs`) is read once, after the Vitest instances are made and before the coverage provider.
- `readVitestBelowRoot(root)` starts before the remote's three imports, and its `.then` reads the notes when it resolves.
- `runsVitest(root, policy)` is read at 1016 and again inside the listing's `list` (1900). Do not pass the first answer to the second.
- `host.exiting()` is read once, in the statement after the remote's creation. It is a function on the host, never a boolean copied when the host is built.
- `host.coverage()` and `host.scheduler()` are called inside the callbacks that use them today (1002, 1112, 1115, 1119, 1186), at each call. Never read when the module starts.
- `host.children.env` is read where `commonRunners` is built (1175) and where the listing's node:test adapter is made (1907); `host.children.envFor(lane)` at each instance's creation.
- `runnerGate.shut("vitest")` is evaluated before `awaitsInstall(root)` is called (1262-1268).
- `host.now()` is called at a verified machine (1131), not earlier. `test/scheduler/step-reading.test.ts` names every clock reader inside a scheduler step by its stack frame: it must stay green, and your new files must not appear in its frames.
- `host.policy()` is called wherever `this.#policy` is read today, at each read; no policy value is kept in a variable across an await.

## Tests you write

`test/daemon/runner-assembly/host.ts`: a fake `AssemblyHost` over a real repository and store (`createFixtureRepo`, `openTestStore` from `test/daemon/helpers.ts`), with overridable members, a recording fake remote (`dormancy`, `wrap`, `sleepRemote`, `beginExit`, `release`; see `test/cli/proof-dormant-kit.ts:118`) and a fake Vitest whose creation a test can hold.

`test/daemon/runner-assembly/order.test.ts` (split by rule when it passes 300 lines): the six rows of the design's table "The rules as code", one test or more per row, plus:

- before the remote exists, `beginExit()`, `retryVitest()`, `closeRunner()`, `idleListing()` and `reconcileContainers(policy)` do nothing and `sleepRemote()` returns `undefined`;
- the build throws after the remote exists (make the fake's `wrap` throw): `opened` rejects with that error, `beginExit()` still reaches the fake, `closeRunner()` returns `undefined`, and the fake's `release` was not called (`// CORNER:` today's behaviour, design "Found, not changed");
- `assembleRunners` has returned before the fake remote is made (the handle exists first).

Each test must bite. For each, make the mutation in the module in your working tree, show the failure, restore. The mutations: move the remote's creation above the gate's; remove the `exiting()` read; remove the slot write of the remote; move `attachRemote` after the listing's await; move the container route after the listed sets; resolve `opened` before the opens are awaited; replace `() => awaitsInstall(root)` by `async () => false`.

## Done when

- `test/daemon/start-opens.test.ts`, `assembly-start.test.ts`, `static-imports.test.ts` and `assembly-exit-remote.test.ts` pass with no expected value edited (the two edits named above excepted).
- Your order tests pass and each failed under its mutation.
- These pass through `timeout 900 pnpm exec vitest run <paths>`: `test/daemon/runner-assembly/`, the four pin files, `test/daemon/dormant-listing-daemon.test.ts`, `test/daemon/dormant-listing-stop.test.ts`, `test/daemon/dormant-listing-wake.test.ts`, `test/daemon/composite-runner.test.ts`, `test/status/container-status.test.ts`, `test/code/coverage/daemon.test.ts`, `test/daemon/remote-prune-start.test.ts`, `test/scheduler/step-reading.test.ts`, `test/daemon/busy-start.test.ts`. No full suite: CI runs it on the candidate. Also read `squeal status --wait 60000 src/core/daemon/daemon.ts src/core/daemon/runner-assembly/assemble.ts` and report what it says, pending files included.
- Counts, with the commands in your last message: `Daemon.#run` at most 290 lines; `daemon.ts` at most 1,650; `import(` in `#run` at most 15; the five fields and nine methods gone (`grep` shows none); `DAEMON_STATIC_IMPORTS` only shrank.
- `pnpm run lint` and `pnpm run typecheck` pass.
- Commits on your branch: `test(011-482): ...` and `refactor(011-482): ...`. The module and the daemon's call site land in one commit, so no commit has the code twice.

Your last message: the commits; the table of moments with new `file:line`; per order test its mutation and two lines of failing output; the counts; the commands and their actual results; every place where you could not keep a statement's order or an await and why. If keeping a moment needs a choice the design does not make, stop and ask with a question to the coordinator instead of choosing.
