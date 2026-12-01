# The gate and a node:test entry that runs in a container (row 020-75; part 1 of row `gate-run-place`)

Design note by coordinator 0b48821d, 2026-12-01, on main at `e3fc70c448` (0.1.706). Evidence: a read-only read of the gate, the daemon's container route and the test kits by one reader, each claim checked against the lines named; nothing was run. Tags as in `/researcher`.

## What happens today

A `nodeTest` entry may name a container target (`"container": "backend"`, spec 027 D4). The daemon then never runs its files on this machine: `defineProcessRunners` builds the container guard for it (`src/core/daemon/process-runners.ts`, `createContainerGuardRunner`), which runs them in a managed container when this machine allows the target, and keys their results in the container's own space (027 D7).

`squeal code --base` opens its own runners. `openRunners` (`src/core/code/gate/runners.ts`) opens Vitest and every `policy.nodeTest` entry with the in-process node:test adapter and never reads `project.container` (read in source code). So under the gate:

- the entry's selected test files run on this machine, outside the container, against 027 D4.2;
- their results and coverage count in the verdict;
- with coverage on, they are looked up and kept at the key a host entry would have, where the daemon never reads them, and the daemon's container results are never read by the gate.

Only node:test entries are affected. The gate opens no pytest and no Jest project, in a container or not (`GATE_RUNNERS` is `vitest` and `node-test`): a function only their files load reads `incomplete (no-loader)` today (read in source code).

Frequency: this repository has no container entry, and the one known container project uses pytest. No known user sees today's behaviour (inferred from the board and spec 027's references; not measured outside this host).

## Why the gate cannot share the daemon's results inside this row

The orchestrator's preferred design was parity: the gate treats the entry as the daemon does, so each reads the other's results. Two facts rule it out here (both read in source code):

1. The gate accepts a stored result only with a coverage record at the same key (`evidenceAt`, `src/core/code/gate/stored.ts`). The daemon collects no coverage for a container project: the container route starts its runner host from `NO_VITEST_POLICY` (`coverage: false`) and node:test's `hostStart` adds none (`src/core/daemon/node-test-runners.ts`), and the container adapter passes no coverage callback. No record exists at any container key, so the gate would read nothing.
2. The container key needs a live container: its Node version, platform, architecture and OS packages are read through `docker exec` (`src/core/runner-host/container/key.ts`, `probeContainer`). Nothing records that probe in the store the way 026 D26 records the last verified remote machine.

Parity therefore means: the daemon's container route collects coverage (every stored container result's key changes, since the coverage marker is part of the key), and the gate starts a managed container per run, with consent, mounts and cleanup (about 2,100 lines of container modules to drive from a one-shot command, and no route in a source layout, so the fallback below is needed anyway). That is a change to spec 027 with its own design. It is not built here.

## What is built: the entry is held out, and the report says why

Under the gate a node:test entry with `container` keeps its adapter (listing, `affected()` and closures are static and run no test) and loses everything else:

1. **No run.** None of its selected files reaches a run, a rerun or a `--rerun-stored-failures` run, also when `--test` names one, and also in the files-only run that `squeal proof` uses.
2. **No `prepare`.** An entry with both `prepare` and `container` runs no command on this machine. The daemon already drops a `prepare` entry before its guard.
3. **No stores, no parts.** Its files are not keyed, not looked up (the stored lookup, the left-out lookup of 026 D5.1) and not kept. Evidence from `--parts` is not read for them either: a part is checked against the gate's own node:test environment, which is this machine's, not the container's.
4. **One line before the run**, per entry with a selected file, in the selection's lines:
   `node:test project "api" runs in container target "backend": the gate does not run its 3 selected test files on this machine`
5. **How a function reads: strict** (the human, 2026-12-01, task 8e9f68fe, "A. Always incomplete"; the other options were to read as a left-out group does, and to read `no-loader` as pytest and Jest do). Each held file is evidence with no run and the mark `inContainer`; a function it loads reads `incomplete` with the new gap `in-container`, which rules out a pass like `not-prepared` does (`UNRUN_GAPS`), and `QUALITY_POLICY_VERSION` goes from 4 to 5. The words: `a test file that loads it runs in a container target, which the gate does not run`. The JSON report lists the held files per entry (`runs[].inContainer`), as it lists a `prepare`'s `notRun`; the files-only run answers `outcome: "not-run"` with the reason `container`. Spec 020 D20.

### The seam

