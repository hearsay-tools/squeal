# Wave 140 (rows 011-480, 011-481): pins before the runner assembly moves. Use /worker.

The human, 2026-12-01 (task 8e9f68fe, architecture recount; coordinator 61e10b47, lane R). Design: `research/runner-assembly.md` (read "Problem", "The six order rules" and "State reads, before and after"). Term: `GLOSSARY.md`, "Runner assembly".

Two rows, two workers, disjoint files. Both are tests only.

## For both rows

Shape: slice, tests only. No file under `src/`, `evals/`, `docs/`, `plugins/` or `package.json` changes in your commits. Do not run `pnpm run build`. No full suite. Read your results with `squeal status --wait 60000 <each test file you wrote>`; when you run Vitest yourself, only as `timeout 600 pnpm exec vitest run <explicit paths>`, never without the timeout and never without paths. Finish with `pnpm run lint` and `pnpm run typecheck`. A test file stays under about 300 lines.

Why: row 011-482 moves lines 970 to 1271 of `Daemon.#run` (`src/core/daemon/daemon.ts`) into a module. Every later row must leave your tests green without editing an expected value. So each expected value is a literal you wrote after running today's code, and each test must bite: for every test, make the mutation named below in `src/` in your working tree, show the test fails, and restore the file (`git checkout -- src/`). Your last message lists, per test: its name, the mutation, the failing assertion's output in two lines, and that `git status --short src/` is empty. A test you cannot make fail under its mutation is reported as such, not weakened until it passes.

A value that looks wrong today is pinned as it is and marked `// CORNER:` with one line saying why.

## Row 011-480: the start's opens, the assembly's words, what a command loads

Files you own: `test/daemon/start-opens.test.ts` (extend), `test/daemon/assembly-start.test.ts` (new), `test/daemon/static-imports.test.ts` (new). Leave every other test file alone.

Read first: `src/core/daemon/daemon.ts:970-1271` and `openedAtStart` (2084-2095); `test/daemon/helpers.ts` (`createFixtureRepo`, `waitFor`, `readNotes`, `withStore`, `SLOW`); `test/daemon/busy-start.test.ts` as the pattern of a daemon started in this process with `startDaemon({ root: repo.root, env: repo.env })`; `test/status/container-status.test.ts:120-160` as the pattern of a daemon with a runner host.

### 1. `test/daemon/start-opens.test.ts`: the install read

First edit: add three tests beside the existing one, with its `counted` helper.

