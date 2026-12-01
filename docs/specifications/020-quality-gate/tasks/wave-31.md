# Wave 31: a node:test entry that runs in a container, under the gate (row 020-75)

Coordinator 0b48821d, 2026-12-01. Design: `research/gate-container-entries.md`. Board: `docs/board/active/020-quality-gate.md`, row 020-75. One worker, `--backend antigravity --model gemini-4-neon --effort high`, in two steps on one branch: 31a, then 31b (the human chose the reading on 2026-12-01: "A. Always incomplete", spec 020 D20; the coordinator resumes the worker with it).

Rules for both steps. Read `CLAUDE.md` and the files it lists, then the design note. Never run a full suite, and never `squeal run --all`. Read affected results with `squeal status --wait 60000 <changed-path>...`. Every direct `pnpm exec vitest run <test paths>` gets a timeout: `timeout 600 pnpm exec vitest run <paths>`. No `pnpm run build` in your worktree. Lint and typecheck before each commit: `pnpm run lint`, `pnpm run typecheck`. Do not edit `docs/board*`, `spec.md`, `status.md` or this file. Final message: commits, the commands you ran with their results, decisions the brief did not settle, any type change.

## 31a. Reproduce today's behaviour (shape: slice, tests only)

Use /worker.

Outcome: one test file shows what `squeal code --base` does today with a `nodeTest` entry that names a container: its file runs on this machine and is kept at the host's key.

Read: `research/gate-container-entries.md` ("What happens today"); spec 027 D4 and D7; `test/cli/code-gate-moments-kit.ts`, `test/cli/code-gate-keep-kit.ts`, `test/cli/code-gate-fixture.ts`; the fixture of `test/ci/export-container-parity.test.ts` (how an entry names a container and `containers` declares the target).

Owns: `test/cli/code-gate-container.test.ts` and, if a helper is needed, `test/cli/code-gate-container-kit.ts`. No file under `src/` changes. Leave every existing test and kit as it is.

First edit: create `test/cli/code-gate-container.test.ts` with a fixture made of `NODE_BASE` (`code-gate-moments-kit.ts`) whose `squeal.config.json` gives the `unit` entry `"container": "backend"` and declares `containers: { backend: { image: "example:latest" } }`, a branch that replaces `src/math.mjs` with `DOUBLED`, and one run through `runMoments(root, ["--base", "main", "--json"])`.

Done when, on the unchanged source, three times in a row (`timeout 600 pnpm exec vitest run test/cli/code-gate-container.test.ts`):

1. "today: a container entry's test file runs on this machine": the log holds `open node:test:unit` and `run test/math.test.mjs`, and the JSON report's `runs[]` gives the file as run by this command.
2. "today: it is kept at the host's key": with coverage on in the worktree's policy (as `keepPolicy` in `code-gate-keep-kit.ts` sets it), after the run `keysNow` gives the file a key, and `hasRecord` and `runIdsAt` show a record and a result at that key.
3. "today: no consent file and no docker are read": the run passes with `HOME` and `XDG_CONFIG_HOME` pointing at an empty temp folder and a `PATH` with no `docker`.

Name each case with the prefix `today:` so step 31b can find and replace them. Commit as `test(020-75): reproduce a container node:test entry under the gate`. Then stop and report; do not start 31b.

## 31b. The hold (shape: slice)

Use /worker. Same worker and branch as 31a.

Outcome: under `squeal code --base` and the files-only run, a `nodeTest` entry that names a container runs nothing on this machine, reads and writes no stored result, and its functions read `incomplete (in-container)`.

Read: `research/gate-container-entries.md` (all of it; the state-reads table is your pin list); spec 020 D15 (the `not-prepared` path this mirrors) and D20; `src/core/code/gate/collect.ts` (`collectEvidence`), `steps.ts`, `lanes.ts`, `plan.ts`, `evidence.ts`, `rule.ts`, `evaluate.ts`, `runs.ts`, `types.ts`, `left-out-stored.ts`; `src/cli/code-gate-text.ts`, `src/cli/code-gate-files.ts` (`fileRun`), `src/cli/code-gate-told.ts`.

