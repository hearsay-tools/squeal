# Wave 152 review: FAIL

Candidate `cand/0.1.762`, exact commit `8f1d8f12ddd312d345ee60952f82eac134fa0705`.
Range `d4cd05dc70..8f1d8f12dd`; rows 011-491 and 011-492, gh-353. Reviewed 2026-12-06.

## Verification

Commands ran at the exact candidate on a clean tracked tree. The build left that tree clean. No product file was edited for this review. The only committed change is this report.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD`; `git status --short` | `8f1d8f12ddd312d345ee60952f82eac134fa0705`; empty status |
| `timeout 120s pnpm install --frozen-lockfile` | Exit 0. Lockfile up to date; resolution skipped. pnpm 12.15.0. |
| `timeout 120s pnpm run lint` | Exit 0. Checked 4914 files; no fixes; 3 warnings, 2 infos in unchanged files. |
| `timeout 120s pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit`. |
| `timeout 120s pnpm run build` | Exit 0, including all five plugin builds. No tracked drift. |
| `timeout 120s pnpm exec vitest run test/scheduler/dormant-remote.test.ts test/scheduler/catch-up-order.test.ts test/scheduler/queue.test.ts test/cli/status-wait-direct-promote.test.ts --maxWorkers=2` | Node 26: 4 files, 50 tests passed, 8.25 s. |
| `timeout 120s pnpm exec vitest run test/scheduler/dormant-moved-files.test.ts test/scheduler/dormant-listing-wake.test.ts test/scheduler/handover-queued.test.ts test/scheduler/listed-before-recheck-handover.test.ts test/scheduler/catch-up-claims.test.ts test/scheduler/catch-up-turn.test.ts --maxWorkers=2` | Node 26: 6 files, 19 tests passed, 10.25 s. |
| `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 120s pnpm exec vitest run test/scheduler/dormant-remote.test.ts test/scheduler/catch-up-order.test.ts test/scheduler/queue.test.ts test/cli/status-wait-direct-promote.test.ts --maxWorkers=2` | Node 22.19: 4 files, 50 tests passed, 8.41 s. SQLite experimental warnings only. |
| `timeout 90s pnpm exec vitest run --config /tmp/squeal-wave152-review-ko8uPQ/vitest.config.mts /tmp/squeal-wave152-review-ko8uPQ/lifecycle.test.ts` | External focused probe: 2 failed, 3 passed, 3.88 s. The two failures prove B1 and B2 below. The temporary file/config were removed before committing. Reproduction recipes and assertions are preserved below. |

The task explicitly requested targeted manual runs. Squeal's broad affected result also remained incomplete, so those runs supplied narrow independent evidence. No local full suite was run or requested.

**Affected results.** Used the session's absolute Squeal launcher (`~/.codex/plugins/data/squeal-hearsay/bin/squeal`). `squeal checks` listed the default edit-triggered test check, 2653 files, and said typecheck/build/e2e were outside its coverage. Two reads of `squeal status --wait 60000 src/core/scheduler/ledger.ts src/core/scheduler/bootstrap.ts src/core/scheduler/queue.ts src/cli/wait/named.ts src/cli/wait/promotion.ts` timed out at revision 33, both exit 3. The second returned 193 current selected files and 1376 selected pending, with worktree known failures 0 and 1 unknown file. This is **unverified** affected coverage, not a pass and not a wave finding. A subsequent six-test-path wait initially timed out with 2 current and 4 pending; a repeat returned exit 0 after 2.4 s: `Named test files at revision 33: no known failures; 6 test files, each with a current result`. That reading still reported 1350 of 2653 worktree files not current (4 running, 1345 queued, 1 unknown), so it does not establish a broader pass.

**CI.** `gh run list --commit 8f1d8f12ddd312d345ee60952f82eac134fa0705 --json databaseId,name,status,conclusion,url` and `gh run view 47585661552 --json status,conclusion,jobs` read the exact candidate. [Private material, 47585661592](https://github.com/hearsay-tools/squeal/actions/runs/47585661592) passed. [CI, 47585661552](https://github.com/hearsay-tools/squeal/actions/runs/47585661552) was still in progress at the last inspection: Node 26 version-sensitive and Node 24 lint/typecheck/version-sensitive passed; all six Node 22 shards were running. Full-suite CI is **unverified**, not a blocker in this review and not release evidence.

**Benchmark.** No wave-152 `@scheduler` comparison of base release 0.1.761 against this candidate was found in the row notes, task brief or benchmark trend. This comparison is **unverified**. Process step 6c and row 011-492 ask for it before review; its absence is recorded without making a correctness finding or release gate of it.

## Verdict

**FAIL: 2 proven blockers, 1 proven should-fix, 1 proven nit.** No plausible race is treated as blocking. B2 is a gap in the newly amended ordering contract at its bootstrap seam; the old contract did not require direct/transitive classes within catch-up.

## Blockers

### B1, proven: preserving the predecessor's key presents an old failure as current during dormancy

**Location:** `src/core/scheduler/ledger.ts:312` and `:808`; called by `src/core/scheduler/bootstrap.ts:348`. The resulting status follows the existing rule in `src/core/state/derive.ts:69` and the refresh at `ledger.ts:878`.

The new map copies the whole pending predecessor row, including its non-null key. Every dirty write substitutes that row for the unkeyed live file. The same transaction refreshes known states against this predecessor key. A stored result at that key is consequently classified `current`, even though this daemon has computed no current key and the source bytes have changed.

**Contract:** vision principle 2, "An old result never gets to pose as the current truth"; 011 C4, "current ... when its key equals the key computed for that check at that revision." A dormant start has read no environment. Its predecessor-work obligation must survive without certifying that old key as this daemon's current input state. The new C4 paragraph at `spec.md:166` requires preservation of the obligation, but its literal old-row representation is insufficient to maintain that honesty rule.

**Reproduction, using `test/scheduler/dormant-fixture.ts`:**

1. `keyedBefore({ failing: [A] })` runs the two-file fixture and closes its scheduler. Keep A's row pending with `store.testFileKeys.upsertMany([{ ...row, pending: "queued" }])`. This models an interrupted same-key rerun of an existing failure; a queued row need not imply that no result exists at its key.
2. Append a line to `src/core.ts` and commit it while no daemon runs. The result at A's predecessor key no longer describes the source on disk.
3. `await dormantSide({ repo, unbound: true })` starts a successor whose wake cannot bind a pool. No runner call runs. Read `buildSnapshot(store, repo.main, Date.now())`.
4. Assert `snapshot.knownFailureCounts.current === 0`.

Actual probe output:

```text
dormant: true
A row: key=<predecessor key>, revision=0, pending=queued
A known state: outcome=fail, validity=current
knownFailureCounts: { current: 1, pending: 0, stale: 0 }
testFileCounts: { current: 0, pending: 1, stale: 0, unknown: 1 }
AssertionError: expected 1 to be 0
```

The queued-file count does not qualify the failure's `current` validity. The false currency lasts as long as no wake succeeds, including indefinitely, and the same issue applies to old passing check states. Merely writing `running` as `queued` prevents a false claim but does not prevent this result-certification error.

**One-worker repair:** separate persisted work owed from the row that certifies current inputs, or explicitly qualify preserved rows throughout validity reads. Preserve the file identity and handover revision/move information across repeated dormant starts; do not make results current against a key this start has not established. At wake, key the listed files, take a result at the actual current key if present, queue only owed misses under lookup-only, then retire the preservation record. Add the above status regression for both an old pass and an old failure, including a second unwoken restart and an edit during dormancy. Keep the existing wake/clean-stop tests.

### B2, proven: bootstrap does not supply the direct-reader classes the new catch-up sort needs

**Location:** the new ordering boundary at `src/core/scheduler/queue.ts:639` / `:674`; its bootstrap caller at `src/core/scheduler/bootstrap.ts:254`, `:274`, and `:322`. `src/core/scheduler/handover.ts:27` returns group membership but no direct-reader set.

The new sorter correctly distinguishes `Priority.direct` from `Priority.transitive`. A successor's baseline starts `reach.direct` empty, however. `handover` restores only first/catch-up membership. `reachOf` does not ask for direct-reader classification when `holds` or `large` is true. Thus a handed-over catch-up, and a large revision processed at baseline, can enqueue every previously run nonfailing reader as transitive. The new queue rule cannot distinguish them.

**Contract:** amended 011 C4 step 4, "the files the revision edited and the direct importers of a changed path as one class, then transitively affected files"; C4/C9 handover orders predecessor work by the revisions whose re-key moves remain open. The new rule applies to catch-up after restart as well as catch-up refined during a live session. This is a missing part of the wave's new policy, not a request to change the old policy further.

**Named interleaving tested:** `catch-up revision -> queued/held tier -> predecessor stops -> successor baseline -> backlog selection`.

**Reproduction, using `catch-up-fixture.ts`:**

1. `sources(12)`; six files `test/d0.test.ts` through `d5`, each `ms: 5000`, directly import the first six sources. Six files `test/t0.test.ts` through `t5`, each `ms: 100`, have empty `imports` and reach the other six sources through `through`.
2. Start and settle `catchUpSide(repo, repo.main, { files, hostSlots: 4, backlogTierSize: 4, clock: "virtual", policy: RUN_MISSING })` so all twelve have prior durations/results.
3. Hold the runner, `await first.edit("watch", ...paths)`, then `await first.scheduler.close({ cancel: true })`. Commit those source bytes. This leaves an actual recorded catch-up revision and its pending rows, not hand-seeded priorities.
4. Start a successor with the same options but default lookup-only policy. `await next.quiet()`; flatten `next.runner.runs` to file names.

Actual versus required:

```text
actual:   t0 t1 t2 t3 t4 t5 d0 d1 d2 d3 d4 d5
required: d0 d1 d2 d3 d4 d5 t0 t1 t2 t3 t4 t5
```

The probe exercises actual backlog selection. The new live-edit regression passes because live refinement supplies the direct set; it does not cover this seam.

**One-worker repair:** reconstruct edited/direct class information for the owed catch-up revisions during baseline/handover, using the runner's graph and existing observed-direct rules. Carry it into the `priorityOf` call before enqueueing. Keep classification separate from permission to queue: asking the graph must not turn unrelated lookup-only misses into work. Cover both a handed-over catch-up and a large live revision accumulated while a remote was dormant. Retain failing-first, unknown-duration placement, the four-tier turn, the quiet wait and 011-22 done-when 7.

## Should-fix

### S1, proven: the new dormant-handover test does not run under lookup-only

**Location:** `test/scheduler/dormant-remote.test.ts:95`, `:305`, `:312`; `test/scheduler/group-lanes-fixture.ts:95`.

The helper spreads `groupPolicy`, which spreads `RUN_MISSING`. The new assertion says "under lookup-only", but both wake files are owed and the actual policy also queues every other miss. The test would pass if the handover were lost and a run-missing baseline simply ran everything. This weakens its promised regression evidence without proving an additional product defect.

**Repair:** override the baseline to lookup-only in this case, and add an unowed file whose key also changes. Assert only the predecessor's owed misses run. The review's explicit lookup-only probe passed with A owed and B unowed, both sources changed while dormant: A ran once at a new key and became current; B did not run and stayed noncurrent. Preserve that assertion in the repository test instead of relying on the comment.

## Nits

### N1, proven: the board still describes the pre-implementation state and a different class split

**Location:** `docs/board/active/011-core.md:116` and `:117`.

Both rows still say planned. Row 011-492's scope says separate edited and direct classes, whereas the approved brief, amendment and implementation combine them to preserve 011-22 done-when 7. Coordinator follow-up: record the candidate/review state and the combined class when folding this review. This reviewer changed no board file.

## What fits

- **Proven:** pending identities survive repeated unwoken starts; predecessor `running` rows become `queued`. The added test covers a wake refused for lack of a pool, stop, another start, and successful wake. A clean stop with no pending rows still produces no wake and no runner call.
- **Proven, focused probe:** under explicit lookup-only, an owed A whose source changes during dormancy runs at its new key, while unowed B's changed source stays noncurrent without a run. Releasing preserved rows after handover and before the final baseline commit does not lose A's obligation in this sequence.
- **Proven, focused probe:** delete owed A while the remote remains dormant; close; wake with a runner listing only B. A is retired, no A run starts, and no unrelated B run starts. `removeFile` also deletes its preserved map entry. Existing dormant-moved-files and listing-wake tests passed for moves/listing retirement.
- **Proven, concurrent probe:** `other worktree starts an environment-key run and holds it -> main dormant start preserves its own pending rows -> main restarts and wakes -> other tier completes`. The other worktree's running rows remained unchanged; main's kept running row became queued; main started no duplicate run while the claim was live and adopted the other result after completion. The normal catch-up claims test also passed. Two production daemons cannot own the same worktree simultaneously: `daemon/lock.ts` holds the per-worktree SQLite singleton lock for process lifetime. No same-worktree fake-scheduler overlap is claimed as a production race.
- **Proven by source and regression:** `currentIds` consumes the `reading` made at `named.ts:126` and used by `countsOf` for that poll's wait decision. It does not make another state read to spend the cap. `classOf` is the verdict's shared classification rule. The 60-direct-reader, 55-current, 5-queued case promotes all five. At a poll that ends, snapshot answers use that transaction's snapshot reads; no promotion is sent then.
- **Proven:** `catchUpClass` correctly combines edited/direct, preserves failing first, then transitive, then never-run. Unknown durations stay last inside each catch-up class, including edited. First-group class ordering and promotion order are unchanged. `tier-pick.ts:100` consumes `view.ordered`, so supplied classes survive backlog selection. The live direct/transitive regression, four-edit-tier turn, promotion-to-first-group and 011-22 done-when 7 tests all passed. B2 concerns missing bootstrap classes, not this sort.
- **Proven by source:** when a wake never succeeds, the pending preservation is not released by a timer or clean close; another start can still discover it. The daemon cannot run without a bound runner. B1 describes the status error during this interval; queue persistence itself works.

## Inputs for the repair wave

1. Fix B1's persisted obligation/validity boundary first. Keep startup detection, handover revision ranges and running-to-queued conversion working across two or more unwoken restarts. Add snapshot/header assertions, not only row or runner assertions.
2. Fix B2 at the bootstrap classification boundary. Supply classes before `priorityOf`/enqueue and keep the queue's combined edited/direct class. Restore no unrelated lookup-only work. Make the stopped-predecessor interleaving a regression test alongside the existing live-edit test.
3. Fold S1 into those tests. Keep explicit timeouts, small fixture grants and explicit test paths. No full-suite checkpoint is required for the repair review. No quiet-wait or source-path-wait policy expansion is authorized here.
4. Record the missing `@scheduler` comparison when available. Candidate full-suite CI remained pending at this review's last read; obtain exact-release passing CI before a release, independently of these narrow checks.
