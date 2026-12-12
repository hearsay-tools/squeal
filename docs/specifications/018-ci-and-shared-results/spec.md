# CI and shared results: first slice, moving results between stores

Stage: approved by the human 2026-11-08, including the cezar workflow file of D7.

## Problem

Each new worktree and each fresh clone checks out content that main's CI has already tested, and runs those tests again. In cezar, CI on main had already run the content of 20% to 37% of local background test seconds (26% to 41% after cezar's lookup-only start on 2026-11-06), mostly catch-up after rebases onto main. In squeal it was 7% to 15% (`research/main-results.md` 1). Results computed on one machine never reach another: worktrees of one clone share a store, other clones and CI do not.

Two things stop reuse today. Squeal has no way to move results out of one store and into another. And no CI key equals a developer key: the Node version, `CI=true` and Squeal's coverage provider each change the environment hash (`main-results.md` 3). The store keeps only that hash, so nobody can see which part differs.

## Goals

1. `squeal export` writes the current passing results of a worktree to one file, with the closure lists and observed sets a fresh store needs to compute the same keys.
2. `squeal import <file>` adds those results to the local store. A result counts only where the key the local daemon computes equals the exported key. Nothing else changes for the local daemon: it computes every key itself, as today.
3. `squeal status` says how many imported results are current, and names each difference that stops the rest from matching, for example `Node v26.13.0 in the export, v24.22.1 here`.
4. One trial in cezar counts how many results exported by CI are current in a fresh developer clone at the same commit (D7). It needs a change to cezar's CI that the human approves first.
5. Nothing in this slice is tuned to this host or this repository (human, 2026-11-07).

## Non-goals

- Transport: no git notes ref, no download, no automatic import at daemon start. The user passes a file. The transport is the next slice, after the trial (`research/remote-store.md`).
- Failures in exports. Passes and skips only. Imported failures as held failures (`result-import.md` Q2) come later.
- Any key change. No `KEY_FORMAT_VERSION` raise; no Node-by-major rule; no tolerance for the `CI` fields of the Vitest config. The trial removes the CI variables instead (D7). Whether Squeal should treat `CI=true` as equal for passes is an open question for the next slice.
- Squeal reading the project's own runner report in CI (`main-results.md` 4, option B). The trial runs `squeal run --all` in a separate, non-gating job (D7).
- Coverage records (`code.sqlite`). Imported results carry none; such files read "no coverage" until a local run.
- Any change to another repository. D7 is a proposal.

## Design

### D1. The environment record

Today the environment hash is computed in `src/core/scheduler/keying.ts` (about lines 265 to 276) from the core inputs and the runner environment, and only the hash is stored. The daemon now records the parts too, where they are known (styleguide: record a fact where it is known).

An `EnvironmentDescriptor` per environment hash:

| Part | Stored as |
|---|---|
| key format, runner name, runner version, adapter version, Node `process.version`, platform, arch | plain values |
| installed-dependency fingerprint | its hash |
| allow-listed environment variables | the sorted names and one hash of the values (never a value) |
| resolved runner config | one hash per top-level field (`allowOnly`, `snapshotOptions`, `coverage`, ...), never a value |
| config and setup files | the `[file, blob hash]` list the hash already uses (relative paths) |
| whether the process saw a CI environment | a boolean, as a hint for the difference text only; not part of any key |

The descriptor is derived from the same objects the hash is computed from, in the same call, so the two cannot disagree. A test proves that two descriptors with equal parts give equal hashes, and that a change in any one part changes the hash.

Storage: a table `environments(hash primary key, descriptor json, recorded_at)` plus `worktree_environment_hashes(worktree_id, project, hash, recorded_at)` (named so because release 0.1.415 already has a `worktree_environments` table with other columns; 2026-11-08, row 018-06) for the hash each worktree keys each project with now. Both are created by the first write, outside `schema.ts`, in the pattern of `IMPORT_GRAPH_TABLES` (`src/core/store/import-edges.ts`), so the key-format alarm does not fire.

`describeDifferences(a, b): Difference[]` is a pure function. Each `Difference` names one part and, for plain values, both values; for hashed parts, the names that differ (`config fields allowOnly, snapshotOptions`; `allow-listed variables differ (names: A, B)`; `installed dependencies differ`). When the exporting side saw a CI environment and only config fields differ, the text adds `(the export ran with CI set)`.

### D2. The export file

One gzipped JSON file, `format: "squeal-results/1"`:

- `header`: Squeal version, key format, commit SHA of `HEAD`, whether the tree was dirty, creation time, and the source where it is known from the environment (`GITHUB_REPOSITORY`, `GITHUB_RUN_ID`, `GITHUB_REF`, `GITHUB_EVENT_NAME`, `GITHUB_SHA`); otherwise `local`. The commit and the source are recorded, never inferred later.
- `environments`: hash and descriptor for each project exported.
- `testFiles`: per test file, project, path, its current key, its closure list, `complete` and `method`, and its entries in the observed maps (`observed`, `observedDirect`, `observedModules`; `observedStartup` per project).
- `results`: per check, project, test path, kind, full name, location, key, outcome (`pass` or `skip`), duration.

What is exported: for each test file whose key in this worktree is computed and not pending, the results at exactly that key, when every check of the file at that key passed or was skipped. A file with any failure at its key is left out whole. A file without a current key is left out and counted.

Never in the file: failure text, run logs, environment values, absolute paths, the worktree id, the user, HOME. Export checks every path it writes is relative. A test file whose own entries (its path, closure, observed entries or result locations) hold an absolute path is left out, named with that path and counted; an absolute path in a project's shared entries (start-up paths, environment files) refuses the export (2026-11-16, #228, row 018-46). The export reads the store only and needs no daemon, but it needs keys the daemon has computed; with none it says so and writes nothing.

`squeal export [--out <file>]` (default `squeal-results-<commit8>.json.gz` in the working directory) prints the counts: test files exported, results, files left out by reason (no current key, a failure at the key).

### D3. Import

`squeal import <file> [--dry-run]` opens the store for writes (`src/cli/store-writes.ts`, as `retry` does today). It refuses a file whose format is unknown or whose key format differs from this Squeal's, and names both. Then, in one transaction:

1. An `imports` row: id, header, file hash, imported time. Created outside `schema.ts` like D1's tables.
2. Checks through `ensureCheckId` (ids are local), and results through `putMany` at the exported key, with provenance naming the import (D4), `commit_sha` from the header, `dirty` from the header, and `recorded_at` set to the import time so running daemons see the new keys through `StoredKeys` without a restart.
3. Closure lists: added only for a test file the store has no row for. An existing row is never changed.
4. Observed maps: an entry is added only for a test file that has none in the local map; an existing entry is never changed or merged. `observedStartup` is added only when the project has none. Reason: a merged set changes the local key and would re-key results the store already holds (`main-results.md` 3).
5. The environment descriptors from the file go into `environments`.

A result at a key no local worktree computes is stored and unused, and pruned under today's rules. The import never queues a run and never changes a local key, so under `baseline.onStart: lookup-only` it only adds results to look up (`result-import.md` Q6).

After the transaction it tells the running daemons of this repository, as `retry` does, and prints what it can know at once for this worktree: results added, and, per project, whether the export's environment equals this worktree's current one (D1), with the differences named. `--dry-run` writes nothing and prints the same.

Rejected: import through the daemon over IPC. The CLI already writes the shared store safely (WAL, short `BEGIN IMMEDIATE`), and an import must work before any daemon has started.

### D4. The imported origin

A result's origin is derived today, not stored: another worktree's id means `inherited` (`src/core/state/derive.ts`, `originOf`). An imported result gets a third kind, `imported`, with the import id, its source label (`CI run <id> on <repository> at <commit8>`, or `local export at <commit8>`) and its commit. It is current by today's rule, an equal key (vision principle 2: the key proves the same content and environment).

The import is marked in the provenance's worktree field with an id that cannot collide with a worktree id (worktree ids are 16 hex characters); `originOf` looks the id up in `imports`. Every `origin.kind` switch handles the new kind, and an older daemon that shares the store and meets a row it does not know must treat it as "no known origin", never fail. The worker confirms how `known_states` is read across worktrees before choosing.

Where it shows, beside `inherited` today: `status --full` (`Imported: N of M current from <source>`), the hook header's count, `why` (`Imported PASS from <source>`), and failure provenance.

### D5. What status says about imports

`squeal status --full` and `--json` gain, per import that has any result for this worktree's test files:

- how many of the exported test files are current here from the import: a file counts only when its current known states come from this import (validity `current`, origin `imported` with this import's id). An equal key alone is not enough (review wave-1-2 B1, 2026-11-08);
- for the rest, the count by reason, in this order: another result kept at the same key (the key matches, but this worktree's current result at it is its own, inherited or from another import, for example a local failure the add-only import did not replace); not adopted yet (the key matches, but the daemon has not taken the imported result yet); environment differs (with D1's named differences); closure list differs (also when the environment differs only in what D10 lets a pass differ in and the re-key was refused for this worktree's list, 2026-12-05, row 018-79: such a file read "environment differs" with no difference named); observed set differs; content differs (equal environment and lists, so a file's bytes differ: the expected case after the commit moved); no local key yet (amended 2026-12-05, row 018-81: a file with no local key reads "no local key yet" whatever its re-key record, list or environment says, tested right after an equal key, so a file this worktree cannot key never reads "closure list differs"; it is still listed last; where the store records a missing or non-regular runtime file for such files (spec 026 D28.3), `--full` names it once per import, `no local key yet (<path> missing)`, and `--json` carries it as `noKeyInputs`; the default text adds no line, the human, 2026-12-05).

The default `status` text speaks of the newest import only (the last one imported) and adds one line only when the environment, after D10's tolerance, blocks at least one of its files: `Imported results from <source>: N of M test files match this worktree; the environment differs for E (a; b; k more in squeal status --full)`. N counts files current from the import, kept at the same key, or not adopted yet. Only blocking differences are named; a Node difference that D19's line names is left out. Silence otherwise (principle 1): content that moved since the import's commit is the normal case. `--full` keeps every import and count (2026-11-11, row 018-32; replaces the earlier rule of one line only when every file's environment differs, and silence on a mix of reasons, review wave-1-2 N1).

**Amended 2026-12-07 (the human, row 018-84, task `d3f0cb7a`):** `--full` splits agent status from operator import diagnostics in `--json` as well as text. Default pathless `squeal status --json` omits `imports` completely (keeping `shared` and `shared.node`, computed cheaply from the newest import and reading older imports only when `shared.ref` is set and the newest import has a Node mismatch). Named reads without `--full` (`squeal status <paths>`, `squeal status --wait <paths>`, text or `--json`) skip import reads completely (zero import SQL). Explicit `--full` (pathless or named, text or `--json`) reads all imports, prints the `Imported:` lines in text, and includes `imports` in `--json`. `squeal start` reads import presence directly without running `readImportsOf()`. A later command split separating coding-agent status from operator diagnostics is tracked in [#365](https://github.com/hearsay-tools/squeal/issues/365).

### D6. Trust and principle 5

The user chooses the file in this slice, so trust is the user's. The design keeps the rule `result-import.md` Q3 sets for any later transport: only results from pushes to the default branch of the same repository. A forged file cannot make a pass stand for other content, because the local daemon computes every key; it can only lie about the outcome at a true key, as a teammate sharing a store could today.

Principle 5 ("Squeal does not replace ... CI. They stay the source of truth for results"): CI's runner produces every result; Squeal only carries results to developer machines and qualifies them, current only at an equal key and named as imported. Nothing in CI gates on Squeal, no CI run is skipped, and CI keeps its full suite.

### D7. The trial in cezar (CI change approved by the human, 2026-11-08)

Question: in a fresh clone of cezar at the commit CI exported, how many test files are current from the import alone?

Proposed CI change, one new file in cezar and nothing else: `.github/workflows/squeal-results-trial.yml`, `workflow_dispatch` only, non-gating, never in the merge queue's required checks. Its one job, on `ubuntu-24.04`:

1. Checkout of the dispatched SHA (a main commit), pnpm `12.11.2`, `pnpm install --frozen-lockfile`.
2. Node pinned to the developers' version (`v24.22.1` today; the dispatch takes it as an input). Only this job pins it; cezar's test jobs keep theirs.
3. Squeal installed from the release the developers run (the dispatch input names it; it must be a release with `export`).
4. `env -u CI -u GITHUB_ACTIONS squeal run --all --wait <ms>`, then `squeal export`. Removing the CI variables keeps Vitest's CI-derived config fields equal to a developer's; the export's header still records the GitHub run. Squeal's coverage provider is on by default, as on developers' machines.
5. Upload the export as an artifact, kept 7 days.

Cost: one full run of cezar's Vitest suite in one job (the browser group is `at: manual` and stays out), once, plus one or two re-runs if the first shows a cause to fix. No change to cezar's required checks, Node versions or merge queue.

Developer side, by a worker of this spec: a fresh clone of cezar at that SHA under `$TMPDIR` with its own store, `squeal import`, `squeal start` with lookup-only, then `squeal status --full --json`. Result: files current from the import, of all test files, and the D5 reasons for the rest. A second count in a fresh worktree of the existing clone shows what the shared store already gave. Findings go to `research/import-trial.md`.

Not chosen: the steps inside cezar's merge-group test job (it touches the gating path, and Squeal cannot yet read Vitest's own report: `main-results.md` 4 B); a scratch repository (it would not answer the question for a real project).

### D18. The project's pinned Node runs the daemon

The human, 2026-11-11: a session's own Node must not decide whether shared results count. When the project pins one exact Node version (`.node-version` or `.nvmrc` at the worktree root, `x.y.z` with or without a leading `v`) and that exact version is installed, the daemon is started with that Node binary instead of the one the hook runs on, and that Node's directory comes first in the daemon's `PATH`, so a test that starts `node` gets the same version. The key does not change: it already holds the daemon's `process.version` (D1). Installed versions are found where common version managers keep them (nvm, fnm, volta, asdf, mise, n) and on `PATH`; nothing is downloaded or installed. A range or alias (`lts/*`, `26`) is not resolved. With no pin, no exact pin or the version not installed, the daemon runs on the hook's Node as today, and D19 says so. `squeal.config.json` `node: "session"` keeps the hook's Node.

