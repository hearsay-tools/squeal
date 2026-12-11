# Wave 38: #370 records its own results, and three CI timing failures

Use `/worker`. The human answered on 2026-12-11 (coordinator ee5e5c6c): in draft pull request hearsay-tools/squeal#370, change the `CLAUDE.md` line on full-suite runs and add recording, exporting and publishing of Squeal's own CI results now that `0.1.794` (row `018-98`) is released; "Fix all three" timing tests that failed CI today. Read the 2026-12-11 `status.md` lines, `research/ci-proof-squeal-proposal.md`, and `reviews/0.1.794.md` first.

Hard rules for every row: no repository path hardcoded in Squeal code or defaults; no credential read, printed or written; never `npm install` or `npm ci` (pnpm); direct test runs under `timeout 600` with `--maxWorkers=2`; no local full suite; never `pnpm run build`. Never weaken what a test checks to make it pass: a timing fix makes the test independent of the runner's speed and keeps every assertion about behaviour. For the pull-request row: push only to its branch, do not merge, do not change its draft state, do not enable auto-merge, do not change repository settings.

## Row `018-103`: #370 records, exports and publishes Squeal's own results; the `CLAUDE.md` line

**Branch:** `proposal/018-95-ci-proof` in `hearsay-tools/squeal` (draft pull request #370 at `c0d7701e65`). Rebase it on current `main` first if it is behind.

1. **Record:** wrap each Vitest command of the six Node 22 test jobs in `squeal ci record --shard i/6 -- <command>` (no `--select`; `0.1.794` labels the part with the job's own split from `scripts/ci-shard.mjs`), using the repository's own `./ci` action at the pushed commit so the CLI under test is the one recording. Shard 6's second Vitest process (the dispose race) is recorded too; its files are disjoint from the first. A shard whose file list could be empty must still leave a part (for example Vitest `--passWithNoTests`); say how the workflow guarantees it. Upload each part as an artifact.
2. **Export and publish** on `cand/**` and `main` pushes only (never `pull_request`): a job after the shards that runs `squeal ci export` over the six parts and `squeal ci publish` to `refs/squeal/<sha>`. A failed export or publish never fails the required check; it reports why.
3. **The proof uses the exports:** `ci proof` on `main` pushes takes the export of a passing candidate as evidence (D41), so files tests read at run time are checked, not only declared `inputs`. Keep the candidate-run requirement already in the pull request (every test job passed) and keep the `CI result` summary naming the proving run.
4. **`CLAUDE.md`:** the sentence "CI keeps its full-suite runs on candidate and main pushes; no PR is needed" becomes true again in its new form: candidate pushes always run the full suite; a `main` push runs it unless `squeal ci proof` shows the commit tree-equivalent to a passing candidate outside `ci.proof.ignore`. Change nothing else in `CLAUDE.md` or `docs/process.md` beyond what the pull request already holds. The human owns both files and approves the wording by reviewing.
5. **Measure again:** with exports, how many of the last 30 days of `main` pushes would have been proven and the minutes saved (the earlier estimate was about 133 runs and 13,033 minutes); state the method and any assumption.

**Verify:** the workflow parses (the YAML-subset parser in `test/ci-action/workflow-yaml.ts`, or `actionlint` if present); run record, export and proof locally in a scratch clone on two small shards; report the pull request's CI result, and whether that run published a `refs/squeal/<sha>` (it should not on a pull-request event). Update the body and `research/ci-proof-squeal-proposal.md` on your task branch. Worker effort: medium.

**Done when** the branch holds the changes, the body states them with the new numbers, its CI result is reported, and the report update is committed on your task branch.

## Row `021-47` (was Triage `ci-46519525658`): a store process from `test/daemon/composite-runner.test.ts` outlives the run

**Evidence:** `docs/board/archived/triage.md`, row `ci-46519525658` (main CI 46519525658 and 46565696176), plus today: exact-main CI 48756192526 (`0.1.792`, job "Node 26 (version-sensitive)") and squeal#370 CI 48764008698 attempt 1 (job "Node 24"). Each time every test passed, then `test/global-teardown.ts:43` (lessons defect 29) killed one leftover `squeal sq-bare-… store` process started by `test/daemon/composite-runner.test.ts`, and the job failed; a rerun passed.

**Outcome:** the cause named and fixed, with a test that fails without the fix (for example a daemon the test stops leaves its store process running until something else ends it, or the test's cleanup removes the repository before the daemon's stop finishes). If the cause is the test's own cleanup order, fix the test; if a daemon stop can return before its store process ends, that is a product fix in the store-process lifecycle (spec 021) and goes through the same review. Reproduce under load the way CI runs it (the job's worker count, Node 26 and 22.19); say how often it reproduced before and after.

**Starting seam:** `test/daemon/composite-runner.test.ts`, its helpers' daemon stop and cleanup, `test/global-teardown.ts`, and the store process's stop path (`src/core/store/` process and the daemon's shutdown). Worker effort: high.

**Done when** the cause is named with evidence, the fix is committed with its test, touched tests pass on Node 26 and 22.19, lint and typecheck are clean.

## Row `029-11` (was Triage `proxmox-ip-test-timing`) and row `018-104`: two deadline tests depend on the runner's speed

One worker, test only, two files:

- **`029-11`:** `test/runner-host/remote/providers/proxmox-machine.test.ts`, "fails at its deadline naming the guest and ipFilter" (line about 191). It gives `discoverIp` (`src/core/runner-host/remote/providers/proxmox/ip.ts`) a 60 ms deadline and expects "no usable IPv4 address yet"; when the mock API's first poll does not answer within 60 ms, `discoverIp` correctly says "the API did not answer in time" (exact-main CI 48774877374 today; Triage row `proxmox-ip-test-timing` in `docs/board/archived/triage.md` lists three more). Make the first poll answer before the deadline can pass (a deadline that starts after the mock's first reply, or an injected clock), keeping the exact reason, the guest, the ipFilter and the 60 ms in the message.
- **`018-104`:** `test/ci/endpoints-limit.test.ts`, "gives up near a multiple of the measured time when one read stalls" (line about 66). With a 100 ms floor and 20 ms reads, a slow runner gave "passed its limit of 0.1 s (0 of 302 paths)" instead of "(301 of 302 paths)" (candidate CI 48770023043 today): the limit passed before any read finished. Make the measured rate independent of the runner's speed (for example a controlled clock or reads that end on the test's signal), keeping what the test proves: the limit is a multiple of the measured rate, past the floor, and only the stalled path is left unread.

No product file changes. Run each changed test at least 20 times in a row under `--maxWorkers=2` beside the host's real load and report the passes. Worker effort: medium.

**Done when** both tests pass regardless of runner speed, keep their assertions, touched tests pass on Node 26 and 22.19, lint and typecheck are clean.
