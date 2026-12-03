# Wave 148 review

PASS c3e2d2344b085e989ae8a06e7a33d4c39ddf5e6c

0 blockers, 1 should-fix, 1 nit. Both findings below are proven and nonblocking. No product correctness break found.

Reviewed `fb64f27974da4424f7a631658b34cfa6d53b4fbd..c3e2d2344b085e989ae8a06e7a33d4c39ddf5e6c`, candidate `cand/011-485-0.1.743`, rows 011-485 and 011-486, issues #117 and #348. Review date: 2026-12-03. The findings commit is a documentation child of the reviewed commit; it changes no candidate code.

## Verification

The review worktree and an isolated boat.dev checkout both reported the exact candidate SHA and an empty `git status --short`. The frozen install passed locally and in the sandbox. The remaining gates ran in that sandbox, using Node 26.13.0 and pnpm 12.15.0. No local or sandbox full suite ran.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD` | `c3e2d2344b085e989ae8a06e7a33d4c39ddf5e6c` |
| `git status --short` | Empty before verification, after build, and after the probes. |
| `pnpm install --frozen-lockfile` | Exit 0; `Lockfile is up to date, resolution step is skipped`; 325 packages added. |
| `pnpm run lint` | Exit 0; `Checked 4861 files in 5s. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics are in unchanged files. |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`, no diagnostics. |
| `pnpm run build` | Exit 0; TypeScript build and all five harness bundle builds completed. No tracked build drift. |
| `pnpm run check:version origin/main` | Exit 0; `version bump: 0.1.742 -> 0.1.743, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. `origin/main` was the supplied range base, `fb64f27974da4424f7a631658b34cfa6d53b4fbd`. |
| `pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts --maxWorkers=2` | Exit 0; `Test Files 2 passed (2)`, `Tests 19 passed (19)`, 18.62 s. |

The first pinned-test attempt could not initialize the key-format suite because the sandbox's shallow clone had no release-tag ancestry: `no squeal--v* tag is an ancestor of HEAD`. This was a review-environment failure, not a candidate finding. After copying the real history and tag, `git describe --tags --abbrev=0 --match 'squeal--v*' HEAD` returned `squeal--v0.1.742`; the identical test command passed. HEAD and tracked source stayed unchanged.

### Targeted tests

Ran this explicit set, first with Node 26.13.0 and then with Node 22.19.0 first on `PATH`:

```sh
pnpm exec vitest run \
  test/scheduler/dormant-moved-files.test.ts \
  test/scheduler/absent-test-file.test.ts \
  test/scheduler/dormant-listing-runtime.test.ts \
  test/scheduler/dormant-listing-drop.test.ts \
  test/scheduler/dormant-listing-wake.test.ts \
  test/daemon/composite-listing-gap.test.ts \
  test/runner-host/remote/lane-invalidate-kinds.test.ts \
  test/runners/vitest/include-source-delete.test.ts \
  --maxWorkers=2
```

| Runtime | Actual output |
| --- | --- |
| Node 26.13.0 | Exit 0; `Test Files 8 passed (8)`, `Tests 58 passed (58)`, 10.71 s. |
| Node 22.19.0 | Exit 0; `Test Files 8 passed (8)`, `Tests 58 passed (58)`, 7.77 s. |

These discriminate delayed/failed inventory, recovery on a later nonstructural edit, reappearance, genuine load failures, a forced queued file behind an in-flight tier, dormant moves, listing-apply cancellation, row 026-101 hits/misses/conflicts/runtime-path changes, cached shut composite members, removed open projects, structural coalescing, failed sends and concurrent retries, and Vitest `includeSource` deletion.

### Independent probes

Throwaway probes lived outside the candidate checkout and imported its unchanged source. Their fixtures used the real scheduler, state sink, store and git, with a controllable runner. They were removed after review; no probe is part of this commit.

```sh
pnpm exec vitest run --root /tmp/w148-probes \
  --config /tmp/w148-probes/vitest.config.ts --maxWorkers=2
```

The initial five probes passed on both Node 26.13.0 and Node 22.19.0: `Test Files 2 passed (2)`, `Tests 5 passed (5)`, respectively 3.88 s and 3.67 s.