### D19. Status names a Node mismatch

When `shared.ref` is set and the fetched results were recorded on another Node version than the daemon runs, status says it once, in plain words, with both versions and what to do: install the pinned version (D18), or why it was not used (no pin, a range, not installed). Imports that differ only in Node are counted in that line, not one by one.

## Testing

- D1: equal parts give equal hashes and any one changed part changes the hash and appears in `describeDifferences`; descriptors carry no value of an allow-listed variable or a config field.
- D2 and D3: a round trip between two fixture stores. Export from store A, import into an empty store B with the same files: every exported file is current in B with origin `imported`. Then the same with B already holding a different observed entry for one file: that entry is unchanged and that file reads "observed set differs". A file with one failure is not exported. A key-format mismatch is refused. The export holds no absolute path and no failure text (a test greps the file).
- D3: a running daemon sees imported results without a restart.
- D4: `why`, `status --full`, the hook header and failure provenance name the import; an unknown origin kind read by the older reader path does not throw.
- D5: each reason, in order, from fixtures.
- Verification as `docs/process.md` says: affected checks through `squeal status --wait`, CI for the full suite.

## Open questions

1. `CI=true`: should Squeal treat the CI-derived Vitest fields as equal for imported passes, so CI need not remove the variables? Owner: the coordinator, after the trial, as a proposal to the human.
2. Observed sets: is a subset rule (accept when the local set is a subset of the export's) safe? Owner: the trial's findings.
3. Transport and automatic import (git notes ref written by CI on main, read at daemon start and on a `HEAD` move). Owner: the next slice's spec section, after the trial.
4. Failures in exports, held on import. Owner: the next slice.
5. Squeal's cost in a CI test step (`main-results.md` open question 1). The trial job measures a separate run, not the step; owner: the next slice.

## References

- `research/main-results.md`, `result-import.md`, `remote-store.md`, `ci-run.md`, `ci-reuse.md`.
- `docs/decisions/0002-content-keyed-shared-store.md`.
- Spec 011 C4 and row 011-159 (held failures, lookup-only), spec 015 (coverage provider in the key).

---

# Second slice: results from the CI run the project already does

Stage: approved by the human 2026-11-09 (fetch only with `shared.ref`; trust bound is push access; cezar pins the latest Node 26.x). Written from `research/import-trial.md`, `ci-step.md`, `transport.md` and `key-rules.md`.

## Problem

The first slice works: a CI export made 1,589 of 1,817 cezar files current in a fresh clone (`import-trial.md`). But the export came from a separate 83-minute job, a person had to pass the file by hand, and three rules cost matches: CI's `CI=true` Vitest fields (the trial removed the variables), node:test's absolute `execPath` (127 files), and the shared observed union (236 files in a clone with a busy store).

## Goals

1. The export comes from the test step the project already runs, with the project's runner unchanged, at about +3% CPU per shard, and a short job after the shards; no added wait for a merge.
2. CI publishes one export per main commit on a git ref, `refs/squeal/<sha>`; Squeal fetches and imports the right one in the background, without a command and without blocking a hook.
3. An export made with `CI=true` matches a developer's key for passes; node:test keys no absolute Node path; an import matches at the export's commit whatever the local observed union holds, with no new wrong-pass exposure.
4. Works for any project and CI; no number tuned to this host.

## Non-goals

- Squeal scheduling the suite in CI (`ci-step.md` option A: about 1.9 times the runner time).
- ~~Squeal's coverage provider in CI~~: reversed by spec 020 D13 (approved through row 020-08 by the human, 2026-11-10; row 020-08a): "`ci record` adds Squeal's coverage provider through `configOverride.coverage` in its `start` wrap" and writes the records into a `squeal-ci-part/4` part (D8). Imported files still keep "no coverage" until a local run: "Exports (`squeal-results/1`), keys and `KEY_FORMAT_VERSION` do not change. [...] Imported files keep no coverage; records travel in parts only" (020 D13.3).
- Failures in exports; exports for main commits whose merge group reused a PR run (none now; `ci-step.md` open question 3).
- Attestations or signatures (`transport.md` 5): an opt-in later.
- Any change to the observed union or a `KEY_FORMAT_VERSION` raise.

## Design

### D8. Recording in the project's test step

`squeal ci record [--out <dir>] -- <the project's test command>` runs the command unchanged and returns its exit code. It adds two things through the runner adapter: Squeal's observed-read recorder (the one the daemon already uses) and a results writer. Each test file's outcome, checks, duration and observed reads with the content hash of every input it read, the part's shard (`index/count`) and whether its tree was clean, plus each project's environment descriptor (D1), go to one part file per process in `<dir>` (default `squeal-parts/`). No daemon, no store, no keys. **Condition (the human, 2026-11-09):** nothing may change the tests' input files while the recorded command runs. The evidence rule of D9 catches changes made through Node's file calls in the command's processes, children and Workers started with an environment of their own included, and an outside rewrite that a later read through Node sees; a read through an already open descriptor, file handle (its numeric descriptor too) or directory handle hashes the file again at that read, and a child or Worker whose environment names another recording withholds every path, so the command's part is left out of the export (row 018-23, 2026-11-10; re-review of 0.1.425). Amended 2026-12-12 (row 018-110, reviews 0.1.805 and 0.1.805-r2): the process that withholds records why, beside the withhold: `foreign`, a child or Worker whose environment names another recording; `unhooked`, a `SHARE_ENV` Worker whose `NODE_OPTIONS` runs a `--require` ahead of the hooks. It also records the test file it runs under, when that can be told: node:test's file, or the outermost Vitest test file recorded for it. Each hooked thread records the children it starts in the recording's own evidence directory, never in a child's environment, so no program sees the records and no other recording reads them. An async child is recorded under its own pid and start time. A sync spawn's child has no pid before it ends, so it is credited to its parent's one thread waiting in a sync spawn, and only when no other thread of that process is starting a child. A process finds its record through its parent chain (`/proc`). Where two threads could have started it, or elsewhere than Linux, the file is unknown, never another test's. `ci record` prints one line with the cause and the files, shown with control characters escaped. It says to run those tests outside the recorded command, and, for a process tied to no known test file, to move it or its setup step out. The file never decides a withhold: the whole part stays withheld. A program outside Node, or a Node process the hook does not reach, can still make the export certify content the test did not see when no read through Node sees its change: between a hash and the read it stands for, or in a file only native code or that program reads (`reviews/wave-5-0.1.421-r3.md`, `reviews/018-23-0.1.424.md`); `squeal ci record --help` states the condition. Vitest first; other runners say "not supported" and change nothing. ~~No coverage provider is added.~~ **Coverage records (spec 020 D13, row 020-08a, 2026-11-10):** "`ci record` adds Squeal's coverage provider through `configOverride.coverage` in its `start` wrap. It maps each completed whole file's payload in a worker thread, from what Vite read, and writes the records into a `squeal-ci-part/4` part. It adds nothing when the run's resolved config already has `coverage.enabled`, or when Node lacks `process.getBuiltinModule`. The part names why. It never changes the exit code. An error of its own is recorded as a reason in the part. A file gets no record with `isolate: false`, with a test name filter, inside a batch of several files, when unfinished, or when its closure imports `node:inspector`." Readers of format 4 accept format 3, and `ci export` leaves out a file whose worker ran `node:inspector` beside the provider (020 D13.4); its export is otherwise unchanged. The provider's cost was +22% CPU on 30 short files at a host load of 24 to 35 (020 D13.7), above Goal 1's +3%; row 020-08c measures a real shard. `squeal ci record --help` says when the provider is added and when it is not. **Recording is invisible to Node (row 018-107, 2026-12-11):** once Squeal's hooks have loaded, each recorded Node process and Worker sees the `NODE_OPTIONS` its starter gave it, unset and empty kept apart, and none of `ci record`'s own variables (`SQUEAL_CI_*`, `SQUEAL_OBSERVE`); the hooks keep their settings for themselves and still put them into every child and Worker they start. One exception (review 0.1.803-r3 S1): a Worker that shares its starter's environment (`SHARE_ENV`), when Node would run a `--require` named by that shared `NODE_OPTIONS` before any hook could load, runs unchanged, without the hooks, and the whole run's evidence is withheld, so nothing from that run can be exported. The top-level command sees the job's own `NODE_OPTIONS` without Squeal's recorders. A wrapped function keeps its source text, and the hooks write their own files through calls a test's own wrappers do not see. A program outside Node, such as a shell, still sees Squeal's hooks in `NODE_OPTIONS`, as under the local daemon; a test that inspects a shell's environment can see them. node:test's own recorder variables (`SQUEAL_NODE_TEST_*`) stay visible, as under the daemon. `squeal ci record --help` states this.

### D9. The export job after the shards

`squeal ci export --parts <dir>... [--out <file>]` runs in a fresh checkout of the same SHA after every shard has passed. It takes the union of the parts (each test file is in exactly one shard), refuses parts whose environment descriptors differ for one project, computes closures from the static graph plus the recorded observed sets, computes keys as the daemon does, and writes the export of D2 (passes and skips only). It also refuses parts made with `snapshotOptions.updateSnapshot` other than `none`, parts whose other snapshot options differ, an incomplete shard set (for Vitest parts across independent suites, shard completeness and uniqueness are checked per pairwise-disjoint project set, each with its own `1/N..N/N` sequence; overlapping project sets and empty-project parts beside named projects are refused; row 018-78, #276, 2026-11-24), and ~~files with two checks of one name~~ files with two checks of one full name unless every check has its location (row 018-43, 2026-11-12: `ci record` turns on Vitest's `includeTaskLocation`; a repeated name is keyed as `name (line N)`, as the daemon names it); it keys a file only when every input has evidence the run took while reading it (a content hash at read, a names hash at listing, absence at a probe), no write during the run cancelled it, and the export checkout matches it (2026-11-09, the human's single-owner rule after two reviews of 0.1.421). A regular file's evidence is the read's identity, certified at the end (row 018-107, 2026-12-11). The hook records the file's `lstat` signature (device, inode, size, modification and change times) and the time of the read, and opens nothing, so recording never drops a lock that the process or any of its threads holds, SQLite's included. After the command, `ci record` takes each such path's signature and content hash in a child it kills past D30's limit, never in its own process (D30). The read's evidence is that hash only when the signature then equals the read's and the file was not modified or changed within `SETTLED_MS` (2 s) before the read; any other read cancels the path (D31). A read through a descriptor the run itself opened is hashed through that descriptor at the read. A listing, a symbolic link and an absence are evidence at the read, as before. The job is not in the merge's required checks. Amended 2026-12-12 (row 018-110, review 0.1.805): a file whose shard's part was withheld whole (`touched: "all"`, D8, D31) is left out under its own reason, "whose recorded command started a process its recording could not follow (see ci record's log for details)"; the first three such files are named with that reason. It is not counted as a file whose inputs here are not what its shard read. The part holds nothing more, so the export names no process or test file as the cause. The shared regression cases are `test/contracts/ci/` and `test/contracts/cli/ci-cases.ts` (spec 032 D13).

### D10. CI fields equal for imported passes

For an imported pass, the import compares environment descriptors with these resolved Vitest fields treated as equal: `allowOnly` only when the export ran with `false` (2026-11-09, review wave-5 B2), `watch`, and `browser.*` when `browser.enabled` is false; and coverage options (a shard may run with Squeal's provider since spec 020 D13, a daemon with coverage off runs without it; D13.6 keeps this tolerance). A browser-mode project keeps `browser.*` keyed. Every other field must be equal. Reason, from `ci-step.md` 3: a pass with `allowOnly: false` and no watch implies the same pass locally; `headless` and `ui` change a browser project's run. Failures never import (D2), so the direction is only CI to local.

### D11. Re-keying at import

The import does not need the exported key to equal the local one. For each exported file it computes, with the local daemon's own rules, the key that file has under this worktree's closure list and environment, but with the file blob ids of the export's commit (Squeal's file hashes are git blob ids; `git ls-tree` of that commit gives them), and with D10's fields taken from the local environment. It stores the exported results at that key. A local daemon at a commit with the same content then computes the same key and finds them; at other content it does not. This is `key-rules.md` option d: it matches all 1,589 Vitest files at the export's commit in a fresh clone and in a busy store, and keeps today's exposure, because the union still enters every key. A file whose closure the export's commit lacks (a path absent there) is not imported. The export carries each file's per-file key parts (installed-dependency and runtime segments, which the store does not keep) as `keyParts`; the import re-keys a file only when its exported key reproduces from the export's own closure list at the export commit with those parts, else it stores at the exported key as D3 does (2026-11-09). ~~It also re-keys only when this worktree's closure contains every input of the exported closure, observed files and listings included (2026-11-09, review wave-5 B1).~~ **Amended 2026-12-05 (the human, row 018-79, option A of `research/import-shared-closure.md`):** It also re-keys only when the list this worktree keys the file by contains every input of the exported closure, observed files and listings included (2026-11-09, review wave-5 B1). That list is the worktree's own: its daemon's, or, for `squeal import` with no daemon of this worktree, the stored list with this worktree's declared inputs at the export's commit and the shared observed entries. It is never a list another worktree stored: the one stored row per test file is the last walker's, and a branch that deleted a declared input refused every import of its project for every worktree (Squawk, 2026-12-04: 0 of 114 browser specs). Each worktree re-keys an import of its start point for itself, when the import lands and again when its list of an imported file changes, from the export it keeps beside the import (`<git-common-dir>/squeal/exports/<sha256>`, checked on read, the newest 8 kept; the coordinator, 2026-12-05, accepting worker 94f60a09's choice); another worktree's re-key never stands for its own. A stored import row (`import_files`) never changes once written: a re-key that lands a file elsewhere records it under another identity of the import, up to 8, so an older Squeal sharing the store reads every adopted pass current (2026-12-05, review 0.1.754-r2 B1, repair R3; past the bound the file runs locally). This replaces 018-70's second import (D14).

**Import pruning (amended 2026-12-07, the human, row 018-85, task `d3f0cb7a`):** The daemon's store prune (`store.sqlite`) prunes historical import tables (`imports`, `import_identities`, `import_files`, `import_exported_files`, `import_rekeys`) in bounded slices (`DELETE_BATCH` rows per short transaction, followed by `PRAGMA incremental_vacuum`). Primary imports and their `import_identities` siblings are pruned atomically as identity groups. The pruner always keeps the newest 5 primary imports (and their sibling identities), any import group within `store.retentionDays`, and any import group still referenced by a live worktree's `known_states` or `results` provenance; `import_rekeys` rows for dead worktrees are removed as well.

### D12. node:test keyed without a path

node:test's environment drops `execPath` and keys the project's Node by `process.version`, `process.versions`, a hash of `process.config`, and its `platform` and `arch` (`key-rules.md` 1). This also covers two builds of one version, which the path covered only by accident. The build is keyed as one hash, `nodeBuild`, in place of `execPath`. Cost: every node:test key moves once, so node:test results re-run once per store (cezar: 126 files, about 10 min summed); no adapter version raise is needed (2026-11-09, row 018-19); Vitest and pytest keys do not move.

### D13. The ref and its writer

`squeal ci publish <export> [--keep 100]` writes a parentless commit whose tree holds the export, pushes it as `refs/squeal/<sha>` (one ref per main commit, so writers never conflict), and deletes refs beyond the newest K main commits in the same push (`transport.md` 1, 2). It runs in the export job, which alone has `contents: write`; the test jobs keep `contents: read` and run no publish. For a merge queue, the SHA is `merge_group.head_sha` (`ci-step.md` 5); D14 only takes it once that SHA is on main.

Amended 2026-12-10 (the human approved `research/ci-incremental-pr-runs.md` 3 and recommendation 3 and `research/ci-runner-savings.md` recommendation 1; row 018-87):

- **No publish from a pull request.** `ci publish` refuses, before it reads the export, when `GITHUB_EVENT_NAME` is `pull_request` or `pull_request_target`, exits 1 with "...; published nothing", and the action turns that into a warning (D20). Code a pull request brings can then never write a ref the reader trusts; a PR's own results belong in a cache scoped to that PR, never in `refs/squeal/*`.
- **Orphan refs are pruned.** A merge group that never lands leaves a ref whose commit is on no branch (in squawk on 2026-12-10, 120 of 215 refs, 452 MB). The same push that prunes beyond `--keep` also deletes each ref whose commit is not on the published commit's first-parent line and whose results commit, dated with the export's creation time, is older than 24 hours: no queue keeps a group that long, so the ref of a group still in flight, or of a main commit newer than this checkout, is never taken. The age is read from the results commits only, without fetching their export blobs. A shallow checkout cannot place older main commits, so it deletes no orphan and says so, as before. A ref whose age cannot be read is kept. `--keep` and its count of main commits are unchanged. Amended the same day after review `reviews/0.1.784.md` (B1, B2): a commit counts as placed when it is on the first-parent line of the published commit or of the remote's current default-branch tip, so a publisher that runs late from an older commit never takes newer main commits' refs; when that tip cannot be listed or this checkout does not hold it, or a first-parent walk is cut short by its limit or fails, no orphan is deleted in that run. The age rule assumes the export's clock and the publisher's agree within the 24 hours (`reviews/0.1.784.md` S3); a future date keeps the ref.
- **Where the job sits.** The README's example runs export and publish in one job after the test shards (`merge_group` with a merge queue, else `push` to main), with `contents: write` and the token handed only to the publish step, and keeps that job out of the merge queue's required checks: `main` then moves without waiting for it, and a developer's daemon imports the nearest published ref (D14) for the minute or two before the new one appears (`ci-runner-savings.md` 2g: 127 s p50 on each green merge group in squawk). Splitting export (`contents: read`) from publish (`contents: write`, no repository code) stays the variant for stricter token isolation.

### D14. The reader

When a project's `squeal.config.json` sets `shared.ref` (for example `"refs/squeal"`), the daemon, at start and when the worktree's nearest main commit changes, picks the nearest first-parent ancestor of `merge-base(HEAD, <remote>/<default branch>)` that has a ref, fetches that one ref in the background with `--no-write-fetch-head --no-auto-maintenance`, `GIT_TERMINAL_PROMPT=0`, ssh `BatchMode` and a kill timer of a few seconds, and imports it (D3, D11). It never edits the user's git config, writes no local ref and no `FETCH_HEAD`, and imports only an export whose commit is on the default branch's first-parent line and whose header names that commit. A failed or slow fetch means local runs, with one status note. One export per start point; no gap filling from older exports. While the start point's own ref is missing, the reader lists again every `shared.lookAgain.everySeconds` (default 30) for up to `forSeconds` (default 600; 0 looks once), until the start point moves or the daemon closes; the last look is due at the window's end, and a look that starts up to 1 s after it still lists, since a timer never fires early (review 0.1.588-r2; the coordinator, 2026-11-21); a later look lists nothing, with one status note when it gives up (row 018-70). ~~An import that lands before the revision that moved the start point has stored its closure lists is imported again after it, so files whose closure gained a path re-key (018-70).~~ A file whose list changes after the import re-keys from the kept export (D11 as amended 2026-12-05, row 018-79; replaces 018-70's second import). **Amended 2026-12-07 (row 018-86):** an async closure walk (`resolveClosures`) buffers its per-file `onListsChanged` notifications and flushes them in one batch when the walk finishes (including on partial error/abort), and the reader coalesces bursts of `listsChanged` notifications on a trailing timer (`REKEY_COALESCE_MS = 500`, capped at `REKEY_MAX_WAIT_MS = 2_000`; cancelled on `close()`/`nudge()`; flushed immediately by `idle()`), instead of decoding the kept export once per 3–4 files on microtasks during a multi-hundred-file walk. The reader does not hold queued runs while it waits: files still queued when the import lands take its results, a running file finishes (the human, 2026-11-21: a known limitation, documented in the README; publish before main moves to avoid it). A project without `shared.ref` fetches nothing: the project opts in by policy (decision filter 5), not each developer.

### D15. What the agent and the human see

Imported results keep D4's origin, now `CI run <id> at <commit8>`. Status names a fetch failure once, "observed set differs" when the static lists agree but the observed sets do not, and that imported files have no coverage record. Default status stays silent when an import works (principle 1).

### D16. Principle 5 and trust

CI's own runner runs the project's own command; Squeal adds a recorder and reads what it wrote, and nothing in CI gates on Squeal. Trust is repository write access: anyone who can push to the repository can write `refs/squeal/*` (rulesets cannot protect such refs). A forged export can only lie about an outcome at a true key, which a local run of a changed file corrects (D6).

### D17. Proof in cezar (proposal; each cezar change needs the human)

1. Node: one exact version in a file (`.node-version`) read by `setup-node` in the Vitest shards and by developers. Today cezar's shards run `lts/*` (26.13.0) and developers 24.22.1; which version to pin is cezar's call.
2. The four Vitest shards run `squeal ci record -- <their current command>` and upload the parts as an artifact.
3. A new job after the shards, outside the required checks, with `contents: write`: download the parts, `squeal ci export`, `squeal ci publish --keep 100`.
4. `shared.ref` in cezar's `squeal.config.json`.
Then one measurement row: CPU and wall time of the shards against the same SHA's earlier run, and the share of files current in new worktrees from the fetched export over one day.

### D20. A CI setup that follows Squeal's releases

The human, 2026-11-11: people who set up CI must not have to track Squeal releases. Squeal ships a GitHub Action in its own repository, `hearsay-tools/squeal/ci`. A project writes `uses: hearsay-tools/squeal/ci@v0` once. The action needs no download: GitHub checks out the action's repository at the tag, and the released bundles are committed there. It puts a `squeal` command on `PATH` for the job's later steps (`squeal ci record -- <command>`, `squeal ci export`, `squeal ci publish`, D8, D9, D13).

1. Tag. Every release moves the tag `v0` to the release commit (`docs/process.md` 6a). `v0` stays on releases whose CI setup is compatible: the action's inputs, the commands it provides and their arguments. A release that breaks a CI file written for `v0` starts `v1`; `v0` stays on the last compatible release. A key format change (D1) is not such a break: CI and developers follow it within hours. A project that requires exact commit pins pins the action's commit; Dependabot and Renovate update `uses:` pins on their own; each release also carries a plain `v<version>` tag, since Dependabot does not read `squeal--v<version>` as a version (2026-11-11, row 018-33).
2. Never fails the user's CI. If the setup cannot run (for example a Node older than Squeal supports), the action warns in the job log and summary and still exits 0, and the `squeal` it provides passes through: `squeal ci record -- <command>` runs the command and exits with its code; `export` and `publish` warn and exit 0. When Squeal itself fails inside `squeal ci record`, also before the command starts, the command still runs and its own exit code decides the step. When `export` or `publish` refuses or crashes, the action's `squeal` prints a GitHub warning and a step summary line with the command and its first error line, and exits 0; a usage error (exit 2) still fails, since it is a mistake in the CI file (2026-11-11, row 018-33). The project needs no `continue-on-error`. Recording does not change a test's outcome: a command passes recorded exactly when it passes unrecorded, within D8's limit on programs outside Node (row 018-107; `test/ci/record-hidden.test.ts` pins it for Vitest and node:test). A read the operating system never ends at the end step holds only a child `ci record` kills, never `ci record` itself (D30; `test/ci/record-exit-reads.test.ts`).
3. A user section in the README shows the whole setup (shards, export job with `contents: write`, `shared.ref`), with the exact-pin alternative.

### D21. Status names a Squeal mismatch with CI

When the reader refuses an export because CI ran a Squeal with another key format (`importRefusal`), status says so once, in plain words, with both Squeal versions and what happens next. Example: "CI results not used: CI ran Squeal 0.1.431, which records results in a different format than this Squeal (0.1.440). They are used again when CI and this machine run releases with the same format." The direction (CI older or newer) changes only the versions. The internal key format numbers go to `--full`. Silent when formats are equal (principle 1). The reader keeps one stored record per worktree, cleared when an export of the same format arrives, rather than a note that other notes can push out (2026-11-11, row 018-34).

## Testing

D8 and D9 on a fixture with two shards: the union, a refused environment mismatch, a refused snapshot update, exit codes passed through. D10: each tolerated field equal for a pass, a browser project still keyed, any other field still keyed. D11: an import into a store whose union holds extra paths makes the file current at the export's content and not at other content. D12: a node:test environment at two paths with one build is equal; two builds of one version differ. D13 and D14 on a scratch bare repository: publish, prune, fetch of one ref, offline, a ref off the default branch refused, nothing written to the user's config. Key-format alarm unchanged except the node:test adapter case.

## Open questions

1. Decided 2026-11-09: fetch only when the project sets `shared.ref`; push access is the trust bound.
2. The real CPU and wall cost of D8 in cezar's shards, and whether cezar's read sets vary between runs at equal content. Owner: the D17 measurement row.

# Third slice: node:test results from CI

Stage: approved by the human 2026-11-20 ("Design: Approve"); building in wave 19 (`tasks/wave-19.md`). Written from `research/ci-other-runners.md` and the human's answers there (2026-11-20, task 7eba4a3d). pytest is out of this slice.

## Problem

`squeal ci record` records Vitest only (D8). node:test files never come from CI, although their keys already travel: in cezar, 148 of 148 node:test keys were equal between a developer clone and a CI-shaped clone at one commit (`ci-other-runners.md` 4). They are about 148 of cezar's 1,956 test files, and every new worktree runs them again.

## Goals

1. `squeal ci record` records a node:test command: each test file's checks, outcomes and durations, the modules each file's processes loaded, read evidence (D9), the Node it ran on and its flags.
2. `squeal ci export` keys node:test files as the daemon does, beside Vitest files in one export, and leaves out a project whose Node or flags differ from its `nodeTest` entry.
3. An imported node:test pass counts where a developer runs with Squeal's coverage on, as D10 does for Vitest.
4. The project changes one thing: it adds Squeal's reporter to its node:test command in the recorded step. Squeal adds no reporter through `NODE_OPTIONS` (the human, 2026-11-20).
5. `KEY_FORMAT_VERSION`, `NODE_TEST_ADAPTER_VERSION` and the export format `squeal-results/1` stay as they are. Nothing fails the user's CI (D20.2).

## Non-goals

- pytest (its keys hold the interpreter's path; `ci-other-runners.md` 3).
- Coverage records from node:test in CI, as 020 D13 makes them for Vitest: a later row (the human, 2026-11-20, answer 3).
- Keying tools a test starts from `PATH` (npm, pnpm, git): not decided, for any runner (answer 4).
- A node:test run in CI that differs from the daemon's run shape: `--test-isolation=none`, name filters, `--test-only`, `--watch`.

## Design

### D22. `ci record` for node:test

`squeal ci record` adds the node:test recording when the project's `squeal.config.json` has at least one `nodeTest` entry, beside the Vitest recording when Vitest resolves (D8). One command may run both. With neither, it runs the command and records nothing, as today. It puts a CI hook (`node-test-ci.cjs`) and then Squeal's unchanged node:test module recorder (`runtime/recorder.cjs`) first in `NODE_OPTIONS`, with the evidence hooks (D24), and adds no reporter there (2026-11-20, row 018-47: the recorder is validity-path text, so the CI mode sits in a hook before it that sets the variables the recorder reads). The command, its output and its exit code stay the project's. Every rule of D8 holds: one part per recorded process, written after the command exits, into `--out` (default `squeal-parts/`); the condition that nothing changes the tests' inputs during the run; the cost line of row 018-29.

### D23. The reporter the project names

The project adds Squeal's reporter as a second reporter to its node:test command in the recorded step:

```sh
squeal ci record -- node --test \
  --test-reporter=spec --test-reporter-destination=stdout \
  --test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr \
  test/*.test.mjs
```

1. **The file.** `SQUEAL_NODE_TEST_REPORTER` holds the absolute path of the reporter in the Squeal that runs: `dist/ci/node-test-reporter.mjs` beside the bundled CLI. The CI action (D20) writes it to `$GITHUB_ENV`, so every later step's shell has it; it writes it also when the setup cannot run, since the file is in the action's checkout (D20.2). `ci record` also sets it in the command's environment, for a command run through `npm run` or `sh -c` and for CI systems other than GitHub's.
2. **The directory.** The project names none. The reporter writes the events of its `node --test` process into `ci record`'s private directory, which `ci record` names in its settings variable, one file per process; `--out` stays the only directory the project chooses. Two `node --test` processes in one command (`npm run a && npm run b`) each write their own file.
3. **The destination.** The reporter yields nothing to its own stream, so its destination prints nothing; Node only requires one destination per reporter. The documented form uses `stderr`. When its own file cannot be written, it writes one line there, keeps draining the events, and the part holds no files; the command's exit code stays the tests' (review 0.1.579 B3).
4. **Outside `ci record`.** Without the settings variable the reporter does nothing, so the same command runs anywhere the variable is set.
5. **A missing reporter.** When the recorder saw test files run in a `node --test` process that left no reporter events, that process's part holds no files and names why: "this node:test command names no Squeal reporter; add `--test-reporter="$SQUEAL_NODE_TEST_REPORTER" --test-reporter-destination=stderr`". `ci record` prints the same line to stderr once. The exit code stays the command's.
6. **What it records.** Every event of the `node --test` process, encoded as the daemon's reporter encodes it (`runtime/reporter.mjs`, one encoding for both). The part builder turns them into checks with the daemon's own code (`run/report.ts`, `identity.ts`): full names joined with ` > `, `(line N)` on a repeated full name, skip and todo as `skip`, durations. Before the events, the reporter writes the process's header: `process.execArgv`, `process.argv`, its working directory, and the raw fields of the Node probe (`process.version`, `process.versions`, `process.config`, `platform`, `arch`).

### D24. Which test file loaded a module

The recorder runs in every Node process of the command and records module-load edges only in node:test's processes:

1. **A test file's process**: `NODE_TEST_CONTEXT` is set and `SQUEAL_CI_NODE_TEST_FILE` is not. The test file is the absolute `argv[1]`. Before any test code runs, the recorder sets `SQUEAL_CI_NODE_TEST_FILE` to it, and writes its edges under that file and its pid.
2. **A process a test spawned**: `SQUEAL_CI_NODE_TEST_FILE` is inherited. Its edges go to that file. ~~A child or Worker started with an environment of its own that lacks the variable is the D8 case: its reads withhold evidence (row 018-23), so the file is left out, never keyed without its loads.~~ A child or Worker started with an environment of its own gets the variable and the hooks back (`children.cjs`), so its loads join the file. The daemon does not see such a child's loads, so that file's CI closure can hold more than the daemon's: its key differs and the import does not make it current, a lost reuse, never a wrong key (2026-11-20, row 018-47).
3. **Any other process** (the `node --test` process itself, `npm`, a Vitest process): no node:test edges.

The edges are rooted and split as the daemon's are (`run/observed.ts` `observedClosure`): loads before the test file's entry are the project's preloads, the rest is the file's observed set. Read evidence follows D9: each loaded module needs evidence taken at its read. The evidence hooks are the ones the Vitest recording uses today, moved out of `src/runners/vitest/ci-runtime/` into a shared folder under `src/runners/` that names no runner (spec 016 D1; `test/runners/boundaries.test.ts`), so both runners load one copy. Where Node's module loader reads a file without the `fs` calls the hooks wrap, the recorder's load step takes the evidence from the bytes Node loaded. A file with an input that has no evidence is left out, as D9 says. A file with no recorded closure is left out of the part with a note; on a Node without `module.registerHooks` (before 22.15) no file is recorded (row 018-47).

### D25. The part, format 5

`PART_FORMAT` becomes `squeal-ci-part/5`. The header's `runner` is `"vitest"` or `"node-test"` (the runner's `runnerName`). A node:test part adds `nodeTest`: the `node --test` process's `execArgv` and working directory (relative to the root), its `--test-shard` as the part's `shard` (`1/1` without one), the probe's `version` and `nodeBuild` (hashed by `ci record` with the daemon's own function, 018 D12), and a hash of each variable an entry's `env` names, as the test file's process saw it. Vitest's fields (snapshot options, coverage) stay Vitest's; a node:test part has none. Readers accept formats 3, 4 and 5. A part of a command run with `--test-isolation=none` (`--experimental-test-isolation=none` on Node 22), `--test-name-pattern`, `--test-skip-pattern`, `--test-only` or `--watch` holds no files and names the flag: those runs either share one process for all files or run part of a file, a shape the daemon never runs.

### D26. Export of node:test parts

`squeal ci export --parts <dir>...` takes Vitest and node:test parts in one call and writes one export (D2). For node:test it builds the node:test adapter from the checkout's `squeal.config.json`, through the core `ciExport` as for Vitest; `src/cli/ci-export.ts` stops refusing a checkout where Vitest does not resolve when it has node:test parts. Per `nodeTest` entry:

1. **Which entry.** A recorded process belongs to the entry whose `cwd` equals its working directory and whose `argv` equals its `execArgv` without the flags the daemon sets itself (`--test`, the reporter and destination pairs, `--test-shard`, `--test-concurrency`, `--enable-source-maps`). A test file belongs to it when the adapter lists the file for that entry in the export checkout. A file of no entry, or of two, is left out and named.
2. **The Node.** The entry's probe in the export checkout (D18: the project's pinned Node) must give the part's `version` and `nodeBuild`. Otherwise the entry's files are left out, with one line: `node:test ran on Node v24.21.0; project "unit" runs v26.13.0 here: left out`.
3. **The variables.** Each variable the entry's `env` names must have the value the entry gives it. Otherwise the entry's files are left out, named by variable, never by value. Each variable of the project's `env.allowlist` must have, in the recorded run, the value the export job keys with; a part that did not record one leaves out its entry (2026-11-20, review 0.1.579 B2).
6. **Node options from the environment.** The project's own `NODE_OPTIONS` (Squeal's hooks left out), recorded per process in `nodeTest.nodeOptions`, gets the refusals of D25, and must equal the export job's own `NODE_OPTIONS`; otherwise the entry's files are left out (2026-11-20, review 0.1.579 B1). The strict rule costs reuse when only the recorded step sets, for example, `--max-old-space-size`: Squeal cannot tell which options leave a test's behaviour unchanged.
7. **Ownership before refusals.** A part is assigned to its entry by the files it ran before any Node, variable or shard refusal, so entries of one `cwd` and `argv` with disjoint files never refuse each other (review 0.1.579 B4).
4. **Shards.** The complete-set rule of D9 applies to each command's own `--test-shard` count, apart from Vitest's.
5. **Keys.** Closures from the static graph and the recorded observed sets, keys by the daemon's own code. No key part, adapter version or export format changes.

A refusal leaves out that entry's files and keeps the rest of the export: the D2 rule of row 018-46. A Vitest export is unchanged by node:test parts beside it.

### D27. Import: the coverage marker equal for node:test passes

`importDifferences` (`src/core/keys/environment-descriptor.ts`) applies D10's coverage tolerance to node:test too: for an imported pass, the node:test config's coverage marker compares equal whether it is present on one side, both or neither, in either form (with or without children). Every other node:test field stays keyed. D11's re-key takes the field from the local environment, from the same list (one owner for both). Reason, as in D10: CI records without Squeal's coverage, a developer's daemon runs with it (coverage on by default), and a pass without coverage implies the same pass with it.

### D28. The CI action and the README

The action (`ci/action.yml`, `ci/setup.sh`) writes `SQUEAL_NODE_TEST_REPORTER` (D23.1). The README's CI section shows a node:test step: the reporter pair to add, that the step must run on the developers' Node (the same `.node-version` as the export job, D18), and that an unrecorded node:test run on another Node can stay beside it. `squeal ci record --help` names the reporter variable and the refused flags. D20.2 holds: a missing reporter, a refused flag or a crash of the recording is a note, never a failed step. `v0` keeps moving: the action's inputs and commands stay compatible (D20.1).

### D29. Proof in cezar (proposal; the cezar change needs the human)

cezar's `unit-tests` job runs node:test on Node 24.21.0, its engines minimum, and stays as it is. A new job, in merge groups only and outside the required checks, on Node 26.13.0 from `.node-version`: `uses` Squeal's action at cezar's pinned commit, then runs both node:test suites (`package`, `scripts`) under `squeal ci record` with the reporter pair and uploads the parts. The `squeal-export` job downloads these parts beside the Vitest shards' parts when they exist; a missing or failed node:test job leaves the Vitest export as it is today. Each cezar unit-test job takes about 2 minutes today (merge-group run 44748111052, 2026-11-20); the recorded run adds about that much runner time per merge group, and nothing to the merge's wait, since the export job already waits about 4 minutes longer for the Vitest shards. Then one measurement: node:test files exported from the next merge-group runs, and how many become current in a fresh developer clone.

## Testing

D22 to D24 on a node:test fixture shaped like cezar's commands: ESM and CJS tests, a `--import tsx` TypeScript test, a test that spawns a Node child, a repeated test name, a skip and a todo. `squeal ci record` with the reporter pair writes parts whose files, checks, outcomes and observed sets equal what the daemon records for the same content; the command's stdout equals the same command without `ci record` (durations and pids aside) on Node 22, 24 and 26; the exit code passes through. A command without the reporter writes a part with no files and the D23.5 line. Each refused flag of D25 gives a part with no files and its note. D26: a fixture export from a CI-shaped clone (other path, HOME and TMPDIR) equals a daemon-made export of the same content, and its import makes every node:test file current in a developer clone, also with coverage on there (D27); a part from another Node, other flags or another `env` value leaves out its entry and names why; Vitest and node:test parts export together, and the Vitest part of that export equals its export alone. D27: the coverage marker present on one side compares equal for a pass; any other node:test field still keyed; Vitest unchanged. D28: the action sets the variable also when setup fails, and the reporter is a no-op without `ci record`. The key-format alarm and `test/version-sensitive.test.ts` stay quiet: no key moves.

## Open questions

1. Whether module loads that Node reads outside the `fs` calls (ESM, a `--import tsx` loader) get evidence through the load step as D24 says. The record row proves it on the fixture; a file without evidence is left out, never keyed wrong.
2. The recorded run's real CPU and wall cost in cezar's CI. Owner: the D29 measurement.

# Fourth slice: inputs nothing touched

Stage: approved by the human 2026-11-20 ("Spec D30-34: Approve"); building in wave 20 (`tasks/wave-20.md`). Written from `research/unread-inputs.md` (row 018-56) and `research/node-test-left-out.md` (row 018-55).

## Problem

D9 certifies a test file only when every input in its key has evidence taken at its read in the file's own command. Many inputs are never read there:
- a module that another shard loads lazily;
- a directory listing;
- a file declared in `squeal.config.json` `inputs` that only `git`, a shell or nothing reads.

In cezar's newest merge-group run (44808547913), 583 of 1,749 test files were left out for this reason, and 1,163 (66%) were exported. In the run that recorded node:test (44805319389), 113 of the 116 node:test files left out had only this cause. No input of these files differed from the commit; the export only lacked proof (`unread-inputs.md` 3).

## Goals

1. An input that no hooked process of the file's own command read, listed or wrote is certified when it had the commit's content at the start and at the end of the command.
2. In cezar, at least 98% of the test files of a merge-group run are exported (measured: 99% on both replayed runs).
3. No key, `KEY_FORMAT_VERSION` or adapter version changes. Every input with read-time evidence keeps D9's rule.
4. The remaining risk is the one D8's condition already names. `ci record --help` and the README say it.

## Non-goals

- Certifying an input from another shard's read alone (`unread-inputs.md` 1: not sound).
- Narrowing closures to what a run loaded (`unread-inputs.md` 2: costs local exactness, and does not help declared inputs).
- Certifying absent paths or paths `.gitignore` hides.
- The node:test graph keying fixes of `node-test-left-out.md` recommendation 2: a later row.

## Design

### D30. Endpoint hashes in `ci record`

`squeal ci record` hashes the checkout twice in its own process: before it starts the command, and after every process of the command has exited. It hashes every path the commit's tree holds, also when it is gone from disk, and the listing of each directory the tree holds (2026-11-20, row 018-57: untracked paths are not hashed; they are absent at the commit, so D33 never certifies them), as the key holds them (`hereOf`: a file by its blob id, a listing by its names hash). It runs no `git status` and starts no other program for this. A path whose two hashes are equal is **stable**. Cost measured: about 1 s per end for cezar's 4,967 tracked files (24 MB) at a host load of about 40. The time joins the cost line of row 018-29. Each round of hashing has a limit (2026-11-21, row 018-61): it gives up once its time passes the larger of 10 s and four times the time all paths would take at the rate measured so far; a stalled read stops the measured rate, so slow progress finishes and a stall does not. Past the limit, `ci record` reads no further path, prints one note, starts the command (or writes the parts) without endpoint hashes, and the export keeps D9 alone (D20.2). The second hashes also serve D9's end step (row 018-107): for each regular file `HEAD`'s tree holds, they take the signature through the descriptor they hash it with, before and after the read, and a file that changes while read has none. `ci record` certifies a hooked read of such a path from them. In the same child and under the same limit, they read every other path a hooked read took a signature of (an untracked file) the same way; without the second hashes (`HEAD` moved, no commit), a child of its own under the same limit reads them (review 0.1.803-r2 B6). `ci record`'s own process reads no file of the checkout. A path gone, no regular file, or changing while read at the end certifies no read. Once an end gave up (past its limit, or failed), no further read starts: every path without an end read cancels its reads (D31), `ci record` prints one note (`no end reads: ...` when the end reads gave up), and exits with the command's code (D20.2).

### D31. Touched paths

A path is **touched** by the command when a hooked process wrote it, read it with two contents, removed a tree above it, or listed a directory that later changed, or read a regular file whose signature at the end differs from the read's, that was modified or changed within `SETTLED_MS` before the read, or that is gone or no regular file at the end, or whose end read was never taken since an end gave up (D9, D30; row 018-107). When a child or Worker withheld its paths (row 018-23), every path is touched. Today `readRecorded` drops written and conflicting paths without a trace. It now returns them as the touched set, so a part can tell "unread" apart from "cancelled".

### D32. The part, format 6

`PART_FORMAT` becomes `squeal-ci-part/6`. A part adds:
- `stable`: the stable paths whose content differs from the commit's tree, each with its hash. Paths equal to the commit are implied by `commit`, so the part stays small.
- `touched`: the command's touched paths, or `"all"`.
- `unstable`: the hashed paths whose hash at the start differs from the hash at the end (2026-11-20, row 018-57: without it, a path a shell changed and did not restore would read as equal to the commit at both ends). D33 refuses a path in `unstable`. A part without `stable` and `unstable` had no endpoint hashing, and D9's rule alone applies.

Every part of one command carries the same two fields. Readers accept formats 3 to 6. A part of format 3 to 5 keeps today's rule.

### D33. The rule at export

`FileReuse.evidence` (`src/core/ci/reuse.ts`) is the one owner for `ci export` and the gate's `--parts` (020 D13.2, row 020-52). It certifies an input that has no read-time evidence in the file's own part when all of these hold:
1. The input is not in the part's `touched` set.
2. The input is stable in that part.
3. The input is present and not ignored, here and at the commit.
4. Its hash at the start, at the end and in the export checkout are equal.

Any other input keeps D9's rule. An input with read-time evidence never falls back to this rule. Its evidence decides, as today. The export report counts files certified this way apart, so a run says how much of its export rests on the rule.

### D34. The risk, stated

What remains: a program outside Node changes an input and restores it within the command, and only a program outside Node reads the changed content. Example: a shell overwrites `config.txt`, a test reads it with `cat` and passes, and the shell restores it before the step ends. The export then shares a pass that belongs to the temporary content. Today's export already does this when any Node process read the file first. D8's condition, accepted on 2026-11-09, covers it. The rule makes it possible without that first read. D8's condition and `ci record --help` are amended to say so. A change that is not restored makes the end hash differ, and the input stays left out.

A program outside Node also still sees Squeal's hooks in `NODE_OPTIONS` (D8). That can change such a program's outcome, not what the export certifies: it is an outcome difference, not a soundness one (row 018-107).

D9's end step rests on a write advancing the file's change time, and on the file times and the read times coming from one clock that does not step back during the command. Residuals, stated and not all tested: a write that advances neither time keeps the signature, so a file changed after a settled read with the same size is certified with its end content. That covers a filesystem whose change time does not advance on a write, and, on ordinary local filesystems, a write through a shared writable memory mapping (`mmap`) of the file made before the read, whose dirty page the kernel can write back without updating either time (review 0.1.803-r2 N3 measured it on Linux ext4). It also covers a file whose times come from another machine's clock (a network filesystem's server) running behind this one by more than `SETTLED_MS`. `ci record` compares the wall clock with a monotonic clock from before the command to its end step: when they moved more than `SETTLED_MS` apart, the clock was set or stepped, and no read is certified by its signature (one note); a read stamped outside that span cancels its path. A step and its reverse within the command that leave the two clocks within `SETTLED_MS` of each other are not seen (row 018-107).

