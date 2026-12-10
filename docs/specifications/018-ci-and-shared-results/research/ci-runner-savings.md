# ci-runner-savings: other ways Squeal could cut CI runner time

Researcher findings for spec 018, topic `ci-runner-savings` (the human, 2026-12-10). Examined 2026-12-10 at Squeal 0.1.783 (`da2331e2c2`) and `hearsay-tools/squawk` main `59155207` (Squawk's CI runs Squeal 0.1.770). Window: 2026-12-03T16:00Z to 2026-12-10T15:50Z, 7 days. GitHub was read only (`gh api` GET, two job logs). No test ran, no daemon started, nothing timed on this host. Squawk was cloned blobless into `$TMPDIR`. Probes and summaries: `probes/ci-runner-savings/`. Tags: **[exp]** a probe on real data, **[src]** read in source, **[docs]** read in official docs, **[inf]** inferred. Job-minutes are unrounded job durations. For attempts after the first, the jobs API lists a copy of every job that was not re-run; the probes drop those copies (`dropCopies`).

This file does not repeat `ci-incremental-pr-runs` (PR selection against `refs/squeal`) or `ci-select-command` (the select command). It measures the other levers.

## Questions answered

| # | Question | Answer |
|---|---|---|
| 1 | Where minutes and wall time go | Squawk: 91,826 CI job-minutes a week. 57% PR runs, 41% merge groups. Browser E2E 51.5%, Vitest 34.6%. Green PR wall p50 9.7 min, merge group p50 11.7 min. Jobs wait 2 s to start (p50; 3 s p90), with up to 147 jobs running at once. Squeal: 14,048 job-minutes, 81% in the six Node 22 shards. Green run wall p50 14 min. **[exp]** |
| 2 | Each idea, measured | See Findings 2a to 2h. Two of the largest levers are not selection: export and publish hold every green merge group for 127 s, and 37 to 54 of Squeal's 70 `main` runs re-tested content that had already passed **[exp]** |
| 3 | Ranked matrix | See the table under Q3 |
| 4 | Recommendation | (1) Take `ci export`/`ci publish` off the merge-group critical path. (2) Skip a full run whose content a passing full run already proved, as an opt-in content proof. (3) Per-spec E2E selection, as part of the PR selection the other two topics design. Reject gating E2E behind unit jobs, Squeal duration-balanced sharding for Squawk, and narrowing E2E inputs to leave out unit tests **[inf]** |

## Findings

### 1. Where the time goes [exp]

Both repositories are public, and the jobs run on standard GitHub-hosted runners (`ubuntu-24.04`, `ubuntu-latest`). That use "remains free" **[docs]** (GitHub billing). The concurrency limit is 60 jobs on Team and 500 on Enterprise **[docs]** (GitHub "Actions limits"). Squawk peaked at 147 concurrent jobs and jobs still waited 2 to 3 s to start. So in these two repositories, job-minutes cost neither money nor wait. Only wall time does. For a private repository on a smaller plan, job-minutes are both **[inf]**.

| Squawk CI, 7 days (`totals-squawk.json`, `squawk-summary.json`) | Job-minutes | Share |
|---|---|---|
| Browser E2E, 8 shards (PR 28,484, merge group 17,924) | 47,278 | 51.5% |
| Vitest, 8 shards (PR 17,129, merge group 14,089) | 31,770 | 34.6% |
| node:test (`Unit tests`, PR and queue) | 3,754 | 4.1% |
| Build and package / typecheck and gates / control | 2,745 / 2,255 / 1,438 | 3.0 / 2.5 / 1.6% |
| Squeal jobs (`Record node:test`, export, publish, ref check) | 2,217 | 2.4% |
| Setup steps inside all jobs (checkout, pnpm, Node, install) | 8,825 | 9.6% |
| Spent in PR runs cancelled by a newer push | 6,942 | 13% of PR |
| PR re-run attempts / merge-group in-job shard reruns | 238 / 414 | 0.3 / 0.4% |

Wall time per first attempt: PR green 9.7 / 10.4 min (p50 / p90, n=351), PR with a failure 8.6 / 9.5 (n=173), merge group green 11.7 / 13.4 (n=259), merge group failed 16.0 / 18.9 (n=39). `main` pushes take 1.4 min, because 225 of 255 reuse the merge group's exact-SHA proof (`queue-proof`). Outside CI, the run spans are PR Readiness 1,648 min, Review signal 770 min, and "Repeat cockpit E2E spec" 1,798 job-minutes (manual flake hunting, 18 dispatches). One workflow-day hit GitHub's 1,000-result cap, so the counts for small workflows are lower bounds.

Squeal (`totals-squeal.json`): 14,048 job-minutes. Candidate pushes 7,323 (91 runs), `main` pushes 5,869 (70 runs), nightly 777. Node 22 shards 11,342 (80.7%), the Node 24 and 26 jobs 1,878. Setup 8.1%. Green wall p50 / p90: candidate 14.0 / 16.2 min, `main` 13.8 / 15.9. Re-runs: 11 runs re-ran one failed shard each, 153 job-minutes. Squeal does not run Squeal in its own CI.

### 2a. Dynamic shard count and Squeal duration-balanced sharding [exp]

- **PR Vitest** (`dynamic-shards-pr-*.json`). The fixed cost per shard (setup plus an empty test step) is p50 66 s. 112 of 499 PR attempts select so little that one shard would do. 255 still need all eight. Packing to today's mean shard work (276 s) saves 1,046 job-minutes a week (6.1% of PR Vitest). Packing to today's longest shard (368 s) saves 1,732 (10.2%). Wall time stays the same, which is why these targets were chosen.
- **Squawk balance** (`shards-*.json`). In merge groups, the longest Vitest shard runs 115 s over the mean (p50) and the longest E2E shard 67 s. But each shard index has nearly the same median (Vitest 300 to 318 s, E2E 443 to 487 s), and the longest shard changes from run to run. The imbalance is run-to-run noise, not stale weights. Fresh `durationMs` weights could remove only the systematic part: about 8 s for Vitest and 29 s for E2E. `refresh-test-durations.yml` costs 17 job-minutes a week. Replacing it does not pay.
- **Squeal's own shards** (`shards-squeal.json`). Shard 1 is the longest job in 65 of 130 runs: 772 s against a 686 to 708 s median for the others. It carries the history-reading pins and the build and bundle steps that `scripts/ci-shard.mjs` does not weigh. `ci/test-timings.json` was last refreshed 2026-11-25. Weighing those steps would save about 70 s of a 14-minute run. That is a repository fix and needs no Squeal feature **[src]** **[inf]**.

### 2b. Single-file flake reruns in merge groups [exp]

46 of 298 merge-group runs reran a shard inside the job (`shards-*.json`). Vitest reran 34 shards: 10 passed, so they were flakes, and 24 failed again, so they were real failures. E2E reran 25 shards and 20 passed. The reruns took 414 job-minutes, and the median rerun took 454 s (Vitest) or 431 s (E2E). Rerunning only the failed files would cost setup plus about 25 s per E2E file or 6 s per Vitest file. Mean per-file durations come from the export **[exp]**. That saves about 90% of the reruns' time, roughly 6 to 7 min of queue wall in 15% of merge groups **[inf]**. Two limits. Squawk reruns the whole shard on purpose, "because a failure can depend on the state another file leaves" (`docs/sdlc/ci.md`) **[src]**, so a single-file rerun can call an order-dependent failure a flake. And Squawk's own `vitest-rerun-reset.cjs` already writes the failed-file list, so this needs no Squeal at all **[src]**.

### 2c. Cutting the blast radius with `squeal impact` [exp]

The export at `59155207` (`refs/squeal/5915520729…`, 2,316 files, `blast-radius.mjs`) holds 12,081 CI seconds of non-E2E tests and 3,195 seconds of E2E. Every `packages/contract/src/*.ts` reaches 88 to 91% of all CI seconds, because the package's barrel puts all of them in every importer's closure. Replayed over the window's 254 merged commits (`merge-blast.mjs`, with closures taken from the newest export), the re-keyed share is bimodal. 198 merges re-key 10% or less of the non-E2E seconds, 48 re-key more than 50%, and the mean is 16.7%. In 47 of those 48, one changed path alone reaches more than half. But a big merge changes a median of 5 such hubs. Removing `contract` from other packages' closures entirely lowers the mean only from 16.7% to 15.4%. Removing every hub path a big merge touches, an upper bound no refactor reaches, lowers it to about 9%. A barrel cut looks good on paper and does not pay at merge level. `squeal impact` already reports seconds-weighted reach and cuts from the local store (spec 015, `src/core/reach/`) **[src]**. Reading an export would make it a "CI blast radius" report. It is cheap but would not move many minutes **[inf]**.

### 2d. Finer E2E selection [exp]

All 127 browser specs share one `inputs` entry with 27 globs. In practice the suite runs either whole or not at all (`e2e-inputs.mjs`, `e2e-spec-only.mjs`, 254 merges):

| Rule | Merges that run E2E | E2E seconds per merge |
|---|---|---|
| Today in CI (`change-surface`: skip docs-only and infra-only) | 236 | 100% when run |
| Squeal's E2E key today | 215 (21 fewer that CI still runs in full) | 84.6% mean |
| Key without unit-test files in the inputs (`*.test.*`, `__snapshots__/`) | 210 | 82.7% |
| Plus per-spec selection when only E2E files changed (19 merges) | 210, 17 of them partial | 76.1% |

- Leaving unit tests out of the inputs moves only 5 merges, so it does not pay alone **[exp]**.
- Per-spec selection: 19 merges changed only E2E files. Walking each spec's static imports selects 12% of E2E seconds on average. 17 merges select 1 to 4 specs, and 2 that changed a shared helper (`agent-browser.ts`) select 121. No changed path was unreachable, so nothing fell back to the full suite. The observed-module sets in the export missed that helper, so the selection must come from static imports and fail closed on config, setup and fixtures **[exp]**.
- A server/web split is not sound. Every spec drives the served app through the browser, and 57 merges changed only `web` while 22 changed only `server` **[inf]**. Selecting by modules observed at run time would not narrow either: the server loads every module at boot and the web build bundles every module. Not measured **[inf]**.
- On PR E2E (28,484 job-minutes), CI runs E2E on 236 of 254 merges today (92.9%). The three rules together bring that to 76.1%, an 18% saving, about 5,200 job-minutes a week **[inf]**. Whether merge groups may skip anything is the trust question below.

### 2e. Fail-fast tiers [exp]

`fail-fast.mjs`: 65 of 596 PR attempts had a cheaper job fail (Vitest, node:test, build, typecheck or gates). Their E2E shards spent 3,451 job-minutes, and 2,074 of those came after the first cheaper failure. In 42 of the 65, E2E itself passed. Cancelling E2E when a cheaper job fails saves 2,074 job-minutes a week (2.3% of CI) at no wall cost. Gating E2E behind the cheaper jobs saves 3,451 but adds 388 s p50 (444 s p90) to each of 373 green PR attempts, taking 9.7 min to about 16. Merge groups: 233 job-minutes after the first failure. This is a workflow change, and Squeal adds nothing to it. Gating is rejected.

### 2f. PR coverage and merge-group overlap [src] [inf]

PR Vitest shards keep `--coverage.enabled` for the CRAP report, which costs 369 job-minutes a week in its own jobs. The coverage overhead inside the shards is not determined, because the window has no full PR run without coverage to compare against. `ci record` already writes Squeal's coverage records, "coverage records for 253 of 253 test files" in a merge-group log. When PR selection skips files, those records at the base export could fill in the coverage of unchanged files. That makes selection compatible with the PR coverage gate. It enables savings but saves no minutes by itself. Merge groups must stay full. Squawk's rule: "A selected PR run never serves as full-suite proof for the queue" (`docs/sdlc/ci.md`). Only merge groups publish exports, because PR runs execute PR-controlled code, so a merge group never adopts a PR result.

### 2g. The cost of Squeal in Squawk's CI [exp]

- **Recording**: E2E shards under `ci record` in merge groups run 1.083 times as long as the unrecorded full PR E2E run, every day between 1.067 and 1.107 (n=267 against 372; mean 3,673 s against 3,394 s summed per run, standard error 13 s). The logs' own line agrees: "Squeal's recording took 37.9 s … 7.8% of the test time" on E2E and "80.7 s … 7.4%" on a Vitest shard. A week costs about 1,280 job-minutes for E2E and about 870 for Vitest **[inf]**. `shared-proof.md`'s +16% is not reproduced.
- **The extra node:test job**: `Record node:test for Squeal` re-runs both unit suites on `.node-version`, because `Unit tests` keeps the engines minimum. It costs 1,651 job-minutes a week (5.5 min per merge group). Export costs 357, publish 166, and the ref check 42.
- **Critical path**: `verify` needs `squeal-export` and `squeal-publish`, "so a worktree that fast-forwards or rebases onto the new `main` finds the results to import" (`docs/sdlc/ci.md`) **[src]**. On 259 green merge groups, `verify` started 127 s p50 (151 s p90) after the last test job. Export finished 84 s after it and publish 125 s after it. That is 18% of the 11.7-minute merge-group wall, about 9 hours of queue latency a week.
- Squeal's total share of merge-group job-minutes is about 4,350, 12%.

### 2h. Already-passed content in the Squeal repository [exp]

`same-tree-runs.mjs` compares each run's tree, with `docs/` left out except `docs/**/probes/**`, the paths the CI filter counts. 37 of 70 `main` runs (3,130 job-minutes, 53% of `main`) tested a tree that an earlier run had already passed. 6 were exact SHAs and the rest were candidates landed beside docs commits. 54 of 70 match (4,536 job-minutes) if a `main` run may wait for a candidate run still in progress (`main-vs-green.sh`). Only 2 of 91 candidate runs matched. Squawk avoids this with exact-SHA `queue-proof`. Squeal has no such proof. Squeal's keys generalize tree equality: a `main` run whose every test-file key equals a key that passed in a recorded full run proved nothing new. But Squeal's release rule asks for "passing full-suite CI for the exact release commit" (`docs/process.md` 6a), so this is a policy decision.

## Q3. Ranked comparison matrix

| Rank | Idea | Job-minutes a week (Squawk / Squeal) | Wall saved | Trust risk | Generality | Size | Vision fit |
|---|---|---|---|---|---|---|---|
| 1 | Export and publish off the merge-group critical path (or merged into one fast step) | about 0 / 0 | 127 s on each of about 260 merge groups | none to results; the ref arrives about 2 min later | every `ci export` user | S | high: Squeal's own integration |
| 2 | Content proof: skip a full run whose test-relevant content, by tree or by every key, already passed a full run | small (exact-SHA proof exists) / 3,130 to 4,536 | about 14 min per proven `main` run | low by tree, medium by keys; the release rule must change | any CI with a separate post-merge run | S by tree, M by keys | medium: a policy checkpoint |
| 3 | Finer E2E selection (key skip plus per-spec static walk), PR runs only | about 5,200 / not applicable | most when all E2E is skipped (about 10% of PRs) | medium: static walk, fail closed | projects with browser specs | M; rides on `ci-select-command` | high |
| 4 | Lower `ci record` cost (coverage records, hooks, the extra node:test job) | 2,150 + up to 1,651 / 0 | about 40 s of merge-group shard time | none | every `ci record` user | M; first find where the 7.5% goes | high |
| 5 | Dynamic shard count for selected PR runs | 1,046 to 1,732 / 0 | 0 | none | needs selection | S after `ci-select-command` | medium |
| 6 | Cancel E2E when a cheaper job fails | 2,307 / 0 | 0 | none | any CI; not Squeal | S | out of scope |
| 7 | Failed-file reruns in merge groups | about 370 / not applicable | about 6.5 min on 15% of merge groups | order-dependent failures pass | any; Squeal not needed | S | low |
| – | Rejected: gating E2E behind unit jobs (+388 s on every green PR); Squeal duration sharding for Squawk (8 to 29 s systematic); unit tests out of E2E inputs (5 of 254 merges); `contract` barrel cut (16.7% to 15.4%) | | | | | | |

## Recommendation for Squeal

1. **Shorten what Squeal adds to the merge queue first.** It is Squeal's own cost, it is wall time on every landing, and the trade is only ref freshness. Options for the spec: let `verify` stop waiting, since a daemon already falls back to "the nearest published ref"; or publish from the export job, which saves the second job's boot and checkout (publish ends 41 s after export). Measure again after a change.
2. **Offer a content proof for full runs** (`squeal ci` answers "this commit's test-relevant content already passed in full at X"). In this repository it removes about half the `main` runs, the largest Squeal-side saving measured here. The human decides whether a proof counts as the release's exact-commit evidence.
3. **Fold per-spec E2E selection into `ci-select-command`** (static imports, fail closed on config, setup and fixtures, PR runs only). It is the largest job-minute lever in Squawk. Leave merge groups full.
4. Then **profile `ci record`** in one CI job: hooks, coverage records, hashing. The separate node:test job is a Squawk configuration choice: Node floor against `.node-version`.

## Open questions for the human

1. In these repositories job-minutes cost no money and no wait. Should Squeal optimize wall time only (ideas 1, 2, 3 when E2E is skipped), or job-minutes too, for users with private repositories?
2. May a content proof (tree or keys) stand in for the "exact release commit" full-suite run in `docs/process.md`?
3. In Squawk, may `verify` stop waiting for export and publish, so a fresh `main` briefly imports the previous ref?
4. Should a selected PR run carry coverage for unchanged files from the base export (idea 2f), so PR selection and the CRAP gate can coexist?

Not determined: where inside `ci record` the 7.5% goes, which needs a profile in CI; coverage's own cost in PR shards, for lack of a same-period full PR run; and the false-skip rate of per-spec E2E selection, which needs a shadow run.

## Sources

- GitHub, read 2026-12-10 with `gh api` GET: `repos/hearsay-tools/{squawk,squeal}/actions/workflows/<id>/runs` per day, `actions/runs/<id>/jobs?filter=all` for 1,932 Squawk runs (CI, Full suite, Release candidate tests, Refresh test durations, Repeat cockpit E2E spec, Rerun label-gated checks) and all 461 Squeal runs; job logs 148629672035 and 148629672043 (merge group, `ci record` cost lines) and one PR E2E shard log (environment boot of about 21 s). `refs/squeal/5915520729047e98aeb6ae416bc9fb3ba438b359` (`squeal-results/1`, Squeal 0.1.770).
- Squawk at `59155207`: `.github/workflows/ci.yml`, `refresh-test-durations.yml`, `.github/scripts/change-surface.cjs`, `queue-ci-proof.cjs`, `docs/sdlc/ci.md` (Selected PR tests, Merge queue and exact-commit reuse, Rerun of a failed queue shard, Squeal shared results), `squeal.config.json`, `packages/web/e2e/`.
- Squeal at `da2331e2c2`: `.github/workflows/ci.yml`, `scripts/ci-shard.mjs`, `ci/test-timings.json`, `src/core/ci/cost.ts`, `src/core/reach/report-types.ts`, `docs/process.md`; earlier findings `ci-reuse.md`, `shared-proof.md`, `status.md`.
- GitHub docs, retrieved 2026-12-10: https://docs.github.com/en/actions/reference/limits (concurrent jobs per plan), https://docs.github.com/en/billing/concepts/product-billing/github-actions (standard runners in public repositories are free).
