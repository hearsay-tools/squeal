# ci-incremental-pr-runs: run only what a PR push affected, reusing earlier CI exports

Researcher findings for spec 018, topic `ci-incremental-pr-runs` (the human, 2026-12-10). Examined 2026-12-10. Squeal at da2331e2c2 (0.1.783). `hearsay-tools/squawk` main at `59155207` (Squeal action pinned at v0.1.770), read through a blobless clone in `$TMPDIR` and `gh api`; `~/projects/cezar` was read only (`git show`), nothing written there. No test ran, no daemon started. Probes and derived data: `probes/ci-incremental-pr-runs/`. Extends `ci-reuse.md` (2026-11-01) and does not repeat it. Tags: **[exp]** verified by experiment (a probe on real data), **[docs]** read in official docs, **[src]** read in source code, **[inf]** inferred.

## Questions answered

| # | Question | Answer |
|---|---|---|
| 1 | What changed since `ci-reuse.md` | Gone: the coverage key blocker (D10 drops `coverage` from both sides), `pull_request_target` (Squawk is on `pull_request`), the missing ref (95 main exports, Vitest + node:test + browser E2E). Still open: no Squeal command selects files or merges exports; skipped files add no PR coverage; `ci publish` refuses no SHA, so 120 exports of merge groups that never landed sit unpruned (452 MB). `test-changed.mjs` ran near-full Vitest on 72% of PR runs **[src]**, **[exp]** |
| 2 | Multi-push replay | 22 PRs, 98 pushes. Push 1 against main's export runs 41.5% of Vitest file-seconds, 24.6% of node:test, 86.8% of E2E. On later pushes that have an earlier completed push, adding that push's export cuts Vitest from 57.8% to 28.7%, node:test from 39.4% to 18.5%, E2E from 80.2% to 73.7%. In job-minutes, 67 completed pushes: 7,333 today, about 5,590 with main's export, about 4,860 with both (about 11 job-min more saved per push). Wall time barely moves: E2E runs whole on 44 of 60 later pushes **[exp]** for files and seconds, **[inf]** for job-minutes |
| 3 | Storage and trust | `actions/cache` in the PR's merge-ref scope: only that PR's runs can read it, later pushes included (seen on Squawk's own caches), main and merge groups cannot. Artifacts work but the trust boundary is in workflow code. Git refs need a write token on PR code and cannot be protected: reject **[docs]**, **[exp]** |
| 4 | Execution shape | Wrap the project's runner: a selection step feeds file lists to the existing shards; Squeal does not schedule tests (1.9 times the runner time, `ci-step.md`). Failures never reused, fail open to the full suite, `merge_group` and release runs stay full **[src]**, **[inf]** |
| 5 | Recommendation | Build main-export selection for PR runs first (most of the saving, no new trust surface); add the previous-push export through the merge-ref cache as a second step. Expect about a third of PR test job-minutes, little wall time **[inf]** |

## 1. What changed since `ci-reuse.md`

| `ci-reuse.md` blocker or assumption | Now | Tag |
|---|---|---|
| PR shards pass `--coverage.enabled`, main does not, and coverage is keyed | Gone. `CI_FIELDS = ["watch", "coverage"]` (`src/core/keys/environment-descriptor.ts:217`) are dropped on both sides by `importDifferences`; export keys come from the export job's own daemon options (`src/cli/ci-export.ts:268-285`), so a PR shard with the project's V8 provider and a merge-group shard without it give equal keys for equal content. Caveat: a shard with any provider makes the export leave out files that load `node:inspector` (`src/core/ci/export.ts:194-200`) | [src] |
| `pull_request_target` cannot write caches | Gone. Squawk's `ci.yml` triggers on `pull_request`, `merge_group`, `push` to main; its comment: "Fork PR approval and branch-scoped caching come from pull_request". PR tests run at the test merge commit (`pr-test-input.cjs`: `merge_commit_sha`, or the head when it already contains main) | [src] |
| No `refs/squeal` | Gone. 215 refs on 2026-12-10: 95 on main's first-parent line (95 of the 100 main commits since 2026-12-06 22:17Z, `--keep 100`), each about 9.6 MB gzip for 2,316 files: 1,988 Vitest (server, web, contract, api-client), 161 node:test, 127 browser E2E. Merge-group runs record all three (`squeal-node-test`, `cockpit-browser` under `squeal ci record`) | [exp] |
| (new) Orphan exports | `squeal-publish` runs in every merge group (`if: ... github.event_name == 'merge_group'`), also groups that never land; `ci publish` has no branch check and keeps refs it cannot place on the first-parent line (`src/cli/ci-publish.ts:90-95`). 120 of 215 refs name commits not on main (sampled: `gh-readonly-queue/main/pr-*` runs, 3 of 4 `failure`), 452 MB in total, never pruned | [exp], [src] |
| `scripts/test-changed.mjs` | Still on PR Vitest shards (`--ci --base=$PR_BASE -- --shard=N/8 --coverage.enabled`). Over 235 completed PR runs (2026-12-06 to 12-10): Vitest job-minutes p25 11.5, p50 42.7, p90 48.4; 28% under 25 min, so about 72% ran (near) the full suite. E2E shards always run all specs on PRs | [exp] |
| PR coverage report | Still a blocker for skipped files: `vitest-coverage-merge` merges 8 shard coverages into `vitest-coverage-<sha>`, and `crap-report` scores changed functions from it. Its failure is a warning ("No check is affected") | [src] |
| Squeal selection and export merging | Still missing. `ci export` takes `--parts` and `--out` only, needs a complete shard set and the parts' own commit (`src/core/ci/export-check.ts:94-97, 272-274`). No command reads an export to select CI files: `code --base` reads parts and runs tests itself, `run --base` needs a daemon, `status --at` gives verdicts, not a list. The reader and `status --at` refuse any export off the default branch's first-parent line (`src/core/shared/choose.ts:114-126`), so a PR export can never reach developers through them | [src] |
| Failures | Unchanged and right: an export holds passes and skips only (`src/core/store/transfer-bundle.ts:262`); `ci export` leaves failed files out of a run that completed (`src/core/ci/export.ts:191`) | [src] |
| Recording cost | 7.5% of test time plus 6.4 s of hashing in Squawk's merge groups (status, row 018-52), against the +3% goal | [exp] (018-52) |

## 2. Real multi-push PR replay

Method (`probes/ci-incremental-pr-runs/README.md`) **[exp]**. 287 PR runs of Squawk's CI from 2026-12-06 to 12-10, 134 branches, 71 with two or more pushed heads. 22 merged PRs with 2 to 12 pushes (98 pushes) were replayed: every pushed head was fetched by SHA, force-pushed ones too. Per push: main at the run's creation (from main's push-run times, 111 of 111 known), the test merge tree `merge-tree(main, head)`, the nearest main export at or before that main commit (0 commits behind in all but 5 pushes). A file runs when a path of its exported closure changed, a listed directory gained or lost a name, an environment path changed, or it failed in the previous push (parsed from 33 failed job logs). Seconds are the export's per-file CI `durationMs`. The previous push's export is "carried forward": it holds every file valid at that push's tree, run or adopted, minus failures; it exists only when that push's 16 test jobs all completed (29 of 98 pushes were cancelled by the next push).

Model checks **[exp]**:
- Against real keys on 94 consecutive pairs of main exports: of 149,887 Vitest files the model calls unchanged, 565 (0.4%, 0.75% of their seconds) had a moved key. All 40 sampled cases have equal environments and differing closure lists: observed read sets vary between runs at equal content (spec open question 2). The model is conservative overall: 11,406 files it re-runs kept their key, so it keeps 6% fewer Vitest seconds than the real keys did. E2E: 0 optimistic, node:test: 3.
- A PR can add imports the main export's closures lack. A static import scanner at the previous push's tree adds them ("scan" column); at main it reaches 242 paths per file, 92% of them inside the real closure (`results/validate-scan.txt`). It moves the result by about one point.

| Pushes | n | Vitest s run: main export / + previous push | node:test | E2E (files run all / none) |
|---|---|---|---|---|
| Push 1 | 22 | 41.5% / - (32.2% of files; 11 PRs ran at most 10%, 4 at least 90%) | 24.6% | 86.8% (19 / 2) |
| 2..K with a previous export | 60 | 57.8% / 28.7% | 39.4% / 18.5% | 80.2% / 73.7% (44 / 16) |
| ... main moved since the previous push | 18 | 61.3% / 31.1% | 44.5% / 12.8% | 89.0% / 83.8% |
| ... main unchanged | 42 | 56.1% / 27.5% | 37.0% / 21.1% | 76.5% / 69.4% |
| ... merge base changed (rebase or update) | 3 | 69.1% / 31.6% | 77.0% / 26.6% | 100% / 100% |
| 2..K, every earlier run cancelled | 16 | 5.1% / no previous export | 3.4% | 81.7% |
| All 98 pushes | 98 | 45.4% / 27.6% | 30.1% / 17.4% | 82.0% / 78.0% |

Two exports together **[exp]**. Each file takes whichever export holds its key at this push's tree, so a rebase or a moved main is no special case: main's newest export covers what the PR did not touch, the previous push covers what the PR touched but this push did not, and a file touched both by main's movement and by the PR runs. Because `pull_request` tests the merge with main's tip, main moved under 20 of 76 later pushes without any rebase; the union still halved their Vitest seconds. Only 5 of 60 later pushes had nothing left to run in Vitest.

Job-minutes **[inf]** from the above. Shard jobs are 89.7% (Vitest) and 93.9% (browser) test step, with a median 35 s and 26 s of setup (64 jobs, `data/steps` not kept). For the 67 pushes whose first run completed, with 8 fixed shards each: Vitest 2,757 job-min today (full: about 2,950), about 1,630 with main's export, about 1,090 with both; browser 4,576 today, about 3,960 and about 3,780. Total 7,333, about 5,590 (-24%), about 4,860 (-34%). The previous-push export adds about 11 job-min per push, 10% of today. Over the whole window, PR test jobs took 24,191 job-min (Vitest 8,892, browser 15,300; 2,115 in cancelled jobs). Wall time: browser shards (about 7.5 min each) set the test phase, and E2E runs whole on 44 of 60 later pushes, so wall time changes only where E2E is skipped. E2E closures hold about 4,930 paths through `inputs` globs; narrowing them is topic `ci-runner-savings`.

Re-runs **[exp]**: of 42 PR runs with a second attempt, only 6 re-ran a test job (one shard each, 40 job-min, 0.17% of PR test time); the rest re-ran label gates and copied the test jobs. Not worth designing for on PRs.

The Squeal repository: no `refs/squeal` exists, so nothing could be replayed. Candidate branches had 2 to 5 pushes in 77 of 194 cases (2026-11-26 to 12-10) **[exp]**: the same shape would apply once it publishes exports.

## 3. Storage, transport and trust for PR exports

| Option | Who can read it | Lifetime, size | Fork PRs | Verdict |
|---|---|---|---|---|
| (a) `actions/cache`, key `squeal-pr-<N>-<run_id>-<attempt>`, restore prefix `squeal-pr-<N>-` | Only runs of the same PR: "the cache is created for the merge ref (`refs/pull/.../merge`) ... It cannot be restored by the base branch or other pull requests" **[docs]**. The docs name only re-runs, but every push of a PR has the same `GITHUB_REF`; Squawk's own `refs/pull/5179/merge` pnpm cache, saved 08:43Z by one push's run, was last read 08:55Z as the next push's run started **[exp]** | 7 days unused, 10 GB default per repository (Squawk uses 0.86 GB); immutable keys, newest prefix match wins; save on failure needs `actions/cache/save` with `if: always()` **[docs]** | May not be allowed to save (README v6.1.0); then no carry-forward, main's export only **[docs]** | **Use** |
| (b) Artifacts of an earlier run, found through the runs API | Any run holding `actions: read` can download any run's artifacts; the boundary is the selecting script **[docs]** | 90 days default **[docs]**; per-run, so finding "my PR's last completed run" is an API search (`pull_requests` is empty for forks) | Read scopes can be added for forks **[docs]** | Fallback only |
| (c) Git refs (`refs/squeal-pr/<N>` or `refs/squeal/<merge sha>`) | Anyone who fetches; writing needs `contents: write` in a job that runs PR code, which can then also push refs main readers trust. Rulesets target "branches or tags ... or block pushes", not custom refs **[docs]** | Never expire: the 120 orphan merge-group refs show what unpruned refs cost (452 MB) **[exp]** | Fork tokens are read-only **[docs]** | **Reject** |

Trust boundary **[src]**, **[docs]**, **[inf]**:
- `main` pushes and `merge_group` runs read only `refs/squeal/<sha>` of default-branch commits, never a cache or artifact a PR wrote. The cache scope rule enforces it for (a): a `merge_group` runs on `gh-readonly-queue/main/...` and can restore only its own and the default branch's scope.
- A PR run reads its own merge-ref cache plus `refs/squeal/*` exports of commits on main's first-parent line (the reader's existing check). A PR export is written only to the cache, never published; `ci publish` should refuse a `pull_request` event and, ideally, a commit that is not the merge-group SHA it was asked for.
- A PR author can forge their own PR's cache. That only lets them skip tests on their own PR, which the full `merge_group` run catches before main.

## 4. Execution shape and safety rules

- **Wrap the project's runner** **[src]**, **[exp]** (`ci-step.md`). A plan step computes each file's key at the PR's test tree and looks it up in the exports; the shards run their usual command with the file list. Squeal scheduling the suite itself cost 1.9 times the runner time and has no sharding. Main-export selection needs no recording on PR shards. Carry-forward needs `squeal ci record` on PR shards (+7.5%) and an export step that writes run passes plus adopted entries, which `ci export` cannot do today. Lookup needs only keys, so the old test merge commit need not be fetchable **[inf]**.
- **Never reuse a failure**: exports hold passes only; a file that failed in the previous push is absent from its export and runs again. A file the PR does not affect keeps main's pass, so a flake there stays hidden until main runs it (`ci-reuse.md` open question 3).
- **Fail open**: no export within reach, a key-format or environment mismatch, an unreadable cache or any selection error runs the full suite, with one line saying why. Squawk keeps about 100 main exports, so a PR whose test merge is on a newer main finds one. An `inputs` or `squeal.config.json` change already moves keys (14 of 98 pushes changed `squeal.config.json`; the model re-ran everything for them).
- **Coverage** **[src]**, **[inf]**: for push 1 against main, every test loading a changed file runs, so coverage of changed functions is complete. With carry-forward, functions changed in an earlier push lose the coverage of tests reused from it; a repository that gates on merged PR coverage needs the previous push's coverage carried too, or carry-forward off.
- **Principle 5 and full runs** **[src]**, **[inf]**: the project's runner and exit code stay in charge. `merge_group` runs stay full and are the only exporters; `queue-proof` must keep reading only merge-group evidence; a PR run with skips is never full-suite evidence for a release commit (`docs/process.md` 6a).

## Recommendation for Squeal

1. **Step 1, main export only**: a selection command that reads `refs/squeal/<nearest main>` and prints, per project, the files whose key at the PR's test tree is missing or failed, with full-suite fallback. On Squawk's 98 pushes it runs about 45% of Vitest seconds and 30% of node:test, against near-full today on 72% of runs, and needs no write anywhere. It is the `ci-select-command` topic's command.
2. **Step 2, carry-forward**: PR shards under `ci record`, an export that adds adopted entries, saved with `actions/cache/save` (`if: always()`) under the merge-ref scope. It halves later pushes' Vitest seconds again (57.8% to 28.7%), about 11 job-min per push in Squawk. Make it a policy switch, off when PR coverage gates.
3. Fix `ci publish`: refuse `pull_request` events and stop leaving orphan merge-group refs (prune refs whose commit is not on main and older than the queue's lifetime).
4. Wall time needs E2E selection, which this does not give: E2E runs whole on about 80% of pushes.

Rough size **[inf]**: step 1 is one command plus the action's plan step and README (most of it shared with `ci-select-command`); step 2 is an export mode and cache steps, about one row each; the publish fix is small.

## Open questions for the human

1. Is about a third of PR test job-minutes, with little wall-time change, worth two rows? Step 1 alone gives about two thirds of that.
2. Carry-forward means recording on every PR shard (+7.5%): accept it, or keep PR shards unrecorded and stop at step 1?
3. Should Squawk's PR CRAP report keep full coverage of changed functions across pushes (carry coverage), or accept partial coverage on later pushes?
4. Orphan merge-group exports: prune them in `ci publish`, or stop publishing from merge groups that do not land?

Not determined, because it needs a CI run: the real selection time on a cold runner (topic `ci-select-command`), whether a fork PR's cache save succeeds, and the real key match rate of PR shards against main's exports (the model is checked only against main-to-main keys).

## Sources

- Squeal at da2331e2c2: `src/core/keys/environment-descriptor.ts`, `src/core/store/transfer-rekey.ts`, `src/core/store/transfer-bundle.ts`, `src/core/ci/export.ts`, `src/core/ci/export-check.ts`, `src/cli/ci-export.ts`, `src/cli/ci-publish.ts`, `src/core/ci/publish.ts`, `src/core/shared/choose.ts`, `src/core/shared/reader.ts`, `src/core/commit/at-keys-ci.ts`, `src/cli/main.ts`, `src/cli/run-group-base.ts`; `spec.md` D8 to D16; `status.md`; `research/ci-reuse.md`, `ci-step.md`.
- Squawk at `59155207`: `.github/workflows/ci.yml` (jobs `vitest`, `cockpit-browser`, `pr-test-input`, `vitest-coverage-merge`, `crap-report`, `squeal-export`, `squeal-publish`), `.github/workflows/rerun-label-gates.yml`, `.github/scripts/pr-test-input.cjs`, `scripts/test-changed.mjs`, `package.json`, `squeal.config.json`; `refs/squeal/*` (215 refs).
- GitHub API (read only, 2026-12-10): `repos/hearsay-tools/squawk/actions/workflows/346945062/runs` (`pull_request`, `push`, `merge_group`, 2026-12-06 to 12-10), `.../runs/<id>/attempts/<n>/jobs`, `.../jobs/<id>/logs` (33 failed jobs), `pulls?head=`, `actions/caches`, `actions/cache/usage`; `repos/hearsay-tools/squeal/actions/workflows/374500850/runs`.
- GitHub docs (retrieved 2026-12-10): https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching, https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows, https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-syntax, https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs, https://docs.github.com/en/rest/actions/workflow-runs, https://docs.github.com/en/rest/git/refs, https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets; `actions/cache` v6.1.0 README, `save/README.md`, `tips-and-workarounds.md`; `actions/upload-artifact` v7.0.2 and `actions/download-artifact` v8.0.2 READMEs.
