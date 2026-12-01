# Wave 143 (rows 011-482 repair, 011-483): no added yield in the assembly; one function for the three Vitest runners. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 61e10b47, lane R). Design: `research/runner-assembly.md`. Same worker as wave 142, on its branch, on top of its two commits.

Squeal's background results can be wrong today (a fault of the shared remote machine). Do not accept a done-when on `squeal status` alone: run the named test files directly, `timeout 900 pnpm exec vitest run --maxWorkers=2 <explicit paths>`, one run at a time. No full suite, no `pnpm run build`. Finish each part with `pnpm run lint` and `pnpm run typecheck`.

## Part 1: repair of row 011-482 (review by the coordinator)

Found: `createAndAdoptRemote` (`runner-assembly/remote.ts`) and `buildListedSets` (`runner-assembly/listed.ts`) are `async`, so `assemble.ts` awaits their results. Before the move, the statements after the remote's creation ran with no yield: the adoption, the `exiting()` read, `attachRemote`, the process host and the container route (`daemon.ts:1141-1152` at `c85149e398`), and likewise the listed sets and the composite (1188-1260). An `await` of an `async` function's result adds a turn of the microtask queue between them, in which a continuation the remote queued at its creation can run before the container summary is cleared. That is a moved moment.

Fix, in `src/core/daemon/runner-assembly/` only:

- `assemble.ts`'s build awaits the three imports itself, at the same place and in the same order (`daemon-lane.js`, `not-run.js`, `machine-record.js`), then calls a synchronous function of `remote.ts` that takes what they export and returns the remote. No `await` on that call.
- The build awaits `import("../process-runners.js")` itself, after the listing's await, then calls a synchronous function of `listed.ts`. No `await` on that call.
- After this, every `await` of the sequence is visible in `assemble.ts`'s build, in today's order: `store/paths.js`, `runner-gate.js`, `vitest-host.js`, `daemon-lane.js`, `not-run.js`, `machine-record.js`, the dormant listing (already an awaited async method before the move, unchanged), `process-runners.js`, the opens.

Pins first, in `test/daemon/runner-assembly/` (a new file `yields.test.ts`), written so they FAIL on your current code and pass after the fix:

- The fake remote's maker queues a microtask (`queueMicrotask`) when it is called. When that microtask runs, a stale container summary seeded in the store already reads cleared: the container route ran before any yield.
- The fake remote's `wrap` queues a microtask the first time it is called (a listed runner is being built; use a node:test project in the policy). When it runs, the host's `trackRuns` has already been called: the composite was built before any yield.

One yield stays and is named in the design: `await runners.opened` in `daemon.ts` resumes one turn of the microtask queue after the opens settled. Do not try to remove it.

Commits: `test(011-482): ...` (the two pins, failing) may be folded into one commit with the fix if you show the failing output in your last message; `refactor(011-482): no yield after the remote's creation or the listed sets`.

Done when: `yields.test.ts` passes and failed before the fix (two lines of output each); the 14 files of wave 142's list pass in one direct run; `git diff` touches only `runner-assembly/assemble.ts`, `remote.ts`, `listed.ts`, `vitest.ts` (types only, if needed) and the new test.

## Part 2: row 011-483, one function for the three Vitest runners

Files you own: `src/core/daemon/runner-assembly/vitest.ts`; `test/daemon/runner-assembly/vitest-builds.test.ts` (new), `test/daemon/runner-assembly/host.ts` (additions only).

Today `vitest.ts` calls `createRecoveringRunner` three times (the fast runner, a lane's, the one beside a named wait's batch) and spreads the shared options three times (the local instance, the listing's, the remote start).

### 2a. Pin first, as its own commit, on the module as it is after part 1

Through `assembleRunners` with the fake `parts.vitest` (it records the options of each creation and can be told to reject) and the fake remote. Reach a lane's and the beside runner through the composite the module returns (`opened.loop.runner`); read `src/core/daemon/slow-instance.ts` (`withSlowInstance`) and `test/runner-host/remote/vitest-lanes.test.ts` for how a lane's instance is asked for. Every expected value is a literal you wrote after running today's code.

Per build, pin:

- the lane mark: `childEnv` equals `host.children.envFor(<lane>)` for `"vitest"`, the slow lane (`SLOW_LANE_PREFIX + "vitest"`), a group's lane, and the beside lane (`BESIDE_LANE_PREFIX + "vitest"`);
- the workers: none for the fast runner; `laneInstanceWorkers` of the group for a lane; `runner.tierSize` for beside;
- the moment the workers are read: when the lane's runner is made, not when its instance is created. Change the policy the host returns after the runner is made and before a second creation (make the first creation reject, then let it be created again): the second creation gets the first value;
- the words of a failed creation, as notes: `<error>; every check of this worktree is unknown until the config loads` (fast), `the slow tier's <error>`, `group <name>: <error>`, `the tier beside a named wait's batch: <error>`;
- the recovery note `Vitest started after the config changed` for the fast runner only: a lane's runner that fails and then starts writes none;
- that `note` and `optimizer` are functions on a local instance's options;
- the remote start: with the fake remote, each `wrap` call for Vitest carries `start`; pin `JSON.stringify(start.options)` for the fast lane, a slow lane and beside (its `childEnv`, its `maxWorkers` or none), and that `start` carries no `optimizer`.

If one of these cannot be reached through the module's interface without a new parameter, do not add the parameter: say which, and name the existing test that holds it or that none does. The idle close of the hosted fast runner (`...(vitest.hosted ? { idleMs } : {})`) is such a case: find the test that holds it (`test/daemon/runner-idle.test.ts`?) and name it.

Mutations to show the pin bites, on today's code: swap the failure words of the slow lane and beside; give a lane's runner `onRecovered`; move `laneInstanceWorkers(group)` inside the `create` thunk; drop `maxWorkers` from the remote start.

### 2b. The fold, as its own commit

- One function makes a Vitest recovering runner from a lane and what differs: the workers, the failure's words, whether a recovery is noted, whether it closes when idle. `createRecoveringRunner` is called once in `vitest.ts`.
- One function gives the options a daemon's own instance of a lane starts with (the shared options, the note, the lane's mark, the workers); the local instance adds `optimizer`, the remote start does not. `...vitestOptions` appears twice in `vitest.ts`: there and in the listing's options, which stay their own (026 D27.5: its notes go to the log).
- Each read keeps its moment: the workers and the failure's words when the runner is made; `host.children.envFor(lane)` at each instance's creation and at each remote start; `host.policy()` at each read; one shared options object for every instance (row 015-70: they share its coverage).

Done when: the pin of 2a passes before and after with no expected value edited; `grep -c "createRecoveringRunner(" src/core/daemon/runner-assembly/vitest.ts` is 1 and `grep -c "\.\.\.vitestOptions" src/core/daemon/runner-assembly/vitest.ts` is 2; the 14 files of wave 142's list, `yields.test.ts` and `vitest-builds.test.ts` pass in one direct run; lint and typecheck pass.

Commits: `test(011-483): ...`, then `refactor(011-483): ...`.

Your last message: the commits; per pin its mutation and two lines of failing output; the counts; the commands and their actual results; what you could not reach and why. If keeping a moment needs a choice the design does not make, stop and ask the coordinator.