A hooked read of an input that a program outside Node changes later in the command is no longer certified: its signature at the end differs. `research/unread-inputs.md`'s "today-node-read-first" fixture, exported before, is now left out (`test/ci/export-unread.test.ts`).

## Testing

The six fixtures of `unread-inputs.md` 1, run through `ci record` and `ci export`, with these outcomes:
- a module that a shell changes and restores, read by Vitest: left out;
- a module that a shell generates and removes: left out;
- a file that Node writes and restores: left out;
- a committed file that only `cat` reads: exported, correct;
- a file that a shell changes, `cat` reads and `git checkout` restores: exported, the documented residual of D34, pinned as such;
- the same with a Node read first: left out, since the shell's change after the Node read changes the file's signature (D9, D34; row 018-107).

Also:
- an input that a shell changes and does not restore stays left out;
- an absent input and an ignored input are never certified by the rule;
- a withheld child makes every path touched;
- a listing that a shell changes and keeps stays left out;
- parts of format 5 export exactly as today;
- the export report counts files certified by the rule.

Acceptance in cezar: the first merge-group run after the release exports at least 98% of its Vitest files. The key-format alarm and `test/version-sensitive.test.ts` stay quiet.

## Open questions

1. The cost of listing hashes and the size of a format 6 part on a real shard. The record row measures both on cezar's shard 3 fixture shape.
2. ~~Whether the gate (`squeal code --base --parts`) uses the rule as is.~~ Answered 2026-11-21 (row 018-64): it does; the gate now passes the commit tree to `FileReuse`.

