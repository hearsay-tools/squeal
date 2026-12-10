# Research brief for spec 018: CI and shared results

Read `docs/vision.md` (principles 2, 5 and 8 most of all), `docs/styleguide.md`, `docs/process.md`, `docs/decisions/0002-content-keyed-shared-store.md` and `../status.md` first.

The human, 2026-10-31, three ideas that may connect, to research before anything is designed:

1. Can Squeal run tests in CI?
2. Could local Squeal import CI results back, so that what merges to main is imported and shared with team members?
3. Could a remote store be an option?

Today the store is one SQLite database under `<git-common-dir>/squeal/`, shared by the worktrees of one clone on one host (decision 0002; WAL does not work across network filesystems). A result is keyed by content: `sha256(environment hash, project, test path, (path, git blob hash) over the test file's closure)`. Commit, revision and worktree are provenance only. In principle, a key computed on a CI runner could equal the key a developer computes for the same content. Whether it does is the question the three ideas share.

The three topics run in parallel. Each owns one part, and the others stay out of it:

- `ci-run`: Squeal as the thing that runs tests in a CI job: the run mode, what it reports, and whether it may skip tests that it already knows.
- `result-import`: whether a result made elsewhere is valid here (key portability, measured), how the agent is told where a result came from, and which results may be trusted.
- `remote-store`: where shared results live and how they move: the backend, the protocol, latency, offline behaviour, write rights.

Each topic is one researcher task. Write your findings to `research/<topic>.md` in this folder. Commit when done.

## Rules for findings documents

- Length: 1 to 4 pages. Structure: Questions answered (a table), Findings per question, Recommendation, Open questions for the human, Sources.
- Mark every finding `verified by experiment`, `read in official docs`, `read in source code` or `inferred`. Name the commit you read source at.
- Prior art comes from official docs and source (Nx and Nx Cloud, Turborepo remote cache, Bazel remote cache and remote execution API, Gradle build cache, sccache, pytest-testmon, Launchable or other predictive test selection, `vitest --changed`, `jest --changedSince`). Name the version and the retrieval date. `specifications/001-core-loop/research/result-fingerprinting-prior-art.md` already covers some of this; extend it, do not repeat it.
- Read-only on GitHub: no pushes, no workflow runs, no reruns, no settings. A CI experiment is proposed as a later row with its cost, not run.
- Experiments on this host: in a fresh clone under your own `$TMPDIR`, never in the main checkout or another worktree. Stop every daemon you start (`squeal stop` in that clone) and remove the clone before you finish. No full test suite, no `squeal run --all` in this repository's worktrees. Skip any timing measurement when the one-minute load average is above the CPU count, and say so. Make no load on purpose. Never run agent CLIs (Claude, Codex, Pi, OpenCode) against your real HOME.
- Throwaway scripts live under `research/probes/<topic>/` with a README that says they are throwaway.
- Do not design the feature. Answer, measure, recommend; the coordinator writes the spec. Where the answer is "this does not fit Squeal", say so with the reason.
- Touch nothing outside `docs/specifications/018-ci-and-shared-results/research/`.

## Topic: ci-run

Can Squeal run tests in a CI job, and what would it add over the runner called directly?

1. What exists today. From source: can `squeal run` (with or without `--all`, `--wait`) run in a fresh checkout with no harness session, no prior store and no daemon left behind? What does it print, what exit code does it give on a failure, and does any machine-readable report exist (JSON, JUnit)? What breaks in an ephemeral, non-interactive environment (no git identity, a shallow clone, detached HEAD, no `$XDG_RUNTIME_DIR`, a read-only HOME)? Verify the cheap ones in a fresh clone of a small fixture repository, not of this repository.
2. What a CI user needs from it: an exit code, a report format CI systems read, logs, a time bound, sharding. Which of these Squeal has and which it lacks.
3. Skipping known results in CI. With a store carried in from an earlier run (a CI cache, an artifact, or the remote store of topic `remote-store`), Squeal could skip every test whose key already passed. How does Nx, Turborepo or Bazel decide that this is safe, and what do they do about incomplete inputs? Squeal's closure is incomplete by construction (decision 0002, consequences). A false skip in CI lets a break reach main, which costs more than a false skip on a laptop. What evidence would show it is safe enough, and which signal (runtime-observed inputs, environment hash, a full run on a schedule) would bound the risk?
4. This repository as a case. From the local store and git history only, without running tests: over the last 20 landings on main, how many of the test files kept the same key from one landing to the next, so that an import-and-skip CI would not have run them? Estimate the job-minutes saved against `specifications/010-ci-cost/research/ci-test-time.md`. Say which failures CI caught in that period (`gh run list`, read-only) and whether a skip would have hidden any.
5. Fit with the vision. Principle 5 says Squeal does not replace CI. Is "Squeal in CI" a runner wrapper, a test selector, a result producer for import, or none of these? Recommend the smallest useful form, or none.

## Topic: result-import

Can a local Squeal take results that CI (or a teammate) produced and treat them as known, and on what terms?

1. Key portability, measured. From `src/core/keys/` (`environment.ts`, `check-key.ts`, `key-format.ts`, `dependencies.ts`, `packages.ts`, `closure.ts`): what goes into the environment hash and the key, and which inputs depend on the machine: absolute paths, user, OS, CPU architecture, Node version, package manager store paths, environment variables, line endings, file modes. Then verify by experiment: compute the keys in two fresh clones of one fixture repository at different absolute paths (and, if `sudo -u squeal-e2e` is available as in memory `reference-squeal-e2e-user`, as another user). Which keys match, which differ, and why? Name the smallest change that would make keys match across machines with the same toolchain, and what it would cost in false hits.
2. What "imported" means for the agent. Vision principle 2: an old result never poses as current truth. Is a result keyed for the same content but run on another machine `current`? How should status and notices name its origin (CI run, commit, machine)? How do Nx and Turborepo report a remote hit? What about imported failures: notify, ignore, or keep only as history?
3. Which results to import. The human named "what merges to main". Which source is trustworthy enough: main pushes only, protected workflows, signed results? What is the poisoning risk (a pull request from a fork writing a pass), and how do Turborepo signatures, Nx Cloud access tokens and Bazel's remote cache handle it?
4. When to import. On `git pull` or fetch, on a new worktree's baseline (today a lookup), on a daemon start, on demand. What does an import add to the time from a new worktree to its first verdict, against today's baseline lookup?
5. Format and size. What the store holds (`src/core/store/` and the schema) and what an export for one main commit would need: results, closures, run outputs or none of the logs. Measure the size of that export from this repository's own store, read-only (copy the database to `$TMPDIR` first; never open the live store for writing).
6. Relation to existing rules: `KEY_FORMAT_VERSION`, "results survive releases" (row 011-35), held failures and baseline `lookup-only` (memory `project-cezar-lookup-only`).

