# ci-select-squawk-proposal: `squeal ci select` on Squawk pull requests, in shadow

Row `018-96` (D43 item 2), worker `71287594`, 2026-12-11. The proposal is a draft pull request in Squawk: hearsay-tools/squawk#5265, branch `ci/squeal-select-shadow`, head `8d9bdeaf`. Only the human merges it.

Squeal `0.1.788` ran from its release tree with `ci/bin/squeal`, in a clone of Squawk at `2eca0374` under `$TMPDIR`. No Squeal daemon started. No workflow was dispatched. The probes are scratch scripts and were not kept; their method is described below.

## 1. What the pull request changes

The pull request has three commits, all in Squawk.

1. **The pin.** `6b69b09e` moves every `hearsay-tools/squeal/ci@<sha>` step from `v0.1.784` (`70080c10ca`) to `v0.1.788` (`8d40ff38ae`). That is four steps in `ci.yml`, plus the single pin in `.github/scripts/ci-squeal-results.workflow.test.cjs`.
2. **The `!` input.** `f04809a8` changes the `inputs` of `packages/web/e2e/*.e2e.ts`: `!packages/web/e2e/*.e2e.ts` now follows `packages/web/e2e/**/*.{ts,mts,mjs}`.
   - `.github/scripts/change-surface-readers.test.cjs` threw on any `!` glob by design. It now applies `!` in D35 order (the last matching glob decides) and counts each spec as its own input.
   - No other Squawk reader is affected. `scripts/test-inputs.mjs` matches with `path.matchesGlob`, and for a `!` glob that returns false for every path. Its e2e key is no `VITEST_TEST` key, and its node:test reader rows only over-select.
3. **The shadow job.** `8d9bdeaf` adds a `squeal-select-shadow` job on `pull_request`. It needs only `pr-test-input`, has `contents: read`, and is no required check.
   - **Checkout:** the shards' test commit, with `fetch-depth: 0` and `filter: blob:none`.
   - **Node setup:** guarded on node-dist with a fallback, as Squawk's guards require.
   - **Plan:** one complete plan, `squeal ci select --base <PR base SHA> --target-node $(cat .node-version) --target-platform linux --target-arch x64 --out plan.json`, with no `--runner`, `--shard` or `--export`.
   - **Comparison inputs:** `node scripts/test-changed.mjs --ci --plan --base=<PR base SHA>` and `vitest list --filesOnly` over the five Vitest projects. The node:test files come from `squeal.config.json` `nodeTest` globs.
   - **Output:** `.github/scripts/squeal-select-shadow.cjs` writes the step summary and `comparison.json`. Everything uploads as `squeal-select-shadow` (14 days).
   - **Failures:** every step except the checkout and the two setup retries continues on error. Squawk's `ci.workflow.test.cjs` requires a second failed setup attempt to fail the job.
   - **Tests:** `squeal-select-shadow.test.cjs` covers the comparison. `ci-squeal-results.workflow.test.cjs` pins the event, the checkout, the flags and which steps continue on error. `docs/sdlc/ci.md` gains a section, § Squeal selection in shadow.
   - **Squawk guards it had to satisfy:** an `auto-merge-gates.test.cjs` NOT_A_GATE entry (the script selects no test), and the install and setup counts in `ci.workflow.test.cjs` (8 to 9 installs, 21 to 23 retried setups).

The summary lists:
- each project's selected, kept and discovered files;
- the unit files only test-changed would run (to examine when test-changed was selective);
- the unit files only the plan would run;
- every discovered file or project the plan neither selects nor keeps;
- an empty-plan warning.

## 2. Local plan comparison

**Method.** I replayed 16 merged pull requests, hearsay-tools/squawk#5234 to #5261:
- The base is the merge commit's first parent. The target is the merge commit, whose tree equals the PR's last test merge.
- Each plan reads the base's own `refs/squeal` export. Those exports come from 0.1.784, which records no `testPatterns`. I grafted on the patterns a 0.1.788 merge group would record (`cwd`, `include` and the default exclude of each Vitest config, and the `nodeTest` entries). The closures and results are real.
- The comparison is `test-changed.mjs --ci --plan` at the same commit.

