PASS 9acb42c9f87edfd33d94e2d0ffb962aa68c61611
Merge-only review of the rebuild on 0.1.740: no blocking findings ("Merge review 0.1.741" at the end). Earlier: re-review PASS 7fe4469fb50758c1c1a83a1f3ecdbd94a9004466 with 0 blocking findings; the original review below is retained as history.

# Wave 12 review: repeated daemon work

Original verdict: FAIL c1b0806b10b9829dbf516068e89ee4d73346ca12.
Original counts: 4 proven blockers; 2 proven should-fix items; 1 plausible nit.

## Verification

Candidate `cand/0.1.738`, range `9467c8fac0..c1b0806b10`, rows 025-43,
025-44 and 025-45. `git rev-parse HEAD` returned exactly
`c1b0806b10b9829dbf516068e89ee4d73346ca12`. `git status --short` was empty
before verification and again after removing the throwaway probe. No product
source or committed test was edited. This review file is the only deliverable.

Commands and actual results on the clean candidate:

```text
pnpm install --frozen-lockfile
  Lockfile is up to date; 325 packages added; exit 0 (pnpm 12.15.0).
pnpm run lint
  Checked 4839 files. No fixes applied. 3 warnings, 2 infos; exit 0.
pnpm run typecheck
  tsrs --fast --noEmit; exit 0.

timeout 300 pnpm exec vitest run \
  test/store/repeated-writes.test.ts \
  test/store/import-graph-repeats.test.ts \
  test/keys/observed-hash-memo.test.ts test/keys/key-format.test.ts \
  test/verdict/read-moments.test.ts test/verdict/read-moments-run.test.ts \
  test/verdict/read-moments-all.test.ts \
  test/cli/commit-side-pins-proof-moments.test.ts --maxWorkers=2
  Node 26.13.0: 8 files passed, 55 tests passed; exit 0.

PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 300 pnpm exec vitest run \
  test/store/repeated-writes.test.ts \
  test/store/import-graph-repeats.test.ts \
  test/keys/observed-hash-memo.test.ts test/keys/key-format.test.ts --maxWorkers=2
  Node 22.19.0: 4 files passed, 39 tests passed; exit 0.
```

The task explicitly requests these targeted runs. Squeal's first source-path
wait also left 1,797 selected files unknown, so it did not provide a complete
affected verdict. `squeal checks` reported the default edit-triggered tests;
typecheck and build are outside its coverage. After the probe was removed,
`squeal status --wait 60000` with the eight paths above plus
`test/harness/work-per-call.test.ts` returned:

```text
Revision: 3 · c1b0806b + 3
Named test files at revision 3: no known failures; 9 test files, each with a
current result, after 3.4 s.
Worktree: known failures 0; not current: 1045 of 2601 test files
(105 running, 103 queued, 837 unknown).
```

This is named-path coverage, not a full-suite pass. No local full suite or
`pnpm run build` was run, as instructed.

`test/harness/work-per-call.test.ts` ran on boat.dev sandbox `bx_yzxnhybd`,
Node 26.13.0, using the candidate source tree. SHA-256 verification matched
the local candidate's tracked regular files under `src/`, `test/`, plus
`package.json`, `pnpm-lock.yaml` and `vitest.config.ts`. Command:

```text
timeout 300 pnpm exec vitest run test/harness/work-per-call.test.ts --maxWorkers=2
  1 file passed, 1 test passed; exit 0.
```

The default reporter omitted annotations. A repeat with `--reporter=verbose`
and JUnit output exposed the counts; it also passed. All match the unchanged
base limits, with no request to lower a limit:

| Call | SQL | File calls |
| --- | ---: | ---: |
| session-start | 188 | 29 |
| user-prompt-submit | 117 | 15 |
| pre-tool-use (Edit) | 63 | 12 |
| post-tool-batch (Read) | 120 | 14 |
| stop | 150 | 16 |
| stop-slow | 0 | 5 |
| waiter (-p) | 0 | 4 |
| status | 71 | 20 |
| status --json | 71 | 20 |
| session-end | 79 | 15 |

