# PASS 1eab797988eca95a6d2ce35c00427db80a4bc6be

One proven blocker and two non-blocking observations. The committed numbers do not support a release speed limit yet. The candidate SHA is the requested `1aae17877af23f764a2c8934fc773f661d21fcff`.

## Verification

- `git rev-parse HEAD`: `1aae17877af23f764a2c8934fc773f661d21fcff`.
- `pnpm install --frozen-lockfile`: passed.
- `pnpm run lint`: passed with the repository's existing three warnings and two infos; no errors.
- `pnpm run typecheck`: passed.
- `pnpm run build`: passed.
- `pnpm run check:private`: passed. It reported 892 added lines over the range and no private material. A direct scan of the committed result directory found no home paths, host names, tokens or e-mail addresses.
- `git diff --check`: passed. `bench/run-all.mjs`, `bench/run-cell.mjs`, `bench/boat-run.sh` and `bench/results/TREND.md` are unchanged. The only existing result additions are the new `2026-12-25-runners-0.1.812-vs-0.2.0-beta.99/` directory.
- Squeal: `squeal status --wait 60000 bench/README.md bench/runners/measure-report.mjs bench/runners/measure.mjs bench/runners/run.sh bench/runners/sandbox.sh bench/runners/local.mjs bench/runners/side.mjs` returned revision 11, 0 known failures, and 1 unknown because no test closure owns these benchmark paths.
- No CI result was available for this exact SHA.

## Required runs

### 1. Independent recomputation

I parsed every committed `*.json` with a separate short Node script. It recomputed files per second, each branch-switch median, and every hook p50, p95 and longest value. It used the same percentile definition as the documented 114th value for 120 calls, but did not import `measure-report.mjs` or `measure-report` helpers.

The recomputed first-pass rates were:

| setup | stable runs | beta runs | beta/stable median |
| --- | --- | --- | --- |
| vitest | 8.55, 7.67, 8.59 | 8.92, 8.26, 8.24 | not shown |
| mixed | 9.82, 9.88, 8.01 | 3.86, 3.76, 3.99 | 0.39x |
| jest | 5.24, 7.51, 6.95 | 2.73, 3.28, 3.58 | 0.47x |
| node-test | 9.59, 10.56, 9.39 | 3.91, 4.37, 3.53 | 0.41x |
| pytest | 19.28, 19.14, 14.61 | 2.39, 2.88, 2.50 | 0.13x |

The pytest branch-switch rates are stable `18.43, 18.66, 17.43` and beta `1.98, 2.08, 1.90`, or `0.11x` by the reported median comparison. Every hook phase has 120 calls in every committed leg. The beta claims in the brief are arithmetically supported.

`node bench/runners/measure-report.mjs bench/results/2026-12-25-runners-0.1.812-vs-0.2.0-beta.99 3 vitest mixed jest node-test pytest` exited `0`. Its stdout compares byte-for-byte with the committed `report.md`.

The same report code was exercised on copies of the committed JSON. The exit codes were `0` for the committed copy, `1` after mutating a result to the opposite verdict, `2` after removing a run, and `2` after setting a run's `finished` flag false.

### 2. Boat.dev measured repeat

After reading `~/projects/notes/topics/boat-dev.md`, I ran:

```sh
bench/runners/run.sh --beta squeal--v0.2.0-beta.99 \
  --stable squeal--v0.1.812 --out /tmp/squeal-runner-review-measure \
  --legs "pytest,jest" --measure 1
```

The command exited `0`. Both sides used 100 generated files, the same runner versions, Node 26.13.0, pytest 9.2.0 or Jest 30.2.0 as applicable, and separate clean HOME, worktree and store paths. The two sides ran in the same sandbox for each leg, with no files copied from the other side. The two sandbox machine records both showed four CPUs and 8 GB. The report said `too few runs`, as expected for the required one-repetition first run.

For pytest, stable measured 19.4 files/s on the first pass and 18.6 on branch switches. Beta measured 3.5 and 3.1. This independently reproduces a large pytest gap, but one repetition cannot estimate spread. Jest also completed with no correctness failures. The beta pytest first `run --all` exited 0 in this repeat.

The committed beta Vitest, mixed and Jest first passes are different: all nine beta first-pass `run --all` calls have exit `3` with `checkpoint ended abandoned`, while stable has exit `0`. The later status poll reaches 100 passing files, so the JSON marks the step `ok: true` and stores a rate. This is not the same command-owned operation on both sides.

The run metadata recorded beta commit `b3ed3eee3547a7c1c30ec6a43023b0962bb024e5`, stable commit `ace84ed8f3eb094a23aca0bf28fb20aa36366dfe`, and harness commit `1aae17877af23f764a2c8934fc773f661d21fcff`. `boat list` showed no `squeal-bench-runners` sandbox after cleanup.

### 3. No-measure compatibility

I ran:

```sh
bench/runners/run.sh --beta squeal--v0.2.0-beta.99 \
  --stable squeal--v0.1.812 --out /tmp/squeal-runner-review-plain \
  --legs pytest --files 60
```

