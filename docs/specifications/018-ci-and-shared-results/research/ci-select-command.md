# ci-select-command: a stateless command that names the test files a commit range must run

Researcher findings for spec 018, topic `ci-select-command` (the human, 2026-12-10). Examined 2026-12-10: Squeal source at `da2331e2c2` (0.1.783); Squawk (`hearsay-tools/squawk`) at main `59155207` with its published `refs/squeal/<sha>` exports (Squeal 0.1.770, key format 21); Vitest 4.1.10, Node 26.13.0 and 22.19.0, pytest 9.2.0, Jest 30.5.2, git 2.43.0. Clones, exports and CI logs were kept in `$TMPDIR`. GitHub was only read (`gh api`, `gh run view`, `git ls-remote`, `git fetch`). Probes: `probes/ci-select-command/` (README marks them throwaway).

## Questions answered

| # | Question | Answer | Tag |
|---|---|---|---|
| 1 | Algorithm and soundness | Export-backed mode: select a test file when any path its export entry lists changed between the export's commit and the target (closure, observed reads, listings), when its project's runner files changed, when a declared `inputs` glob at the target matches a changed path, or when the file has no passing entry. Select everything when the lockfile, `.node-version` or `squeal.config.json` outside `inputs` changed. This is re-keying with the environment held equal, without computing keys. Export-free mode is the same rule over closures computed at the target, and it must fail closed on unmapped paths. Two gaps: the export lacks the projects' test globs, and lockfile changes can only be caught whole-run | verified by experiment (11 PRs, 7 PR failures), read in source code |
| 2 | Cold-runner speed and dependencies | Export-backed mode needs Node and git, no `node_modules`, no daemon, no store. A cold plan job took 4.2 to 9.7 s wall: fetch 1.4 to 3.5 s, gunzip 1.0 to 2.9 s, select 1.6 to 3.3 s. CPU was 1.1 s for selection and memory peaked at 515 MB (Squawk, 2,316 files). Export-free mode needs installed dependencies for Vitest and Jest. Squawk's equivalent, `vitest list --changed`, costs 24.3 s per shard | verified by experiment, read in CI logs and source code |
| 3 | Output, sharding, runner CLI | Write a JSON manifest; plain lists are views of it. Durations come from the export. A dynamic shard count saves 4 job-minutes on a small PR; on the 11 PRs, selection itself saves 56% of Vitest job-minutes and the dynamic count about 10% more. Never pass the list as one argument or one environment variable: both hit Linux's 128 KiB per-argument limit. Vitest positional arguments are substring filters that cost seconds per thousand. The node:test runner reads each argument as a glob, pytest takes `@argsfile`, and Jest needs `--runTestsByPath` | verified by experiment, read in official docs and source code |
| 4 | Reuse and comparison | Reuse the export reader, commit-tree reads, policy-at-commit and the fail-closed taint rule. No existing command fits as is. Against Squawk's `scripts/test-changed.mjs`: full-suite fallback 0 of 11 PRs against 8 of 11; Vitest unit files 26.3% against 76.6%; known Vitest seconds 36.9% against 78.9%. Every one of 7 real PR failures was selected | verified by experiment, read in source code |
| 5 | Recommendation | Build `squeal ci select`, export-backed first, as one slice of about three rows. Projects without an export get a full plan until an export-free row exists | inferred |

## 1. Selection algorithm and soundness

