# Wave 43 review: cand/0.1.750

Verdict: **FAIL**. **B/S/N: 2/0/0**. Both blockers are proven on Node 26.13.0 and Node 22.19.0. No product files were edited.

## Verification

Reviewed `cd5ae7cd258d064a559206b5b3b44fa76b4a4f60..c31ec7a54e844bb98f4d864f97801057e5136109` against `tasks/wave-43.md`, rows `005-159` and `015-130`, and the relevant 005, 015 D8 and 028 D5.3 contracts. Initial commands:

```text
git rev-parse HEAD
c31ec7a54e844bb98f4d864f97801057e5136109
git status --short
(no output)
pnpm install --frozen-lockfile
Lockfile is up to date, resolution step is skipped
Packages: +325
Done in 320ms using pnpm v12.15.0
```

Heavy verification ran on boat.dev sandbox `bx_5paaf8rd`, on a separate checkout with the same HEAD and a clean tracked tree. Frozen install also passed there. The sandbox was created for this review; no existing sandbox was reused. No full suite was requested or run.

| Command | Actual result |
| --- | --- |
| `pnpm run lint` | Exit 0; `Checked 4869 files in 4s. No fixes applied. Found 3 warnings. Found 2 infos.` The diagnostics are outside this range. |
| `pnpm run typecheck` | Exit 0, `tsrs --fast --noEmit`. |
| `pnpm run check:board` | Exit 0; `board: 156 files, 324 open and Triage rows, ok`. |
| `pnpm run check:version cd5ae7cd258d064a559206b5b3b44fa76b4a4f60` | Exit 0; `version bump: 0.1.749 -> 0.1.750, ok`; `adapter version: 1.0.4 -> 1.0.4, ok`. |
| `pnpm run check:private cd5ae7cd258d064a559206b5b3b44fa76b4a4f60` | Exit 0; `private: 1543 added lines in 72 files ... ok`. Warning: `SQUEAL_PRIVATE_DENYLIST is empty; the private denylist rule is skipped`. That rule is unverified locally. |
| `pnpm run build` | Exit 0, TypeScript build and all five harness bundle builds. |
| `git diff --exit-code` after build | Exit 0, no output. |
| `test -z "$(git ls-files --others --exclude-standard plugins/)"` after build and tests | Exit 0; no added plugin files. |
| Session Squeal launcher, `code` on the eight changed implementation files named below | All 597 functions at or below CC 20. `createCoverageWriter` CC 8, `recordedRun` CC 12, `step` CC 9. |

The eight complexity paths were `src/core/code/coverage/{recorded,runtime,writer}.ts`, `src/core/scheduler/{record,record-tier,tiers,scheduler}.ts` and `src/core/daemon/daemon.ts`.

The sandbox's first unqualified private check could not infer a base from its shallow history; the explicit-base command above passed. The first key-format suite could not find a release ancestor, so its 12 tests were skipped under a failed setup. After adding authentic history through `squeal--v0.1.748`, the key-format file passed all 12 tests. Neither setup failure is a candidate finding.

### Targeted tests

With each Node version selected, the command was `pnpm exec vitest run --maxWorkers=2` with these explicit paths:

```text
test/code/coverage/run-recorded.test.ts
test/code/coverage/writer.test.ts
test/code/coverage/writer-busy.test.ts
test/code/coverage/writer-batch.test.ts
test/code/coverage/other-machine-key.test.ts
test/runner-host/remote/remote-key.test.ts
test/code/coverage/children.test.ts
test/version-sensitive.test.ts
test/harness/skill.test.ts
test/harness/shared/skill-pytest.test.ts
test/harness/skill-wait.test.ts
test/harness/skill-no-edit.test.ts
test/harness/antigravity/plugin-schema.test.ts
test/harness/pi/package.test.ts
test/harness/codex/packaging/skill-description.test.ts
test/harness/codex/packaging/runtime.test.ts
test/keys/key-format.test.ts
test/scheduler/slot-records.test.ts
```

- **Node 26.13.0:** the first invocation passed 17 files, 132 tests, with one intentional schema-test skip; the key-format setup failed and skipped its 12 tests. The corrected-history invocation of `test/keys/key-format.test.ts` passed 12/12. Final evidence across the 18 files: **144 passed, 1 intentional skip**.
- **Node 22.19.0:** **18 files passed, 144 tests passed, 1 skipped**, exit 0, 12.52 s.
- The new candidate regression file itself passes its 11 tests on both versions. Those tests do not cover the two failures below.

The direct runs satisfy this review's explicit two-Node gate and add independent probes. Squeal's first path wait timed out before listing. A later broad path wait selected 922 files: 779 current passes and 143 unknown, exit 3. No broad affected-pass claim is made. Finally, using the session's absolute Squeal launcher as `SQUEAL_CLI`:

```text
"$SQUEAL_CLI" status --wait 60000 \
  test/code/coverage/run-recorded.test.ts \
  test/code/coverage/writer.test.ts \
  test/code/coverage/writer-busy.test.ts \
  test/code/coverage/writer-batch.test.ts \
  test/code/coverage/other-machine-key.test.ts \
  test/runner-host/remote/remote-key.test.ts \
  test/code/coverage/children.test.ts \
  test/harness/skill.test.ts \
  test/harness/shared/skill-pytest.test.ts
Revision: 0
Named test files at revision 0: no known failures; 9 test files, each with a current result, after 3.3 s.
Worktree: known failures 0; not current: 161 of 2619 test files (161 unknown).
Nothing left runs by itself; waiting again changes nothing.
```

### Candidate CI and benchmark

At the last CI read on 2026-12-04, approximately 17:55 UTC:

- [CI run 47390433157](https://github.com/hearsay-tools/squeal/actions/runs/47390433157), exact candidate SHA: **in progress**. Node 26 version-sensitive and Node 24 lint/typecheck/version-sensitive jobs passed. All six Node 22 full-suite shards remain in progress. Bundle-version and nightly jobs are skipped. Full-suite evidence is pending, not passed.
- [Private material run 47390433332](https://github.com/hearsay-tools/squeal/actions/runs/47390433332), exact candidate SHA: **success**.
- No paired base/candidate benchmark comparison for `015-130` is present in its board notes or `bench/results/`. Under process step 6c this store/scheduler/daemon change should name that comparison. Performance is **unverified**, not a blocker or a counted finding. No benchmark was run by this reviewer.

### Independent probes

The complete temporary test, config and actual output are preserved in [Wave 43 probe evidence](/p/squeal/tasks/11f025f0-4a16-43c7-a8a4-4f144b2a1a1f/files?artifact=0f1a3a6b-dc0e-46c9-8028-7444d21ab115). They live outside the candidate checkout and are not committed. The worker wrapper delays loading the real built mapper until a release marker; it does not fabricate mapper diagnostics. Other probes use the real SQLite code store and real scheduler fixture.

Command, after selecting each Node: `pnpm exec vitest run --config <external-probe-config>`. **Both versions: 8 tests, 5 passed, 3 failed, exit 1.** Two failures are independent manifestations of B1; the third proves B2. Passing probes establish successful mid-map cancellation, cancellation followed by close, committed callback behavior across an injected rollback for ordinary tiers and backlog slots, and `mainStoreResultAtKey`'s worktree/run/file discrimination.

## Blockers

### B1. Proven: a cached key bypasses ownership verification on retry and at the eventual write

**Location:** `src/core/code/coverage/writer.ts:350`, especially the `job.key === undefined` gate around the new `keyOf` call at line 353; batching and writing at lines 274 and 235.

**Contract:** Wave 43 C1 says a later same-key run must not let earlier coverage overwrite its newer record. It specifically requires, in `place(job, record)`, calling `resultAtKey` when a stored key is known and discarding `"replaced"`. Vision principle 2 forbids old evidence standing for the current result.

**Reproduction A, busy retry:**

1. Hold the real `code.sqlite` write lock from another connection.
2. Tell writer A that run `r1` stored file F at K; enqueue an already-mapped record marked `old.ts`. Its `resultAtKey` returns `"ours"`, caching K.
3. Wait until a real `BEGIN IMMEDIATE` fails on the lock. The job enters the writer's existing busy retry path.
4. Change the ownership callback to report `"replaced"` for `r1`, release the lock, and let writer B store `r2`'s record marked `new.ts` at K. This models another worktree/daemon replacing the shared result and coverage.
5. Allow writer A's retry to complete.

Actual output on both Node versions:

```text
busy retry lookup count 1
record { v: 1, sources: [], unread: [ 'old.ts' ] }
AssertionError: expected [ 'old.ts' ] to deeply equal [ 'new.ts' ]
```

The retried `place` never asks `resultAtKey` again because `job.key` is already set. This directly violates the new handoff contract, despite the old writer already having a key-cache mechanism.

**Reproduction B, ready batch:** No lock is needed. Admit `r1` while it owns K, let it enter its 200 ms batch window, change ownership to `r2`, and close writer B to flush the newer record before writer A flushes. Writer A's subsequent close overwrites `new.ts` with `old.ts`. The store's monotonic recorded time changes from 2000 to 2001, making that stale replacement look newer as well.

**One-worker fix:** Keep result ownership separate from the cached destination key. Revalidate notified jobs on retries and immediately before every actual batch/single-record write, including close flushes. Discard replaced records without notes or drops; handle genuinely missing results through the result-wait path. Preserve the existing fallback key/retry behavior for runs without a handoff. Add deterministic regressions for both sequences using different record contents, not only timestamps. Do not solve this by removing batching or the busy budget.

### B2. Proven: a discarded in-flight map still emits child-drop diagnostics

**Location:** `src/core/code/coverage/writer.ts:365` (new cancellation handling), with `mapping.childDropped` at line 182. The successful mapper path publishes child diagnostics before the new post-map decision can discard its record.

**Contract:** Wave 43 C1 requires an explicit-null run to cancel queued, held, mid-map and late work, with `dropped()` empty and zero notes: “Do not increment `drops` or emit `coverage:no-record`.”

**Reproduction:**

1. Collect a valid parent payload with `children.dir` containing malformed `child.json`.
2. Hold the real mapper worker after it receives the job, while it is in flight.
3. Call `runRecorded(runId, Map([[testFileId(F), null]]))`, as for first-seen or focused work.
4. Release the worker. The real mapper returns its normal child-error diagnostic. Wait for `idle()` and close.

Actual on both Node versions:

```text
dropped(): { child: 1 }
notes: ["coverage: 1 coverage file of a child process was dropped since this daemon started: 1 child ..."]
AssertionError: expected { child: 1 } to deeply equal {}
```

`Drops` publishes that note under `coverage:no-record`. Payload and children cleanup succeeds, and the parent record is discarded, but the cancelled run leaves a permanent daemon note. The candidate's test described as cancellation before mapping does not exercise this in-flight child-diagnostic path.

**One-worker fix:** Associate mapping diagnostics with the active job and suppress or defer them until that job's outcome is accepted. A scheduler-discarded job must publish neither parent nor child drops. Retain child diagnostics for accepted runs, and retain genuine map-error/no-result diagnostics for unnotified or stored runs. Add a real-worker or deterministically deferred-mapper test with a malformed child; assert empty drops, zero note calls, cleanup and resolved `idle()` both with and without close.

## Should-fix

None beyond the two blocker fixes.

## Nits

None.

## What fits

- **P1:** All four skill/report mirrors contain exactly the requested substitutions. Independent comparisons prove unchanged frontmatter, unchanged harness-specific `Under ...` paragraphs and exactly one literal `nodeTest` mention in each skill. `plugins/codex/**` is byte-for-byte unchanged across the range. Tests cover the four harnesses, the pinned description, wait/no-edit rules and runtime packaging.
- **Explicit outcomes:** `recordFile` initializes every entry to null before any early return. Only successful `storeFile` and `storeOtherMachine` paths replace it with `storeKey` or `ownKey`. This covers superseded/gone/withheld/requeue/incomplete/first-seen/environment/no-key and null-key cases without inference.
- **Commit boundary:** `TierRecords.#write` notifies after the outer store transaction returns. An injected `SQLITE_BUSY` after executing the transaction body rolls it back with no callback; retry produces exactly one callback, with the result found at its handed key and its closed run visible to an independent connection. The same probe passes through backlog `SlotRecords`. Their later ledger commit does not undo the already-committed result rows. Focused notification follows `recordFocusedTier`'s committed write.
- **Wiring:** Scheduler options forward the callback through `RecordHost`; the daemon supplies both the handoff and `mainStoreResultAtKey`. Scheduler callback errors route to `onError` rather than ordinary callback throws undoing the committed record.
- **Helper and preservation:** `mainStoreResultAtKey` distinguishes ours/replaced/missing, including foreign worktrees, runs and files, and queries `byKey(key, 0)`. `mainStoreResultKey`'s body is unchanged; both 026-19 regression files pass on both Nodes.
- **Ordinary lifecycle:** Queue and held cancellation, timer wakeup, late `collected` and `recordMapped`, valid mid-map cancellation/close, payload plus children cleanup, fallback/missing no-result diagnostics, bounded 256-run FIFO eviction, first-seen automatic rerun, focused tiers and re-key after storage all have passing targeted evidence. Genuine missing results still drop. Already-replaced ownership is discarded correctly when first inspected. B1 concerns ownership changing after that first inspection; B2 concerns diagnostic publication during cancellation.
- Build, bundle hashes, version bump and complexity limits fit the wave.

## Inputs for the repair wave

One coverage-writer worker can own B1 and B2 together, plus focused regressions in `test/code/coverage/run-recorded.test.ts`. Changes to mapper diagnostic plumbing may be needed for B2. Keep scheduler outcome recording and commit ordering, explicit-null semantics, the 256-run bound, `mainStoreResultKey`, provider version, batch size/window and separate busy/result budgets intact.

Re-review must exercise ownership changing during a batch window and after a busy write, as well as a cancelled mapper returning child diagnostics. Run those on Node 26 and 22.19 with the existing targeted writer, remote-key and harness tests. Refresh bundles and version through the coordinator, retain a clean build, attach or explicitly leave the step-6c benchmark unverified, and read the new exact-candidate CI status. This review does not authorize landing or release.