It exited `0` and produced the unchanged `report.mjs` table. Stable and beta each had 11 right results. Stable's second worktree reused 60 of 60 results; beta reused 0 of 60 and ended with 60 unknown files. This is a proven beta behavior already described by the runner research as extra work without a wrong result. The report exposes it and does not count it as a verdict error. Copies of this plain JSON gave `report.mjs` exits `0` for the original data, `1` for a mutated wrong beta result, and `2` for a missing beta leg.

## Findings

### Proven blocker: abandoned beta first passes are reported as valid rates

`bench/runners/measure.mjs:26-39` records a first-pass rate whenever the later status poll reaches `allPass`, regardless of the `run --all` exit code. `bench/runners/measure-report.mjs:20-39` only marks a step incomplete when `ok` is false, so exit `3` is a note and the report still exits `0`.

The committed data proves the mismatch: all 9 beta Vitest, mixed and Jest first passes have `exit: 3` and text `checkpoint ended abandoned`; their stable counterparts have `exit: 0`. The report therefore compares stable's completed checkpoint with beta's later background completion and allows the table to look valid. A person cannot choose a stable speed limit from those first-pass numbers as an apples-to-apples command measurement.

Fix by treating any nonzero first-pass verdict as no rate, recording the eventual status time only in a note, marking the run incomplete, and returning exit `2`; or make both sides use the same successful completion path. Add a report fixture for exit `3`.

### Proven, should-fix: branch-switch interval starts after checkout

`bench/runners/measure.mjs:56-59` captures `at` after `git checkout` completes. `bench/README.md` documents the interval as starting at the checkout. A temporary boat.dev instrumented run measured the omitted checkout at stable `17/12/8 ms` and beta `15/7/9 ms`, against branch-switch catch-up times of stable `1.7/1.8/2.8 s` and beta `15.0/15.2/15.4 s`. The omission is under 1.1% and symmetric, so the committed relative rates stand as an approximation. Capture the start before checkout for future runs and annotate the committed comparison with this bound.

### Proven observation, non-blocking: beta local-worktree reuse is absent

The no-measure compatibility run reports beta `0 of 60` reused results where stable reports `60 of 60`. The raw JSON has 60 unknown beta files after the second worktree starts. This is a product behavior, not a harness mismatch, and the report states it. It should remain visible when interpreting timing results.

## What fits

- The committed rates and hook percentiles are internally reproducible.
- Pytest and node:test first passes have `run --all` exit 0 on both sides in all three committed runs.
- Every committed branch switch has exit 0 on both sides.
- The measured hook groups have 120 calls per phase, above the 100-call requirement.
- The no-measure path still invokes the original `report.mjs`; that file has no diff in this range.
- The committed raw data contains no private material, and the new result directory does not alter existing benchmark cells.

## Not tested

- No full TypeScript suite or full benchmark suite was run. The review instructions forbid a local full suite; CI for this SHA was unavailable.
- No Node 22.19 run was needed for these docs and benchmark-only changes.
- No Docker, Agent37, remote-machine or mixed three-run repeat beyond the committed evidence was run.
- No stable release speed limit was selected. The abandoned-checkpoint blocker prevents that decision.

## Inputs for the repair wave

Make a nonzero first-pass `run --all` verdict invalidate that rate and make the report exit `2`, then add the fixture and rerun the affected Vitest, mixed and Jest measurements. Preserve the honest note that beta's first command abandoned. Start branch-switch clocks before checkout in new runs. Keep the pytest and node:test comparisons as valid command-verdict evidence, subject to the normal three-run spread requirement.

## Re-review 1eab797988

**PASS 1eab797988eca95a6d2ce35c00427db80a4bc6be.** The one prior blocker is closed. No new blocker was found in the bounded repair.

- `node_modules/.bin/vitest run test/bench/runners-measure-report.test.ts`: 1 test file and 2 tests passed in 496 ms.
- `measure-report.mjs` now gives no first-pass rate when `run --all` exits nonzero, records the eventual all-files-passed time in the note, prints `INCOMPLETE`, and exits 2. Against the committed data, all nine Vitest, mixed and Jest beta first passes now show `-` and `too few valid runs`; the command exits 2. The report's content is the script output plus one closing line that bounds the omitted checkout interval.
- `measure.mjs` captures the branch-switch clock before `git checkout`. The report says the committed comparison was measured after checkout, bounds that omission at 7 to 17 ms on both sides, and says later runs start before checkout.
- The no-measure path is unchanged in `git diff d00f1a8b8e..1eab797988`: `run.sh`, `sandbox.sh`, `local.mjs`, `side.mjs` and `report.mjs` have no changes. The only changed paths are the README, the measure scripts, the regenerated report, this review file and the focused test.
- Exit-code copies remain covered: a verdict-normalized copy exits 0, a mutated wrong result exits 1, and a missing run exits 2. No new boat.dev run was needed, per the re-review brief.

No absolute home path was added. The candidate is ready for the coordinator's repair-wave landing flow.