1. **Actual fast-forward after dormant adoption.** Seed A and B passing; restart dormant with `lookup-only`; apply the local listing; register a consumer with `interrupt.onRegression: true`; create a descendant commit in a linked worktree using `git mv`; fast-forward the observed checkout with `git merge --ff-only`; verify its tree is clean; deliver the reconciled old/new paths and an interval pass. Exactly one wake, only `test/moved/a.test.ts` ran, the old key row and known checks disappeared, nothing remained queued, and no old-path failure transition appeared. The stored commit report had `files: 2, failures: 0, notDetermined: 0, running: 0, unknown: 0`. The real PreToolUse hook returned `stdout: "", stderr: "", exitCode: 0`, with the registered consumer present.
2. **The same move with runtime selection.** Select old and new test paths through `runtimeFiles`. Before the move the dormant result hit had a published key and `verified: false`; after wake the old runtime reader was gone. All observations in probe 1 held, including the clean commit report and allowed edit.
3. **Runtime-selected deletion before dormant start.** Commit removal of a previously passing runtime-selected test, then start dormant and apply the new listing. The key row, known states and runtime application reader were removed without a wake or a run.
4. **Forced guard in `Ledger.settle`.** Queue a present file forced, mark its own path absent in the stat cache, then settle it. It left the queue and its pending phase became null before the forced fast-path could return.
5. **Stored-hit guard in `Ledger.settle`.** Supply a stored passing hit with a positive control: a present file probes once and adopts its key/check. With its own path known absent, settling probes zero times, adopts no result and queues nothing.

An additional Node 26 probe seeded and delivered a genuine old failure, committed deletion, then restarted through the wake baseline. Its known state was removed, the old file never ran, and two real PostToolBatch calls delivered exactly one `no longer reported by the runner` resolution. Command: the external-probe command above plus `-t 'old told failure'`; exit 0, `Tests 1 passed | 5 skipped`. Initial attempts corrected two probe mistakes: the test option argument order and the fixture's default callback resetting a deliberately seeded failure. Neither attempt demonstrated a candidate defect.

The incident runner version was also checked in an isolated pnpm fixture with **Vitest 4.1.10**, using the built candidate adapter on Node 26.13.0. A cached listing contained an ordinary test and an in-source test. Deleting a source and ordinary test together refreshed it without throwing; deleting the in-source test refreshed it again. The fixture asserted `environment().runnerVersion === '4.1.10'`. `node probe.mjs` exited 0:

```text
PASS Vitest 4.1.10: source+test deletion and in-source test deletion both refresh cached listing without ENOENT
```

The first fixture attempt lacked the empty `src` directory after file transfer; creating it corrected that setup error. This small adapter probe does not replay either original incident's full repository, daemon or store.

### Squeal and CI

Read `squeal checks` through the session launcher, `~/.codex/plugins/data/squeal-hearsay/bin/squeal`. Default `tests` runs after edits; typecheck/build and excluded e2e files remain outside that check. The installed validator is 0.1.742; its results are supporting evidence. The direct sandbox runs above execute the exact candidate.

Ran that launcher's `status --wait 60000` with all seven changed source paths. An initial startup timeout had no verdict. The next read selected 1,644 affected files: 1,046 current passes, 598 unknown, zero known failures. Of the unknown files, 97 awaited the parent worktree's shared run and 501 had never run at these inputs under `lookup-only`. This is incomplete affected coverage, not an all-green suite.

A narrower wait on the six principal regression files subsequently reported five current passes and only `dormant-listing-runtime.test.ts` awaiting a shared result. A final `status --wait 60000 test/scheduler/dormant-listing-runtime.test.ts` exited 0: `no known failures; 1 test file, each with a current result, after 1.2 s`. The worktree still had 302 unknown files out of 2,613. Unknown files are not claimed passing.