`collectEvidence` (`src/core/code/gate/collect.ts`) builds `known`, the evidence known without a run, from `storedOf(picked, options)` before it orders, fits and tells the selection. Files in `known` never run (`orderRuns` in `plan.ts`, `runLanes` in `lanes.ts`). The hold goes there:

- `Runner` (`runners.ts`) carries the entry already (`project`); the hold reads `runner.project?.container`.
- A new step in a file of its own, `src/core/code/gate/container.ts`: for each pick whose runner has a container and at least one selected file, the evidence of each file with no run (`evidenceOf(runner, ref, null, new Map(), children)`) and the mark, plus the line. It runs whether or not the stores are open: `storedOf` returns early when the worktree has coverage off, which this repository has.
- `storedOf` is called with the other picks only, so a held file reaches no lookup, no part and no keeper.
- `preparedBefore` (`steps.ts`) returns nothing for a container runner, before it reads the entry's `prepare`.
- `leftOutFailures` (`left-out-stored.ts`) skips a container pick.

### State reads: what the change adds or moves

The gate session failed review twice on a read that moved (`gate-session.md`, "Injected values"). Every read here, as its own moment:

| Read | Before | After | Pin |
|---|---|---|---|
| `container` of a node:test entry | not read by the gate | read from the worktree policy the collector already loads (`loadPolicy(root)` in `collectEvidence`), at the hold, after the adapters open and the selection is made, before the stored lookup. Not from the base policy: the head's entry is the one `openRunners` opens and the daemon guards, a branch that adds `container` only holds files out, and one that removes it declares them host files, as its daemon will run them | the moments case: the line sits after the adapters' notes and before the selection's lines; a case where only the head names the container (held) and one where only the base does (runs) |
| the worktree policy file | once, in `collectEvidence` | unchanged: no second read | the moments log holds one read |
| a held file's closure (`adapter.closure`, through `evidenceOf`) | read by the stored lookup when the stores are open, by the fit, and by the run | read once at the hold, before the stored lookup, with no setup. For a held file the lookup's and the run's reads go | the moments log names each adapter call in order |
| the stored lookup (`sources.stored`), its keys and `keeper.expect` | called for every pick with a selected file | not called for a container pick; unchanged for the others, at the same place | a recording `stored` in a collector test; the keep kit shows no result and no record at the host key afterwards |
| the left-out lookup (`sources.stores.leftOut`) | called for every pick with a left-out file | not called for a container pick | the same collector test |
| the stored observed rows and durations under `--narrow` (`observed.directOf`, `observed.readsOf`, `durations`: reads of the main store, in `select`, before the hold) | asked of every listed file of every runner | not asked of a container entry's files: the entry is not narrowed and takes no observed candidate (`narrowingOf` in `collect.ts`); unchanged for the others (review 0.1.709 B1; this row was missing from the first table) | `test/code/gate/container.test.ts`, "asks the main store's observed rows and durations of no container file", on a real main store |
| the keys' bootstrap (`openDaemonKeying`: each adapter's `environment()`, then the observed meta rows of each environment's project copied from the main store into the scratch store), at the first stored lookup | all adapters the run opened | without a container entry's adapter (`told` in `with-stores.ts`); a run whose only node:test entries are container entries reaches no lookup for them (review 0.1.709 B2; missing from the first table) | `test/cli/code-gate-container-keyer.test.ts`: the adapters the keys take, and every meta key read from the main store |
| a `prepare` command | run before the entry's first file | not run for a container entry | a case with both keys: no `prepare-output`, no `prepares` in the evidence |
| `io.env`, `io.cwd`, `io.now`, `io.hostLoad`, `io.chunkFiles`, `process.env` | as `gate-session.md` lists | no read added, none moved | the injected-values pin of `code-gate-moments.test.ts` passes unchanged, and the new case's `ioReads` log equals a plain run's |
| the consent file `containers.json`, `docker` | never read by the gate | still never: the hold needs neither | the new case runs with no consent file and no `docker` on `PATH` |
| the stores' opens, the clock | as today | unchanged | the moments pins pass unchanged |

### Not built here, each a later row

- The gate running a container entry in its container, and coverage on the daemon's container route (the parity above).
- A CI job that runs inside the image: there the gate's own run of the files would be the right place, and it can no longer happen. The gate cannot tell where it is; `squeal ci export` assumes it (027 D7.2).
- `squeal proof`, `status --at` and `status --at --run` key through the same `daemonAdapters` (`src/cli/code-gate-runners.ts`) and so look up a container entry's files in the host's key space, where the daemon stores nothing.
- pytest and Jest under the gate.
