# ci-proof-squeal-proposal: `squeal ci proof` on Squeal's own `main` (row 018-95)

Worker report for row `018-95` (spec 018 D43 item 1, brief `tasks/wave-36.md`), 2026-12-11. The change is a proposal: draft pull request [#370](https://github.com/hearsay-tools/squeal/pull/370), branch `proposal/018-95-ci-proof`, one commit `de635a7bda` on `main` at `bae8444f51`. Only the human merges it. Scripts and data are in `ci-proof-squeal-proposal/` beside this file. That folder is not named `probes`, because files under `docs/**/probes/**` start a full CI run when they land on `main`.

## Revision for row 018-100 (2026-12-11)

Brief `tasks/wave-37.md`. The coordinator decided the three open points below; the human reviews the result. Commit `c0d7701e65` on `proposal/018-95-ci-proof`, on top of `de635a7bda`; the pull request stays a draft and its body states the decisions.

| Point | Change |
|---|---|
| Which jobs a proof skips | A candidate counts only when its run (same workflow, push on `cand/**`) has overall conclusion `success` and each test job in it passed: `gh run view <id> --json conclusion,jobs` must list six `Node 22 (i/6)`, one `Node 24 …` and one `Node 26 …` job with conclusion `success`. Skipped on a proven `main` push: the six Node 22 shards (with shard 1's floor-Node build and bundle check), Node 26, and Node 24's version-sensitive test step. Always run: the Node 24 job's lint, typecheck, build and bundle checks (the job now runs on every push; only its test step has `if: proven != 'true'`), the version job, `proof`, `CI result`, the private-material workflow. `CI result` now also fails when Node 24 did not pass. |
| Shared-host rule | `docs/process.md` "Test runs on a shared host" and `CLAUDE.md`'s release sentence add "or for an earlier commit `squeal ci proof` shows tree-equivalent outside `ci.proof.ignore`". Nothing else changed in either file. |
| Where a releaser reads the proof | `proof` outputs `matched_run`, the run id of the matched candidate. On a proven push `CI result` writes run id, run URL and candidate commit to its step summary and as a `::notice` that `gh run view <main run id>` prints. Step 6a and `CLAUDE.md` say so. |

Checks at `c0d7701e65`:

- The `proof` step's script, extracted from the workflow with PyYAML and run against `hearsay-tools/squeal`: from a `--depth=1` clone of `main` (`5ec2cf3467`) it took 36 s and wrote `proven=false`, `diff_count=194`, `matched_run=`; at candidate `6b01ed2d68` (0.1.792) it wrote `proven=true`, `matched_commit=6b01ed2d68…`, `matched_run=48752537289`. The first version also required a `CI result` job in the candidate run; no candidate before the merge has one, so that would have proven nothing until new candidates carried the workflow. The test jobs' own conclusions are the evidence instead.
- The `CI result` script with six input sets: a proven push with Node 24 `success` passes and writes the notice; a full pass passes; tests skipped without a proof, Node 24 skipped on a proven push, a failed shard and a failed Node 24 each exit 1.
- The 8 test files that read `ci.yml` or `squeal.config.json`: `timeout 600 pnpm exec vitest run … --maxWorkers=2`, 8 files, 86 tests passed. `biome check .github squeal.config.json`: no fixes. `pnpm run check:private`: ok (local denylist empty). PyYAML parses the workflow; `actionlint` is not installed.

The pull request's CI at `c0d7701e65`, run [48764008698](https://github.com/hearsay-tools/squeal/actions/runs/48764008698): attempt 1 failed in `Node 24` only. All 1012 of its tests passed (5 skipped), but the global teardown killed a store process `test/daemon/composite-runner.test.ts` left running ("1 process(es) from the test build outlived the run"), and `CI result` then failed as designed ("Node 24: failure"). The change touches no test or source file, and none of the 8 newest failed CI runs shows that leak. After a re-run of the failed jobs, attempt 2 passed: six Node 22 shards, Node 24, Node 26, the version job, `CI result` ("The tests ran and passed: Node 22, Node 26: success success; Node 24: success"); `proof` and the nightly skipped, as on any pull request.

Open after the revision: `CLAUDE.md` still says "CI keeps its full-suite runs on candidate and main pushes", which a proven push no longer does (outside the brief's one-sentence scope). Until row `018-98` ships in a release, the workflow cannot record or export, so the guard stays inputs-only (below).

## What the pull request changes

| File | Change |
|---|---|
| `.github/workflows/ci.yml` | A `proof` job on `main` pushes runs before the tests. It lists this workflow's newest passing push runs (`gh run list --status success --limit 100`, newest first), keeps those on `cand/**`, fetches up to ten of their commits (`--depth=1`; a commit that cannot be fetched is left out) and runs `squeal ci proof --against <each> --github-output` with this commit's own `./ci` action. `node22`, `node24` and `node26` now need `proof` and run unless `proven == 'true'`; their `if` checks `!cancelled()`, so a pull request, a candidate, a dispatched run, or a proof job that failed still runs every test. A new `CI result` job reads the three test jobs: it fails on a failed or cancelled one, or on one skipped without a proof, and on a proven push writes the matched candidate into the step summary. The job needs `actions: read` for `gh run list`. |
| `squeal.config.json` | `"ci": { "proof": { "ignore": ["docs/**", "!docs/**/probes/**"] } }`, as D43 states. |
| `docs/process.md` | Step 6a: "Before release through the hub, require passing full-suite CI for the exact release commit, or for an earlier commit proven tree-equivalent (outside project-configured `ci.proof.ignore` paths) by `squeal ci proof`", the wording the human approved on 2026-12-11. The local fallback clause stays. |

Unchanged: the push path filter (a push only under `docs/`, probes aside, still starts no run), `cand/**` and pull-request runs (always every test), the nightly job and the version job.

## Brief item 1 was not possible: Squeal's CI cannot make an export

The brief asked for `squeal ci record` around the Node 22 shards, a `squeal ci export` job and `squeal ci publish` to `refs/squeal/<sha>`, so that `proof` could compare against commits with published full-suite exports. That draft (commit `7bde5eea6f`, not pushed) failed when run locally. A scratch clone at the proposal ran the shard step as proposed, `squeal ci record --out P -- node scripts/ci-shard.mjs --shard 1000/1000 $SHARD_ARGS`, then a second recorded process as the dispose-race step does, then `CI=true squeal ci export --parts P`:

```text
squeal ci export: refused: shard 1/1 has 2 parts: …/squeal-part-6d5c870f-….json, …/squeal-part-9b136098-….json; export takes one per shard; wrote nothing
```

Squeal's CI splits the suite by file list (`scripts/ci-shard.mjs` packs by duration and pins every history reader to shard 1), not with Vitest's `--shard`. Each of the six shards' parts therefore says shard `1/1`, and `ci export` takes one part per shard (`sequenceRefusal` in `src/core/ci/export-check.ts`). `ci record --shard i/n` is a usage error without `--select` (`src/cli/ci-record-args.ts`). No released Squeal can export this suite, so there would be no `refs/squeal/<sha>` to compare against.

The coordinator chose option C (2026-12-11, reply to request `8a09054b`): open the pull request without recording, exporting or publishing; compare against the newest passing `cand/**` push runs; add a product row (row B below) for the export.

The two recorded processes themselves worked: 3 files and 1 file recorded, exit 0. The `vitest list` that `ci-shard.mjs` starts wrote no part ("ended without the end of a run; no part"). Recording took 13.8% to 17.3% of the test time on this host, plus about 5 s per command hashing the checkout.

## The guard is declared `inputs` only

With no export, `ci proof` guards `squeal.config.json` and every path `inputs` names, at both commits. That includes `docs/board.md` and `docs/board/**`, which `test/policy/board-layout.test.ts` declares. It does not see the paths a test reads at run time. **A test that reads a file under `docs/` outside `docs/**/probes/**` without declaring it in `inputs` is not protected.** A docs-only push that changes such a file would be proven, and the change would go untested on `main` until the next full run.

Today's evidence that no such read exists, at `de635a7bda`:

```sh
grep -rnE "\.\./docs/|\"docs/[a-z]" test src scripts --include=*.ts --include=*.mjs --include=*.cjs --include=*.js \
  | grep -v "^test/fixtures/" | grep -vE "^\S+:[0-9]+:\s*(\*|//)"
```

It prints 177 lines. Every line naming this repository's own `docs/` is one of these:

- five probe directories, which the `!docs/**/probes/**` takes back:
  - `test/cli/codex-hash.test.ts` (`002-codex-adapter/research/probes/wave-0-checks`)
  - `test/bench/compare.test.ts` (`025-performance/research/probes/hook-slowdown`)
  - `test/evals/metric-exec.test.ts` (`005-agent-adoption/research/probes/adoption-baseline`)
  - `test/lint/replay.test.ts` (`016-extensions/research/probes/diagnostic-identity`)
  - `test/harness/dropped-args.test.ts` (`012-claude-code-adapter/research/probes/cursor-dropped-args`)
- the board files, read through `scripts/check-board.ts` and declared in `inputs`.

The other lines name `docs/` paths inside the scratch repositories the tests build. An earlier, broader grep for `docs/specifications`, `docs/process`, `docs/board`, `"docs",` and `../docs` found no other read. A grep cannot see a path a test builds at run time; only an export can.

**What restores the export guard:** row B, which the coordinator adds to the board pending the human. `squeal ci record --shard i/n` without `--select` would label the part of a split the wrapped command made itself, with a rule for a second recorded process in one shard (the dispose race). Then the workflow can record the Node 22 shards, export after every test job passes, and publish `refs/squeal/<sha>` on `main` and `cand/**` pushes. `proof` would fetch each candidate's ref with its commit, and the guard would become `inputs+export`: every path a test of the candidate read, closures, observed reads and listed directories. The first draft (local commit `7bde5eea6f`, never pushed) holds those jobs ready; its workflow diff is `ci-proof-squeal-proposal/ci-yml-with-export.diff`.

## Measurement

### Method

- Runs: `gh run list -R hearsay-tools/squeal --workflow ci.yml --event push --created <window> --json databaseId,headSha,headBranch,conclusion,status,createdAt,updatedAt,event`, in two windows because one listing returns at most 1,000 runs: 2026-11-11T00:00Z to 2026-11-17T12:00Z, and from 2026-11-11T00:00Z (it returned 2026-11-17T11:26Z to 2026-12-11T08:14Z). Merged: 1,717 push runs, 634 of them `main`.
- Jobs: `gh api repos/hearsay-tools/squeal/actions/runs/<id>/jobs` for each `main` run (`fetch-one.sh`).
- Proof: `simulate.mjs` replays the proposed `proof` job for each `main` run in order. Its candidates are the push runs among the newest 100 created before the run that are on `cand/**`, passed, ended before the run started, and were still their branch's head (a commit pushed over cannot be fetched by its SHA), newest first, at most ten. It runs the real `squeal ci proof` (0.1.788's bundle) with `--no-config-ignore --ignore 'docs/**' --ignore '!docs/**/probes/**'`, since the historical commits have no `ci.proof.ignore`, in a scratch repository borrowing this host's object store. The guard is inputs-only, as in the pull request.
- Minutes: unrounded runner minutes of the `Node 22`, `Node 24` and `Node 26` test jobs of each proven run (`analyze.mjs`). The repository is public, so they cost no money; they are runner time and the wall time of `main`'s CI.
- The 2026-11-17 history rewrite: 142 passing candidate commits from before it no longer exist on GitHub or on this host, so the 172 `main` runs before it are a lower bound (27 of them had no candidate at all).

### Results

| Window | `main` push runs | Proven | Same commit as a passing candidate | Other candidate, docs only between | Main ancestor | Test runner-minutes saved (of all) |
|---|---:|---:|---:|---:|---:|---:|
| 30 days, 2026-11-11 to 2026-12-11 | 634 | 80 (12.6%) | 18 | 62 | 0 | 7,791 of 58,933 (13.2%) |
| after the rewrite, 2026-11-17 13:26Z on | 462 | 72 (15.6%) | 18 | 54 | 0 | 6,959 of 42,386 (16.4%) |
| last 7 days, 2026-12-04 08:40Z on | 75 | 9 (12.0%) | 5 | 4 | 0 | 732 of 6,191 (11.8%) |

- The matched candidate was the newest one in 78 of 80 proven runs, the second and third in one each. Ten candidates is ample.
- **Main ancestors add nothing.** The first design also compared against earlier `main` commits that ran in full (`simulate-refs.mjs`: candidates within 24 h plus first-parent `main` commits with a full run, 50 deep, uncapped). It proved 81: 18 same commit, 62 other candidate, 1 main ancestor.
- **Board files, counted separately:** of the runs not proven, 145 in 30 days differ from their closest candidate only under `docs/`. In 65 of them every remaining path is a board file, which the guard keeps full as intended. The other 80 include probe files (alone or beside board files), which `!docs/**/probes/**` keeps full. In the last 7 days, 41 of the 66 unproven runs were kept full by board files alone. Each counts as one run, not as runner-minutes.
- **Failures a proof would have hidden:** 3 of the 80 proven runs failed in reality. All three were timing or daemon tests unrelated to the docs difference: `test/e2e/pi.test.ts` (run 44124231656), `test/integration/node-test.test.ts` (44982367614) and `test/cli/launcher-one-node.test.ts` (45803553154). Each would have read green, carried by the candidate's passing run.
- Median wall time of the test jobs in a proven run: 19.2 min over 30 days, 13.6 min in the last 7 days. A proven push skips that wait.
- Cost not counted above: `proof` adds one job to each `main` push run and delays its tests by its duration. The job's script took 16 s locally against GitHub (10 candidates fetched); with checkout and `setup-node` expect under a minute. `CI result` adds one short job to every run. Over 634 `main` runs that is roughly 634 proof jobs of under a minute each, against 7,791 runner-minutes saved.

`analysis.json` holds the windows; `simulated-runs.jsonl` holds one row per `main` run.

### What the export guard would add (estimate)

An export guard would protect the probe files tests read, not every probe. As a stand-in, the same simulation re-included only the five probe directories the grep found: `--ignore 'docs/**'` plus `!` for each of `002-codex-adapter/research/probes/wave-0-checks/**`, `025-performance/research/probes/hook-slowdown/**`, `005-agent-adoption/research/probes/adoption-baseline/**`, `016-extensions/research/probes/diagnostic-identity/**` and `012-claude-code-adapter/research/probes/cursor-dropped-args/**` (`analysis-read-probes-only.json`). This is not safe without an export, since a grep can miss a read, so it is not proposed.

| Window | Proven | Test runner-minutes saved | Runs kept full by board files alone |
|---|---:|---:|---:|
| 30 days | 133 (21.0%) | 13,033 (22.1%) | 78 |
| last 7 days | 9 | 732 | 50 |

Its proven runs that failed in reality rise from 3 to 9. The six extra are daemon and timing tests as well (`test/code/coverage/writer-busy.test.ts`, `test/harness/codex/runtime-update/lock-process.test.ts`, `test/daemon/outlived.test.ts`, `test/cli/stop-at.test.ts`, `test/runner-host/daemon-host.test.ts`, `test/cli/remove.test.ts` with `test/cli/status-at-now-daemon.test.ts`), none reading a probe. In the last 7 days board files alone keep the count at 9 either way.

## Local checks of the pull request

- PyYAML parses the workflow; jobs: `proof`, `node22`, `node24`, `node26`, `nightly`, `version`, `result`. `actionlint` is not installed here. The repository's `test/ci-action/workflow-yaml.ts` subset parser cannot read `ci.yml`, which uses `>-`.
- The tests that read `ci.yml` or `squeal.config.json` pass at the proposal: `timeout 600 pnpm exec vitest run test/ci-shard.test.ts test/harness/antigravity/version-bump.test.ts test/harness/launcher-copy.test.ts test/harness/license-notices.test.ts test/node-floor.test.ts test/policy/repository-inputs.test.ts test/policy/board-layout.test.ts test/cli/status-config-problem.test.ts` gives 8 files, 86 tests passed. `pnpm exec biome check squeal.config.json .github` gives no fixes.
- `squeal ci proof --against <proposal commit>` on one-change commits in a scratch clone: a spec file or `docs/process.md` is proven (`ignoredChangedPaths` names it). `docs/board.md`, a board row file, a probe file, `src/cli/ci-proof.ts` and `docs/.gitignore` (declared by `**/.gitignore`) are not proven. An invalid `squeal.config.json` cannot guard, so it is not proven. With `--github-output` and no `GITHUB_OUTPUT` it warns and exits 0.
- The `proof` step's script ran as written against `hearsay-tools/squeal` in a fresh `--depth=1` clone of `main` (`bae8444f`). It took 16 s and fetched 10 candidates. It wrote `proven=false`, `matched_commit=`, `diff_count=138`; that `main` has no `ci.proof.ignore`, and its closest candidate differs in code (`ci/args.sh`, `ci/fallback.sh`).

## The pull request's own CI

Run [48748990986](https://github.com/hearsay-tools/squeal/actions/runs/48748990986) at `de635a7bda` passed. The six Node 22 shards, Node 24, Node 26, the version job and both private-material checks passed. `Proof of an earlier full run` and the nightly were skipped, as on any pull request. `CI result` logged "The tests ran and passed: success success success". The proven branch, a `main` push that skips its tests, can only run after the merge.

## Risks and open points

1. The inputs-only guard, above, until row B.
2. `gh run list` decides which commits passed. A candidate counts by its run's conclusion: every test job passed, the full suite on Node 22 and the version-sensitive files on Node 24 and 26. If the API call fails, the list is empty and the tests run.
3. A skipped test run on `main` hides a flaky failure that would have shown there: 3 in 30 days. It does not hide a failure the content causes, since the tree outside the ignored paths equals one that passed.
4. `docs/process.md` has the old rule in two other places: "Test runs on a shared host" says "require passing full-suite CI for the exact commit being released", and the root `CLAUDE.md` says the same. The brief limits this pull request to step 6a, so both still state the exact-commit rule and the human may want them to match.
5. A release reads the proof in the `main` run's `CI result` step summary, which names the candidate whose full run passed. Step 6a does not say where to read it.
6. The `proof` job runs the action of the pushed commit. A `main` push that breaks the CLI makes `ci proof` fail open (`proven=false`, D42), so the tests run.