## Topic: remote-store

Could the store, or part of it, live somewhere a team and its CI share?

1. Prior art, in detail: the protocol and data model of Turborepo's remote cache API, Nx Cloud and Nx's self-hosted remote cache, Bazel's remote cache (content-addressed store plus action cache) and Gradle's build cache. Where each keeps its keys and blobs, what it sends per lookup, how it batches, and how it authenticates and authorizes writes.
2. What part of Squeal's store could be remote. Split the tables (`src/core/store/`) into shared, read-mostly data (results and closures by key) and local state (worktrees, revisions, locks, per-worktree `meta`, running work). Which split keeps the daemon's hot path local?
3. Latency budget. A hook is a short-lived process, and a new worktree's baseline looks up every test file's key (about 1,358 files here). Measure the local lookup time today (read-only, a copied database). What does a remote lookup per key, or one batched request, add? What must stay true when the remote is slow or down (offline, timeouts, never blocking an agent's turn)?
4. Backend options with their cost to a user: a plain HTTP service, S3-compatible object storage, GitHub (Actions cache, artifacts, Packages, a git ref such as `refs/notes` or an orphan branch), a shared filesystem. Which needs no server the user runs? Which fits topic `result-import`'s "main only" import without a service at all?
5. Write rights and trust: only CI writes and developers read (the Nx and Turborepo pattern), or everyone writes? How does this meet vision principle 8 (anything externally visible needs explicit policy) and the secrets and environment rules?
6. Scope: does a remote store belong in Squeal, in a Hearsay service, or nowhere? Recommend the smallest form that would serve ideas 2 and 3 together, or say that the git-ref or artifact route makes a store service unnecessary.

## Topic: ci-reuse (row 018-04, the human 2026-11-01)

The human: "If Squeal and CI could run and record the store so that new PRs or reruns could actually reuse the results from earlier, that would probably shorten CI wall time a lot." Take cezarion (`hearsay-tools/cezarion`, checkout `~/projects/cezar`) as the reference for CI time: it lands through pull requests, already uses Squeal (`squeal.config.json`) and runs several Vitest projects. "Also, the research should also check whether existing tools cannot accomplish this." This topic answers both. It reuses `ci-run.md` 3 and 4; extend them, do not repeat them.

1. Cezarion's CI today, from GitHub's record (read-only): the workflows that run tests on pull requests and main, their jobs and shards, wall time and job-minutes per run (p50, p90 over the last few hundred runs, queueing apart), the test step's share, and how many runs are reruns (`run_attempt` > 1) or repeat a SHA already tested. Read its `ci-benchmark.yml` and any earlier CI-time work in its repository.
2. What reuse would save there. Replay cezarion's last 30 to 50 merged pull requests: for each PR head, which test files keep the key they had at its base on main, so that a run with main's results restored would skip them. Use the closures in a copy of its store (`git -C ~/projects/cezar rev-parse --git-common-dir`, then `squeal/`; copy to `$TMPDIR`, never open the live one) and git blobs, as `probes/ci-run/same-key.mjs` did. Weight by per-file times from its CI logs. Report the saved share of test time and an estimate of wall time per run, given its sharding. Do the same for reruns of one SHA. Name the inputs that re-key the most files (as `package.json` and the test setup did here).
3. This repository with its two causes treated as fixed: the version in `package.json` (row 011-35) and the test setup's import of `src/core/types` (`ci-run.md` 4). Re-run the replay over the same 20 landings and say what share each fix frees.
4. Existing tools. Can any of these, as shipped, give a Vitest (and pytest) project per-file reuse of earlier passes across PR runs and reruns, without Squeal: Vitest's own cache and `--changed`, Vitest sharding with caching, Nx (affected, remote cache, Nx Cloud), Turborepo, Bazel, Gradle Develocity and Predictive Test Selection, Datadog Test Impact Analysis, Launchable or CloudBees Smart Tests, Buildkite Test Engine, CircleCI test splitting, `pytest-testmon` in CI, GitHub's own rerun-failed-jobs. For each: the unit it skips (task, package, file, test), what decides a skip (declared inputs, coverage, recorded reads, a model), what a project must change to adopt it, its cost (free, paid service, data leaves the repository), and whether it already does what the human describes. Where a tool already does it well enough, say so plainly.
5. GitHub cache rules, from official docs: which branches a pull-request run may restore a cache from and write to, size and eviction limits, and whether this blocks a PR from writing a result that main or another PR later reads (the Nx CVE-2025-36852 case). Also what a rerun restores.
6. The rules reuse needs to be safe enough in CI: always re-run a file whose last result failed (Bazel), a full run on main after merge or nightly, and what the release rule ("passing full-suite CI for the exact commit") then requires.
7. Recommendation: whether Squeal adds enough over the existing tools to be worth a spec, with saved wall time per PR run and per rerun, for cezarion and this repository.

Rules as above: read-only on GitHub, no CI runs or reruns; no test runs in cezarion's checkout or worktrees; a copied store only.

## Second slice topics (the human, 2026-11-09: "A: spec the useful form")

The first slice shipped `squeal export`/`import` and measured it in cezar (`import-trial.md`): 1,589 of 1,817 files current from a CI export alone; misses only from node:test's `execPath` in the key; a clone sharing a busy store gains nothing at a commit its worktrees already ran; 236 closure-list differences from the shared observed sets' union. The next slice should make the export come from the test run CI already does (no extra job), move it on a git ref, and import it without a command. Three topics, in parallel, each owning its part. CI experiments stay proposals: read-only on GitHub.

## Topic: ci-step (row 018-13)

How cezar's existing CI test step can produce an export without adding wall time. Questions: (1) Where the export could be made: run the step's Vitest under Squeal (a wrapper), or let Vitest run as today and have Squeal read what it needs afterwards (a reporter, Squeal's recorder for observed reads, Squeal's coverage provider, keys computed in a later job); what each costs in CPU and wall time, measured on this repository's suite in a fresh clone or estimated from spec 015's coverage cost and named as such. (2) Shards: how per-shard outputs combine into one export per commit. (3) `CI=true`: which resolved Vitest fields differ (`allowOnly`, `snapshotOptions.updateSnapshot`, `browser.*`, any others in Vitest 4 and 5), and whether treating them as equal for passes can ever give a wrong pass, browser mode included. (4) Node: cezar's test jobs use `lts/*` (26.x); what a project must pin, and what Squeal should say when the version differs. (5) The merge-group run is the exact SHA that becomes main: can its export be attributed to the main commit safely. Owns `research/ci-step.md`, `research/probes/ci-step/`.

## Topic: transport (row 018-14)

How one export per main commit reaches developers with no server. Questions: (1) A git ref such as `refs/notes/squeal` or `refs/squeal/<sha>` written by a CI job after the tests: which token and permissions a `merge_group` or `push` job needs, repository rulesets for such refs, concurrent writers. (2) Retention: how many commits to keep, size per commit (2.1 MB gzipped for cezar), pruning. (3) The reader: when Squeal fetches (daemon start, after `HEAD` moves, a pull), with which git command, its cost on this host's clones, and offline behaviour; it must never block a hook (principle 3). (4) Which export to import for a worktree at commit X (nearest main ancestor; several). (5) Trust: only exports written by default-branch CI of the same repository; what proves that from git alone. Owns `research/transport.md`, `research/probes/transport/`.

## Topic: key-rules (row 018-15)

The two key rules that cost matches in the trial. Questions: (1) node:test keys its environment by the absolute `execPath` (`adapter-environment.ts:70-74` at 0.1.419): what else in that environment is machine-specific; whether keying by `process.version` plus platform and arch (as Vitest's environment does) can ever give a wrong pass; what a change costs (a one-time re-key of node:test results). (2) Observed sets: the shared per-project union makes a store's closure lists larger than one CI run's. Options: accept an import when the local list is a superset of the exported list and the extra paths are only union paths (is that safe?), key a result by its own run's observed set, or prune the union. Measure on a copy of cezar's store how many files each option would match, and name any wrong-pass risk. Owns `research/key-rules.md`, `research/probes/key-rules/`.

## Topic: local-capture (row 018-22, the human 2026-11-09)

The human: "start a separate research of whether we could do something similar locally where a dev could create an alias or something like that so if agents choose to run tests manually - squeal would still collect those results? Not sure if we could force it to reuse what we already have, but at least we would always be collecting them?"

Questions: (1) How often agents here run tests themselves (vitest, `pnpm test`, `npm test`, node --test) despite Squeal, from session transcripts or hook logs Squeal already keeps (`src/harness/shared/test-command*.ts`, the pre-tool-use hooks), and how many CPU seconds those runs cost. (2) Ways to capture a manual run's results into the store: a shell alias or PATH shim, a Vitest reporter or setup in the project's config, `squeal ci record`'s recorder (spec D8) used locally, the harness hook rewriting the command; for each, what it needs from the developer and the project, whether it works in every harness, and whether it changes the command's output or exit code. (3) Whether a captured run is valid in the store: it ran on the agent's working tree at some revision, maybe with filters (`-t`, a path), watch mode or `--update`; which runs can be stored at the key the daemon computes, and which cannot. (4) Reuse: whether Squeal could answer a manual run from current results instead of running it (deny, rewrite, or a fast path), what the existing deny rules already do, and the risk of a stale or partial answer (principle 2). (5) Fit with principles 1, 3, 5 and 8. Owns `research/local-capture.md`, `research/probes/local-capture/`. Read-only on the product; no agent CLI against the real HOME.

## Topic: coverage-records (2026-11-11, row 018-35, issue #190)

The human, 2026-11-11: "#190: Yes, research first". Shared results carry no coverage (020 D13.3), so `squeal code --base` runs every selected imported test file again to collect coverage; squawk reports about 10 minutes for that. CI's merge-group shards already write per-file coverage records into their parts (020 D13.1). Read spec 018 D2, D3, D10, D11, D13, D14, D16 and spec 020 D11.7, D13 first.

1. Size. From the parts of one real squawk merge-group run (read-only `gh run download` of `squeal-parts-shard-*` from `hearsay-tools/squawk`, for example run 43073375295 or a newer merge group; into your `$TMPDIR`): bytes of the records per test file (median, p95, total for about 1,500 files), and the export size compressed with and without them. What a developer fetches per start point today and with records. Which bounds or forms would keep it small (only files whose result is exported, dedupe of shared sources, a separate ref fetched only when the gate runs), each with its measured or estimated size.
2. Validity at import. From source: what a record's validity depends on (tested input, blobs, record and provider versions, 020 D13.2) and whether a record stays valid when D11 re-keys a result at import. Can the gate find an imported record through the same lookup it uses for stored ones (020 D11.7, `runs[].from: store`)? Name the seam a design would use and any case where a re-keyed result's record would be wrong.
3. The local cost it saves. Verify the "about 10 minutes" from squawk's own notes or a gate report you can read without running anything, and say what share of the gate's time it is.
4. Trust and principle 5. A record says "these lines are tested". Is the trust bound the same as for results (D6, D16)? What a forged record could make the gate accept, and whether any check bounds it.
5. Recommend: carry records in the export, in a separate ref, or not at all, with the size and the saving behind it.

Findings go to `research/coverage-records.md`; probes under `research/probes/coverage-records/`. No changes to squawk or any run; no Squeal daemon in squawk's checkout; nothing written outside `$TMPDIR` and this folder.

## Topic: live-saving (2026-11-12, row 018-39)

The human, 2026-11-12: "1: measure the saving". The goal of spec 018 is less test load on developers' machines. squawk's CI publishes shared results on every merge (since squawk#3336, 2026-11-12 09:19Z, through Squeal's Action); developers' plugins follow Squeal releases from the hub.

1. From the stores of squawk's live checkouts on this host (`~/projects/cezar` and its worktrees under `~/projects/cezar/.ai/cezar/worktrees/*`; the store is `<git-common-dir>/squeal/store.sqlite`), **read-only** (`node:sqlite` with `readOnly: true`, or a copy of the database file in your `$TMPDIR`; never open them writable, never start or stop a daemon, never run `squeal` in those checkouts): per worktree and day, how many test files became current from an import (origin `imported`) versus from a local run, and the local test seconds those imports replaced (the CI result's duration, or the local median for that file).
2. The same numbers before and after 2026-11-12 09:19Z and per Squeal release the daemons ran (the store records the version), to separate the effect of the Action, Node 26 (0.1.441) and the node:test re-key (0.1.449).
3. Where imports exist but are not current (status reasons: environment, content, closure, observed), the count per reason.
4. Recommend what the numbers say about the goal, with the caveats (load, how many worktrees, how many days).

Findings to `research/live-saving.md`; probes under `research/probes/live-saving/`. Nothing written outside your `$TMPDIR` and this folder; nothing in `~/projects/cezar` changes.

## Topic: left-out-files (2026-11-12, row 018-40)

The human, 2026-11-12: "2: why 150 files are left out". squawk's merge-group run 43188846583 (`ci export` log): "Exported 1484 test files ... Left out: 150 test files whose inputs here are not what their shard read, 31 test files with two checks of one name."

1. From that run's artifacts (read-only `gh run download 43188846583 --repo hearsay-tools/squawk`, parts `squeal-parts-shard-*`, into your `$TMPDIR`) and the export's code (`src/core/ci/export.ts`, `export-check.ts`): for each left-out file, which input differed between what its shard read and the export job's fresh checkout; group the causes (built files such as `dist/`, files a test writes, generated or time-stamped content, files outside the repository, a shard-specific checkout).
2. Which causes Squeal could handle soundly (a key that stays exact) and which must stay left out; the share of the 150 each would recover.
3. The 31 duplicate-name files: is that squawk's tests or Squeal's naming?
4. Recommend a row or none.

Findings to `research/left-out-files.md`; probes under `research/probes/left-out-files/`. Read-only on GitHub; no runs, no comments.

## Topic: results-at-commit (2026-11-16, no row yet)

The human, 2026-11-16: an agent wants to compare test results before and after a change by asking Squeal for the results at a commit, to learn which checks have no result there, and maybe to have Squeal run those. Results are stored by content key (`results`, PRIMARY KEY `(check_id, key)`); `commit_sha` and `dirty` are labels only, and an unchanged test is reused across commits without a new row. The human asked: "do we need the checkout if we already have the hash stored?"

1. With the stores of this host (read-only, as live-saving does), measure what `WHERE commit_sha = X` returns for recent main commits against the test files that exist at X. Name each reason the two differ: reused rows, overwritten rows, dirty rows, pruning.
2. Can the keys at a commit be computed from git objects alone (`git cat-file`, no files written), including closures and the environment hash? Name each key input that needs files on disk or a run.
3. Alternative: record each clean revision's test-file keys by commit (`test_file_keys` keeps only the current one). The cost in rows and bytes per commit, and what it answers for commits no daemon saw.
4. Reuse rate: for pairs of commits 1, 10 and 50 main commits apart, the share of test-file keys that match. Lockfile and Node changes are the expected breaks; count them.
5. Where `squeal code --base` (spec 020 D3, D11.7) and CI's `refs/squeal/<sha>` already cover this, and the smallest command shape that answers "results at X, missing at X, run the missing".
6. Recommend: lookup by label, computed keys, a key history, or none; with the numbers.

Findings to `research/results-at-commit.md`; probes under `research/probes/results-at-commit/`. Nothing written outside your `$TMPDIR` and this folder; no daemon started in another checkout; no product code.

## Topic: unread-inputs (2026-11-20, row 018-56)

The human, 2026-11-20: "Unread input: A: research a rule change". D9 certifies a test file only when every input in its key has read-time evidence from the file's own shard. Two kinds of input never get it, and they now cost cezar about 445 Vitest files and 110 node:test files per merge (`research/node-test-left-out.md`; `research/left-out-files.md` causes C and D):
- **C. Read only in another shard.** The input is in the file's static closure, and another shard read it at the commit's content. Example: cezar #3978's lazy `runners/*/…-model-catalog.ts`.
- **D. Read by no hooked process.** A declared `inputs` file, or one that only `git`, a shell or native code reads. Example: cezar's six unread `.github/scripts/` files.

1. **Soundness.** For each kind, can the export certify the input without a wrong pass? Candidate rules:
   - C: the file's own shard never read the input, another shard read it at the export commit's content, and no write in any shard cancelled it.
   - D: the input's content hash at the start and at the end of the command both equal the commit's blob, and no hooked process wrote it.
   Name each way the input could still differ from what the test saw: writes by non-hooked processes, a write followed by a revert, native readers, files the test generates, symlinks, `.gitignore`d inputs. Name what each existing evidence rule (D9, rows 018-23 and 018-43) already bounds. Say which residual risk equals the one the human accepted on 2026-11-09 (D8's condition) and which is new.
2. **Alternatives in the key, not the evidence.** A closure that keys only what the run loaded, or a lazily imported module keyed apart from the closure. What each costs in local exactness (spec 011 C-rules, a re-run missed), and whether it moves keys (`KEY_FORMAT_VERSION`, adapter versions).
3. **Gain, measured.** Count the files each rule recovers on cezar runs 44805319389 (artifacts until 2026-11-23) and the newest merge-group run, and on this repository's own CI parts if any exist. Report per kind, per runner and in test-seconds.
4. **Recommend** a rule or none, with a design sketch the coordinator can turn into a spec section, and the tests that would prove it. Put the question for the human in plain words, with the risk in one example.

Findings go to `research/unread-inputs.md`; probes go under `research/probes/unread-inputs/`. Read-only on GitHub. Clones go in your `$TMPDIR`; start no daemon in another checkout. Use the released 0.1.579 CLI, or 0.1.580 once released.

## Topic: import-shared-closure (2026-12-05, row 018-79)

The human, 2026-12-05: CI-result imports must re-key browser (`e2e`) and server test files reliably, whichever worktree last walked them. Evidence so far (task a038f446, read from data, not reproduced): `rekeyFiles` (`src/core/store/transfer-rekey.ts`) re-keys over the one shared `test_files` row per (project, path), which the last walker overwrites, and skips a file unless that list holds every exported path (review wave-5 B1). In the Squawk repository the import of CI run 47440609716 (`cbeda929`, import id `2f1b05aa66f82b8f`) left all 114 `e2e` files and 816 of 1,489 `server` files un-re-keyed; the `e2e` lists were written by a branch deleting `packages/web/e2e/fixtures/*-proof.md`, later by a worktree based before `sidebar-view-tabs.test.tsx`.

1. **Mechanism.** From source: which closure list does a daemon key a file by (in memory, and in `test_file_keys`), and how is it built at start and after a walk (shared `test_files`, `declaredFor` over its own tree, observed entries)? Does a worktree at `cbeda929` key an `e2e` file with the path another branch deleted? From Squawk's store, read-only: for the `cbeda929` import, a sample of the un-re-keyed files per project, the paths their shared list lacks, its `updated_by`, and the key worktree `93a1b1e0` (at `cbeda929`) holds for them.
2. **Why the second import does not help.** Row 018-70's re-import "over revision R's closure lists" (`src/core/shared/reader.ts`, `look-again.ts`): when it runs, what it reads, and why it recovered none of these files.
3. **Candidates.** (a) re-key over the importing worktree's own list (the daemon's index; and the `squeal import` CLI with no daemon); (b) a list over the export commit's blobs from the declared globs plus the export's static list; (c) re-key later, when a file's list or a worktree's key changes (for example at adoption, from stored import records); (d) row 018-74's union. For each: does it equal the key the importing daemon computes at the export's content; does it keep review wave-5 B1; cost (CPU, rows); what it does to 018-70's second import and to rows 018-74 and 018-75. Count, by computing keys from the store and git objects (no daemon, no writes), how many of the 930 files each would have made current in worktree `93a1b1e0`.
4. **Status.** `reasonOf` (`src/core/status/imports.ts`) checks the environment before the closure; confirm, and say which reason such a file should read.
5. **Recommend** one candidate, with the tests that prove it and the D11 wording it needs. Put the question for the human in plain words with one example.

Findings to `research/import-shared-closure.md`; probes under `research/probes/import-shared-closure/`. The Squawk checkout (`~/projects/cezar`) is evidence only: open its store with `node:sqlite` read-only, read its logs and git objects, never write there, never stop its daemons, never run tests or start a daemon in its worktrees. Experiments in fixtures under your own `$TMPDIR`, daemons stopped and removed before you finish.

## Pytest in `squeal ci record` and `squeal ci export` (2026-12-09)

The human, 2026-12-09: "Start a research on pytest support for squeal ci export". Prior baseline: `research/ci-other-runners.md` (2026-11-20, Squeal 0.1.577) surveyed pytest briefly alongside node:test and stopped because keys did not travel across interpreter paths or venv layouts and no user was named. Since then Squeal shipped node:test CI recording/export (`squeal-ci-part/5`, D22-D29), endpoint hashes and touched paths (`squeal-ci-part/6`, D30-D34), D11 per-worktree re-keying (`import_rekeys` / `import_identities`, 0.1.754-0.1.755), and spec 027 (slot allocation, env templating `{slot}`/`{slot0}`/`{worktreeSlot}`, build-stage empty editables, and container execution `ContainerKey` already wired into `src/cli/ci-export.ts`). Extend `ci-other-runners.md`; do not repeat it.

Two parallel topics, disjoint files:

- `pytest-ci-keys`: key portability, environment matching, container parity, and import/re-keying for pytest.
- `pytest-ci-record-export`: CI recording attach, sharding/`pytest-xdist`, input evidence (D9 vs D30-D34 vs Python audit hooks), part format, and `ci export` integration.

Rules for both topics: read `docs/vision.md`, `docs/styleguide.md`, `docs/specifications/018-ci-and-shared-results/{spec.md,status.md,research/ci-other-runners.md}`, `docs/specifications/007-pytest-runner/spec.md`, and `docs/specifications/027-docker-execution/spec.md` (relevant sections) first. Run experiments in fresh clones/fixtures under `$TMPDIR` using the committed CLI bundle (`plugins/claude-code/dist/`) and local `python3` / `uv`; stop every daemon you start and clean `$TMPDIR` clones before finishing. Keep `.venv`, `__pycache__` and `node_modules` out of git. Never commit absolute home paths (write `~`) or private repository names (`pnpm run check:private`). Read-only on GitHub; no product code or board edits. Touch nothing outside `docs/specifications/018-ci-and-shared-results/research/`.

## Topic: pytest-ci-keys (2026-12-09)

Can pytest results recorded in CI produce keys that match a developer's local (or container) Squeal daemon without false passes, and does the existing import/re-key path adopt them?

1. **Exact pytest key and environment inventory at HEAD.** Read `src/runners/pytest/environment/` (`hash.ts`, `fingerprint.ts`, `site.ts`, `states.ts`, `interpreter.ts`, `config.ts`, `config-values.ts`, `entry-points.ts`, `import-roots.ts`), `src/runners/pytest/adapter-environment.ts`, `src/runners/pytest/version.ts`, `src/core/keys/` (`environment.ts`, `environment-descriptor.ts`, `key-format.ts`), and `src/core/runner-host/container/key.ts`. List every field that enters the pytest environment hash, `files`, and `EnvironmentDescriptor`, and tag each as portable, path-dependent, installer-dependent, build-dependent, or CI-env-dependent.
2. **Portability measured across realistic CI-vs-dev setups.** Run experiments on a small pytest fixture (`test/fixtures/pytest/small` or a fresh `$TMPDIR` fixture with a lockfile) comparing a developer clone against CI-shaped clones (different checkout path, `HOME`, `TMPDIR`, `CI=true GITHUB_ACTIONS=true`):
   - Same installer (`uv sync --locked`), interpreter at a different path (e.g. simulated `/opt/hostedtoolcache/Python/...` vs `~/.local/share/uv/python/...`).
   - Same Python minor/patch from two builds if available locally (system `python3` 3.12 vs `uv`-managed Python, inspecting `sys.version`, `sys.implementation`, `sysconfig.get_config_vars()`, `pyvenv.cfg`).
   - Different venv creators / installers (`uv sync --locked` vs `python -m venv` + `uv pip install` or `pip`): which `site-packages` entries (`pip`, `setuptools`, `wheel`, `_virtualenv.pth`, `_virtualenv.py`, `*.dist-info/RECORD` / `INSTALLER` / `direct_url.json`) differ, and what editable installs look like (including spec 027 D3 build-stage editables).
   - Spec 027 `env` templating (`{slot}`, `{slot0}`, `{worktreeSlot}`) and `ContainerKey`: how `adapter-environment.ts` and `wrapContainerEnvironmentAdapter` key them today, and whether a CI job running inside the same Docker image matches a local container daemon.
3. **Smallest safe key normalization and import tolerance.** Propose the concrete D12-style key change (what leaves the hash / `files` and what replaces it, e.g. `pyvenv.cfg` semantic fields vs raw bytes, interpreter build fingerprint vs real path, installer-only packages, `CI=true` / `PYTEST_*` / `PYTHON*` handling) and any D10-style `importDifferences` tolerance for pytest passes. For every relaxed field, state the concrete false-pass risk (e.g. C-extension ABI, differing `sys.flags` / `include-system-site-packages`, editable vs wheel, extra installed pytest plugins via entry points). Check what happens to `PYTEST_ADAPTER_VERSION`, `KEY_FORMAT_VERSION`, and `test/keys/validity/cases/adapter/pytest.ts`.
4. **Import, D11 re-keying, and first-start adoption.** Test with a fixture (using the committed CLI bundle or targeted probe): if a `squeal-results/1` export carries pytest results, closures (imports + `open` reads + `conftest.py` + `files`), and `keyParts`, does `squeal import` + D11 re-keying (`src/core/store/transfer-rekey.ts`, `src/core/shared/import-keying.ts`, `src/core/status/imports.ts`) adopt them cleanly on first start and after restart, and report environment differences accurately? Name any pytest-specific gap in core import/status code.
5. **Recommendation and open questions for the human.** Recommend the exact key-portability boundary (e.g., same Python build + locked deps, or wider), whether container parity works out of the box or needs a change, and the decisions the human must make before a spec is written.

Findings to `research/pytest-ci-keys.md`; probes under `research/probes/pytest-ci-keys/`.

## Topic: pytest-ci-record-export (2026-12-09)

How should `squeal ci record` capture a project's CI pytest run, certify its inputs, and feed `squeal ci export` (including sharded/parallel CI jobs and multi-runner exports)?

1. **Attaching `squeal ci record` to pytest commands.** Read `src/cli/ci.ts`, `src/cli/ci-parts.ts`, `src/runners/pytest/runtime/{squeal_pytest.py,sitecustomize.py}`, `src/runners/pytest/run/{command.ts,run.ts,events.ts,observed.ts,report.ts}`, and compare with `src/runners/vitest/ci-record.ts` and `src/runners/node-test/ci-record.ts`. Verify by experiment how `PYTEST_ADDOPTS` + `PYTHONPATH` attaches across real CI invocations: plain `pytest`, `.venv/bin/pytest`, `python -m pytest`, `uv run pytest`, pre-existing `PYTEST_ADDOPTS` in env or `pyproject.toml`/`pytest.ini` `addopts`, `PYTEST_DISABLE_PLUGIN_AUTOLOAD=1`, `-p no:...`, `python -I`/`-E`/`-S`, `--cov` / `pytest-cov`, and nested `pytester` runs. Confirm stdout, stderr and exit code stay unchanged (D8, D20.2). Determine whether zero-edit attach works reliably or whether any invocation requires explicit opt-in or refusal.
2. **Check results, observed sets, and policy matching.** Compare what `squeal_pytest.py` + `sitecustomize.py` capture during a single CI pytest invocation versus the daemon's batched runs: check identity (`nodeid` after `::`, parametrized tests, duplicate/dynamic names, collection errors, setup/teardown failures, xfail/xpass/skip), duration, observed imports, observed file reads/listings (`open` audit hook, `written` dirs, import-time reads), and `conftest.py`/plugin files. List every piece of process metadata a pytest part must carry so `ci export` can match it to a `pytest` entry in `squeal.config.json` (relative `cwd`, resolved config file, `args`, interpreter identity, `env` + `env.allowlist` hashes, templated slot vars from spec 027) and refuse or leave out mismatched runs.
3. **Sharding, `pytest-xdist`, and completeness.** Examine how Python CI pipelines split pytest runs: `pytest-xdist` (`-n auto`/`-n N`, controller + worker processes, `PYTEST_XDIST_WORKER`), `pytest-split` (`--splits`/`--group`), `pytest-shard`, and explicit per-job file/directory subsets. Experiment with `pytest-xdist` (installable via `uv` into a `$TMPDIR` fixture venv) to test whether `squeal_pytest.py` attributes imports/reads and reports results cleanly per file across xdist workers, or where it breaks (controller vs worker hooks, cross-file shared workers, load scheduling). Analyze how `ci export` should handle part completeness and duplicate files across pytest jobs when pytest has no built-in `--shard=i/n` flag (contrast with Vitest/node:test `shardRefusal` in `src/core/ci/export-check.ts`).
4. **Input evidence and soundness (D9 vs D30-D34 vs Python audit hooks).** Read `src/core/ci/{endpoints.ts,reuse.ts,reuse-endpoints.ts,inputs.ts}` and `src/runners/ci-runtime/evidence*.cjs`. Because Python processes are not Node processes, Node's `evidence.cjs` hooks never see Python's reads or writes. Evaluate and test three options:
   - (a) D30-D34 endpoint hashes alone (what they certify for tracked files/dirs, and what stays uncertified: untracked/ignored files, generated files, files a test writes and restores, non-repo reads).
   - (b) Python-side read-time evidence + write cancellation via `sys.addaudithook` (`open`, `os.listdir`, `os.scandir`, `os.stat`, `os.remove`, `os.rename`, `shutil`, `subprocess.Popen`, etc.) in `squeal_pytest.py` / `sitecustomize.py`.
   - (c) Both together (D30-D34 + Python audit evidence).
   Measure recording overhead (wall time and CPU) on a fixture, check interaction with `pytest-cov` / `coverage.py` (`sys.settrace` / `sys.monitoring`), and state the residual soundness condition compared to D8/D34.
5. **Part format, `ci export`, refused flags, and CI action.** Read `src/core/ci/{parts.ts,export.ts,export-check.ts,export-node-test.ts}`, `src/cli/ci-export.ts`, and `ci/action.yml`. Name:
   - What part format change is needed (`squeal-ci-part/7` or widening `PartRunner` to `"pytest"`), keeping formats 3-6 readable and Vitest + node:test + pytest parts exportable together.
   - Which pytest CLI flags / config overrides must refuse or leave out files (`-k`, `-m`, `-x`, `--maxfail`, `--lf`, `--ff`, `--sw`, `--pdb`, `--cov`, `--snapshot-update`, `-o`, `-c`, `-n` if unsupported, explicit test-node filters `file.py::test_x`).
   - How `ci export` creates/wraps `createPytestAdapter` (including `wrapContainerEnvironmentAdapter` for spec 027) and handles a CI export job that may or may not have Python/venv installed vs running inside the project's container/venv.
   - Any changes needed in `ci/action.yml` while keeping `v0` compatible (D20.1, D20.2).
6. **Recommendation, rough size, risks, and open questions for the human.** Propose the smallest useful first slice (e.g., plain/split pytest first vs xdist, endpoint-hashes + Python audit hook vs endpoint-only), estimate size relative to the node:test slice (D22-D29), and list the concrete design decisions the human needs to make.

Findings to `research/pytest-ci-record-export.md`; probes under `research/probes/pytest-ci-record-export/`.

## Topic: ci-incremental-pr-runs (2026-12-10)

The human, 2026-12-10: research giving Squeal the ability to run in CI and execute only the tests a PR actually affected, and on a later push to the same PR only the tests affected since the prior push, reusing previous CI exports (`refs/squeal/<main>` and earlier PR exports) instead of starting from scratch.

Prior context: `research/ci-reuse.md` (2026-11-01, Squeal 0.1.389) parked CI reuse when `refs/squeal` did not exist yet, `coverage` options broke PR/main key equality, and Squawk used `pull_request_target`. On 2026-12-10 an 11-PR baseline replay on `hearsay-tools/squawk` (`cd1ae78b..59155207`, PRs #5202, #5210, #5212, #5213, #5217, #5220, #5221, #5229, #5230, #5231, #5234) using live `refs/squeal/<sha>` exports showed Squeal cuts Vitest CPU by 63.4% (74.3% of files; ~192 runner-min vs 366 actual PR CI runner-min and 525.6 full merge-group runner-min), `node:test` CPU by 86.8%, and E2E by 27.2% (0/127 on 3/11 PRs; 127/127 on 8/11 PRs).

1. **What changed since `ci-reuse.md` (2026-11-01).** Re-check every blocker and assumption from `ci-reuse.md` against Squeal 0.1.783 and current `hearsay-tools/squawk` (`~/projects/cezar` and GitHub): D10 coverage tolerance (`importDifferences`), `squeal ci record`/`export`/`publish` across Vitest + `node:test` + `e2e`, `pull_request` vs `pull_request_target`, `merge_group`, and `scripts/test-changed.mjs`. Name which blockers are gone and which remain (for example, PR coverage uploads when skipped files do not run).
2. **Real multi-push PR replay (push 1 vs pushes 2..K, plus rebases).** Measure 15 to 20 recent multi-push PRs in `hearsay-tools/squawk` (and check `hearsay-tools/squeal` if multi-push PRs/candidates exist) using real commit histories and `refs/squeal/<sha>` closures/durations:
   - Push 1 vs `main`: files and CI seconds run vs skipped.
   - Pushes 2..K reusing push K-1's passing export + `refs/squeal/<main>`: additional files and CI seconds saved across later pushes (review tweaks, single-test fixes, flake reruns, rebases onto newer `main`).
   - How combining two exports (latest `refs/squeal/<main>` + prior PR export) behaves after a rebase or merge from `main`.
3. **Storage, transport, and trust for PR exports.** Compare options for carrying a PR's passing export across pushes and shard re-runs in GitHub Actions (and general CI):
   - (a) `actions/cache` (PR merge-ref scope, branch scope, 7-day eviction, 10 GB cap, saving on partial/failed runs, CREEP cache-poisoning rules).
   - (b) Workflow artifacts downloaded from a prior run of the same PR/branch (`gh`/API token permissions, retention, fork PRs).
   - (c) Git refs (ephemeral PR refs vs `refs/squeal/<sha>`: write permissions on `pull_request`, fork PRs, repo bloat).
   State the exact trust boundary: `main` and `merge_group` must never adopt PR exports; only PR runs read their own prior PR exports plus default-branch `refs/squeal/*`.
4. **Execution shape and safety rules.** Compare Squeal running tests directly in CI vs wrapping the project's own runner (`squeal ci record` + selection/skipping). Address: never reusing failures (always re-run failed files on retry/next push), cold-start / missing-export fallback (fail-open to full suite), PR coverage report interaction (when a repo expects merged PR coverage), and `docs/vision.md` principle 5 / full-suite release/merge-queue guarantees.
5. **Recommendation, risks, rough size, and open questions for the human.**

Findings to `research/ci-incremental-pr-runs.md`; probes under `research/probes/ci-incremental-pr-runs/`. Read-only on GitHub and `~/projects/cezar`; clones and temporary stores go in `$TMPDIR`; start no daemon in another checkout; never edit product code, spec, or board; never commit absolute home paths (write `~`).

## Topic: ci-select-command (2026-12-10)

The human, 2026-12-10: research adding a Squeal CLI command that prints or saves the test files that should run for a commit range or a PR, so CI can feed that file into its own sharded test runners.

Prior context: `hearsay-tools/squawk` currently uses a custom `scripts/test-changed.mjs` on PR Vitest shards, which fell back to the full suite on 8 of 11 recent PRs (`#5202, #5212, #5213, #5220, #5221, #5229, #5230, #5234`) due to unmapped paths, baselines, scripts, or e2e specs. Squeal already has static closures, declared `inputs`, `refs/squeal/<sha>` exports (with observed reads and exact CI `durationMs`), `src/core/commit/at-keys*.ts`, `src/core/store/transfer-rekey.ts`, `src/cli/run-group-base.ts`, and `src/cli/code-gate-files.ts`.

1. **Selection algorithm and soundness (export-backed vs export-free).** Read Squeal's existing keying, closure, and `--base` code. Compare:
   - Export-backed mode (`--from <export|ref>` or `refs/squeal/<base>` + optional prior PR export): re-keying each test file at `HEAD` over base closures + observed reads + declared inputs + new static imports + environment descriptor.
   - Export-free / cold diff mode (no export available): static import graph + declared `inputs` + fail-closed triggers (lockfile, manifests, runner config/setup, `squeal.config.json`, unmapped inputs).
   Audit every soundness edge case: deleted files, renamed files, newly added files matching globs or directory listings, edited `squeal.config.json`, runner config/setup changes, `runtimeFiles`, dynamic imports / `fs` reads, and runner-specific behavior across Vitest, `node:test`, `pytest`, and `jest`.
2. **Cold-runner speed and dependency requirements.** Measure experimentally (in `$TMPDIR` clones of Squeal and Squawk) how fast a stateless selection command runs on a cold CI runner (no daemon, no SQLite store):
   - Can it run in a lightweight pre-shard `plan` job without `pnpm install` / `node_modules`, or where do runner adapters require installed dependencies (Vitest config resolution, TS paths, workspace packages)?
   - Measure wall time, CPU time, and peak memory over Squawk's ~2,316 test files.
3. **Output format, sharding, and runner CLI integration.** Because `refs/squeal/<base>` already carries per-file CI `durationMs`, evaluate:
   - Plain list vs structured JSON manifest (per project/check group, selected files, skipped files + reason, fallback flag, per-file estimated duration).
   - Built-in duration-balanced shard planning (for example `--shards N` or dynamic shard count `--target-seconds T`, scaling 8 shards down to 0 or 1 when few tests are selected) and how GitHub Actions `strategy.matrix` consumes `fromJSON(...)`.
   - How Vitest, `node --test`, `pytest`, and `jest` accept large explicit file lists (test CLI arg-length limits when 1,400+ files are selected, e.g. response files / `--` / stdin / custom sequencer / config file).
4. **Reuse of existing Squeal code and comparison with existing commands.** Map exact reuse vs new code across `status --at`, `run <group> --base`, `code --base`, `impact`, and `ci export`, and verify against Squawk's `scripts/test-changed.mjs` on real PRs (precision, recall, fallback rate).
5. **Recommendation, concrete CLI shape, risks, rough size, and open questions for the human.**

Findings to `research/ci-select-command.md`; probes under `research/probes/ci-select-command/`. Read-only on GitHub and `~/projects/cezar`; clones and temporary stores go in `$TMPDIR`; start no daemon in another checkout; never edit product code, spec, or board; never commit absolute home paths (write `~`).

## Topic: ci-runner-savings (2026-12-10)

The human, 2026-12-10: research any other concrete ideas that could reduce CI runner time (job-minutes and wall time) using Squeal, grounded in real CI data and Squeal's architecture.

Prior context: `docs/vision.md` sets the decision filter (fast, relevant, trustworthy validation; runner/CI-independent; policy-governed; no false confidence). Nothing may be tuned only to Squawk, though `hearsay-tools/squawk` and `hearsay-tools/squeal` are the two real-world measurement repos.

1. **Where CI runner-minutes and wall time actually go today.** Pull a recent 7-day window of GitHub Actions runs for both `hearsay-tools/squawk` and `hearsay-tools/squeal`. Break down total job-minutes and p50/p90 wall time by event (`pull_request`, `merge_group`, `push` to `main`/`cand/*`), job category (Vitest shards, E2E browser shards, `node:test`, lint/typecheck/build, setup/install overhead, reruns/flakes, failed runs that burned parallel jobs).
2. **Quantify candidate Squeal-enabled CI savings ideas beyond basic PR diff selection.** Measure each against real data from Squawk and Squeal (tag every number `[exp]`, `[src]`, `[docs]`, or `[inf]`):
   - **Dynamic shard sizing + Squeal duration-balanced sharding:** using `refs/squeal` `durationMs` to eliminate fixed-matrix boot/install waste on small PRs, eliminate straggler shard imbalance, and replace manual duration-refresh workflows (`refresh-test-durations.yml`).
   - **Single-file flake reruns in CI:** Squawk's `merge_group` currently reruns an entire 7 to 9 min shard on a 1-file flake; measure how often shard reruns happen and what targeted failed-file reruns would save in job-minutes and merge-queue wait.
   - **Cutting CI blast radius via `squeal impact`:** on the 11-PR Squawk slice, 5/11 PRs hit 62 to 91% of Vitest CPU via central hubs (`packages/contract/src/index.ts`, `workflows/run/compose.ts`) and 8/11 hit 100% of E2E via broad `inputs` globs. Measure what `squeal impact`-guided cuts (and narrower E2E `inputs`, e.g. excluding `*.test.ts` and non-runtime scripts) save on CI runner-minutes, and whether Squeal can surface "CI blast radius" directly in `squeal impact` or PR checks.
   - **Fine-grained E2E / browser selection:** can Squeal narrow E2E beyond all-or-nothing (narrower `inputs` globs, server/web split, or runtime route/module observation during E2E runs)? State what is sound vs unsound.
   - **Fail-fast tiered CI gating:** running fast affected unit checks before spinning up expensive E2E browser shards; measure how many PR runner-minutes are currently burned on E2E shards during runs that already failed unit/lint/typecheck/build.
   - **Reusing PR `squeal-parts` for coverage/CRAP gates & reducing `merge_group` / `pull_request` overlap:** e.g. avoiding duplicate `--coverage.enabled` runs when `squeal ci record` already captures coverage records, or scoping `merge_group` deltas safely (and whether `merge_group` must stay full-suite for trust/release rules).
   - **Reducing `squeal ci record` overhead itself** (recorded ~6 to 16% shard overhead in `status.md`) and any other lever visible in the 7-day CI breakdown.
3. **Ranked comparison matrix.** Score every idea on: runner-minutes saved (Squawk and Squeal), wall-time saved, soundness/trust risk, generality across projects, implementation size, and fit with `docs/vision.md`'s decision filter. Explicitly name ideas that look good on paper but do not pay off.
4. **Recommendation and open questions for the human:** top 2 to 3 highest-ROI ideas to pursue (alongside or ahead of `ci-incremental-pr-runs` and `ci-select-command`), and what to reject.

Findings to `research/ci-runner-savings.md`; probes under `research/probes/ci-runner-savings/`. Read-only on GitHub and `~/projects/cezar`; clones and temporary stores go in `$TMPDIR`; start no daemon in another checkout; never edit product code, spec, or board; never commit absolute home paths (write `~`).