- `installing` answers true, a counted Vitest, no host: `opened` is `["node-test", "pytest"]`. The Vitest is not opened; the listed runners are (today's rule covers Vitest only; mark it `// CORNER:`).
- `vitestDeferred` true: `installing` is never called (count its calls), the Vitest is not opened, the listed runners are.
- Vitest `null` with no host: `installing` is never called.

Mutations: in `openedAtStart`, drop `|| (await installing())`; then, separately, swap the operands so `installing()` is read before `vitestDeferred`.

### 2. `test/daemon/assembly-start.test.ts`: a daemon in this process

Each test starts a daemon with `startDaemon` on a `createFixtureRepo`, waits for `daemon.ready`, and stops it in `onTestFinished`.

- **A fresh daemon's Vitest stays closed until the install is there (task 001-113).** The fixture's `vitest.config.ts` is replaced through `files` by one that writes a marker file at an absolute path outside the repository (under `repo.runtimeDir`) when it is loaded, then exports the fixture's config. Case A: `package.json` declares a dependency and nothing is installed: once `ready` settled, the marker is absent. Case B, the control: the fixture's own `package.json` (no dependencies): once `ready` settled, the marker is present. No `runnerHost` in either. Mutation: in `daemon.ts:1263`, `() => awaitsInstall(root)` becomes `async () => false`; case A fails.
- **The words of a Vitest that could not start, and of one that recovered.** A `vitest.config.ts` that throws when loaded: after `ready`, one note ends with `; every check of this worktree is unknown until the config loads` (pin the whole text with the error's own words as a literal or, where a path varies, as a regular expression anchored at both ends). Then write a good config: within the wait, a note reads exactly `Vitest started after the config changed`. Mutation: change each literal in `daemon.ts:1024-1025`.
- **A runner host that is no bundle.** `startDaemon({ ..., runnerHost: SOURCE_LAUNCH, log })` (`test/runner-host/process-helpers.ts`): the log holds exactly one line that starts `containers: no container route: ` and ends ` is not inside a complete Squeal bundle (its observe/, jest/ and pytest/ runtime files are missing)`. Mutation: change the text at `daemon.ts:512`.
- **A stale container summary is gone at ready.** Before the start, `withStore(repo, (store) => writeContainerSummary(store, repo.worktreeId, "container old (ready)"))` (`src/core/status/container-status.ts`); after `ready`, `readContainerSummary` answers what a store with no summary answers (find that value by running; pin it as a literal). Once with no `runnerHost`, once with `SOURCE_LAUNCH`. Mutation: remove the `writeContainerSummary(store, worktreeId, "")` at `daemon.ts:491`.
- **The coverage provider's note**, only if you can reach it cheaply: `PROVIDER_MISSING_NOTE` (`src/core/code/coverage/runtime.ts:36`) is noted once when coverage is on and no provider is found. If reaching "no provider" needs more than a config value or an environment variable, leave it out and say so.

### 3. `test/daemon/static-imports.test.ts`: what every command loads

`src/cli/main.ts` imports `src/core/daemon/daemon.ts` statically, so a static import added to `daemon.ts` is evaluated at the start of every `squeal` command. The heavy modules are reached only through `import()` inside `Daemon.#run`.

Write a walker over the sources (pattern: `relativeImports` in `test/runners/boundaries.test.ts:51`): from `src/cli/main.ts`, follow every static import that loads a module (`import x from`, `import { a } from`, `export ... from`, a bare `import "..."`; not `import type`, not a clause whose every name is `type`, not `import()`), resolving `./x.js` to `./x.ts`. Assert two things:

- None of these is reached: any file under `src/runners/`, `src/core/daemon-loop/`, `src/core/runner-host/remote/daemon-lane.ts`, `src/core/runner-host/vitest-host.ts`, `src/core/scheduler/runner-gate.ts`, `src/core/daemon/composite-runner.ts`, `src/core/daemon/process-runners.ts`, `src/core/daemon/runner.ts`, `src/core/daemon/node-test-runners.ts`, `src/core/daemon/pytest-runners.ts`, `src/core/daemon/jest-runners.ts`, `src/core/daemon/vitest-options.ts`, `src/core/daemon/slow-instance.ts`, and any file under `src/core/daemon/runner-assembly/` (it does not exist yet; the assertion is for row 011-482). If one of them is reached today, do not hide it: leave it out of the list, name it and the chain that reaches it in your last message.
- The static imports of `src/core/daemon/daemon.ts` that load a module, as a sorted literal list of specifiers. The failure message says: a static import here runs at every `squeal` command; use `import()` inside `#run`, or add a light module to this list on purpose.

Mutation: add `import "../scheduler/runner-gate.js";` to `daemon.ts`; both assertions fail.

Done when: the three files pass through Squeal or the timed direct run, each test failed under its mutation, lint and typecheck pass, `git status --short src/` is empty.

## Row 011-481: an exit that reaches the remote during the start

File you own: `test/daemon/assembly-exit-remote.test.ts` (new). You may add an export to `test/daemon/dormant-daemon-fixture.ts` if you need one; change nothing it already exports.

The rule (review 0.1.623 B1, `docs/specifications/026-tiered-and-cloud-execution/reviews/0.1.623.md:80-84` and `0.1.623-r2.md`): the daemon's shutdown calls the remote's `beginExit` as its first statement (`daemon.ts:1948`), before it waits for the start (`await this.#starting`, 1958), so an acquire in flight ends at once; and a remote created after the exit began is told at its creation (`#adoptRemote`, 1928-1931, called at 1141). The repair was checked with a throwaway script. No committed test starts a daemon with a remote and stops it during the start.

Read first: `daemon.ts:1080-1144` and `1928-2017`; `test/daemon/dormant-daemon-fixture.ts` (`dormantWorld`: a real daemon in this process over the mock Agent37 API and a fake `ssh`; `world.lane(more)` writes `remote.json`; `world.worktree(name)`; `world.start(repo)`); `test/runner-host/remote/providers/agent37-api-mock.ts` (`api.calls`, `api.instances`, `api.beforeCreate`: awaited after a `POST /v1/instances` arrived and before the mock answers, so a promise you hold keeps the acquire in flight); `test/runner-host/remote/daemon-lane-exit.test.ts:150-200` (the same rule held on the remote alone, with the assertions to mirror); `test/daemon/dormant-listing-stop.test.ts:76-90` (a stop during a start, timed).

First edit: a test that makes an eager lane (`world.lane({})`: no `environmentMode`, so the remote is not dormant; check with the fixture which entry makes it connect at the start), sets `world.api.beforeCreate` to a promise you resolve later, starts the daemon of a second worktree, waits until `world.api.calls` holds `POST /v1/instances`, and reads whether `daemon.ready` has settled at that moment.

Then the pin, when the acquire is in flight while the start is still pending:

- `await d.stop()` returns in under 5 s (measure with `performance.now()`), while the create is still unanswered;
- after you let the create answer, the mock ends with no instance (`world.api.instances.size` is 0) or with what today's code leaves: run it, then pin the calls after the `POST` as literals or anchored regular expressions, as `daemon-lane-exit.test.ts` does;
- the log line of the exit, if one is written (`the daemon's exit began`), as an anchored regular expression.

Mutation A: remove `this.#remoteLane?.beginExit();` at `daemon.ts:1948`. The test must fail (a stop that waits for the held create times out or exceeds the bound). Give the test its own timeout so the failure is a failed assertion or a test timeout of at most 60 s, not a hung run.

Mutation B: in `#adoptRemote`, remove `if (this.#exit !== null) remote?.beginExit();`. Try to reach it: call `d.stop()` without awaiting, in the same tick as `world.start` resolves or as early as the fixture allows, so the exit begins before the remote is created; then find something a test can observe that differs with and without the line. If nothing a daemon shows from outside differs, do not invent a test: say so in your last message with what you tried. Row 011-482's tests hold that half inside the module.

Stop condition: if after the first edit the acquire never is in flight before `ready` settles with any lane entry the fixture can write, stop and report what you saw (the calls, the moment `ready` settled, the entries you tried). Do not change `src/` to make it reachable.

Done when: the test passes three times in a row through `timeout 600 pnpm exec vitest run test/daemon/assembly-exit-remote.test.ts`, fails under mutation A, lint and typecheck pass, `git status --short src/` is empty.