**What an export already holds** (read in source code, `src/core/store/transfer-bundle.ts:16-89`; verified on Squawk's export of `59155207`). Each of 2,316 test files has a `closure` (static imports plus matched declared inputs, `method: "static imports plus declared inputs"`). It also has `observed`, `observedDirect` and `observedModules`, and `keyParts`. Each project has an environment descriptor whose `files` list gives `[path, blob]` for the runner files: `vitest.config.ts`, `packages/cezar/vitest.setup.ts`, the sequencer, the duration reporter. Each node:test project has `observedStartup`. Results are pass or skip only, with `durationMs` per file (`kind: "file"`, all 2,316) and per test (38,079). Closures carry absent resolution candidates: 2,621 distinct absent paths, of which 466 are not snapshots (for example `.postcssrc.cjs`). So a new file that shadows a resolution is caught. `keyParts.dependencies` is empty for every file, so dependency changes reach keys only through the project's `installedDependencies` hash.

**Export-backed rule** (`probes/ci-select-command/select.mjs`, verified by experiment). The diff is `git diff-tree -r --no-renames` from the export's commit to the target. A rename counts as a delete plus an add. The target is the tree CI tests; for a PR, that is `git merge-tree` of the head into `PR_BASE`. A file is selected, with a reason, when any of these holds:

- a path in its closure or observed reads changed;
- a listing entry `dir/` has an added or deleted path under it;
- a runner file of its project changed (the whole project is selected);
- a declared `inputs` glob, read from the target's `squeal.config.json`, matches a changed path, or the row itself changed;
- it has no passing entry: new, failed at the export, or left out (19 files at `59155207`).

Everything is selected when the lockfile, `.npmrc`, `pnpm-workspace.yaml`, `.node-version` or `squeal.config.json` outside `inputs`, `coverage`, `lint` and `complexity` changed. Files deleted at the target drop out.

This is re-keying with the environment held equal. A key over the same paths changes only when a path's blob or a listing changes. Path intersection therefore gives the same answer without computing a key (inferred from `src/core/keys/check-key.ts:57-72` and `transfer-rekey.ts:181-233`). The brief's re-key formulation would need the environment hash at the target: runner version, installed dependencies and resolved-config hashes. That means loading the config with `node_modules` (`src/runners/vitest/environment.ts:30-75`). Path intersection needs only git, and it keeps working across Squeal releases that raise `KEY_FORMAT_VERSION`. Selection answers "could this outcome differ from the export's pass", not "is this key equal", so a key-format change alone does not select anything (inferred).

**Soundness edge cases**

| Case | Export-backed | Export-free | Tag |
|---|---|---|---|
| Deleted file | In importers' closures, so they are selected; a deleted test drops out | Same, if the graph keeps absent candidates (Vitest `affected.ts:20-22`, js-graph `graph.ts:20`) | verified by experiment (5202, 5221), read in source code |
| Renamed file | Delete plus add | Same | verified by experiment |
| New file matching a glob or listing | Declared globs are read at the target; `dir/` listings are hit by an add | Same for declared globs; listings are not seen | verified by experiment (`listing` reason on 6 PRs) |
| New test file | Needs the project's test globs. **The export lacks them**; the probe used hand-written ones (`squawk-globs.json`) | Adapter lists tests at the target (needs `node_modules` for Vitest and Jest) | verified by experiment |
| `squeal.config.json` edited | `inputs` rows are compared row by row; any other change selects everything | Same | verified by experiment |
| Runner config or setup | `descriptor.files` blob ids select the whole project, no install needed | Same rule needs the adapter's environment | verified by experiment, read in source code |
| `runtimeFiles` | The run creates gitignored ones (`.ai/qa/*`), and they are not in a diff. A tracked one is in closures | Not covered | read in source code (`src/core/keys/runtime-files.ts`); inferred |
| Dynamic import, `fs` read | Covered when observed on the export's run: `observedModules` and `observed`. A read that new code adds comes with a changed path that is already in the closure | Literal `import()` only; a computed specifier marks the closure incomplete (`select-closures.ts:9-14`); fail closed is needed | read in source code; inferred |
| Lockfile, Node version | Whole-run trigger (per-file dependency keys are empty) | Same | verified by experiment (`keyParts.dependencies` empty in all 2,316) |
| Node patch, platform, arch of the CI runner | Not compared by the probe. The descriptor carries `nodeVersion`, `platform` and `arch`, readable without install | n/a | read in export; not tested |
| Reads Squeal does not observe (git subprocesses, network, environment variables outside the allowlist) | Same gap as Squeal's local keys (row 018-75 `.git` files) | Larger: no observed reads at all | read in status.md; inferred |

**Per runner** (read in source code). Vitest and node:test have CI parts and exports (`src/core/ci/parts.ts:67-68`, `PartRunner = "vitest" | "node-test"`). pytest and Jest have none. In export-backed mode every pytest and Jest file therefore lands in "no passing entry" and always runs. That is sound and saves nothing. node:test before Node 22.15 records no closure, so its files are left out and always run (status.md, 2026-11-20).

**Export-free mode.** The probe's `--static-only` flag uses only the export's static closures and fails closed on any changed path that no closure, runner file, listing or declared glob accounts for. It selected exactly the same files on all 11 PRs (verified by experiment). The reason is that every changed path was accounted for (`results/changed-path-classes.txt`):

| Class | Paths |
|---|---|
| Static closure | 78 |
| Test file | 37 |
| Listing | 14 |
| Declared glob at the target only | 3 |
| Observed only | 0 |
| Read by nothing | 0 |

Squawk's broad declared inputs (for example `.github/scripts/auto-merge-gates.test.cjs` reads `.github/**`, `.ai/**`, `scripts/**`) map docs and CI files. So in Squawk the gain over `test-changed.mjs` comes from per-file closures, not from observed reads. A real export-free run must also compute closures at the target. For Vitest that is Vite's transform graph, with `node_modules` (`src/runners/vitest/graph.ts:67-76`). For Jest it is `jest-config`. node:test (es-module-lexer plus enhanced-resolve) and pytest (tree-sitter) read files only (`src/runners/js-graph`, `src/runners/pytest/graph/index.ts`). A repository without such broad inputs would hit "read by nothing" paths and fall back to full, as `test-changed.mjs` does (inferred).

## 2. Cold-runner speed and dependency requirements

The plan job was `probes/ci-select-command/cold.sh`, run three times on this host (16 vCPU VM, load 3 to 6, network to GitHub). It starts in an empty directory with no `node_modules`, no daemon and no store. It runs `git fetch --depth=1 --filter=blob:none` of two commits, then the `refs/squeal/ebdedf9d…` export ref (9.6 MB gzip), then gunzip and `select.mjs`. All of it is verified by experiment (`results/cold.txt`):

| Step | Wall, 3 runs |
|---|---|
| Fetch two trees, no blobs | 0.73 / 0.75 / 2.70 s |
| Fetch export ref | 0.69 / 0.82 / 2.28 s |
| Gunzip to 111 MB JSON | 1.03 / 1.19 / 2.93 s |
| Select (2,335 files, 62 changed paths; includes two lazy blob fetches) | 1.58 / 1.69 / 3.29 s, user+sys 1.06 to 1.12 s, max RSS 515 MB |
| Repository after fetch | `.git` 9.3 MB |

Selection alone, with the export already on disk, took 212 to 409 ms, median 291 ms, plus 430 to 460 ms to parse the export (11 PRs). Memory is dominated by `JSON.parse` of the whole bundle. A product reader could skip `results` except per-file durations (inferred).

For comparison, from Squawk's CI logs (read from `gh run view --log` timestamps): `test-changed.mjs` takes 0.1 to 0.5 s when it does not call Vitest. When source changed, `vitest list --changed` took 24.3 s in each of 8 shards (PR #5231), after `pnpm install`. Squawk's install step is 1 to 3 s from the cache, and an empty shard job costs 29 to 43 s end to end (runs 48530579617, 48545714181). So the plan job saves little on install. Its value is computing once instead of 8 times, and letting the matrix size itself.

Not measured: export-free mode on Squeal's own repository. Squeal publishes no `refs/squeal/*` (`git ls-remote` returned 0), so there is no export to replay. Its Vitest config runs `test/global-teardown.ts` as globalSetup, which could reach live daemons, so the graph was not loaded in a clone.

## 3. Output format, sharding and runner CLI integration

**Manifest, not a list** (inferred from the cases above). A plain list cannot say four things CI needs:

- whether it is a full fallback and why;
- which project or runner each file belongs to (Vitest runs a file in every project whose include matches it);
- the file's estimated duration;
- which export was the evidence.

Proposed `squeal-select/1`:

```
{ format, from: { commit, export: "refs/squeal/<sha>", squealVersion, keyFormat, distance },
  to: { commit }, full: false, reasons: [ ... ],
  projects: [ { project, runner, selected: [ { path, reason, estimatedMs } ], kept: <count>, unknownDurations: <count> } ],
  shards: [ { index, estimatedMs, files: [ { project, path } ] } ] }
```

`--format list` (one path per line, `-z` for NUL) and `--shard i/n --format args` are views of the same plan.

**Durations.** Every exported file has a per-file `durationMs` (verified). Squawk already balances shards by duration. `.github/scripts/ci-test-sequencer.mjs` places files longest first, using the manifests `.github/test-durations.json` and `cockpit-test-durations.json`. A workflow, `refresh-test-durations.yml`, refreshes those manifests through PRs (#5025, #5157, #5205 in 4 days) (read in source code). Export durations would replace the manifests and the refresh PRs. Files with no export entry get the 75th percentile, Squawk's own fallback.

**Shard plans** (`shard-model.mjs`, `results/shard-model.tsv`). The model's fit: the test step is about 0.245 × the shard's summed file durations (4 workers, coverage on), measured on PR #5231 (0.242) and PR #5202 (0.247). Each job adds 34 s of boot. Over the 11 PRs:

| Plan | Vitest job-minutes | Mean wall |
|---|---|---|
| Full suite in 8 shards (today on 8 of 11) | 520 | 355 s |
| Selection in 8 fixed shards | 227 | 155 s |
| Selection with a dynamic count (240 s target per shard, at most 8) plus a 15 s plan job | 205 | 193 s |

Model, inferred; the full-suite row matches the brief's 525.6 merge-group runner-minutes. A dynamic count saves 3.7 job-minutes on each 21-file PR (5.0 to 1.3), but runs up to 100 s longer, since one shard does all the work. So the shard count should be a policy knob (`--target-seconds`, `--max-shards`), not a fixed rule.

**GitHub Actions.**
- The plan job should output only the count and the export commit, for example `matrix={"shard":[1,2,3]}`, consumed with `strategy.matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}`.
- Each shard then re-runs the deterministic select with `--shard i/n`; that takes 2 to 4 s (verified above). Shards could also download the manifest as an artifact.
- Limits (read in official docs, docs.github.com workflow-syntax and limits pages):
  - job outputs are at most 1 MB per job, counted as UTF-16. 2,400 paths is about 450 KB, so it fits, but fragile;
  - a `run:` script is at most 21,000 characters;
  - a matrix is at most 256 jobs.
- An empty selection needs an `if:` guard on the shard job, and the aggregate required check must accept a skipped matrix (inferred, not tested).

**Runner arguments** (verified by experiment unless tagged; 2,400 paths of 93 characters, 225.6 KB):

| Runner | Exact list | Semantics and limits |
|---|---|---|
| Vitest 4.1.10 | Node API (`createVitest`, `globTestSpecifications`, filter by `moduleId`, `runTestSpecifications`): 0.2 s for 2,400. Or a generated config `include` (globs, so `[` must be escaped). Squeal's adapter already does the former (`src/runners/vitest/adapter.ts:601`) | Positional arguments are case-insensitive **substring** filters: `a.test.ts` also ran `xa.test.ts` and `sub/a.test.tsx`. Cost is files × filters: 2,400 × 2,400 took 14.3 s, 300 filters 3.7 s. `--shard` hashes paths with SHA-1 and cuts by count, not duration (`BaseSequencer.shard`). Missing files are dropped silently |
| `node --test` | Plain paths | Each argument is a glob: `[id]` matched `d` and `i`; escape as `[[]`. 1,500 arguments in 0.84 s. All missing exits 1; one missing among others is skipped silently |
| pytest 9.2.0 | `@argsfile`, since 8.2 (2,400 lines ran) | A missing path exits 4 and nothing runs. A path with `[` is refused, exit 4, even from the argsfile |
| Jest 30.5.2 | `--runTestsByPath` (2,400 in 0.22 s); Squeal's adapter uses it (`src/runners/jest/run/run.ts:332`) | Positional arguments are case-insensitive regexes. A missing file exits 1 even with `--passWithNoTests` |
| OS | Separate argv, or a file | `ARG_MAX` 2,097,152; one argument or environment string over 131,071 bytes fails with E2BIG. Both happened in this research: the 2,400-path list as one argument, and this probe's own JSON passed as one argument (`replay.sh` now pipes it). Windows command line 32,767 characters |

For Vitest the clean exact path is in-process. `squeal ci record` already injects a hook into the Vitest CLI process through `NODE_OPTIONS` (`src/runners/vitest/ci-runtime/vitest-ci.cjs`, status.md 2026-11-09). A `--select <manifest> --shard i/n` there could restrict the specs exactly, with no argv and no project sequencer (inferred). It depends on the same Vitest internals that `ci record` already depends on.

## 4. Reuse, and comparison with existing commands and `test-changed.mjs`

| Existing piece | What it gives `ci select` | Fit | Tag |
|---|---|---|---|
| `ci export`, `transfer-bundle.ts` | The input: closures, observed sets, runner files, durations | Reuse the reader. Add the projects' test globs to parts and export (new field) | read in source code |
| `status --at` (`src/core/commit/at-keys*.ts`) | Ref read and fetch (`at-keys-ci.ts:97-126`, only with `shared.ref`), first-parent check, blob ids without checkout (`tree.ts:15-22`) | Reuse the ref and tree parts. Not the whole: it accepts an export of the **same** commit only (`at-keys-ci.ts:108`), and keys other files in a checkout after a frozen install (`at-keys-walk.ts:163-235`) | read in source code |
| `run <group> --base` | Diff rules (`run-group-base.ts:52-60`) | No. It needs a daemon, diffs the working tree, and narrows to edit work (namesakes, shortest importers); other readers "wait for CI" | read in source code |
| `code --base` (`src/core/code/gate/collect.ts:323-381`) | The export-free selection: changed tests, adapter `affected`, declared inputs; policy read at the base (`policy.ts:60-69`) | Reuse for export-free mode. It needs the adapters, so `node_modules`, and it runs tests | read in source code |
| `impact` (`src/cli/reach.ts`) | Re-run seconds per route | No: it needs the store and covers the current worktree only | read in source code |
| `lane-proof.ts` `splitProof` / `taintedBy` (`src/core/runner-host/remote/lane-proof.ts:172-226`) | A changed config, or a path no closure holds, taints every file | Reuse as the fail-closed rule | read in source code |
| New | Diff from the export commit to the target; nearest exported first-parent ancestor; manifest; shard planner; GitHub output; per-runner argument writers; Vitest in-process filter | About 600 to 900 lines plus tests | inferred |

**Replay on 11 Squawk PRs** (#5202, #5210, #5212, #5213, #5217, #5220, #5221, #5229, #5230, #5231, #5234). Inputs:
- each PR's `PR_BASE` and head from its last PR CI run;
- the export of `PR_BASE`, or for #5220, whose base had none, the export 2 commits earlier;
- target: the merge tree.

Verified by experiment (`results/replay-11.txt`, `results/test-changed-decisions.txt`):

| | `test-changed.mjs` (actual CI) | `select.mjs` |
|---|---|---|
| Full-suite fallbacks | 8 of 11 (7 "Package input outside the import graph": fixtures, baselines, e2e specs and package scripts; 1 "Unmapped input": `.github/pull_request_template.md`) | 0 of 11 |
| Vitest unit files run | 17,193 of 22,431 (76.6%) | 5,909 (26.3%) |
| Vitest unit seconds, export durations | 78.9% | 36.9% |
| node:test seconds | not selected by it (separate job) | 12.7% (330 of 1,805 files) |
| e2e seconds | not selected by it | 73.4% (127 of 127 on 8 PRs, through declared inputs) |

These match the brief's earlier replay (63.4% Vitest CPU cut, 86.8% node:test, 27.2% E2E) within 0.6 points.

Precision against `test-changed.mjs` on the 3 PRs where it did not fall back:
- `select.mjs` picked 15, 14 and 31 files more. Most are the 19 files the export leaves out, which therefore always run.
- `test-changed.mjs` picked one file `select.mjs` skipped: `packages/cezar/src/lint/stubborn-test-child.test.ts` in #5231. Vitest's `--changed` graph selected it. A walk of its relative imports at the target reached no changed file, and its declared input (`scripts/*.test.mjs`) did not change. Vitest's walk also follows Vite `dynamicDeps` (`cli-api.BK8pd4xc.js`, `getTestDependencies`). Whether this is Vitest over-selecting or a gap in Squeal's closure: **not determined**, because resolving it needs Squawk's installed Vite graph at that commit.

Recall:
- **PR failures.** All 25 PR CI runs that failed since 2026-12-07 were scanned; 5 had failed Vitest shards, with 7 failing test files (6 distinct). All 7 were selected, each through a changed path in its closure (`results/pr-failures-check.txt`).
- **Merge-queue failures.** 100 merge-group runs, 5 unreadable through API 504s. They held 2 failures: `workspace.test.ts`, which passed on rerun, and node:test `qa-fixture.test.mjs`, fixed later by #5217. Both were on unchanged inputs, and the selection for their PRs did not select them (`results/merge-queue-failures.txt`). That is the intended PR behaviour; the merge queue keeps the full suite.

Seven failures cannot give a false-skip rate (inferred).

**Export availability.** 37 of the 42 first-parent main commits since 2026-12-08 had a `refs/squeal/<sha>`. 4 more had one 1 to 2 commits back, and 1 had none within the commits read (verified). Using an older export is sound, because the diff covers the extra commits; it only selects more.

## 5. Recommendation

1. Build `squeal ci select`, export-backed, as a stateless command: no daemon, no store, no `node_modules`.
   - **Rule.** The path-intersection rule of finding 1, with whole-run triggers: lockfile, toolchain files, `squeal.config.json` outside `inputs`, and a descriptor `nodeVersion`, `platform` or `arch` unequal to the running Node.
   - **Fallbacks.** With no export within N first-parent commits, print a full plan with the reason, exit 0. Usage errors exit 2.
   - **Trust.** Read only `shared.ref` exports from the default branch, the same trust bound import already uses (repository write access, status.md 2026-11-09). PR exports belong to `ci-incremental-pr-runs`.
2. Export the projects' test-file globs (Vitest `include`/`exclude` per project as resolved by the CI hook; node:test from `squeal.config.json`). This is a part and export format addition, and the one product change the selection needs.
3. CLI shape, proposed:

   ```
   squeal ci select [--base <ref>] [--to <commit>] [--export <file|ref>] [--project <name>...]
                    [--format json|list|args] [-z] [--out <file>]
                    [--shards <n> | --target-seconds <s> [--max-shards <n>]] [--shard <i>/<n>]
                    [--github-output]
   ```

   Write files and `$GITHUB_OUTPUT`, never one long argument. Add `squeal ci record --select <manifest> --shard i/n -- <cmd>` for an exact Vitest list in-process. For node:test, pytest and Jest, print arguments: escaped paths, `@argsfile`, `--runTestsByPath`.
4. Size, rough: one slice of about three rows. (a) Globs in parts and export, plus `ci select` with a JSON or list output. (b) Shard planner and GitHub output. (c) The Vitest in-process filter. Export-free mode is a later row, built on `code --base` selection plus `taintedBy`.

**Risks**
- Selection trusts observation. Reads by unobserved processes, the network, or environment variables outside the allowlist are missed, as in local keys.
- Memory: 515 MB to parse a 111 MB export, and it grows with the suite.
- Positional Vitest lists over-select and cost seconds.
- PR coverage becomes partial: Squawk merges shard coverage and reports CRAP. It already is partial on test-changed PRs.
- pytest and Jest gain nothing until they have CI parts.
- The export header says `"dirty": true` for `59155207`. What that flag covers was not examined.

## Open questions for the human

1. Export-backed only for now: do projects without published exports, Squeal itself included, get a full plan from `ci select`, with export-free mode later?
2. Should `ci select` plan shards (`--target-seconds`), replacing a project's own duration manifests such as Squawk's `refresh-test-durations.yml`, or only print files and durations?
3. For Vitest, is an in-process filter under `squeal ci record` acceptable, given that it adds dependence on Vitest internals, or should the command print positional filters with their substring semantics?
4. Whole-run on any lockfile change, or a later per-package rule? Per-package needs per-file dependency keys, which are empty in today's exports.
5. Should E2E files be in scope? In Squawk, declared inputs select all 127 E2E files on 8 of 11 PRs; narrowing them is topic `ci-runner-savings`.

## Sources

- Squeal source at `da2331e2c2`: `src/core/store/transfer-bundle.ts`, `transfer-rekey.ts`, `src/core/commit/at-keys*.ts`, `tree.ts`, `src/cli/run-group-base.ts`, `src/core/code/gate/collect.ts`, `policy.ts`, `select-closures.ts`, `src/core/runner-host/remote/lane-proof.ts`, `src/runners/vitest/{graph,affected,environment,adapter}.ts`, `src/runners/jest/run/run.ts`, `src/core/ci/parts.ts`.
- Squawk at `59155207`: `scripts/test-changed.mjs`, `scripts/test-inputs.mjs`, `scripts/ci-test-selection.mjs`, `.github/workflows/ci.yml:1220-1250`, `.github/scripts/ci-test-sequencer.mjs`, `squeal.config.json`; `refs/squeal/*` (215 refs, 2026-11-10 to 2026-12-10).
- GitHub Actions runs: PR runs in `results/pr-runs.txt`, failed PR runs since 2026-12-07, merge-group runs 48128483449 and 48370439898.
- Vitest 4.1.10 `dist/chunks/cli-api.BK8pd4xc.js` (`filterFiles`, `filterTestsBySource`) and `coverage.DM_a_rWm.js` (`BaseSequencer.shard`); https://vitest.dev/guide/filtering
- https://nodejs.org/api/test.html, https://nodejs.org/api/cli.html (`--test-shard`)
- https://docs.pytest.org/en/stable/how-to/usage.html (`@argsfile`, 8.2)
- https://jestjs.io/docs/cli (`--runTestsByPath`)
- https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax and https://docs.github.com/en/actions/reference/limits
- https://man7.org/linux/man-pages/man2/execve.2.html; `/usr/include/linux/binfmts.h` (MAX_ARG_STRLEN)
- https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw
- Earlier findings: `research/ci-run.md`, `research/ci-reuse.md`, `research/import-shared-closure.md`, `status.md`.