| PR | changed files | test-changed | its unit files (s) | plan unit files (s) | all unit (s) | only test-changed | only plan | e2e plan | node:test plan | unknown / vanished / new projects | plan without grafted patterns |
|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---|---|
| 5261 | 1 | full | 2052 (10019) | 18 (26) | 10019 | 2034 | 0 | 128/128 | 7/165 | 0 / 0 / 0 | selective |
| 5254 | 58 | full | 2052 (10177) | 1827 (9812) | 10177 | 225 | 0 | 128/128 | 12/165 | 0 / 0 / 0 | full: missing-test-patterns |
| 5253 | 9 | changed | 750 (6609) | 772 (6800) | 10021 | 0 | 22 | 128/128 | 9/165 | 0 / 0 / 0 | selective |
| 5252 | 3 | full | 2051 (10250) | 18 (26) | 10250 | 2033 | 0 | 128/128 | 7/165 | 0 / 0 / 0 | selective |
| 5249 | 4 | full | 2048 (9802) | 20 (28) | 9802 | 2028 | 0 | 128/128 | 7/165 | 0 / 0 / 0 | selective |
| 5248 | 5 | full | 2048 (10797) | 67 (463) | 10797 | 1981 | 0 | 128/128 | 9/165 | 0 / 0 / 0 | selective |
| 5247 | 2 | changed | 1 (3) | 16 (3) | 9796 | 0 | 15 | 0/128 | 120/165 | 0 / 0 / 0 | selective |
| 5246 | 155 | full | 2051 (10108) | 1461 (9326) | 10108 | 590 | 0 | 128/128 | 13/165 | 0 / 0 / 0 | full: missing-test-patterns |
| 5245 | 6 | changed | 1 (4) | 17 (5) | 8996 | 0 | 16 | 0/127 | 120/165 | 0 / 0 / 0 | selective |
| 5244 | 1 | full | 2031 (10770) | 4 (32) | 10770 | 2042 | 0 | 127/127 | 3/165 | 19 / 0 / 0 | selective |
| 5243 | 42 | full | 2048 (10447) | 1409 (9486) | 10447 | 639 | 0 | 128/128 | 13/165 | 0 / 0 / 0 | full: missing-test-patterns |
| 5242 | 2 | full | 2046 (10770) | 16 (5) | 10770 | 2030 | 0 | 0/127 | 4/165 | 0 / 0 / 0 | selective |
| 5239 | 11 | full | 2045 (11251) | 1519 (9429) | 11251 | 526 | 0 | 127/127 | 11/165 | 0 / 0 / 0 | full: missing-test-patterns |
| 5238 | 67 | full | 2045 (11566) | 1825 (11150) | 11566 | 220 | 0 | 127/127 | 11/165 | 0 / 0 / 0 | full: missing-test-patterns |
| 5237 | 34 | full | 2046 (9796) | 595 (6261) | 9796 | 1451 | 0 | 127/127 | 12/165 | 0 / 0 / 0 | full: missing-test-patterns |
| 5234 | 9 | full | 2040 (10538) | 1351 (9323) | 10538 | 689 | 0 | 127/127 | 9/165 | 0 / 0 / 0 | selective |

Seconds come from each export's per-file `durationMs`. Rows 5244 and 5242 had no export at the base: their plan used the nearest earlier export (0.1.770) without grafted patterns, which explains 5244's 19 unknown files.

- **Totals.** Test-changed ran 142,907 s of Vitest unit file-seconds (86.6% of all 165,104 s); it went full on 13 of 16 PRs. The plan ran 72,175 s: 43.7% of all, 50.5% of test-changed.
- **False skips against test-changed.** On the 3 PRs where test-changed was selective, it ran no file the plan did not select. The plan added 22, 15 and 16 files.
- **Kept files against the real keys at the merged commit.** I could check 15 PRs. 67 kept files have a moved key. All 67 differ only by closure paths the PR did not change: observed-set variance, which the research measured at about 0.4%. None has a changed path in its closure.
- **E2E.** Each spec's exported closure holds all 128 specs. They come only from the `packages/web/e2e/**/*.{ts,mts,mjs}` input; 0 appear in any observed set. The plan selected all specs on 13 of 16 PRs and none on 3.
- **The `!` rule with Squeal 0.1.788.** I made scratch commits on base `3b5e22f2`. Config `A` adds the `!` glob. `B` is `A` plus an edit to `activity.e2e.ts`. `C` is the same edit on the old config. `D` is `A` plus an edit to `agent-browser.ts`.
  - Against today's closures, `B`, `C` and `D` all select 128 specs.
  - I then modelled an export recorded under `A` by dropping the other specs from each e2e closure. Against it, `B` selects only `activity.e2e.ts` (reason `closure`; a spec's own path is in its closure, as every test's is) and keeps 127. `D` still selects 128.
  - So the narrowing starts only with the first merge-group export recorded under the new config.