Read exact-candidate [CI run 47196971048](https://github.com/hearsay-tools/squeal/actions/runs/47196971048) with `gh run view 47196971048 --json status,conclusion,jobs`. At the last read, Node 26 version-sensitive, Node 24 lint/typecheck/version-sensitive, and Node 22 shards 2/6 through 6/6 passed. Node 22 shard 1/6 was still running. Nightly and the conditional bundle-version job were skipped. Exact-candidate [Private material 47196970946](https://github.com/hearsay-tools/squeal/actions/runs/47196970946) passed. **Full-suite CI completion is unverified at this review read.** No local full suite was requested or run.

**Benchmark comparison: unverified, missing.** The brief says it has not run yet because only dormant/deletion/error paths changed. This wave nevertheless touches scheduler/daemon paths covered by process step 6c's on-demand comparison rule. No base/candidate `ref`/`wt-3` comparison was supplied or found in the row notes. Per the reviewer skill, unavailable verification is nonblocking. This review makes no performance claim.

## Blockers

None.

## Should-fix

### S1. Preserve the downstream fast-forward/runtime assertions in the regression suite

**Proven, nonblocking test coverage gap.** `test/scheduler/dormant-moved-files.test.ts:181`, especially the simulated move at line 198, exercises `renameSync` plus a watcher batch. It does not create an incoming commit, read a commit report, invoke the regression interrupt, or combine a moved test with `runtimeFiles`. `test/scheduler/absent-test-file.test.ts:166` pins forced queue retirement but does not directly pin refusal to adopt a stored hit for an absent file.

The brief's done-when explicitly names “fast-forward/branch switch”, “triggers no `interrupt.onRegression`”, “0 failures in commit summary” and interaction with 026-101. The independent probes above establish those behaviors at this candidate, so there is no demonstrated product break. Keeping equivalent assertions in the repository would protect those seams after this review.

**One-worker follow-up:** extend the scheduler regressions with a committed linked-worktree move after dormant adoption, repeat it for a runtime-selected test, and assert the stored report and real hook result. Add a focused settle test with present/absent controls for the stored-hit guard. No product change, new public seam or broad test run is needed.

## Nits

### N1. Row 011-486's integration status is stale

**Proven, nonblocking board drift.** `docs/board/active/011-core.md:118` still says “awaiting 011-485 integration”. The reviewed candidate contains both slices, including the later forced/stored-hit settle repair. The coordinator should update that status when recording this review and move the finished rows under the normal landing process. No board file was edited by the reviewer.

## What fits

| Contract | Evidence and conclusion |
| --- | --- |
| Vision: old results must not pose as current; 011 C2/C4 | Missing own paths leave the queue before forced shortcuts or stored lookup. Successful listings retire old files across both stored rows and the pre-populated dormant ledger. A failed refinement listing records a runner failure and the next retry lists again. Delayed/failed-listing and real-load-error tests pass. |
| 011 C5/C6: retirement, honest failures and summaries | Removal restores known checks when necessary before `Ledger.removeFile`, which retires them through the sink. The independent old-failure probe resolves exactly once; fast-forward probes show zero failure transitions, zero commit failures and no denied edit. |
| 026 D1.3/D1.4: deferred members | A shut member's cached list is marked incomplete. `listsInFull` prevents retiring its omitted files. Open members and genuinely removed projects remain authoritative even beside a shut member. Composite gap tests pass. |
| 026 D28.3/D28.4 and row 026-101 | Covered absent files retire before runtime reconciliation and lookup. `Keying.removeTestFile` also removes tentative pins; tentative misses/conflicts remain unkeyed. The existing 14 runtime-listing cases and the independent move/deletion probes pass. The wake still performs the full baseline. |
| 021 D10 and 026 D8.3: remote planning | Coalescing keeps structural invalidations over change/touch, with the newer opposite structural kind winning. A failed send restores its paths while merging newer pending entries in order. Same-host sends serialize. Remote transport reads the current disk bytes, so preserved kinds do not replay old content. Twelve focused tests pass. |
| 011 C14: Vitest boundary | Failed glob reads conservatively count as possibly containing tests, allowing specification-cache clearing and a fresh authoritative listing. Both ordinary/source and in-source deletions pass on Vitest 5.0.3 and the isolated 4.1.10 probe. |
| Key and bundle compatibility | Key-index and store-decision sources are unchanged. The key-format test passes against the real last release. Version 0.1.743 is greater than 0.1.742, and rebuilding the committed bundles leaves the tree clean. |

## Inputs for the next wave

- No repair wave is required by this review. S1 is one optional regression-test follow-up; N1 belongs to the coordinator.
- Preserve ordering: restore known checks before retirement; respect `listsInFull` at baseline; retire only projects represented by dormant environments; remove tentative keys with their file; reject known-absent files before forced and stored-hit decisions; retry listing after planning failure.
- Keep remote restore merging in temporal order and serialize pending sends before planning/running. A later change/touch must not erase a structural kind.
- Retain the current wake/listing budgets and `lookup-only` policy. This wave changes no timeout, public adapter signature, key format or capacity budget.
- Read the pending exact-candidate CI jobs before treating full-suite coverage as complete. Release still requires passing full-suite CI for its exact commit. Record the missing benchmark comparison separately; no performance result is implied by these correctness checks.
