# Wave 36: fifth slice, Wave D: proof in Squeal and Squawk, and two follow-ups

Use `/worker`. Waves 33 to 35 are released (`0.1.786`, `0.1.787`, `0.1.788`): `!` in `inputs` (D35), test patterns in exports (D36), `squeal ci select` (D37, D38), `ci record --select` (D39), PR carry-forward (D40), `squeal ci proof` (D41) and the action fallbacks (D42). Read `spec.md` "Fifth slice" and D43, the 2026-12-11 `status.md` lines, and `reviews/0.1.789.md` "Inputs for Wave 36" (binding) first.

Rows `018-95` and `018-96` are **proposals**. Each ends as a draft pull request the human reads; nobody merges it but the human. Do not push to any repository's `main`, do not mark a pull request ready, do not enable auto-merge, do not change repository settings, secrets or branch protection. Row `018-97` is ordinary Squeal product work and follows the usual candidate, review and release path.

Hard rules for all three: no repository path hardcoded in Squeal code or defaults (a repository's own `squeal.config.json` and workflows may name its own paths); no credential read, printed or written; never `npm install` or `npm ci` in the Squeal repository (pnpm); direct test runs under `timeout 600`; no local full suite.

## Row `018-95` (D43 item 1): proposal for Squeal's own CI

**Outcome:** one draft pull request against `hearsay-tools/squeal` `main` that, once the human merges it, lets a `main` push whose tree equals an earlier commit with passing full-suite evidence (outside `ci.proof.ignore`) skip the full suite, and otherwise changes nothing.

**What it needs, in order:**

1. **Exports to prove against.** Squeal's own `.github/workflows/ci.yml` records no results today. Add `squeal ci record` around the Vitest shard commands on `cand/**` and `main` pushes, a `squeal ci export` job after the shards, and `squeal ci publish` to `refs/squeal/<sha>` on those pushes only (never on `pull_request`, which `ci publish` refuses anyway). Use the repository's own `./ci` action at the pushed commit, so the CLI under test is the one recording.
2. **`ci.proof.ignore`** in `squeal.config.json`: `["docs/**", "!docs/**/probes/**"]`, as D43 states. The `docs/board.md` and `docs/board/**` inputs of `test/policy/board-layout.test.ts` stay protected by the safety guard; do not widen anything to get around it.
3. **A pre-shard proof job** on `main` pushes: `squeal ci proof --github-output` against the most recent commits whose exports came from a passing full-suite run (D41: only passing full-suite evidence, never a carry export or another proof-only run). The shard jobs run unless `proven == 'true'`; a required-check aggregator job keeps the branch's required check meaningful either way. `cand/**` pushes always run the full suite.
4. **The release rule.** The human approved the step 6a wording on 2026-12-11 (`status.md`, line by the human, task 2f83abb9): "require passing full-suite CI for the exact release commit, or for an earlier commit proven tree-equivalent (outside project-configured `ci.proof.ignore`) ...". Put that exact wording into `docs/process.md` step 6a in the same pull request; `docs/process.md` is human-owned, so it changes only with the merge.

**Measure, do not guess:** over the last 30 days of `main` pushes, how many would have been proven (docs-only outside board files and probes) and how many CI minutes that saves; count board-file pushes separately, which the guard keeps full. State the numbers and the commands that produced them in the pull request body.

**Verify:** the workflow parses (`actionlint` if available, else the YAML-subset parser in `test/ci-action/workflow-yaml.ts`); run the new jobs' commands locally against a scratch clone where they can run (record and export around one small test file, proof between two commits differing only in `docs/`). Do not trigger workflow runs on `main`.

**Owns:** a branch `proposal/018-95-ci-proof` in `hearsay-tools/squeal` holding `.github/workflows/ci.yml`, `squeal.config.json`, `docs/process.md` step 6a only. Your task branch gets a short report under `docs/specifications/018-ci-and-shared-results/research/ci-proof-squeal-proposal.md` (what the pull request changes, the measured numbers, the risks). Worker effort: high.

**Done when** the draft pull request is open with the body above, its own CI result is reported (pass or the exact failure), and the report file is committed on your task branch.

## Row `018-96` (D43 item 2): proposal for Squawk's PR CI, in shadow

**Outcome:** one draft pull request against `hearsay-tools/squawk` that (1) moves the pinned Squeal action to the `0.1.788` release commit, (2) narrows the E2E rule's `inputs` with a D35 negation, and (3) adds `squeal ci select` beside the existing `scripts/test-changed.mjs` selection on pull requests **in shadow**: it plans, records the plan as an artifact and reports the difference, but the existing selection still decides what runs.

**Read first:** Squawk's own `AGENTS.md` and its CI documentation (`docs/sdlc/ci.md`, section "Squeal shared results"); follow Squawk's conventions for branches, commit messages and pull requests. Clone it with `gh repo clone hearsay-tools/squawk "$TMPDIR/squawk"`; install there with the package manager Squawk pins. Also read `research/ci-runner-savings.md` section 2d and `research/ci-incremental-pr-runs.md` here.

**Details:**

- **Pin:** every `uses: hearsay-tools/squeal/ci@<sha> # v0.1.784` becomes the `0.1.788` tag's commit (`git ls-remote https://github.com/hearsay-tools/squeal refs/tags/v0.1.788`), with the comment updated.
- **Inputs:** D43's rule for `packages/web/e2e/*.e2e.ts`: `["packages/web/e2e/**/*.{ts,mts,mjs}", "!packages/web/e2e/*.e2e.ts"]` (negation after the positive glob). Confirm with `squeal` at `0.1.788` that the rule compiles and that each spec still has its own file as an input.
- **Shadow plan:** one job on `pull_request` that runs `squeal ci select` with the complete shared manifest, the same target environment flags the Vitest shards use (`--target-node` and so on), against the `refs/squeal` exports Squawk already publishes; it uploads the plan and writes a step summary comparing the plan's selected file set with the files `scripts/test-changed.mjs` selects for the same pull request, including new files, new projects and empty plans. It must never fail the pull request's required checks and must not change which tests run.
- **Not in this pull request:** replacing `scripts/test-changed.mjs`, `ci record --select` on the shards, and PR carry-forward. Write them as the next steps in the body, gated on a shadow window with zero false skips (a file the plan keeps that the full run fails, or that `test-changed.mjs` selects and the plan does not, examined case by case).

**Verify:** Squawk's own lint and workflow checks for the changed files; run `squeal ci select` locally in the clone against one real `refs/squeal/<sha>` export and one recent pull request's diff, and paste the summary it would write. Report the pull request's own CI result.

**Owns:** a branch in `hearsay-tools/squawk` named by Squawk's conventions, holding its workflow files and `squeal.config.json`. Your task branch gets `docs/specifications/018-ci-and-shared-results/research/ci-select-squawk-proposal.md` (what the pull request changes, the local plan comparison, the next steps and their gates). Worker effort: high.

**Done when** the draft pull request is open, its CI result is reported, and the report file is committed on your task branch.

## Row `018-97`: two follow-ups from the Wave 34 and 35 reviews

**Outcome:** (1) `squeal ci select --out <path>` creates the parent directory as `ci export --out` does, instead of throwing `ENOENT` (018-94 worker report); (2) when Squeal cannot run, the fallback refuses the `ci proof --ignore` globs the CLI refuses with exit 2, where a POSIX shell can tell (review `0.1.789-r2.md` N2 found three: a bare `!`, an absolute path such as `/src/**`, an unclosed `[`; check each candidate rule against the CLI first, since a negation such as `!docs/**/probes/**` is valid); anything it cannot tell stays accepted and still reports nothing proven.

**Starting seam:** `src/cli/ci-select.ts` (the `--out` write) and how `src/cli/ci-export.ts` creates its directory; `ci/args.sh` (`squeal_ci_args proof`) and `test/ci-action/fallback-usage.test.ts`, which pairs fallback and CLI on the same arguments.

**Owns:** those files and their tests. Do not touch `ci/action.yml` outputs or the README recipes. Worker effort: medium.

**Done when** a test writes a plan into a directory that does not exist; the paired fallback-vs-CLI usage test gains the three N2 cases with matching exit 2 and stderr, under `/bin/sh` with and without node; touched tests pass on Node 26 and 22.19; lint and typecheck are clean.