**The summary the job writes**, run locally against the real export `e08538ee41` (0.1.784, no grafted patterns) for #5253's diff:

```
Plan: selective against `e08538ee41` (Squeal 0.1.784, 0 commits back).
test-changed: **changed**, Vitest import graph plus declared readers.
| api-client | vitest | selective | 0 | 1 | 1 | 0 |
| contract | vitest | selective | 0 | 40 | 40 | 0 |
| e2e | vitest | selective | 128 | 0 | 128 | 3542 |
| root:test:unit | node-test | selective | 5 | 148 | 157 | 63 |
| server | vitest | selective | 757 | 751 | 1523 | 6800 |
| test:unit | node-test | selective | 0 | 8 | 8 | 0 |
| web | vitest | selective | 0 | 487 | 487 | 0 |
Vitest unit files (server, contract, api-client, web): plan 757, test-changed 750, both 748.
### test-changed runs, the plan does not select (2): examine each
- packages/cezar/src/core/module-imports.testkit.test.ts
- packages/cezar/src/server/projects-api.test.ts
### The plan runs, test-changed skips (9)
### Discovered files the plan neither selects nor keeps (19): examine each
```

On the proposal branch itself the plan is `full: missing-test-patterns`, because the branch adds a test file. The discovery check names that new file (`squeal-select-shadow.test.cjs`) plus the same 19.

## 2a. The pull request's own CI

Run `48747494345` on head `8d9bdeaf` passed. This includes the 8 Vitest shards, the 8 browser shards, `Unit, build, E2E, and package`, typecheck, complexity, clones, the test budget and `Squeal selection in shadow` (job `149854827324`).
- **The shadow job.** Every step concluded `success`, not continue-on-error. Squeal 0.1.788 ran on Node v26.13.0 and wrote `squeal ci select: 2326 selected, 0 kept`. The summary matches the local preview line for line:
  - `Plan: **full** (missing-test-patterns) against 2eca03742b (Squeal 0.1.784, 0 commits back)`;
  - test-changed `changed`;
  - unit files: plan 2037, test-changed 3, both 2;
  - 1 file test-changed runs that the plan does not select;
  - 20 discovered files the plan neither selects nor keeps: the new test file plus the 19 the export leaves out.
- **Unrelated cancelled check.** A `signal` check (workflow `Review signal`, event `pull_request_review`, run `48749116176`) was cancelled. It is unrelated to this change.

## 3. A Squeal finding for the coordinator

This is a possible defect in D37's fallback universe, outside this row.

**What happens.** When an export has no `testPatterns` and the diff adds no file, D37 rule 3 takes the test-file universe from the export's `testFiles`. A test file present at `--to` that the export left out is then neither selected nor kept. The export leaves a file out when it failed in that run, was skipped for the platform, read a path the clean checkout lacks, or loads `node:inspector`.

**Where it bites.** Squawk's exports leave out the same 19 files every time, for example `windows-workspace-*.test.ts`, `groups-macos.test.ts`, `lint/*-import.test.ts` and `auto-merge-gates.test.cjs`. On #5253, 2 of those 19 were files test-changed ran.
- Under `ci record --select` they would still run, since D39 never drops an unknown spec.
- Under `--format args`, which node:test, pytest and jest use, a non-full plan would skip them: a false skip.

**Who is exposed.** With 0.1.786+ exports the patterns exist, and the same files become `missing-from-export`, which is selected. So the gap affects old exports, and probably any project whose patterns are `unsupported`. The latter I did not test.

**Candidate fix.** A plan over an export without usable patterns could treat the project as `missing-test-patterns` even when no file was added.

## 4. Next steps and their gates

1. **Shadow window.** It starts once merge groups export with 0.1.788, so the plans carry test patterns. Run it for at least two weeks of PRs, with zero false skips, each examined case by case. A false skip is one of:
   - a kept file that the merge-group full run fails;
   - a file test-changed selects and the plan does not;
   - a discovered file the plan neither selects nor keeps.
2. **Replace `test-changed.mjs` on the PR Vitest shards.** Use `squeal ci select --runner vitest` plus `squeal ci record --select <plan> --shard i/n`, with an aggregator job as the required check. Then do the browser shards, once the exports hold the narrowed E2E closures (step 1 measures how many specs a PR then selects).
3. **node:test on PRs.** The `unit-tests` job runs Node 24.21.0, but the exports are recorded on `.node-version` (26.13.0). It needs its own `--target-node 24.21.0` plan, which is `environment-mismatch` and so full today, or a move to `.node-version`.
4. **PR carry-forward (D40).** Only if PR coverage policy allows it, since `crap-report` reads merged PR coverage and carried files add none. It needs one pinned cache/export input set per run. The shadow proof must include a deliberately failing file after an empty plan, show that file absent from every next push's kept set, and save the actual part evidence (review `0.1.789.md` input 5).