Owns: new `src/core/code/gate/container.ts`; edits in the files above and in `src/core/code/gate/prerun.ts` and `src/cli/code-gate-prerun.ts` only where the selection's lines count files; `test/cli/code-gate-container.test.ts`, new `test/code/gate/container.test.ts`; `test/version-sensitive.txt` if `test/version-sensitive.test.ts` asks. Leave alone: `src/core/daemon/**`, `src/core/runner-host/**`, `src/core/scheduler/**`, `src/cli/code-gate-runners.ts`, `src/cli/ci-export.ts`, the keep files (`keep*.ts`), `stored.ts`, `with-stores.ts`, every existing test (if one must change, report before the edit).

Test first. Replace each `today:` case of 31a with its opposite, see it fail, then build:

1. First edit: `src/core/code/gate/container.ts` exports `heldInContainer(picked, { children, note })`: for each pick whose `runner.project?.container` is set and whose `run` is not empty, each file's evidence with no run (`evidenceOf(runner, ref, null, new Map(), children)`) marked `inContainer: <target>`, and one `note` per entry: `node:test project "<name>" runs in container target "<target>": the gate does not run its <N> selected test file(s) on this machine`. It returns the map and the picks that are not held.
2. `collect.ts`: call it right after `select(...)`; call `storedOf` with the picks that are not held; `known` is both maps. `leftOutFailures` gets the picks that are not held.
3. `steps.ts` `preparedBefore`: a container runner returns no known, no prepares, before `prepareEntry` is reached.
4. `types.ts`: `TestFileEvidence.inContainer?: string`; `GateGap` and `MissingGap` gain `"in-container"`; `QUALITY_POLICY_VERSION` 5. `rule.ts`: `UNRUN_GAPS` is `["in-container", "not-prepared", "not-finished"]`. `evaluate.ts` `standing`: `inContainer` before `notPrepared`. `runs.ts`: `unfinished` leaves such a file out; `runs[]` of the entry's runner gains `inContainer: [{ project, target, notRun }]`, built as `preparesOf` builds its list (the evidence carries what it needs: add an `Evidence.containers` list filled where the hold is made). `code-gate-text.ts` `GAP_WORDS`: `"in-container": "a test file that loads it runs in a container target, which the gate does not run"`. `code-gate-files.ts` `fileRun`: `outcome: "not-run"`, `reason: "container"`, before the `notPrepared` branch.

State reads, each its own moment with its pin (design note, table): the entry's `container` from the worktree policy the collector already loaded, never the base's and never a second policy read; each held file's closure read once at the hold; no call of `sources.stored` or `sources.stores.leftOut` for a held pick; no `prepare`; no new read of `io.env`, `io.cwd`, `io.now`, `io.hostLoad`, `io.chunkFiles` or `process.env`; no consent file, no `docker`; no new store open, no new clock read.

Done when (`timeout 900 pnpm exec vitest run test/cli/code-gate-container.test.ts test/code/gate/container.test.ts test/cli/code-gate-moments.test.ts test/cli/code-gate-files-moments.test.ts test/code/gate/session-events.test.ts`, and `squeal status --wait 60000 <each changed path>` names no failure):

- through `runMoments`: the ordered log holds `open node:test:unit`, no `run ` line, the entry's line after the adapters' notes and before the selection's lines; exit 3; the JSON gives the function `double` as `incomplete` with the gap `in-container`, `runs[].inContainer` with the file, no `prepare`;
- with `ioReads: true` the log's `io.*` entries equal those of the same run on a host entry;
- with coverage on (`keepPolicy`): afterwards `hasRecord` is false and `runIdsAt` is empty at the key `keysNow` gives; a second run still runs nothing;
- only the head names the container: held. Only the base names it: the file runs;
- an entry with `prepare` and `container`: no `prepare-output`, no `prepares`;
- `--test test/math.test.mjs`, `--rerun-stored-failures` and `--narrow`: no `run ` line;
- a host entry beside the container entry runs and keeps as before;
- `test/code/gate/container.test.ts`: a recording `sources.stored` and `sources.stores.leftOut` are never called with a held pick's runner or files (a container pick with a left-out file included);
- the files-only run (`runGateFiles` with the file): `outcome: "not-run"`, `reason: "container"`, nothing kept;
- `pnpm run lint`, `pnpm run typecheck` clean; `timeout 300 pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts` passes or its failure is reported as it prints.

Commit as `fix(020-75): the gate holds out a node:test entry that runs in a container`. Report every decision this brief did not settle before you build on it.
