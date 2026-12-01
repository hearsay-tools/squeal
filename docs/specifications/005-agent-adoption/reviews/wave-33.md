PASS: B0, S0, N3

Candidate: `cand/005-wave-33`, exactly `5bee9bffa8cdc79d2b2caee70f1fb3c23b737bc2`.
Range: `f480fc915f..5bee9bffa8cdc79d2b2caee70f1fb3c23b737bc2`. Rows 005-131, 005-132 and 005-133. Independent review, 2026-12-01.

## Verification

The commands below ran on the clean candidate before this review file was added, using Node `v26.13.0` and pnpm `12.15.0`.

| Command | Actual result |
| --- | --- |
| `git fetch origin` followed by `git checkout --detach 5bee9bffa8cdc79d2b2caee70f1fb3c23b737bc2` | Exit 0. `git rev-parse HEAD` returned the requested full SHA. |
| `git diff --stat f480fc915f..HEAD` | 19 files, 3,948 insertions: three notes files, one test helper and 15 test files. |
| `git diff --name-only f480fc915f..HEAD -- src plugins evals` | Empty. No version or lockfile change. |
| `pnpm install --frozen-lockfile` | Exit 0. Lockfile up to date; 325 packages reused, none downloaded. |
| `pnpm run lint` | Exit 0. `Checked 4721 files ... No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics are outside this range. |
| `pnpm run typecheck` | Exit 0. `tsrs --fast --noEmit`, no diagnostics. |
| `git diff --check` and `git status --short` | Exit 0 and empty before writing the review. |

Each file below ran separately, sequentially, with the exact command `timeout 900 pnpm exec vitest run <file>`. All exited 0 with `Test Files 1 passed (1)` and the case counts shown. This is 151 passing cases across 15 files, not a full-suite result.

| File | Passing cases |
| --- | ---: |
| `test/delivery/trace-register.test.ts` | 6 |
| `test/delivery/trace-boundary.test.ts` | 6 |
| `test/delivery/trace-boundary-edits.test.ts` | 3 |
| `test/delivery/trace-stop-prompt.test.ts` | 10 |
| `test/delivery/trace-idle.test.ts` | 5 |
| `test/delivery/trace-end.test.ts` | 5 |
| `test/delivery/order-rules-tell.test.ts` | 4 |
| `test/delivery/order-rules-tell-waiter.test.ts` | 4 |
| `test/delivery/order-rules-tell-header.test.ts` | 2 |
| `test/delivery/order-rules-tell-stop.test.ts` | 2 |
| `test/delivery/order-rules-register.test.ts` | 7 |
| `test/delivery/order-rules-end.test.ts` | 2 |
| `test/delivery/session-rows-life.test.ts` | 86 |
| `test/delivery/commit-told-resume.test.ts` | 3 |
| `test/harness/test-command-deny-resume.test.ts` | 6 |

CI: `gh run view 46630793700 --json headSha,status,conclusion,jobs` returned this exact candidate SHA. At the final observation before filing, Node 24 (lint, typecheck, version-sensitive) and Node 26 (version-sensitive) succeeded. All six Node 22 shards remained `in_progress`; the run's conclusion was empty. Nightly and bundle-version jobs were skipped. Full-suite CI is **unverified/pending**, not a finding or a claimed pass. Run: <https://github.com/hearsay-tools/squeal/actions/runs/46630793700>.

Squeal: read the session's pinned Squeal skill, then ran the session launcher with `checks`. It reported default `tests`, after each edit, `Test files now: 0`; typecheck and build are outside coverage. Ran that launcher with `status --wait 60000` and all 15 test paths above. Actual result: exit 3, `Named test files have no verdict: the deadline passed after 60.1 s: no result yet`; remote agent37's tunnel returned HTTP 502, with `whenLost "not-run"`. The listing and affected checks remain **unknown**. Direct runs were explicitly required by the review brief and provide the local evidence.

No local full suite, `squeal run --all`, build, eval script, benchmark or artificial load was run. No runtime change calls for a benchmark comparison here. No push or runtime change was made, so the floor-version push check does not apply; Node 22 CI remains pending as stated above.

## B: blocking findings

None. Each of the ten sampled non-equivalent order-rule pins failed for its intended assertion under the independently applied mutation below.

## S: should-fix findings

None. No new test sleeps on a real clock or asserts an elapsed-time/load threshold. Waiter calls use `timeoutMs: 0`. The stopped/slow-start cases set mark timestamps and advance an injected clock; their races use deterministic callbacks or a second connection, rather than scheduling delays.

## N: notes and limits of the safety net

### N1, proven: direct SQLite operations have no trace position

File: `test/delivery/trace-store.ts:87` (peer construction), `:93` (repository wrapping); `test/delivery/trace-idle.test.ts:185` (empty trace assertion).

Scenario the trace would miss: move `statesToSeed(store, consumer.worktreeId)` in `registerNow` from after the leaving clear to immediately before `consumers.register`. All six registration trace cases still pass. Duplicate `seedView(store, consumer, rows, at)` immediately after its existing call: all six still pass. Add a second `changeMarker(store)` immediately after `deliverIdle` reads `before`: all five waiter trace cases still pass, including the case described as reading only the change marker.

These are a moved store read, an added store write and an added store read that this safety net does **not** catch. The helper wraps repo objects while sharing the original `Connection`; `statesToSeed`, `seedView`, `relevantStates` and `changeMarker` bypass those objects. The worker discloses this in `tasks/005-131/notes.md`. An empty trace establishes zero repo/injected-clock calls, not the number of SQL reads.

This is a limit of the prescribed repo-call instrumentation, not a surviving sampled non-equivalent order-rule mutation. The state-read move is behaviorally equivalent in today's single transaction, and the duplicate seed leaves the same view. For the next wave, preserve these direct helper calls and their positions by source review. If their access counts/order must also be mechanically enforced, one test-only connection observer or focused helper spy can pin them without changing `src/`.

### N2, proven: only the injected clock is counted

File: `test/delivery/trace-store.ts:115`; exercised by `test/delivery/trace-boundary.test.ts:57`.

Scenario the trace would miss: add `Date.now();` immediately after `const at = now()` in `deliver`. All six boundary trace cases still pass. Adding `now();` at that same position fails the quiet-boundary trace with an extra `"now"`, as required. Thus an extra injected-clock reading is covered; a newly introduced global clock reading is not. This does not make an existing test depend on load, but an extraction that bypasses the injected clock cannot rely on these traces to reject it.

Next-wave action: keep passing the captured `at` through the walks and review for global clocks. A test-only spy around the delivery call can reject unexpected `Date.now` reads if that guarantee needs enforcement.

### N3, proven: comments point to the wrong future behavior-change row

Files: `test/delivery/session-rows-life.test.ts:43` and `:45`; `test/harness/test-command-deny-resume.test.ts:13`.

Failing scenario: a later worker follows these comments and empties `LEFT_AT_END` in 005-135, or changes the deny expectations in 005-135/005-136. That contradicts the current board: 005-135 and 005-136 preserve today's behavior, while 005-138 clears the rows and resets the deny. The comments reproduce stale references in the wave brief; the tests correctly pin today's behavior.

Fix: update only the row references to 005-138 in the next documentation/test-comment change. Keep the current assertions through the restructuring waves.

## Independent mutation evidence

Used a detached scratch worktree at the exact candidate and symlinked this worktree's installed `node_modules`, following the brief. Source edits were made only there and restored between every mutation. Each run was a single file with `timeout 900 node_modules/.bin/vitest run <file> -t '<title selector>'`. The scratch worktree was removed with `git worktree remove --force`, then pruned. No probe or mutation remains in this branch.

Five rules from 005-132:

| Rule | Mutation | File; title selector | Actual failure, exit 1 |
| --- | --- | --- | --- |
| 4B | Move the `atLatest` guard after `startTurn` and `markLeaving`. | `test/delivery/order-rules-tell.test.ts`; `rule 4B:` | `:53`, expected `idle`, received `in-turn`. |
| 7 | Capture the precheck's selection and reuse it inside the transaction instead of re-reading the turn. | `test/delivery/order-rules-tell-waiter.test.ts`; `rule 7:` | `:96`, expected null, received the failure delta after the turn started. |
| 8A | Replace `idle ? null : trustedMark(...)` with `trustedMark(...)`. | `test/delivery/order-rules-tell-waiter.test.ts`; `rule 8A:` | `:134`, expected F1 still owed, received an empty owed set. |
| 47 | Pass `{}` instead of `countsOwed` to `showsOwnCount`. | `test/delivery/order-rules-tell-header.test.ts`; `rule 47:` | `:182`, expected `edits.since` 0, received 1. |
| 79 | Replace the guarded marker choice with `after ?? before`. | `test/delivery/order-rules-tell-waiter.test.ts`; `rule 79:` | `:231`, expected F1's failure next poll, received undefined. |

Five rules from 005-133:

| Rule | Mutation | File; title selector | Actual failure, exit 1 |
| --- | --- | --- | --- |
| 53 | Delete `oweRegistration(store, consumer, owesText ?? null)`. | `test/delivery/order-rules-register.test.ts`; `rule 53` | `:85`, expected `{ primer: true }`, received null. |
| 54 | Delete `forgetStopWait(store, consumer)`. | `test/delivery/order-rules-register.test.ts`; `rule 54` | `:103`, expected false, received true at the same registration clock tick. |
| 59, stopped half | Remove `header.daemon.startStopped === true` from the slow/stopped guard. | `test/delivery/order-rules-register.test.ts`; `stopped start told at registration` | `:144`, expected null, received the repeated stopped-start delta. |
| 61, groups half | Delete the registration's `tellGroupTiers`. | `test/delivery/order-rules-register.test.ts`; `rule 61` | `:194`, expected no changed group, received `["e2e"]`. |
| 76 | Remove `!left(consumer)` from the in-transaction check. | `test/delivery/order-rules-end.test.ts`; `rule 76` | `:52`, expected no dropped consumer, received C1. |

Also independently repeated both 005-131 helper proofs, each against `test/delivery/trace-boundary.test.ts -t 'in a turn with nothing new'`: a second injected `now()` and a second `store.views.list(consumer)` each exit 1 at `:65`, with precisely the additional call in the trace.

The four supplementary probes in N1/N2 each used the same timeout and direct scratch Vitest command, without `-t`: moved SQL read, duplicate seed write, duplicate marker read and extra global clock call all exited 0 with the counts recorded there. Those results are limited to the named trace files, not a claim about an unrun full suite.

## What fits

- The 35 trace cases each assert trace, payload and final meta rows. Repo methods added to existing or new repo objects are wrapped generically. Meta prefixes are sorted longest first; unknown keys keep their literal name. Expected traces/payloads are visible in the test source.
- Read two traces against the source: `trace-register.test.ts:40`, fresh registration without a daemon, matches `registerNow`'s transaction, one clock reading, consumer lookup/register, owed-text/Stop-wait/leaving operations, header/told writes, registration seed and closing operations. Its direct state/view SQL calls are invisible as N1 explains. `trace-boundary.test.ts:57`, quiet in-turn boundary, matches consumer/turn/leaving, one clock reading, state/view planning, liveness/holds/commit/edit reads, touch and commit; it performs no eager live-header repo pass.
- The 21 lifecycle entries agree with the design's **today** row table, including `registered` surviving 12-hour expiry, `registeredLeft` parked separately, and the nine exceptions. The table covers four moments per row, plus its coverage and slot-sweep cases. This is the present behavior, before the design's later clears.
- All six deny cases state today's source behavior. In particular, another session's deny while C1 is ended prunes C1's stale slot, so C1 is denied once again after resuming. Same-id resume without that intervening write, still-registered starts and compaction retain the mark.
- Commit-resume coverage includes checks present, checks absent at resume then added, and a waiting group whose repeated line would be visible.
- The mutation notes contain all 51 tell/wrapper rule numbers and all 28 registration/end numbers. The declared equivalents are documented; the review independently tested ten non-equivalent rules, not all 79.

## Inputs for the next wave

Keep the captured `at`, existing transaction boundaries, short-circuit reads, and per-write `consumers.list` pruning. Registration must read the old consumer/view before replacing them. Delivery must keep the stale-revision gate before any turn/leaving write, re-read waiter state inside its transaction, and record changed header facts after comparing them. The end must park before forgetting/pruning and revalidate removal eligibility inside its transaction. The new tests provide concrete failing pins for those sampled seams.

Preserve trace literals, payloads, life-table results and today's deny behavior through rows 005-134 to 005-137. Review direct SQL helper positions and global clock calls explicitly, because N1/N2 are outside the trace's observation boundary. Row 005-138 owns the visible behavior changes. CI's six Node 22 shards and Squeal's affected results are still unverified as recorded above; this PASS does not supply release evidence.

## Re-review of the CI repair

PASS: B0, S0, no new N findings. Reviewed only repair commit `5f8d1fc6ef8ccd29b654585434e4c38f86a5d546`, whose parent is `2c1ec28982745b148f8f33029149a580e972d8bb`. The earlier review above remains the historical record for `5bee9bffa8`; N1 to N3 remain as written.

The original CI run `46630793700` is now completed with `failure`: Node 22 shard 5/6 failed the stopped-start case at `test/delivery/order-rules-register.test.ts:140`; the other five Node 22 shards, Node 24 and Node 26 succeeded. A run of each new file alone did not expose this shared-module failure in the original review.

**Scope and mechanism, proven.** `git diff 5bee9bffa8 5f8d1fc6ef8ccd29b654585434e4c38f86a5d546 -- test src plugins evals vitest.config.ts` shows exactly one added line, `"test/delivery/order-rules-register.test.ts",` in `MOCKED` at `vitest.config.ts:45`. `git show` of the repair itself shows the same one-line change. No test body, runtime, plugin or eval changed. The `unit` project excludes `MOCKED` and keeps modules between files; `unit-isolated` includes `MOCKED` with isolation enabled by default. This moves the file without dropping it or weakening its assertions. Its `vi.mock` of `daemon/terminate.js` can then replace `lifeOf` even when another file previously loaded the real module in its own graph. The file clears `stoppedPids` and releases its locks after each case.

**Independent red/green evidence.** Installed with `pnpm install --frozen-lockfile` (exit 0; lockfile up to date), and ran the two requested commands sequentially on clean checkouts, Node `v26.13.0`. No source mutation was applied. Both finished before the timeout:

| Commit | Exact command | Actual result |
| --- | --- | --- |
| `2c1ec28982745b148f8f33029149a580e972d8bb` (before repair) | `timeout 900 pnpm exec vitest run --project unit --maxWorkers=1 --no-file-parallelism test/delivery test/presence` | Exit 1; `Test Files 1 failed, 86 passed (87)`; `Tests 1 failed, 794 passed (795)`; 59.84 s. Only rule 59's stopped-start case failed at `:140`: expected `startStopped: true`, absent from the returned header. |
| `5f8d1fc6ef8ccd29b654585434e4c38f86a5d546` (repair) | `timeout 900 pnpm exec vitest run --maxWorkers=1 --no-file-parallelism test/delivery test/presence` | Exit 0; `Test Files 99 passed (99)`; `Tests 1366 passed (1366)`; 138.14 s. This includes the isolated files, including all seven registration-rule cases. |
| Same repaired candidate | `timeout 900 pnpm exec vitest run test/unit-isolation.test.ts` | Exit 0; `Test Files 1 passed (1)`; `Tests 3 passed (3)`. Includes the imported-helper hook census and cleanup across two files sharing one worker. |

On that clean repaired candidate, `pnpm run lint` exited 0 (`Checked 4721 files ... No fixes applied`, the same three warnings and two infos outside this repair); `pnpm run typecheck` exited 0 with no diagnostics. `git status --short` and `git diff --check` were empty. Then returned to this review branch to append this section; only the review file is committed.

**Other new files and the peer store.** Scanned all 16 added test/helper files from the original range for mocks, spies, fake timers, process/global mutations and prototype changes, and read their setup/cleanup paths. Only `order-rules-register.test.ts:31` uses `vi.mock`. No other new unit file changes an imported module export, shared prototype, process environment or working directory. File-local mutable fixtures are reset by their hooks; the harness test belongs to the already isolated harness project. The shared store helpers defer cleanup to `test/unit-cleanup.ts`, whose setup runs before each unit file, rather than relying on an imported helper's first evaluation.

`trace-store.ts:87` constructs a new peer `Store` on the test's own connection. Its assignments replace repo properties on that new peer alone. They do not replace the original store's repos, any `Connection` method or any module-global prototype. The store module's `WeakMap` gains the new peer identity, with no global current store or shared trace array; each call supplies its own trace and per-test connection. I see no dependence here on module state another unit file could have changed. The serial repaired run and the helper-hook census support that conclusion; they do not prove every possible file order.

**Outstanding validation.** `gh run view 46633702410 --json headSha,status,conclusion,jobs` confirms the repaired candidate SHA. At the final CI observation for this re-review, Node 24 succeeded; Node 26 and all six Node 22 shards were still in progress. This PASS is not a full-suite CI pass. A Squeal snapshot of `test/delivery/order-rules-register.test.ts` at the repaired SHA showed a queued old `unit` identity and a never-run `unit-isolated` identity, with a late daemon heartbeat: no affected verdict. The required direct runs above provide the local evidence. No full suite, `squeal run --all`, build or eval script was run.