---

# Fifth slice: CI PR selection, shard planning, carry-forward, content proof and negated inputs

Stage: approved by the human 2026-12-11 (written 2026-12-10 from `research/ci-select-command.md`, `ci-incremental-pr-runs.md` and `ci-runner-savings.md`; verified across 3 Claude Opus passes; human also approved the proposed `docs/process.md` step 6a release-proof wording).

## Problem

1. **Redundant PR test runs.** CI already publishes `refs/squeal/<sha>` for main commits (D13), carrying closures, observed reads, runner files and per-file `durationMs` across every exported runner (Vitest and `node:test`, and any future runner that exports `squeal-results/1`). Yet PR workflows either run the full suite or maintain custom diff scripts (Squawk's `scripts/test-changed.mjs` fell back to full Vitest on 8 of 11 recent PRs and ran near-full Vitest on 72% of 235 PR runs; `ci-select-command.md` 4, `ci-incremental-pr-runs.md` 1).
2. **Repeated work across pushes of one PR.** Over 22 multi-push Squawk PRs (98 pushes, 60 later pushes with a previous export), later pushes re-ran 57.8% of Vitest seconds against main's export alone; reusing the previous push's passing export cuts that to 28.7% (`ci-incremental-pr-runs.md` 2).
3. **Coarse `inputs` globs block per-spec selection.** `globToRegExp` (`src/core/keys/glob.ts`) rejects negated globs (`!pattern`). A browser or integration suite that declares `"packages/web/e2e/**/*.{ts,mts,mjs}"` pulls every spec into every other spec's closure, forcing all-or-nothing runs in both local daemons and CI (`ci-runner-savings.md` 2d).
4. **Duplicate full runs after non-test edits.** In Squeal's own CI, many `main` runs re-run the 14-minute full suite on code a passing candidate run already tested when only documentation or spec paths differ (`ci-runner-savings.md` 2h notes 37 of 70 `main` runs had code-identical passing candidates, before accounting for `docs/board/**` edits that are declared test inputs).

## Goals

1. `squeal.config.json` `inputs` supports ordered negation globs (`!pattern`) with per-rule matching everywhere (D35).
2. `squeal-results/1` carries each project's resolved test-file patterns for every exporting runner, failing closed on new files when a pattern cannot be compiled identically (D36).
3. `squeal ci select` runs stateless in a cold CI checkout (Node and Git only, no daemon, no store, no `node_modules`), selects affected test files per project across every runner present in the export (Vitest, `node:test`, and any future exporting runner), and plans duration-balanced fixed or dynamic shards per runner (D37, D38).
4. `squeal ci record --select <manifest>` filters Vitest specs in-process by removing proven-kept `(project, moduleId)` entries (never dropping unknown specs or new projects), avoiding Vitest positional substring filters and OS argument-length limits; other runners consume manifest views (`--format list -z` / `--format args`) (D39).
5. `squeal ci export --carry <export>... --select <manifest>` supports opt-in incremental PR carry-forward through PR-scoped CI caches, storing blob OIDs so carry exports remain verifiable after GitHub overwrites `refs/pull/<N>/merge`, never reusing failures, and never writing to `refs/squeal/*` (D40).
6. `squeal ci proof` proves full-suite tree equivalence against earlier full-suite passing commits using project-configured ignore globs only (zero hardcoded path names), guarding both declared `inputs` and export-observed reads, and reporting results via `$GITHUB_OUTPUT` without breaking CI steps (D41).
7. Every rule is runner-agnostic, repo-agnostic, and fails open to the full suite without breaking CI (D42).

## Non-goals

- Export-free static-graph selection (for repositories without published exports): deferred to a later slice; such repositories receive a full plan with a reason from `ci select`.
- Per-package dependency selection on lockfile edits: exports leave `keyParts.dependencies` empty today, so any lockfile change selects everything.
- Carrying coverage records in PR carry-forward exports: carry-forward is an opt-in policy switch kept off when a repository requires full merged PR coverage on later pushes.
- Squeal scheduling tests itself in CI (`ci-step.md` option A): the project's own runner and exit code stay in charge (vision principle 5).
- Hardcoding repository-specific paths (such as `docs/**`) anywhere in Squeal.
- Allowing PR runs to write `refs/squeal/*`, allowing `merge_group` to adopt PR exports, or allowing `ci proof` to accept selected PR runs as full-suite evidence.

## Design

### D35. Negated globs in `squeal.config.json` `inputs`

`createInputMatcher` (`src/core/keys/glob.ts`) evaluates one rule's input glob list in order:
1. A positive glob adds matching relative paths.
2. A glob starting with `!` compiles the remainder with `globToRegExp` and removes paths matched by earlier globs in the same list. A later positive glob in the same list re-includes paths it matches.
3. A list containing only `!` globs matches nothing.
4. A bare `!` or `!/...` (absolute after `!`) throws the same validation error as an invalid positive glob.
5. Map keys in `inputs` (`testGlob`) and every glob field outside `inputs` and `ci.proof.ignore` (D41) (`vitest.exclude`, `nodeTest`, `pytest`, `jest`, `slow.include`) still reject leading `!`.

**Per-rule matching everywhere (no flattened negation):**
- `inputGlobs()` (`src/core/keys/closure.ts:144-146`) currently flattens all map rules into one deduplicated list, which `src/core/scheduler/keying.ts` (`#isDeclared`, used by `updateDeclaredInputs` and `rekeyListings`), `src/core/scheduler/wake-hint.ts`, and `src/core/reach/declared.ts` compile flat. With `!`, flattening would let one rule's negation cancel another rule's positive glob and miss newly added or deleted declared inputs.
- Replace every flattened `inputGlobs` matcher with a **union of per-rule matchers**: a path is a declared input iff at least one rule's ordered `createInputMatcher` matches it. Drop the flattened `inputGlobs` matcher across `closure.ts`, `src/core/scheduler/keying.ts`, `src/core/scheduler/wake-hint.ts`, and `src/core/reach/declared.ts`.
- `unmatchedInputs` (`src/core/keys/closure.ts`) checks each negated glob (stripped of `!`) per rule against the set of files that rule holds just before it, read in order (so in `["a/**", "!a/**", "!a/x"]` the last glob removes nothing), reporting a negated glob that removes nothing once per glob text (amended 2026-12-11, row 018-88).

**Policy validation and older-release rollout:**
- Update `inputs` validation in `src/core/daemon/policy.ts` (`inputs: Leaf`, lines 50-59) so map keys use the strict positive-glob compiler (`compiles`) while input glob lists use a negation-aware validator (`compilesInputGlobs`).
- **Older-release compatibility:** older Squeal releases reject `!` in `inputs` (`glob.ts:15`), report a config problem, and apply the empty `inputs` default (`config-file.ts:7-8`), silently dropping every declared input in the file. A repository MUST upgrade its pinned Squeal release (CI action and local/daemon minimum version) to a release containing D35 before adding `!` to `squeal.config.json` `inputs`.
- **Key format:** configs without `!` produce byte-identical closures. Add a negated-`inputs` fixture to the key-format validity corpus and let the key-format alarm decide whether `KEY_FORMAT_VERSION` bumps.

Both local daemons and `squeal ci select` share `createInputMatcher` and per-rule evaluation, so narrowing an E2E `inputs` entry gives per-spec selection everywhere with no E2E-specific code in Squeal.

### D36. Project test-file patterns in CI parts and exports

To detect newly added test files without installing dependencies or running adapters at selection time, `ExportedEnvironment` (`src/core/store/transfer-bundle.ts`) adds an optional field (keeping `format: "squeal-results/1"` backwards-compatible; readers already ignore unknown fields):

```ts
export interface ExportedTestPatterns {
  readonly cwd?: RelativePath;
  readonly include: readonly string[];
  readonly exclude?: readonly string[];
  /** Whether wildcards match dot-prefixed segments; true for Vitest and node:test (amended 2026-12-11). */
  readonly dot?: boolean;
  /** True when the runner configured patterns Squeal cannot evaluate identically. */
  readonly unsupported?: boolean;
}
```

- **Vitest:** `src/runners/vitest/ci-runtime/vitest-ci.cjs` records each project's resolved `root`/`dir` (normalized as repo-relative `cwd`, or refused/omitted under D2's relative-path check), `include` (combining `config.include`, `config.includeSource`, and `config.typecheck.include` when `typecheck.enabled` is true), `exclude`, and `dot: true` (amended 2026-12-11: Vitest's `globProjectFiles` globs with `dot: true`) on `PartProject` in `squeal-ci-part/6` (optional field, readable by format 6 readers), plus the root config's `projects` globs (when configured). `ci export` copies per-project patterns onto `ExportedEnvironment.testPatterns` and records root project-discovery globs on optional `ResultsBundle.projectDiscovery` (keyed by runner name, for example `{ vitest: ["packages/*"] }`, ignored by older `squeal-results/1` readers) so D37 can detect newly added workspace packages.
- **Vitest extglob and dotfile fidelity:** Vitest's default `include` uses extglob (`**/*.{test,spec}.?(c|m)[jt]s?(x)`), which `globToRegExp` cannot compile directly (`src/cli/retry-unlisted.ts:190-193` already rewrites this pattern by hand), and Vitest matches dotfiles (amended 2026-12-11; the earlier text said it skips them, which Vitest 5.0.3 disproved). Share a single pattern compiler between `retry-unlisted.ts` and `ci select` that honours `dot` either way and converts supported Vitest extglobs accurately. Any pattern using syntax the compiler cannot evaluate identically (such as unsupported extglob operators or custom functions) sets `unsupported: true` (or is rejected as uncompilable at selection time).
- **`node:test`:** `ci export` populates `testPatterns` directly from each matched `nodeTest` entry's `cwd`, `include`, and `exclude` in `squeal.config.json`.
- **Future exporting runners (`pytest`, `jest`):** populate the same `ExportedEnvironment.testPatterns` field from their runner adapter or config in `ci export`, so `ci select` supports them automatically with no selection-code change.
- **Soundness fallback (amended 2026-12-11, row 018-99, reviews `0.1.792.md` and `0.1.792-r2.md`):** a project narrows only when at least one export that may keep its files (not blocked by a trigger, a matching environment) records `testPatterns` that compile exactly; its universe then comes from those patterns. Otherwise (no `testPatterns`, as in exports before `0.1.786`, `testPatterns.unsupported === true`, a pattern that fails exact compilation, or patterns only on a blocked export, which may be stale) `ci select` fails closed for that project (`full: true`, reason `missing-test-patterns`) whatever the diff: `ci export` leaves out a file that failed at the export commit, so the export's own `testFiles` cannot name it, and a modify-only diff would skip it. When no export may keep the project's files, the project is full through those exports' own reasons and `missing-test-patterns` is not added. A usable export without patterns beside a usable patterned one still keeps files: the universe is the patterned export's matches together with the other export's listed files, and the unpatterned export's added-file check (`missing-test-patterns` when an added file no closure covers) still blocks that one export.

### D37. `squeal ci select`: stateless export-backed test selection

```sh
squeal ci select [--base <ref>] [--to <commit>]
                 [--export <file|ref>]...
                 [--runner <name>] [--project <name>...]
                 [--target-node <ver>] [--target-platform <os>] [--target-arch <arch>]
                 [--match-runner-env]
                 [--format json|list|args] [-z] [--relative-to-cwd] [--out <file>]
                 [--shards <n> | --target-seconds <s> [--max-shards <n>]]
                 [--shard <i>/<n>]
                 [--github-output]
```

**Execution model and git history:**
- Stateless CLI reading only Git objects (`git diff-tree`, `git ls-tree`, `git show`, blobless `git fetch` of one ref when needed) and `squeal.config.json` at `--to` (default `HEAD`). Starts no daemon, opens no SQLite store, and needs no `node_modules`.
- `--base` defaults to `origin/$GITHUB_BASE_REF` when `GITHUB_BASE_REF` is set, else `origin/HEAD`, or fails open if no base ref resolves.
- **Shallow clones:** many CI jobs check out with `fetch-depth: 1`. The plan job should fetch commit history for `merge-base` and the bounded ancestor walk (for example `fetch-depth: 0`, or blobless `git fetch --filter=blob:none --depth=50 origin <base> <to>`). If `merge-base` or a non-carry export's commit is missing from local history, `ci select` fails open cleanly (`full: true`, reason `shallow-history`, exit `0`).

**Export discovery and integrity:**
- When `--export` is given (repeatable: local `.json.gz` file path or git ref), `ci select` loads those exports in order.
- When `--export` is omitted, `ci select` reads `shared.ref` from `squeal.config.json` at `--to`, walks at most 50 first-parent commits back from `git merge-base <base> <to>` to find the nearest commit with a ref under `<shared.ref>/<sha>`, and fetches that single ref bloblessly if absent locally.
- Every loaded export is validated with `decodeBundle` plus D14's ref-integrity checks: for ref-loaded exports, `header.commit` must equal the ref's SHA and lie on the first-parent line. `ci select` does not reject exports solely because `header.dirty === true` (CI exports commonly see untracked build artifacts, while D9 and D30-D33 already certify tracked inputs).
- **Explicit target environment (no planner-process drift):** `ci select` never compares an export's `nodeVersion`, `platform`, or `arch` against the planner process's own runtime unless `--match-runner-env` is passed. Instead, CI matrix jobs with multiple Node versions or OSes pass `--target-node`, `--target-platform`, and `--target-arch` explicitly (or run one plan per matrix environment). When `--target-node` and `--match-runner-env` are omitted, `ci select` defaults the target Node version to `.node-version` or `.nvmrc` at `--to` when present; if neither a target flag nor a Node pin file exists, `ci select` records `env-unchecked` on the export summary so an unverified environment is never silent. When a target check disagrees with a project's `ExportedEnvironment.descriptor`, that export is ignored for that project with reason `environment-mismatch`. (A `keyFormat` difference alone does not invalidate path-intersection selection.)

**Selection rule (runner-agnostic, per project, per test file at `--to`):**
1. **Whole-run triggers (for a given export `E` to `--to`):**
   - If the changed paths between `E` and `--to` touch any lockfile (`pnpm-lock.yaml`, `package-lock.json`, `yarn.lock`, `bun.lock`, `bun.lockb`, `uv.lock`, `poetry.lock`, `requirements*.txt`) or toolchain file (`.npmrc`, `pnpm-workspace.yaml`, `.node-version`, `.nvmrc`, `.python-version`, `pyproject.toml`) at **any directory depth**, or root `squeal.config.json` outside `inputs`, `coverage`, `lint`, `complexity`, and `ci.proof`, then `E` cannot keep any file (`full: true`, reason `global-trigger: <path>`).
   - For Vitest exports, if any added path at `--to` is a `vitest.config.*` or `vitest.workspace.*` file at any depth, or matches a glob in `E.projectDiscovery?.vitest` outside existing exported projects, then Vitest goes full (`full: true`, reason `new-project: <path>`, ensuring `shard_count >= 1` so new packages are never skipped by an empty matrix).
2. **Comparing `E` to `--to` (commit diff or carry state):**
   - If `E.header.commit` is readable locally, changed/added/deleted paths come from `git diff-tree -r --no-renames E.header.commit --to`, and `E`'s `inputs` come from `git show E.header.commit:squeal.config.json`.
   - If `E.header.commit` is not locally readable (typical for a cached prior PR push whose `refs/pull/<N>/merge` commit was overwritten), `ci select` verifies `E` using `E.carryState` (D40: per-path git blob OIDs with absent paths stored as `null`, git tree OIDs for listed directories including root `./`, the full map of trigger-named files at any depth, a canonical hash of `squeal.config.json` excluding non-trigger keys, and normalized `policyInputs`) compared against `git ls-tree -r --to` and `--to`'s `squeal.config.json`. If `E` has neither a readable commit nor `carryState`, `ci select` ignores `E` with reason `export-commit-unavailable`.
3. **Test-file universe at `--to`:** per project in the export, all tracked files in `--to`'s tree matching `testPatterns` (amended 2026-12-11, row 018-99: with no usable export recording exact patterns the project is full, `missing-test-patterns`; the export's `testFiles` no longer stand in, see D36's soundness fallback). Deleted files drop out.
4. **Keep vs select:** a test file `(project, path)` at `--to` is **kept** (skipped) iff **at least one** valid export `E` holds a passing entry for `(project, path)` AND none of these changed between `E` and `--to`:
   - any path in `entry.closure.paths`, `entry.observed.observed`, `entry.observed.observedDirect`, or `entry.observed.observedModules`;
   - any directory listing `dir/` in `entry.closure.paths` or observed listings, invalidated by **any added or deleted path at any depth below `dir/`** (and for the root listing `./`, any added or deleted path anywhere in the repository; `observed.ts:38-46`), or by a changed git tree OID for `dir` when comparing via `carryState`;
   - any runner/setup file in `E.environment.descriptor.files` or `E.observedStartup` for `project`;
   - any file matched by `squeal.config.json` `inputs` at `--to` (evaluated per rule with D35 negations) for `path`, OR any change to the ordered list of input globs applicable to `path` between `E`'s `squeal.config.json` and `--to`'s `squeal.config.json` (handling added, removed, renamed, or reordered map keys).
   Otherwise the file is **selected** with the first matching reason (`new-file`, `new-project`, `missing-from-export`, `closure`, `observed`, `listing`, `declared-input`, `runner-file`, `global-trigger`, `no-export`, `environment-mismatch`, `missing-test-patterns`, `shallow-history`, `export-commit-unavailable`).
5. **Projects without exports:** if `--project` names a project absent from all exports (or no export exists at all), that project gets `full: true` with reason `no-export` (never silently selects 0 files).
6. **Multi-export union (for D40 carry-forward):** when both a `main` export and a prior PR carry export are passed via `--export`, each file is kept if *either* export proves all of its inputs unchanged up to `--to`. A rebase or moved `main` needs no special case: `main` covers untouched files, the prior PR export covers files unchanged since the prior push, and files touched by both or failed on the prior push run.

**Assumptions and known limits:**
- Selection assumes test execution environment is held equal between the export run and the PR run (allowlisted `env.allowlist` values, runner CLI flags, and runtime-resolved config). Workflow changes outside the export's `descriptor.files` are not detected automatically unless tracked in `inputs` or `runtimeFiles`.
- Selection inherits Squeal's known observation limits documented in `research/ci-incremental-pr-runs.md` 2: unobserved reads not declared in `inputs` are invisible until declared, ~0.4% of files exhibit run-to-run observed-set variance, and the `stubborn-test-child.test.ts` edge case in the Squawk study remained undetermined. Merge queues and `main` still run the full suite as the safety net.

**Output format (`squeal-select/1`):**
```json
{
  "format": "squeal-select/1",
  "to": { "commit": "<sha>" },
  "exports": [
    { "commit": "<sha>", "source": "refs/squeal/<sha>", "squealVersion": "0.1.783", "keyFormat": 21, "distance": 0 }
  ],
  "full": false,
  "reasons": [],
  "projects": [
    {
      "project": "server",
      "runner": "vitest",
      "full": false,
      "selected": [{ "path": "packages/cezar/src/foo.test.ts", "reason": "closure", "estimatedMs": 1240 }],
      "kept": ["packages/cezar/src/bar.test.ts"],
      "keptCount": 1460,
      "unknownDurations": 0
    }
  ],
  "shards": [
    { "index": 1, "count": 4, "estimatedMs": 48200, "files": [{ "project": "server", "path": "packages/cezar/src/foo.test.ts" }] }
  ]
}
```
- `kept` lists the proven-unchanged relative paths per non-`full` project so D39's Vitest filter drops only proven-kept specs (never unknown specs or new projects). It stays in the JSON manifest (`--out`) and is never written to `$GITHUB_OUTPUT`.
- `--out <file>` writes the formatted output (`json`, `list`, or `args`) to `<file>` instead of stdout.
- `--format list` prints one sorted deduplicated relative path per line, or NUL-delimited with `-z` (for `xargs -0 -r`; with `--relative-to-cwd`, relativized to the single selected project's `testPatterns.cwd`).
- `--format args` prints runner-safe path arguments for non-Vitest runners:
  - for `node-test`: paths relativized to the entry's `cwd` with Node glob metacharacters (`*`, `?`, `[`, `]`, `{`, `}`, `(`, `)`) escaped in single-character brackets (for example `[` as `[[]`);
  - for `pytest`: one path per line suitable for `@argsfile`, failing closed to `full: true` if any selected path contains `[` (which pytest parses as a node-id parameter);
  - for `jest`: raw relative paths paired with Jest's `--runTestsByPath` flag (never positional regex args);
  - for `vitest`: rejected with exit `2` advising `squeal ci record --select <manifest>` (D39), because Vitest positional args are substring filters.
- Exit codes: `0` on any valid plan (including `full: true` fallback and empty selection), `2` on usage errors.

### D38. Duration-balanced shard planning and `--github-output`

- **Single-runner shard plans:** shard planning operates on one runner at a time. When an export holds multiple runners (for example Vitest and `node:test`), requesting `--shards`, `--target-seconds`, or `--github-output` without `--runner <name>` or `--project <name>...` narrowing to one runner exits `2` with a clear message naming the runners present.
- **Duration lookup:** for each selected file, `estimatedMs` comes from the newest input export holding a `kind: "file"` result for `(project, path)`. Files with no recorded duration receive the project's 75th-percentile file duration from the export (or `1000` ms if the project has none), counted in `unknownDurations`.
- **Full-plan shard count (never 0):** when `full: true` for any project in scope, `shard_count` is `--shards <n>` if given, else `--max-shards <m>` (default `8`) when `--target-seconds` is given, else `1` when neither sharding flag is passed (never `0`). If exports exist (for example after a lockfile edit), exported durations still balance all known files across shards `1..shard_count` via LPT; if no exports exist, `shards` holds `shard_count` entries with empty `files` arrays and D39 splits specs across shards in Squeal's filter.
- **Fixed shards (`--shards <n>`):** greedy longest-processing-time-first (LPT) assignment across shards `1..n` with deterministic tie-break on `(project, path)`.
- **Dynamic shards (`--target-seconds <s> [--max-shards <m>]`):** when `full: false`, computes `count = selected.length === 0 ? 0 : Math.min(maxShards, Math.max(1, Math.ceil(totalEstimatedMs / (targetSeconds * 1000))))` and packs with LPT (default `--max-shards`: `8`).
- **Shard determinism:** matrix shard jobs MUST NOT re-discover `refs/squeal/*` independently (a new ref published mid-workflow would split shards inconsistently). Shards either read the planner's `--out` manifest artifact (recommended) or re-run `ci select` pinned to the exact `--export <sha|ref>...` values emitted in `export_commits` with identical target-environment flags.
- **`--shard <i>/<n>`:** filters `--format list`, `--format args`, or `shards` to shard `i` of `n` deterministically.
- **`--github-output`:** appends compact keys to `$GITHUB_OUTPUT` (no file lists, staying far below GitHub's 1 MB output cap):
  - `full=true|false`
  - `selected_count=<n>`
  - `shard_count=<k>`
  - `matrix={"shard":[1,...,k]}` (or `{"shard":[]}` when `full=false` and `k=0`)
  - `export_commits=<comma-separated SHAs>`
- **Empty matrix guard in GitHub Actions:** GitHub rejects `fromJSON('{"shard":[]}')` unless the matrix job has `if: needs.plan.outputs.shard_count != '0'`. README recipes include this `if:` guard plus a lightweight aggregator job for branch-protection required checks that accepts `skipped` shard jobs when `shard_count == '0'`.

### D39. In-process Vitest filter (`squeal ci record --select`) and runner integration

`squeal ci record` (`src/cli/ci.ts`) gains optional flags `--select <manifest>`, `--shard <i>/<n>`, and `--project <name>...`, staying backwards-compatible with `v0` (D20.1):

- **Shard mismatch and incompatible runner flags:**
  - `ci record` exits `2` if `--shard i/n` specifies an `n` that disagrees with `manifest.shards.length` (when `manifest.shards.length > 0`).
  - Because `ci record` wraps arbitrary commands (such as `pnpm test`), incompatible Vitest flags cannot be parsed reliably from argv. Instead, `vitest-ci.cjs` detects them inside `Vitest.prototype.start` (non-empty `start(filters)` arguments, or `this.config.shard` or `this.config.changed` set): it emits a warning and skips applying the manifest so Vitest runs unmodified (failing open per D20.2).
- **Vitest in-process deny-list filter (`src/runners/vitest/ci-runtime/vitest-ci.cjs`):**
  - `ci record` passes the resolved manifest slice to `vitest-ci.cjs` via a temporary JSON file referenced by an internal env var (never passing paths through argv or large env vars, avoiding Linux's 128 KiB `MAX_ARG_STRLEN` limit).
  - Inside the existing `Vitest.prototype.start` wrapper (`vitest-ci.cjs:199`), `vitest-ci.cjs` wraps Vitest's specification discovery (`this.specifications.getRelevantTestSpecifications` in Vitest 5.0.3, to be verified against Vitest 4.1.10 during Wave C) to filter `TestSpecification` entries by **removing proven-kept `(project.name, normalizedModuleId)` entries** rather than allow-listing selected ones:
    1. If a project is marked `full: false` in the manifest and `(project, path)` is in that project's `kept` set, drop the spec.
    2. If `--shard i/n` is active and `manifest.shards` is populated (including balanced `full: true` plans from D38): keep the spec iff it is assigned to shard `i/n`, OR if `(project, path)` is unknown to the manifest (for example a brand-new project matched by a `projects` glob, or a file missed by `testPatterns`), keep it iff `deterministicHash(project + "\0" + path) % n + 1 === i`. Unknown specs and new projects are never dropped.
    3. If `manifest.full === true` and `manifest.shards` has empty file lists (no export existed) and `--shard i/n` is active: apply the `1/n` split directly inside Squeal's own specification filter using the same `deterministicHash(project + "\0" + path) % n + 1 === i` rule (rather than mutating `configOverride.shard`, which Vitest only sends to workers and ignores in the main process's shard check), so every shard runs `1/n` of the full suite cleanly.
  - **Empty filtered shard and part headers:** inside the `Vitest.prototype.start` wrapper, `vitest-ci.cjs` sets `this.config.passWithNoTests = true` directly on the Vitest instance's main config (not `configOverride`, which does not reach the empty-run exit check), preventing `FilesNotFoundError` exit 1 when shard `i/n` filters to 0 specs, and writes Squeal's `--shard i/n` into the recorded part header (`shard: { index: i, count: n }`) instead of `vitest.config.shard` (which would otherwise record `1/1` on every shard and trigger `shardRefusal` in `src/core/ci/export-check.ts:252-274`).
  - **Corrupt or unreadable manifest:** under D20.2, `ci record` warns and runs the full suite (applying Squeal's `deterministicHash % n + 1 === i` filter when `--shard i/n` was given).
- **`node:test` and other runners:**
  - When `full == 'false'`: CI passes shard paths via `squeal ci select --runner <name> --shard i/n --format list -z | xargs -0 -r <runner>` (or `--format args` for `node:test` / `@argsfile` for `pytest` / `--runTestsByPath` for `jest`), wrapped in `squeal ci record -- <cmd>`. Recipes ALWAYS use `xargs -0 -r` or guard `selected_count != 0`, because invoking `node --test`, `pytest`, or `jest` with zero file arguments runs the entire suite.
  - When `full == 'true'`: CI runs the runner's normal full-suite command (with its native `--shard=i/n` if supported).
- **`--shard` without `--select` (amended 2026-12-11, row 018-98):** `squeal ci record --shard i/n -- <command>` with no `--select` filters nothing: the wrapped command chose its own files (for example a split by file list such as Squeal's own `scripts/ci-shard.mjs`). Each part the command's processes leave says shard `i/n` with `labelled: true` (`PartShard`), whatever runner wrote it (Vitest or `node:test`); a runner's own shard that differs is noted and the part keeps the label. `ci export` takes a set of labelled parts when every `i` in `1..n` has a part, all share `n` and the commit, and no `(project, test file)` is in two parts; it refuses a missing shard, a mixed `n`, and a file in two parts (naming the file and both parts with their shards). One labelled shard may hold several parts (two processes or two `ci record` calls in one job) when they are disjoint; parts of a shard that are not all labelled still refuse as two parts of one shard. Why disjoint parts are taken, not refused: a refused second process would be left unrecorded in practice, so its test files' reads would be missing from the export that `ci proof` guards (D41), and a proof could skip a job whose test read a changed file; disjointness keeps each file's result the one run that covered it. `--project` still needs `--select`. With `--select`, this section is unchanged.

### D40. Opt-in PR carry-forward (incremental pushes across one PR)

PR carry-forward reuses passing results from an earlier push of the same PR without touching `refs/squeal/*` or weakening merge-group/main guarantees:

1. **`squeal ci export [--carry <export>...] [--select <manifest>] [--with-input-hashes] --parts <dir|file>... --out <file>`:**
   - **Carry header and `carryState`:** exports produced with `--carry` or `--select` set `header.carry = true` (marking a partial or carried PR export that `squeal import`, `squeal ci publish`, and `squeal ci proof` refuse). Passing `--carry` or `--with-input-hashes` attaches an optional `carryState` object on `ResultsBundle` built from one `git ls-tree -r HEAD` call and `squeal.config.json` (`--with-input-hashes` alone on a full run attaches `carryState` without setting `header.carry = true`, while Push 1 of a PR using `--select` + `--with-input-hashes` sets both):
     - `blobs`: relative path -> git blob OID for every referenced closure, observed, runner, startup, and declared-input path (with paths absent at export time stored explicitly as `null`, so later additions are detected);
     - `trees`: relative directory path -> git tree OID for every listed directory `dir/` (and root tree OID for `./`), so any change at any depth below a listed directory invalidates;
     - `triggers`: complete map of all trigger-named lockfile and toolchain paths present at any depth -> git blob OID, compared against the complete map at `--to` so newly added lockfiles or toolchain files at any depth are detected;
     - `configHash`: canonical SHA-256 hash of `squeal.config.json` excluding non-trigger keys (`inputs`, `coverage`, `lint`, `complexity`, `ci.proof`);
     - `policyInputs`: normalized `squeal.config.json` `inputs` at export time.
     Strictly honors D2 (no secret values, no absolute paths, no logs).
   - **Zero-part empty plans:** when `--carry` and `--select <manifest>` are given and `manifest.full === false` with `manifest.shards.length === 0`, `ci export` permits zero `--parts` (relaxing `export-check.ts:198` only for this explicit carry-empty case) and produces a verified carry export for the new push.
   - **Selected-shard completeness:** when `--select <manifest>` is given (`manifest.full === false`, `manifest.shards.length > 0`), `ci export` validates shard completeness against `manifest.shards.length` (`1/N..N/N`, allowing empty-selection shards) rather than requiring a full-repository shard set.
   - **Environment, startup and file merge rule:**
     - For a project present in `--parts`: keep the new run's `ExportedEnvironment` and `ExportedStartup`; carry a kept `(project, path)` from `--carry` only if its `ExportedEnvironment.hash` matches the new run's `ExportedEnvironment.hash` and its inputs are unchanged at `--to` under D37 (via commit diff or `carryState`).
     - For a project with zero selected files (absent from `--parts`): copy that project's `ExportedEnvironment` and `ExportedStartup` from `--carry` intact only if its `descriptor.files` and `observedStartup` are unchanged at `--to`, then copy its verified kept files.
   - **Failures never carried:** any file that ran in `--parts` and failed (or had no valid part) is never taken from `--carry` and is omitted from the output export, guaranteeing it re-runs on the next push.
   - **No coverage carry-over:** PR carry-forward exports carry `squeal-results/1` passes only (no coverage records). Repositories that require full merged PR coverage on every push keep carry-forward off by policy and use D37 main-export selection alone.
2. **Storage and trust boundary:**
   - `squeal import` (D3, unless explicitly opted in) and `squeal ci publish` refuse any bundle with `header.carry === true`.
   - `squeal ci publish` (`src/cli/ci-publish.ts`) already refuses `GITHUB_EVENT_NAME=pull_request` and `pull_request_target` (shipped in row `018-87`, `0.1.784`, D13), so PR exports can never reach `refs/squeal/*`.
   - PR workflows save `squeal-pr-results.json.gz` using `actions/cache/save` (`if: always()`) with key `squeal-pr-<N>-<run_id>-<attempt>` and restore prefix `squeal-pr-<N>-` (scoped by GitHub to `refs/pull/<N>/merge`). Note: fork PRs under `pull_request` cannot save caches to the base repository; they degrade cleanly to `main`-export selection (D37).
   - `merge_group` and `main` full runs never pass PR caches to `--export` or `--carry` and remain the sole publishers of `refs/squeal/*`.

### D41. `squeal ci proof`: project-configured tree content proof

```sh
squeal ci proof [--head <commit>] --against <commit>...
                [--ignore <glob>...] [--no-config-ignore]
                [--export <file|ref>...]
                [--json] [--github-output] [--exit-code]
```

**Purpose:** answer whether `--head` (default `HEAD`) has a byte-for-byte identical test-relevant git tree to any full-suite passing commit listed in `--against`, so CI can skip a duplicate full-suite run when only project-ignored non-test paths differ.

**Zero hardcoded paths and policy key:**
- Squeal hardcodes **no** default ignore patterns. Ignored paths come solely from `squeal.config.json` `ci.proof.ignore` (new `SHAPE` entry in `src/core/daemon/policy.ts`, validated as an ordered D35 negation-glob list; older Squeal releases report `ci` as an unknown key and ignore it safely) unioned with any `--ignore <glob>` CLI flags (use `--no-config-ignore` to ignore the config entry).
- When neither sets any ignore globs, `ci proof` requires exact whole-tree equality (identical git tree SHA).

**Full-suite evidence requirement:**
- Callers MUST pass in `--against` only commits with passing **full-suite** CI runs (never selected PR runs). When an export is inspected via `--export` or auto-discovered for an `--against` commit, `ci proof` refuses any export marked `header.carry === true`.

**Safety guard against test-read ignored paths:**
- `ci proof` protects `squeal.config.json` itself plus every path matched by `squeal.config.json` `inputs` (per-rule D35 evaluation) at both `--head` and the candidate `--against` commit: no such path can ever be ignored.
- When an export is supplied via `--export` or locally available for `--against`, `ci proof` ALSO protects every path in any test file's `closure.paths`, `observed.observed`, `observed.observedDirect`, `observed.observedModules`, `observedStartup`, and `descriptor.files` (and any path under a listed directory `dir/`). If no export is available for `--against`, `ci proof` warns that the guard covers declared `inputs` only (so any test-read path outside `inputs`, such as `docs/**/probes/**` in Squeal, must be re-included with `!` in `ci.proof.ignore`).

**Comparison and CI-safe exit codes:**
- `ci proof` makes no network calls (the workflow fetches candidate commits). For each `--against <sha>` in order, unavailable local commits are recorded as `unavailable` and skipped; available commits are compared via `git diff-tree -r --no-renames <against> <head>` minus paths matched by the effective ignore matcher outside the protected set.
- **Proven (`proven: true`):** zero remaining differing paths against the first matching commit `C`. Emits (`--json` `squeal-ci-proof/1`): `{ format: "squeal-ci-proof/1", proven: true, head, matchedCommit: C, guardCoverage: "inputs+export" | "inputs-only", ignoredChangedPaths: [...], treeDiffPaths: [] }`.
- **Not proven (`proven: false`):** at least one non-ignored path differs against every available `--against` commit (or none is available). Emits `proven: false` with the closest commit's non-ignored differing paths (capped for display).
- **Exit codes and `--github-output`:** `--github-output` writes `proven=true|false`, `matched_commit=<sha or empty>`, and `diff_count=<n>` to `$GITHUB_OUTPUT`. Default exit code is `0` for both `proven: true` and `proven: false` (honoring D20.2 and Goal 7 so a normal code push never fails the proof step); pass `--exit-code` to exit `1` when not proven; usage errors exit `2`.
- **Release policy (human-owned `docs/process.md` 6a):** approved by the human 2026-12-11 (recorded in `status.md`; `docs/process.md` is human-owned and updated by the human): a passing full-suite CI run proven by `squeal ci proof` (with identical non-ignored tree outside project-configured `ci.proof.ignore` paths) satisfies the full-suite CI requirement for releasing a commit whose delta from that run is confined to ignored paths.

### D42. `ci/action.yml`, `ci/lib.sh`, `v0` compatibility and failure safety

- All additions (`ci select`, `ci proof`, `ci record --select`, `ci export --carry --select`) are strictly additive under `v0` (D20.1).
- Both `ci/action.yml` runtime failure handling and `ci/lib.sh` (`squeal_ci_pass_through`, lines 138-163, when Squeal cannot run at all) handle `ci select` and `ci proof` explicitly:
  - **`ci select` failure or pass-through:** warns, resolves shard count using the same default as D38 (`--shards <n>` if given, else `--max-shards <m>` or `8` when `--target-seconds` was given, else `1` when no sharding flag was passed), writes ALL `$GITHUB_OUTPUT` keys (`full=true`, `selected_count=0`, `shard_count=<n>`, `matrix={"shard":[1,...,n]}`, `export_commits=`), writes a valid `squeal-select/1` `full: true` manifest to `--out` when `--out` was passed, and exits `0`. When Squeal cannot run at all (`squeal_ci_pass_through`), `ci record --select` runs the wrapped command unmodified in every shard (fail open).
  - **`ci proof` failure or pass-through:** warns, writes `proven=false`, `matched_commit=`, `diff_count=0` to `$GITHUB_OUTPUT` when `--github-output` was passed, and exits `0` (or `1` if `--exit-code` was explicitly requested).
  - Usage errors (exit `2`) remain exit `2`.
- README documents three copy-paste recipes: (1) PR selection with `ci select` + `ci record --select` (Vitest) and `xargs -0 -r` (`node:test`, `jest`, `pytest`), including the `if: shard_count != '0'` matrix guard and required-check aggregator job, (2) opt-in PR carry-forward via `actions/cache` (noting fork-PR graceful degradation), and (3) skipping duplicate `main` full runs with `ci proof` + `ci.proof.ignore`.

### D43. Proof in Squeal and Squawk (proposals; each repo CI change needs the human)

1. **Squeal (`hearsay-tools/squeal`):** add `ci.proof.ignore: ["docs/**", "!docs/**/probes/**"]` to `squeal.config.json` and a pre-shard `ci proof` step on `main` pushes comparing against recent passing full-suite `cand/*` runs. Because `squeal.config.json:27` declares `docs/board.md` and `docs/board/**` as inputs of `test/policy/board-layout.test.ts`, the safety guard blocks proofs on board edits (as intended); measure the true post-guard skip rate on non-board doc/spec/research pushes over 7 days.
2. **Squawk (`hearsay-tools/squawk`):** after upgrading Squawk's pinned Squeal version past the D35 release, narrow `packages/web/e2e/*.e2e.ts` `inputs` to `["packages/web/e2e/**/*.{ts,mts,mjs}", "!packages/web/e2e/*.e2e.ts"]` (negation after positive glob; per-spec E2E selection mattered on 19 of 254 historical merges in `ci-runner-savings.md` 2d), replace `scripts/test-changed.mjs` on PR Vitest + `node:test` + E2E shards with `squeal ci select` + `ci record --select` (D37-D39), verify 0 false skips across a shadow/live window, then trial opt-in PR carry-forward (D40) if PR coverage policy permits.

### D44. Paths on one command line (rows 018-108 and 018-111)

A list of paths Squeal passes a child process on one command line stays within 16 KiB, each path counted as its UTF-8 bytes plus one (`COMMAND_LINE_PATH_BYTES` in `src/core/fs/command-line.ts`). Linux refuses about 2 MB of arguments and Windows 32,767 characters with `spawn E2BIG`; the bound is the same on every platform, so the same work runs the same way everywhere. Past it:

- A git query lists without pathspecs and keeps a name when its bytes equal an asked path's or lie below an asked directory's (`ci export`'s rewritten reads and the gate's `--parts`, row 018-108; the `squeal code` keeper's listing moves, row 018-111). The answer does not depend on how many paths were asked.
- A runner's tier closes a batch at `batchSize` files or before its test file arguments pass the bound (Jest and pytest); a file whose argument alone is past it runs alone. A split tier reports as any tier of several batches does.
- The remote runner host's `treePathsFor` lists the whole tree past 256 paths or past the bound of its pathspecs, as it already did past 256 paths. Its membership matches git's names by their bytes in both branches, so a tracked name that is not valid UTF-8 never makes another path, such as an ignored one, part of the tree (review 0.1.806 B1); the first full sync leaves such names out. The runner-host messages are unchanged.

Shared cases: `test/contracts/path-bounds/` (spec 032 D13).

## Testing

- **D35:** unit tests in `test/keys/glob.test.ts`, `test/keys/closure.test.ts`, `test/daemon/policy.test.ts`, `test/scheduler/deferred-keying*.test.ts`, `test/scheduler/wake-hint.test.ts`, and `test/reach/declared.test.ts` covering ordered include/exclude/re-include, `!`-only list, invalid `!`/`!/` rejection, map-key and non-`inputs`/`ci.proof.ignore` `!` refusal, per-rule union matching (verifying rule A's `!` never cancels rule B's positive glob in `#isDeclared` / `updateDeclaredInputs` / `rekeyListings`), `unmatchedInputs` reporting dead negations per rule, and a negated-`inputs` case in the key-format validity corpus.
- **D36:** Vitest and `node:test` CI record+export fixtures asserting `ExportedEnvironment.testPatterns` includes `cwd`, `include`, `exclude`, `dot: true`, root `projects` globs, Vitest default extglob conversion, `includeSource` / `typecheck.include`, preserved across `encodeBundle`/`decodeBundle`, and fail-closed (`missing-test-patterns`) on added files when `testPatterns` is absent or `unsupported: true`.
- **D37 & D38:** stateless `ci select` tests in a scratch git repo (no `node_modules`, no daemon, no store): modified/deleted/renamed/added files, new Vitest workspace package / `vitest.config.*` triggering `new-project` (`shard_count >= 1`), deep directory listings (`dir/new/x.ts` invalidating `dir/` and any add/delete invalidating root `./`), declared inputs (D35 negations + per-path rule-list diff on map-key rename/remove), runner-file changes, nested lockfile/`.node-version`/`squeal.config.json` global triggers, D14 ref integrity while accepting `dirty: true` exports, shallow-clone `shallow-history` fallback, explicit `--target-node`/`--target-platform`/`--target-arch` plus `.node-version`/`.nvmrc` default and `env-unchecked` reporting without planner-process drift, multi-export union (including missing-commit carry export via `carryState` and `export-commit-unavailable` fallback), single-runner shard enforcement, fixed `--shards` and dynamic `--target-seconds` LPT packing, `full: true` never returning `shard_count=0`, `--github-output` formatting, `--format list -z --relative-to-cwd`, and `--format args` (`node:test` escaping, `pytest` `[` fail-closed, `vitest` refusal).
- **D39:** real Vitest fixture with `squeal ci record --select <manifest> --shard 1/2`: deny-list filtering (removing kept specs, keeping substring-collision names like `a.test.ts` vs `xa.test.ts`, never dropping an unknown spec or newly added project), `this.config.passWithNoTests = true` empty-shard exit 0 with `shard: i/n` part header accepted by `export-check.ts`, balanced `full: true` shard execution vs export-less `full: true` deterministic-hash `1/n` split, exit 2 on mismatched `--shard` count, `--shard i/n` without `--select` labelling parts of a command's own split that `ci export` takes as one set (six disjoint labelled shards export; a file in two shards, a missing shard and a mixed `n` refuse; row 018-98), and hook-side fail-open warning when Vitest runs with `config.shard`, `config.changed`, or CLI positional filters.
- **D40:** two-push fixture running `ci export --carry <push1.json.gz> --select <manifest> --parts <push2-parts>` after deleting push 1's commit from git: verifies `carryState` (`blobs` with `null` for absent paths, `trees` for deep directory invalidation, `triggers` for newly added lockfiles at any depth, `configHash` for non-`inputs` config edits, and `policyInputs`) works with push 1's commit gone, zero-part carry export works on empty selection, environment-hash merge rules, failed files omitted (and re-selected on push 3), and `squeal import` / `squeal ci publish` / `squeal ci proof` refuse `header.carry === true`.
- **D41:** scratch git repo tests for `squeal ci proof`: exact whole-tree match with empty ignore, `ci.proof.ignore` policy schema + `--ignore` + `--no-config-ignore` with D35 negations, safety guard protecting both `inputs` AND export `closure`/`observed` paths, refusal of `carry: true` exports, unavailable `--against` skip, default exit 0 with `--github-output` (`proven=true|false`) vs `--exit-code` exit 1, and `--json` schema.
- **D42:** `ci/action.yml` and `ci/lib.sh` (`squeal_ci_pass_through`) tests confirming crash and unavailable-Squeal fallbacks emit all `$GITHUB_OUTPUT` keys + `--out` manifest (`full=true`, `shard_count >= 1`) for `ci select` and `proven=false` for `ci proof`, plus a workflow test for `if: shard_count != '0'` with an aggregator job.

## Open questions

1. **Vitest hook stability across Vitest 4.1 and 5.0:** verify the exact specification-filtering hook inside `Vitest.prototype.start` in `src/runners/vitest/ci-runtime/vitest-ci.cjs` (`this.specifications.getRelevantTestSpecifications` in Vitest 5.0.3) works identically on Vitest 4.1.10 (Squawk) during Wave C.
2. **Memory ceiling on large exports:** `JSON.parse` of Squawk's 111 MB export peaked at 515 MB RSS in the probe (`ci-select-command.md` 2); check whether streaming or dropping per-test `results` during `ci select` decode is needed if suites grow further.
3. ~~**`docs/process.md` 6a wording:** the human owns `docs/process.md`; confirm exact wording for accepting `squeal ci proof` full-suite evidence at release time before landing the Squeal CI change.~~ Answered 2026-12-11: approved by the human (wording recorded in `status.md`; `docs/process.md` is human-owned and updated by the human).

# Sixth slice: composable GitHub Actions

Scope reviewed by the human 2026-12-12 (task `4750628d`, “get it done” on the four-action proposal). Source: `research/github-action-scope.md`. The project owns checkout, Node, dependencies, job conditions, matrix, permissions and the actual test command. No reusable workflow or change to Squeal's own CI. These are adapters to the existing public CLI, not TypeScript or Rust features (032 D3).

### D45. `hearsay-tools/squeal/select@v0`

All four new paths are self-contained composite actions on GitHub.com Linux runners. Keep `ci@v0` and its D20 and D42 contracts unchanged. Use `sh "$GITHUB_ACTION_PATH/../ci/setup.sh"` then the sibling `ci/bin/squeal` from the same commit, never a second moving ref. No hardcoded runtime or new package dependency. Pass inputs via environment, not expressions in scripts. Each invocation uses a fresh directory under runner temp. Use same-run artifacts, retention one day, scoped by `github.run_attempt` so a retry never consumes stale parts. Use `actions/upload-artifact` v7.0.2 (`cf430e030ddbb5b0abf93d22962f4752f3646cd9`) and `actions/download-artifact` v8.0.2 (`9000827ccba6bdab643e8b6fd33ac0654aef8333`) by SHA. One pipeline per workflow run. Re-run all jobs to restore all artifacts.

`select` accepts `runner` (default `vitest`), optional `base`, `shards` or `target-seconds` with optional `max-shards`. Delegate to D37/D38 `ci select --github-output --out .../plan.json`. Return its five outputs verbatim: `matrix`, `shard_count`, `full`, `selected_count`, `export_commits`. Upload that file as `squeal-select-<attempt>`. No shard re-plans. Only an explicit zero `shard_count` skips the matrix. Missing outputs or broken planning must never be treated as an empty plan. The CLI handles unavailability, missing history or baseline. The example uses D38's stable required check.

### D46. `hearsay-tools/squeal/record@v0`

`command` is required, trusted Bash from the workflow, run once under `ci record --out <fresh dir> ... -- bash -eo pipefail -c "$COMMAND"`. Preserve its status, including failures. Do not interpolate untrusted values into `command`. Numeric `shard` (one-based matrix index) means selected Vitest: download D45's artifact, get N from `plan.json`'s shards and pass `--select <file> --shard i/N`. Never filter with a different commit's plan. Before reading the shard count, validate the entire manifest with D39's reader. If the plan is missing or unreadable, including a parseable but invalid manifest, warn and run the entire command unfiltered (neither `--select` nor `--shard`). Reject invalid indices, including a numeric index into a valid zero-shard plan. This path is for Vitest only (D39). Other runners keep their CLI recipes.

Omit `shard` for the full, unfiltered command; `shard: i/N` instead labels a command that **already** splits itself (D39, no plan). Upload full-run parts as `squeal-parts-<attempt>-<i>` (default i=1); selected parts use `squeal-selected-<attempt>-<i>` even on fallback, never D47's input. Artifact transfers must not hide a test failure or turn a passing command red on loss of optional results. Only successful runs need upload. No PR carry-forward here.

### D47. `hearsay-tools/squeal/export@v0`

After the full test jobs pass, in a read-only checkout of the same commit with dependencies, download and merge `squeal-parts-<attempt>-*` into a fresh directory. Run `ci export --parts <dir> --out <fresh path>/squeal-results.json.gz`. D9 checks completeness and provenance. Upload only an actual export from this invocation as `squeal-results-<attempt>`. Missing parts, failed downloads or refusal must leave no uploaded result. No publication or write permission.

### D48. `hearsay-tools/squeal/publish@v0`

Explicit final job only, no install. Accept `keep` (default 100), a positive integer without leading zeros; reject invalid input before downloading. Only a push to the repository's default branch or `merge_group` may publish. Guard before downloading. Check the checkout matches the event commit. Download exactly `squeal-results-<attempt>` to a fresh directory and call `ci publish` only with that export. Use the job's checkout authentication, never take credentials as action inputs. D13 applies. A missing export, disallowed event or runtime refusal warns without claiming success. No `published` output inferred from wrapper status. Only this job needs `contents: write`. For other policies use the existing CLI.

**Proof.** Test each adapter's actual action metadata and scripts against success and loss of evidence. Demonstrate the handoffs in checked examples, including a full fallback with zero named files and a nonzero matrix, a selected run, a failing test, and no publication from a PR. No live ref mutation in tests.