The test and limits have no diff in this range. These hook paths do not exercise
the daemon's repeated identity, touch and import-walk calls. The table compares
the candidate's measured counts to committed base limits; no independent base
work-count run was performed.

The independent failure probes were moved outside the checkout, then rerun
against the clean candidate with their external Vitest config and the repo's
unit cleanup setup:

```text
timeout 300 pnpm exec vitest run /tmp/squeal-wave12-review-probe/probe.test.ts \
  --root /tmp/squeal-wave12-review-probe \
  --config /tmp/squeal-wave12-review-probe/vitest.config.mjs --maxWorkers=2
  Node 26.13.0: 1 file passed, 9 tests passed; exit 0.
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH <same command>
  Node 22.19.0: 1 file passed, 9 tests passed; exit 0.
```

These probes assert the bad outcomes described below, plus safe failed-COMMIT
and held-savepoint cases. Their pass confirms the reproductions, not product
correctness. They are throwaway files, not part of this commit.

Full-suite evidence is [candidate CI run 46882680715](https://github.com/hearsay-tools/squeal/actions/runs/46882680715),
whose `headSha` matches exactly. At the last query, Node 24 lint/typecheck/
version-sensitive/build verification and Node 26 version-sensitive jobs had
succeeded. Node 22 shards 2, 3, 4 and 5 passed; shards 1 and 6 **failed**.
The full run has completed with conclusion `failure`. Shard 6's job log reports:

```text
Test Files  1 failed | 450 passed | 1 skipped (452)
Tests       7 failed | 3441 passed | 14 skipped (3462)
```

All seven shard 6 failures are compression-count assertions in the new
`test/store/import-graph-repeats.test.ts`, with zero calls observed. S2 below
explains and reproduces this separately from the four product blockers.
Shard 1 failed `test/harness/opencode/idle.test.ts:158`, "deletion spends one
deadline over a delayed ancestry and a stalled end": `bridge.requests()` was
`[]` instead of an end request. It reports 1 failed test, 3,733 passed,
2 expected failures and 16 skipped. Attribution of that failure to this range
is **unverified**; this review makes no new product finding from it.
Known CI failures must be resolved before release; the narrow passes do
not override them.

The step 6c benchmark comparison is **unverified**: the parent reports
`bench/boat-run.sh --ref squeal--v0.1.737 --ref . --cells @contention` running
on boat.dev, with no results path yet. The candidate's row notes contain no
comparison. This does not block this verdict. The 2,700-file import test proves
call counts, not a measured heap size on Squeal's actual suite. No speed-up is
claimed.

## Proven blockers

### B1. P1: a normal prune invalidates committed cached check IDs

**Proven.** `src/core/store/codec.ts:175-176`, with the invalidation premise at
`:149-151`. The brief says: "Nothing a user or agent can observe may change."

The premise that no code deletes `checks` is false. Existing
`src/core/store/prune-unused.ts:72-95` calls `deleteByKey` with `table: "checks"`.
It removes identities after their last references are pruned. A per-connection
memo does not see another connection's prune, or this connection's own prune.

Reproduced with two stores opened on one common directory:

1. A stores a result for check `old`, key `old-key`, `recordedAt=1`. Its
   successful transaction publishes `old -> 1` into A's memo.
2. B runs `prune({ now: 100 * DAY_MS, retentionDays: 7, maxSizeMb: null })`.
   It removes the result and reports `checksRemoved: 1`.
3. B ensures `replacement`. SQLite reuses ID 1.
4. A calls `results.putMany` for `old` under `new-key`. Its memo returns 1.
5. `A.results.byKey("new-key", 0)[0].check` is **replacement**, not `old`.

This changes returned check identity and can attribute a pass or failure to
another check. The base re-inserts/finds the actual identity on every call.

**Worker-sized fix:** restore uncached `ensureCheckId` unless a shared-store
invalidation rule can be proved against every delete and rowid reuse. Clearing
only the pruning connection's memo is insufficient. Add the normal two-store
retention/prune/reuse reproduction above, asserting the result retains `old`.

### B2. P1: managed commit callbacks survive untracked rollbacks

**Proven.** `src/core/store/connection.ts:62-64,81-83` and
`src/core/store/codec.ts:186-188`.

`db.isTransaction` says that some transaction is open; it does not identify
which transaction/savepoint contains the row. The callback stack tracks only
`Connection.transaction` savepoints. This sequence commits a callback for an
insert SQLite already undid:

```text
conn.transaction(() => {
  conn.db.exec("SAVEPOINT raw_sp");
  oldId = ensureCheckId(conn, old, 1);
  conn.db.exec("ROLLBACK TO raw_sp; RELEASE raw_sp");
  replacementId = ensureCheckId(conn, replacement, 2);
});
```

`replacementId === oldId`, and a later `ensureCheckId(conn, old, 3)` incorrectly
returns `replacementId`. The raw savepoint has no callback frame to discard.

Two further reproduced variants, inside the managed outer callback: ensure
`old`, execute raw `ROLLBACK`, execute `BEGIN IMMEDIATE`, ensure `replacement`,
then let the managed COMMIT finish; or replace raw ROLLBACK with a caught
`INSERT OR ROLLBACK` uniqueness failure. Both remove the first row, reuse its ID,
and publish its stale callback when the replacement transaction commits. The
implicit rollback probe used a one-row `INTEGER PRIMARY KEY` table, with a
duplicate insert. No artificial I/O fault was required.

Ordinary managed rollback, managed nested rollback and raw transactions wholly
outside the managed stack are covered by the candidate tests. A real deferred
foreign-key failure at COMMIT correctly discarded callbacks in the review
probe. HoldingConnection's held savepoint rollback was also safe: with no base
callback frame, it never promotes those IDs. Those safe cases do not cover the
mixed managed/raw sequences above.

**Worker-sized fix:** restore uncached identity lookup, jointly with B1, or
validate identity again before publishing/serving any callback-derived ID.
Checking only `isTransaction` or only successful outer COMMIT is insufficient.
Add the three mixed rollback reproductions with expectations for distinct IDs.

### B3. P1: import memo borrows bytes from a different incarnation of its source row

**Proven.** `src/core/store/import-edges.ts:220-236,249`.

The memo proves that the current serialized walk equals a previously serialized
walk. It does not prove that the shared row at `prev.key` still holds those
bytes. The fallback handles an absent row, but accepts a replaced row.

Reproduced:

1. A writes walk X at K inside a transaction. The memo immediately records
   `{ hash: H(X), key: K }`. The transaction rolls back; the memo remains.
2. B commits walk Y at K for the same file.
3. A writes X at K2. Its hash matches the memo. The INSERT SELECT copies Y.
4. K2's blob equals `encodeImports(Y)` and differs from `encodeImports(X)`.

X contained `a.ts -> b.ts` and `b.ts -> []`; Y was the same two FileImports in
reverse order. The serializer preserves that order. Keys cover sorted closure
paths and file bytes, so this needs no hash collision or different source bytes.
The rows legitimately can share K. The probe also confirms K2 receives the
current environment E2 and `recorded_at=3`; those bindings are correct.

Publishing the memo only after commit does not establish permanent source
identity either: an old row can be deleted when no worktree keeps its key and
then recreated by another daemon. The retained DELETE permits that lifecycle.

**Worker-sized fix:** fall back to encoding every missing target row, or retain
the compressed bytes actually hashed under an explicit memory budget instead
of borrowing mutable shared-row bytes. Any database-backed alternative needs
a pin proving the source's content, not merely its existence. Test both
rollback/replacement and committed deletion/recreation. A changed environment
and `recorded_at` must still come from the current write.

### B4. P2: skipping the initial touch changes LRU eviction and returned hits

**Proven.** `src/core/store/repos/results.ts:122-138`.

The repair SELECT detects old replacement timestamps only after the old code's
UPDATE moment. The check is too late when another connection evicts the row
between entry and SELECT. This is a new decision based on database state with
no pin covering the touch/selection order.

Reproduced with the size-cap eviction statement from `prune.ts:293-296`, its
actual `UNPROTECTED` predicate, and its 32-row batch:

1. A stores key K and reads it at `start = 10 * RESULT_TOUCH_INTERVAL_MS`.
   Its memo now knows `last_used_at=start`.
2. B replaces K through `putMany`, setting `last_used_at=1`, and stores 32
   other unprotected rows with `last_used_at=1000`.
3. A calls `byKey(K, start + 1000)`. Immediately before its result SELECT,
   B executes one size-cap eviction batch, ordered by `last_used_at, rowid`.
4. Base: the initial UPDATE refreshes K before B's batch. B removes the 32
   other rows; A returns one hit.
5. Candidate: the memo skips that UPDATE. B removes K plus 31 other rows.
   A's SELECT returns zero rows, so no fallback touch can save the hit.

This leaves less result evidence and changes the return value. It is not just
a harmless timestamp delay. The probe schedules B at a statement boundary;
separate daemon processes can commit in precisely that interval.

A second probe replaces K immediately before SELECT without eviction. Base
leaves the replacement's timestamp at 1; candidate touches it after SELECT to
`start+1000`. Thus even the successful fallback changes stored rows under the
strict byte/row-equivalence criterion.

**Worker-sized fix:** retain the original UPDATE-before-SELECT behavior for
this row. A future skip needs a shared-store validity rule and a pinned test
showing equivalent eviction/lookup ordering, including `putMany` and
`copyNewest` from another connection. Keep the existing exact-hour and +1 ms
tests; they pass but do not cover the interleaving above.

## Should-fix

**S1, proven documentation drift.** `docs/board/active/025-performance.md:19`
still promises skipped `busy_timeout` and equal `test_files` writes; row
025-44's scope still promises skipping the old-row DELETE. The candidate
deliberately keeps all three. Update the row notes/amendment record to name
these decisions and their evidence. This review does not edit the board.

**S2, proven test isolation defect.** `test/store/import-graph-repeats.test.ts:22`
adds `vi.mock("node:zlib")` but the file is absent from `vitest.config.ts`'s
`MOCKED` list. It runs in `unit` with `isolate: false`. Once an earlier file
loads `import-edges.ts`, this file's mock cannot replace the dependency of that
already loaded module. Seven count assertions see zero calls, exactly as CI
shard 6 reports at lines 206, 267, 306, 342, 384, 426 and 543. A standalone pass
does not prove safe execution in the configured shared worker.

An external config that runs this file with `isolate: false` and imports
`src/core/store/import-edges.ts` from a setup module before the file runs
reproduced all seven failures on Node 22.19:

```text
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 300 pnpm exec vitest run \
  test/store/import-graph-repeats.test.ts \
  --config /tmp/squeal-wave12-review-probe/preloaded.config.mjs --maxWorkers=2
  1 file failed; 7 tests failed, 2 passed; exit 1.
  AssertionError: expected "vi.fn()" to be called 1 times, but got 0 times
```

Running just `import-graph.test.ts` and `import-graph-repeats.test.ts` with
`--no-file-parallelism` happened to pass 24 tests; that command does not force
the required load order. The setup preload does. Add the mocked file to the
existing isolated project through `MOCKED`, or remove its dependency mock using
a test strategy compatible with shared modules. Keep the actual count
assertions. Recheck the relevant isolated tests and candidate CI after repair.

## Nits

**N1, plausible estimate error.** `src/core/store/codec.ts:156-157` calls
~6.5 MB a worst case for 65,536 identities. The count cap is real, but each
identity includes variable-length project, path and full test name strings.
Document memory as proportional to retained key lengths, or enforce a byte/
character budget if claiming a byte ceiling. The touched-key and import memos
also cap entries rather than arbitrary input-string bytes. This is not a
missing-bound blocker: all three explicitly state and enforce entry limits.

## What fits

- **025-45 is byte-equivalent.** The memo key is exactly the base's
  `names.sort(compare).join("\0")` SHA-1 input, with the same encoding and
  sort mutation. Project/worktree identity cannot contaminate the module-wide
  cache: neither was an input to the original hash. `Listings.hashOf` retains
  disk-read/index-read ordering. Reusing its computed `diskHash` adds no read.
  The global budget is 1,048,576 UTF-16 code units, not a claim of 1 MiB actual
  heap; 2,048 entries and 16,384 characters per entry also apply. Hits add no
  character charge, clearing resets the counter, oversized entries bypass the
  memo. Candidate tests prove equal/changed outputs and both eviction limits.
- **All memos state bounds.** IDs: 65,536 entries per connection; touches:
  16,384; walks: 8,192. Connection keys are weak. This does not settle their
  invalidation bugs. The walk test's 2,700-file second pass uses zero deflates
  versus 2,700 first-pass deflates; changed walks compress again. IDs on a
  committed hit use zero INSERT/SELECT calls versus one each in the base;
  within-hour unchanged touches use zero UPDATEs versus one in the base.
- **Row 12 DELETE must stay.** The new tests demonstrate actual orphan removal
  when another worktree moved keys and when a worktree was removed, even with
  the caller's key unchanged. Skipping it would change stored rows.
- **Row 13 omission is conservative and correct.** `busy_timeout` is mutable
  in `Connection.#withinSlice`, `HoldingConnection.#begin`, `truncateWal` and
  `setStoreBusyTimeout`. Remembering a previous value does not establish the
  current value. The candidate leaves these paths alone. No independent proof
  of a safe further omission was supplied; dropping the optimization preserves
  today's behavior.
- **Row 14 write must stay.** `updatedBy` governs closure ownership/trust in
  `core/delivery/closure.ts:26-28`, `core/commit-side/daemon-store.ts:92-93` and
  `cli/stored-closures.ts:64,88`. `updatedAt` feeds the stale-reader summary in
  `core/reach/stale.ts:62`. The new two-store test proves both ownership and
  stale timestamps change when the same closure is written by another worktree.
- The existing read-moment tests and key-format alarm are unchanged and pass.
  `KEY_FORMAT_VERSION` remains 21. Their pass does not pin the new shared-row
  assumptions in B2-B4. No new `await` precedes a state read in the source diff.

## Inputs for the repair wave

1. Give one worker ownership of codec/connection identity memo removal or
   repair, with both B1 and B2. Its contract must cover committed prune,
   rollback, raw savepoints, implicit rollback, replacement transactions,
   HoldingConnection and failed COMMIT before any cached ID is returned.
2. Give the import worker B3. Keep the original write transaction and DELETE;
   use the current walk's bytes and the current environment/time. If keeping
   bytes, state and test the memory budget. Commit-only promotion is insufficient.
   Include S2's mock-isolation repair, with ownership of the `MOCKED` list entry.
3. Give the results worker B4. Preserve UPDATE-before-SELECT and the exact
   hour cutoff unless a replacement proves the same two-connection outcomes.
   Include cross-connection `copyNewest` replacement alongside `putMany`.
4. Keep 025-45 and the three justified omissions. Do not lower hook work-count
   limits: this candidate's counts equal them. Add pins specifically for any
   remaining database-dependent skip; the old read-moment pins alone do not
   establish it. Re-run the narrow reproductions and named candidate tests on
   Node 26 and 22.19. CI remains the full-suite source; the benchmark comparison
   and actual-suite memory measurement remain unverified here.

## Re-review

PASS 7fe4469fb50758c1c1a83a1f3ecdbd94a9004466

2026-12-02. Narrow re-review of B1-B4 and S2, after the candidate was rebuilt
from main `b8975524e9` with rows 025-44 and 025-45 only. No blocking finding
remains. This supersedes the original verdict for the repaired candidate.

### Verification at the repaired commit

Fetched `origin cand/0.1.738`, checked out the requested SHA detached, and
confirmed `git rev-parse HEAD` returned exactly
`7fe4469fb50758c1c1a83a1f3ecdbd94a9004466`. The tree was clean throughout
the following checks; probes and their configs lived outside the checkout.
The review append is committed separately on `cez/550e6333-rereview`.

```text
pnpm install --frozen-lockfile
  Lockfile is up to date; exit 0 (pnpm 12.15.0).
pnpm run lint
  Checked 4838 files. No fixes applied. 3 warnings, 2 infos; exit 0.
pnpm run typecheck
  tsrs --fast --noEmit; exit 0.

timeout 300 pnpm exec vitest run \
  test/store/import-graph-repeats.test.ts \
  test/keys/observed-hash-memo.test.ts test/keys/key-format.test.ts \
  test/verdict/read-moments.test.ts test/verdict/read-moments-run.test.ts \
  test/verdict/read-moments-all.test.ts \
  test/cli/commit-side-pins-proof-moments.test.ts --maxWorkers=2
  Node 26.13.0: 7 files passed, 46 tests passed; exit 0.

PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH timeout 300 pnpm exec vitest run \
  test/store/import-graph-repeats.test.ts \
  test/keys/observed-hash-memo.test.ts test/keys/key-format.test.ts --maxWorkers=2
  Node 22.19.0: 3 files passed, 30 tests passed; exit 0.

timeout 300 pnpm exec vitest run /tmp/squeal-wave12-rereview/b3.test.ts \
  --root /tmp/squeal-wave12-rereview \
  --config /tmp/squeal-wave12-rereview/vitest.config.mjs --maxWorkers=2
  Node 26.13.0: 1 file passed, 2 tests passed; exit 0.
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH <same command>
  Node 22.19.0: 1 file passed, 2 tests passed; exit 0.

timeout 300 pnpm exec vitest run \
  /tmp/squeal-wave12-rereview/preload.test.ts \
  test/store/import-graph-repeats.test.ts \
  --config /tmp/squeal-wave12-rereview/preloaded.config.mjs --maxWorkers=2
  Node 26.13.0: 2 files passed, 12 tests passed; exit 0 (verbose reporter).
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH <same command>
  Node 22.19.0: 2 files passed, 12 tests passed; exit 0.
```

The preload config imports the candidate config, asserts that the mocked file
belongs to `unit-isolated`, and retains that project's isolation setting. A
sequencer runs a separate file that imports `import-edges.ts` first, then the
mocked file. The Node 26 verbose output confirms that order. Preloading from
every file's own setup while forcing `isolate: false`, as the original negative
control did, would override the repaired configuration rather than test it.

The Squeal launcher was also read with
`status --wait 60000 test/store/import-graph-repeats.test.ts test/keys/observed-hash-memo.test.ts test/keys/key-format.test.ts`.
The first wait timed out while Vitest's listing was pending. A second returned:

```text
Revision: 10 · 7fe4469f + 1
Named test files at revision 10: no known failures; 3 test files, each with a
current result, after 12.7 s.
Worktree: known failures 0; not current: 1760 of 2600 test files
(4 running, 1756 queued).
```

[CI run 46886687834](https://github.com/hearsay-tools/squeal/actions/runs/46886687834)
has exactly the repaired `headSha`; at the query its Node 22 full-suite shards,
Node 24 verification and Node 26 version-sensitive jobs were in progress.
Full-suite success remains **unverified**. Per the re-review brief, the verdict
does not wait for it. No build, full suite, benchmark or external daemon control
was performed. The benchmark comparison and actual-suite memory measurement
remain **unverified** at this commit and do not block the review.

### Resolution of the original findings

- **B1, B2 and B4 resolved by removal.** `codec.ts`, `connection.ts`,
  `repos/results.ts` and `repos/test-files.ts` are byte-identical to both the
  original base `9467c8fac0` and main base `b8975524e9`. The relevant timeout
  files also match main. No identity memo, commit-callback stack, `onCommit`
  API, touch memo or skipped initial touch remains in `src/`. The source diff
  against main contains only `keys/observed.ts` and `store/import-edges.ts`.
  Thus row 025-43, including the row 13/14 proposals, contributes no product
  change. Its drop and reasons are recorded in the archived board row.
- **B3 resolved by validating the bytes actually inserted.**
  `import-edges.ts:234-264` reads the source blob, checks its SHA-256 against
  `bytesHash`, and passes that validated Uint8Array directly to the target
  VALUES insert. A missing or mismatched source triggers fresh compression.
  It does not validate one row and later copy a different row incarnation.
  The caller's existing transaction remains synchronous; the new source read
  and invalidation cases are pinned by the updated tests.
- **Independent B3 reproductions pass.** First, A writes X at K then rolls
  back; B commits Y at K; A writes X at K2. Second, A commits X at K; B writes
  another key so the normal DELETE removes K, then recreates K with Y; A
  writes X at K2. X and Y use identical files in opposite serialization
  order, with no hash collision. Both now store `encodeImports(X)`, differ
  from `encodeImports(Y)`, and retain the current environment E2 and record
  time 4. These are independent external probes, in addition to the two new
  candidate regressions. The memo remains capped at 8,192 entries per live
  connection, with two digests and a key per file; its comment now states
  variable-string storage without a fixed byte-ceiling claim.
- **S2 resolved.** `vitest.config.ts` adds the mocked file to `MOCKED`,
  excluding it from shared `unit` and selecting it in `unit-isolated`.
  The ordered preload run passes all 11 candidate tests on both Node versions.
- **025-45 unchanged.** `git diff --exit-code c1b0806b10 HEAD -- src/core/keys/observed.ts test/keys/observed-hash-memo.test.ts`
  returns exit 0 with no output. The prior byte-equivalence and module-wide
  character-budget judgment stands. The read-moment pins, hook work-count
  test/limits and `KEY_FORMAT_VERSION = 21` also have no source diff from the
  original base. The read-moment and key-format tests pass above. No new hook
  count measurement is claimed in this narrow re-review.

No fix wave is required for these reviewed mechanisms. Landing/version
bookkeeping and exact-commit CI/release checks remain the coordinator's work.

## Merge review 0.1.741

PASS 9acb42c9f87edfd33d94e2d0ffb962aa68c61611

2026-12-02. Merge only: rows 025-44/025-45, previously passed at
`7fe4469fb5` in review commit `853027a094`, rebuilt on main `88f253b314`
with row 025-42. No proven or plausible merge defect found. This supersedes
the original verdict for this candidate; it does not re-review unrelated main
changes.

### Evidence

Fetched `origin cand/0.1.741`, checked out the requested SHA detached, and
confirmed `git rev-parse HEAD` returned exactly the SHA above. Read all three
requested `import-edges.ts` diffs: `88f253b314..9acb42c9f8`,
`7fe4469fb5..9acb42c9f8`, and `f84e740e39..88f253b314`.
The product tree was clean. The only subsequent test change is the regression
in test-only commit `186db75ec0`; verification below includes that test.
This review file is committed alone after it.

```text
pnpm install --frozen-lockfile
  Lockfile is up to date; exit 0.
pnpm run lint                         # boat.dev, candidate + test-only regression
  Checked 4848 files. No fixes applied. 3 warnings, 2 infos; exit 0.
pnpm run typecheck                    # same boat.dev snapshot
  tsrs --fast --noEmit; exit 0.

timeout 300 pnpm exec vitest run test/store/import-graph-repeats.test.ts \
  test/store/import-graph.test.ts --maxWorkers=2
  Node 26.13.0: 2 files passed, 34 tests passed; exit 0.
PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH <same command>
  Node 22.19.0: 2 files passed, 34 tests passed; exit 0.

timeout 300 pnpm exec vitest run test/harness/work-per-call.test.ts --maxWorkers=2
  boat.dev Node 26.13.0: 1 file passed, 1 test passed; exit 0.
  boat.dev Node 22.19.0: 1 file passed, 1 test passed; exit 0.
```

The first hook runs' default reporter omitted annotations. To distinguish an
unchanged count from a count below the limit, repeated just that file on each
Node version with `--reporter=default --reporter=/tmp/count-reporter.mjs`.
The external reporter prints `onTestCaseAnnotate`; it changes no test or limit.
Both repeats passed and printed exactly these counts, each equal to its limit:

| Call | SQL | File calls |
| --- | ---: | ---: |
| session-start | 188 | 29 |
| user-prompt-submit | 117 | 15 |
| pre-tool-use (Edit) | 63 | 12 |
| post-tool-batch (Read) | 120 | 14 |
| stop | 150 | 16 |
| stop-slow | 0 | 5 |
| waiter (-p) | 0 | 4 |
| status | 71 | 20 |
| status --json | 71 | 20 |
| session-end | 79 | 15 |

Squeal `status --wait 60000 test/store/import-graph-repeats.test.ts test/store/import-graph.test.ts`
reported revision 13, `186db75e + 0`: both named files current, no known
failures. The broader worktree still had 1,653 of 2,597 files not current,
including 12 unknown. This is not a full-suite result.

[CI run 46950767561](https://github.com/hearsay-tools/squeal/actions/runs/46950767561)
has the exact candidate `headSha`; at the final query it was **in progress**.
Full-suite success is **unverified**. No full suite, `pnpm run build`, or
benchmark was run. The hook test builds only its disposable test artifact on
the owned boat sandbox. No daemon outside this worktree or sandbox was
controlled. The sandbox was deleted after collecting results.

### Merge checks

- **(a), cleanup preserved.** `import-edges.ts:389-400` keeps the walk DELETE
  and `pruneClosurePathsAfterWalk` outside the target-row existence condition.
  Both execute after a freshly compressed insertion, a verified-byte copy, or
  a skipped insertion. The closure-path DELETE and all its predicates are
  unchanged from reviewed main `88f253b314`.
- **New regression fills the seam gap.** Existing tests separately exercised
  memo copies and path cleanup. Added "cleans closure paths on an equal-walk
  copy and on an existing-row skip" in `import-graph-repeats.test.ts`.
  It first stores a real walk at K1 and a cache-served path row at K2 for the
  same file. The equal walk at K2 performs zero deflates and removes the path
  row; moving to K3 still copies byte-equal imports with zero deflates.
  It then seeds K4 paths and an older-writer-shaped K4 real walk. The
  row-exists skip still removes the K4 paths row and prunes the old walk.
  Both paths passed on both Node versions.
- **(b), no stale bytes or skipped cleanup.** The inserted target alone is
  remembered, only after INSERT reports a change. The walk DELETE excludes
  that target key; the paths DELETE changes only the separate additive table.
  `insertWalk` is byte-identical to the passed `7fe4469fb5` helper. Its source
  read, SHA-256 validation and materialized-byte insertion remain intact.
- **Accepted memo note.** On an existing-row skip at K4, the memo can retain
  its old K3 source while the walk DELETE removes K3. This was already the
  accepted 025-44 invalidation design, rather than a new merge behavior.
  The added test moves to K5, observes one deflate and verifies exact bytes:
  the source check detects the deleted K3 and recompresses. Per the review
  brief's clarification, this safe retained key is not a blocker.
- **(c), read moments and statement order preserved.** `walkMemoFor` adds no
  database read. Main's `hasPathsTable` remains lazy at the same first use,
  after the walk DELETE. The existing environment writes, target existence
  read, insert, walk DELETE, closure-table read/DELETE, environment pruning,
  then closure-path writes retain their order. The 025-44 source read stays
  between target existence and insertion, exactly where its passed helper
  placed it. No read moves across a transaction or an asynchronous boundary.
- **(d), hook counts unchanged.** All ten measured SQL/file pairs above equal
  the committed limits on both versions. The harness test and its limits
  have no diff against main `88f253b314`.
- `observed.ts` and `observed-hash-memo.test.ts` are byte-identical to
  `7fe4469fb5`; the prior 025-45 judgment stands. No repair is required for
  this merge. Exact-commit CI and landing bookkeeping remain with the
  coordinator.
