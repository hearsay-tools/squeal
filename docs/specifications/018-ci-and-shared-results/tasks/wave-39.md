# Wave 39: a remote run proves the test's declared inputs (row 018-106, fix B)

Use `/worker`. The human chose "Both, A first" for the stale remote result (2026-12-11, coordinator ee5e5c6c). Fix A (row `018-105`) shipped in `0.1.797`. This is fix B. Read first:

- `research/stale-untracked-copy.md`, all of it, especially "The mechanism" and "Fixes and their size", item 2.
- Spec 021 D11, the remote run proof, in `docs/specifications/021-remote-store-and-execution/spec.md`.
- `reviews/0.1.797.md`, the "018-106" bullet: keep the before-run send order, the single baseline listing, later-edit ordering and the runner-part bound.

Hard rules: no repository path hardcoded in Squeal code or defaults; no credential read, printed or written; never `npm install` or `npm ci` (pnpm); direct test runs under `timeout 600` with `--maxWorkers=2`; no local full suite; never `pnpm run build`. Selection, export, carry-forward and proof stay runner-agnostic: the change is in the remote lane and its assembly, not in one runner's adapter. Never weaken what an existing test checks.

## Row `018-106`: a remote run checks declared inputs as it checks imports and config

**The defect.** A remote run's proof covers the runner's closure of each test file and the environment's config files (`src/core/runner-host/remote/lane.ts`, `runInputs`, about line 1160; `lane-proof.ts`, `runInputsOf`). A key also holds the test file's declared inputs: the files that `squeal.config.json`'s `inputs` globs match (`src/core/scheduler/keying.ts`, `createDeclaredInputs`, about line 371; `DeclaredInputs`). The lane never sees those. So a run on a remote tree that lacks a declared input, or holds a different version of it, counts as proven. Its result is then stored at a key that matches the worktree. That is how `ci/args.sh` went missing in row 018-102's incident.

**Outcome.**

- The lane takes each test file's declared inputs into that file's proved inputs (`RunInputs.byFile`), next to its closure.
- A declared input that is missing or different on the remote is then handled as a closure path already is. Before the run, the lane sends it again ("tree differs at <path>; sending again"). If it cannot be sent (Git ignores it, or it exists only on the remote), the run stays unproven.
- The declared inputs come from the same `DeclaredInputs` the key was built from, at the moment the run is planned, so a file added under a glob is included once the key includes it. Feed them as a new lane option through the daemon-lane assembly (`src/core/runner-host/remote/daemon-lane.ts` and the code that builds it). In `keying.ts`, add at most a small accessor near the declared-inputs code, and do not change how keys are built.
- With D8.3 remote planning (`remotePlans`), the declared inputs still come from the local keying: they are this worktree's files, and the remote's planner does not know the policy.

**Coordination.** Coordinator 8cbd81f3's candidate `cand/025-58r3` changes 15 lines of `keying.ts` (the `forgetTouched` hook's return value and a `listingViews` field near `startTouched`). Stay out of those lines; an accessor near the declared-inputs code merges cleanly. Coordinator 4398b747 is freezing the runner-host protocol for Spec 032. Do not change the shape of any message between the daemon and the remote host (`src/core/runner-host/protocol.ts` and the remote reply types). More paths in an existing list is fine. If you find you need a new field, stop and report.

**Tests.**

- `test/runner-host/remote/stale-untracked-copy.test.ts`: the lane case ("closure does not name it") passes without `.fails`, and fails again if the declared inputs are not passed.
- Add a case: a declared input that differs on the remote (same path, other bytes) is sent again before the run.
- Add a case: a declared input that Git ignores locally, or that exists only on the remote, leaves the run unproven.
- The existing lane, daemon-lane and dormant tests still pass: `test/runner-host/remote/lane*.test.ts`, `test/runner-host/remote/daemon-lane*.test.ts`, `test/scheduler/dormant-*.test.ts`, `test/scheduler/declared-inputs.test.ts`.

**Cost.** The benchmark in `bench/` has no remote cell, so it cannot show this change. Instead, measure what the proof adds on Squeal's own repository:

- the number of declared-input paths per test file (from `squeal.config.json`'s `inputs`), as a median and a maximum;
- the time the lane's pre-run comparison takes for a run of 10 and of 50 test files, with and without declared inputs.

Use the lane tests' fake remote, or a probe that calls the comparison directly. Write the numbers and the method into `docs/specifications/018-ci-and-shared-results/tasks/018-106-notes.md`. Do not start a boat.dev sandbox.

**Verify.** Read `squeal status --wait 60000 <changed paths>`. Run the touched test files directly on Node 26 and on Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <paths> --maxWorkers=2`). Lint and typecheck must be clean. Before finishing, check for leftover vitest processes that you started.

**Worker effort:** high.

**Done when:**

- the lane reproduction passes without `.fails`, and the two new cases pass;
- the touched tests pass on Node 26 and 22.19;
- the cost numbers are in the notes;
- each step is committed on your task branch: the fix with its tests, then the notes.

The coordinator amends spec 021 D11 and builds the candidate.