## 5. Risks

- **The pin changes Squawk's merge-group recorder from 0.1.784 to 0.1.788.** That adds test patterns and project discovery to exports, and the `dot: true` patterns. The PR's own run does not exercise merge-group paths; the first merge group after merge does. Squeal's action never fails a job.
- **Older developer Squeal.** A developer or agent whose Squeal is older than 0.1.786 reads the `!` glob as a config problem until they update.
- **Brief deviation.** Squawk's `AGENTS.md` asks for ready (not draft) PRs. The row requires a draft, so the PR is a draft and its body says why.

## 6. Review follow-up (row `018-101`, 2026-12-11)

CodeRabbit's review of hearsay-tools/squawk#5265 had one inline finding and one failed description check. Both are addressed on `ci/squeal-select-shadow`, head `9440a0d4`.

- **Fallback plan.** Verified: Squeal's fallback (`ci/fallback.sh`, `fullPlan` in `src/cli/ci-select.ts`) writes `full: true` with `projects: []`. The shadow script counted that as zero files, warned of an empty plan and listed every discovered file as unknown. Now:
  - a full plan with no project list is reported as a full run, every discovered project counts as full, and the counts are the discovered files with no time estimate (`n/a`);
  - a full project counts every file discovered in it as selected, because the export's list can leave files out (section 3); other projects keep their own selected and kept sets.
- **Tests.** Two new cases in `squeal-select-shadow.test.cjs`. They fail against `8d9bdeaf` (5 pass, 2 fail) and pass on `9440a0d4` (7 of 7). `npm run prepr` on `9440a0d4`: `prepr: PASS`. `docs/sdlc/ci.md` § Squeal selection in shadow states the rule.
- **Description.** The body now opens with the no-issue reason where the template's closing reference goes, has a three-sentence Summary and Verification as command → result lines. Evidence, Design decision, Left undone and Merge Danger are unchanged, apart from qualified PR citations.
- **Reply.** Posted on the review thread (`discussion_r4886399645`); the thread stays open for the owner, as Squawk's `docs/sdlc/ci.md` says.
- **CI on `9440a0d4`.** Run `48763777906` passed: 8 Vitest shards, 8 browser shards, `Unit, build, E2E, and package`, typecheck, complexity, clones, the test budget and `Squeal selection in shadow`. The `signal` check (workflow `Review signal`, run `48764052934`) was cancelled, as on `8d9bdeaf`; it is unrelated to this change.

## 7. Pin moved to v0.1.793 (row `018-101` follow-up, 2026-12-11)

The human asked to move the pin before hearsay-tools/squawk#5265 merges. Squawk commit `7e93fa567` on `ci/squeal-select-shadow` changes the five `uses: hearsay-tools/squeal/ci@…` lines in `ci.yml` to `f2ff4f02be07296bee63442a1b2bbfa643ace5a0 # v0.1.793` (the `v0.1.793` tag per `git ls-remote`), the pin `ci-squeal-results.workflow.test.cjs` asserts, the `docs/sdlc/ci.md` paragraph on pattern-less exports and a comment in `squeal-select-shadow.cjs`.

Why: 0.1.793 contains 0.1.792 (row `018-99`). A project whose exports carry no usable test-file patterns plans full (`missing-test-patterns`) instead of narrowing from the export's file list, which omits failed files. Squawk's merge-group exports are still recorded by 0.1.784 without patterns, so until merge groups record under the new pin the shadow reports full plans: the 19 left-out files of section 3 are run, not missed. The replay (section 2) was with 0.1.788 and was not re-run; with grafted patterns 0.1.793 narrows the same way. The PR body says both.

`npm run prepr` on `7e93fa567` → `prepr: PASS`; `node --test` on the two workflow test files → 23 of 23 pass. CI run `48773902850` on `7e93fa567` passed: 8 Vitest shards, 8 browser shards, `Unit, build, E2E, and package`, typecheck, complexity, clones, the test budget and `Squeal selection in shadow`. The shadow job set up Squeal 0.1.793 and planned `full (global-trigger: squeal.config.json)` against the 0.1.784 export `2eca03742b` (2326 selected, 0 kept), because this PR edits `squeal.config.json`; so this run does not exercise the `missing-test-patterns` path, which the first PRs after merge show. The PR stays open and ready for review; nothing was merged.
