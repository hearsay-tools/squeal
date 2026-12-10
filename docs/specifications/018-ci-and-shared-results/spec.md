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

`squeal ci record [--out <dir>] -- <the project's test command>` runs the command unchanged and returns its exit code. It adds two things through the runner adapter: Squeal's observed-read recorder (the one the daemon already uses) and a results writer. Each test file's outcome, checks, duration and observed reads with the content hash of every input it read, the part's shard (`index/count`) and whether its tree was clean, plus each project's environment descriptor (D1), go to one part file per process in `<dir>` (default `squeal-parts/`). No daemon, no store, no keys. **Condition (the human, 2026-11-09):** nothing may change the tests' input files while the recorded command runs. The evidence rule of D9 catches changes made through Node's file calls in the command's processes, children and Workers started with an environment of their own included, and an outside rewrite that a later read through Node sees; a read through an already open descriptor, file handle (its numeric descriptor too) or directory handle hashes the file again at that read, and a child or Worker whose environment names another recording withholds every path, so the command's part is left out of the export (row 018-23, 2026-11-10; re-review of 0.1.425). A program outside Node, or a Node process the hook does not reach, can still make the export certify content the test did not see when no read through Node sees its change: between a hash and the read it stands for, or in a file only native code or that program reads (`reviews/wave-5-0.1.421-r3.md`, `reviews/018-23-0.1.424.md`); `squeal ci record --help` states the condition. Vitest first; other runners say "not supported" and change nothing. ~~No coverage provider is added.~~ **Coverage records (spec 020 D13, row 020-08a, 2026-11-10):** "`ci record` adds Squeal's coverage provider through `configOverride.coverage` in its `start` wrap. It maps each completed whole file's payload in a worker thread, from what Vite read, and writes the records into a `squeal-ci-part/4` part. It adds nothing when the run's resolved config already has `coverage.enabled`, or when Node lacks `process.getBuiltinModule`. The part names why. It never changes the exit code. An error of its own is recorded as a reason in the part. A file gets no record with `isolate: false`, with a test name filter, inside a batch of several files, when unfinished, or when its closure imports `node:inspector`." Readers of format 4 accept format 3, and `ci export` leaves out a file whose worker ran `node:inspector` beside the provider (020 D13.4); its export is otherwise unchanged. The provider's cost was +22% CPU on 30 short files at a host load of 24 to 35 (020 D13.7), above Goal 1's +3%; row 020-08c measures a real shard. `squeal ci record --help` says when the provider is added and when it is not.

### D9. The export job after the shards

`squeal ci export --parts <dir>... [--out <file>]` runs in a fresh checkout of the same SHA after every shard has passed. It takes the union of the parts (each test file is in exactly one shard), refuses parts whose environment descriptors differ for one project, computes closures from the static graph plus the recorded observed sets, computes keys as the daemon does, and writes the export of D2 (passes and skips only). It also refuses parts made with `snapshotOptions.updateSnapshot` other than `none`, parts whose other snapshot options differ, an incomplete shard set (for Vitest parts across independent suites, shard completeness and uniqueness are checked per pairwise-disjoint project set, each with its own `1/N..N/N` sequence; overlapping project sets and empty-project parts beside named projects are refused; row 018-78, #276, 2026-11-24), and ~~files with two checks of one name~~ files with two checks of one full name unless every check has its location (row 018-43, 2026-11-12: `ci record` turns on Vitest's `includeTaskLocation`; a repeated name is keyed as `name (line N)`, as the daemon names it); it keys a file only when every input has evidence the run took while reading it (a content hash at read, a names hash at listing, absence at a probe), no write during the run cancelled it, and the export checkout matches it (2026-11-09, the human's single-owner rule after two reviews of 0.1.421). The job is not in the merge's required checks.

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
2. Never fails the user's CI. If the setup cannot run (for example a Node older than Squeal supports), the action warns in the job log and summary and still exits 0, and the `squeal` it provides passes through: `squeal ci record -- <command>` runs the command and exits with its code; `export` and `publish` warn and exit 0. When Squeal itself fails inside `squeal ci record`, also before the command starts, the command still runs and its own exit code decides the step. When `export` or `publish` refuses or crashes, the action's `squeal` prints a GitHub warning and a step summary line with the command and its first error line, and exits 0; a usage error (exit 2) still fails, since it is a mistake in the CI file (2026-11-11, row 018-33). The project needs no `continue-on-error`.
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

`squeal ci record` hashes the checkout twice in its own process: before it starts the command, and after every process of the command has exited. It hashes every path the commit's tree holds, also when it is gone from disk, and the listing of each directory the tree holds (2026-11-20, row 018-57: untracked paths are not hashed; they are absent at the commit, so D33 never certifies them), as the key holds them (`hereOf`: a file by its blob id, a listing by its names hash). It runs no `git status` and starts no other program for this. A path whose two hashes are equal is **stable**. Cost measured: about 1 s per end for cezar's 4,967 tracked files (24 MB) at a host load of about 40. The time joins the cost line of row 018-29. Each round of hashing has a limit (2026-11-21, row 018-61): it gives up once its time passes the larger of 10 s and four times the time all paths would take at the rate measured so far; a stalled read stops the measured rate, so slow progress finishes and a stall does not. Past the limit, `ci record` reads no further path, prints one note, starts the command (or writes the parts) without endpoint hashes, and the export keeps D9 alone (D20.2).

### D31. Touched paths

A path is **touched** by the command when a hooked process wrote it, read it with two contents, removed a tree above it, or listed a directory that later changed. When a child or Worker withheld its paths (row 018-23), every path is touched. Today `readRecorded` drops written and conflicting paths without a trace. It now returns them as the touched set, so a part can tell "unread" apart from "cancelled".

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

## Testing

The six fixtures of `unread-inputs.md` 1, run through `ci record` and `ci export`, with these outcomes:
- a module that a shell changes and restores, read by Vitest: left out;
- a module that a shell generates and removes: left out;
- a file that Node writes and restores: left out;
- a committed file that only `cat` reads: exported, correct;
- a file that a shell changes, `cat` reads and `git checkout` restores: exported, the documented residual of D34, pinned as such;
- the same with a Node read first: exported, as today.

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
