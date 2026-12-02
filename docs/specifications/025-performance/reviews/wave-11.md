FAIL d93bbe9768b3e4220d656808ce2bd155b52e8d44

1 proven blocker; 0 should-fix findings; 0 nits. Row 025-42, candidate `cand/0.1.739`, range `5106b1d1fc..d93bbe9768`. Reviewed 2026-12-02 with `/reviewer`. Only this findings file is committed.

## Verification

The checkout started at exactly `d93bbe9768b3e4220d656808ce2bd155b52e8d44`. `git status --short` was empty before the checks and again before writing this report. No product file was edited. No build or local full suite was run, as the task explicitly required. No external daemon was controlled.

| Command | Actual result |
| --- | --- |
| `git rev-parse HEAD` | `d93bbe9768b3e4220d656808ce2bd155b52e8d44` |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages installed; pnpm 12.15.0. |
| `pnpm run lint` | Exit 0; `Checked 4838 files in 1837ms. No fixes applied. Found 3 warnings. Found 2 infos.` Diagnostics concern unchanged files. |
| `pnpm run typecheck` | Exit 0; `tsrs --fast --noEmit`, no diagnostics. |
| Node 26.13.0 targeted command below | Exit 0; `Test Files 9 passed (9)`, `Tests 46 passed (46)`, 12.31 s. |
| Same targeted command with `PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH` | Exit 0; `Test Files 9 passed (9)`, `Tests 46 passed (46)`, 12.98 s; SQLite experimental warnings only. |
| Clean-tree external selection probe below | Exit 0; `Test Files 1 passed (1)`, `Tests 1 passed (1)`, 2.79 s. Its assertions prove the regression, rather than expecting the desired behavior. |

Targeted command, required by the task, run on the clean exact candidate on both Node versions:

```sh
timeout 300 pnpm exec vitest run \
  test/daemon/composite-gate-closures.test.ts \
  test/scheduler/deferred-closure-cache-walks.test.ts \
  test/scheduler/import-rewalk.test.ts \
  test/harness/work-per-call.test.ts \
  test/verdict/read-moments.test.ts \
  test/verdict/read-moments-run.test.ts \
  test/verdict/read-moments-all.test.ts \
  test/keys/key-format.test.ts \
  test/version-sensitive.test.ts --maxWorkers=2
```

Squeal was inspected through `~/.codex/plugins/data/squeal-hearsay/bin/squeal checks` and `status --wait 60000`. The first source-path wait timed out before listing; the next source-path wait reported 279 current passes and 396 unknown among at least 675 selected test files. Those broad affected results remain incomplete, not a suite pass. After the throwaway probe was removed, the explicit three changed test paths returned:

```text
Revision: 4 · d93bbe97 + 4
Selected: test/daemon/composite-gate-closures.test.ts, test/scheduler/deferred-closure-cache-walks.test.ts, test/scheduler/import-rewalk.test.ts
Named test files at revision 4: no known failures; 3 test files, each with a current result, after 9.0 s.
Worktree: known failures 0; not current: 1003 of 2600 test files (211 queued, 792 unknown)
```

The revision increments came from creating, correcting and removing a throwaway test, not candidate code edits. Early probe attempts did not establish the scenario: the peer initially reused a result without writing its closure, then an intermediate peer edit accidentally supplied a real K2 walk. The final probe touches the peer twice before its start, so it never supplies K2. Its final evidence was rerun from `/tmp` after `git status --short` was empty. These exploratory failures are not candidate failures.

CI command: `gh run view 46886281585 --json headSha,status,conclusion,jobs`. Last observed at 13:07 UTC: exact candidate SHA; Node 26 version-sensitive and Node 24 lint/typecheck/version-sensitive/build jobs successful; Node 22 shards 4/6 and 6/6 successful; the other four Node 22 full-suite shards still in progress. Full-suite evidence is **unverified/pending**. CI supplies that coverage; this review did not repeat it locally. Node 24's successful job includes build and bundle-drift checks.

The row's paired step-6c benchmark and candidate post-edit heap measurement are **unverified/pending**, not findings. No candidate comparison is committed here. The coordinator confirmed both are running on boat.dev: `bench/boat-run.sh --ref squeal--v0.1.737 --ref . --cells @scheduler`, and release versus candidate heap measurement on one sandbox. `research/daemon-alloc.md` sections 2.5 and 3 supply prototype evidence only: four lean pairs lower settled heap from 464–467 MB to 242–246 MB, main-thread CPU by 3–11%, with lower ending RSS. That is not verification of this exact build. Add the candidate comparison and heap evidence to the row before landing.

## Blocking findings

### B1 · proven · a peer closure write makes source selection lose A while Vitest is shut

Changed boundary: `src/core/daemon/composite-gate.ts:102`. Downstream reader: `src/cli/named-selection.ts:130`–135, with closure trust in `src/cli/stored-closures.ts:94`–97 and the key-specific fallback in `src/cli/stored-walks.ts:74`.

**Contract:** the review criterion says “a reader that gets less than today” blocks outside the approved change. The coordinator clarified during review that the human approved both the absent K2 walk and temporary direct-importer promotion loss, but only “provided A is still SELECTED ... and only its promotion order changes”. A case where A drops out of selection is explicitly a blocker. This case does so.

**Failure scenario:**

1. Use `afterShutEdit()` from the candidate's `test/scheduler/deferred-closure-cache-walks.test.ts`. Main's deferred Vitest cached A while open, then shut. Editing `src/core.ts` moves A to K2. Main still selects A and the node:test file D from that source. Lean leaves no A walk at K2.
2. Start a second scheduler in the fixture's linked worktree. Before starting it, touch `src/core.ts` twice, so its key Kp differs from K2 and it never visits K2. Its real scheduler writes the shared `test_files` row for A, with `updatedBy` naming the peer. Keep main's runner shut and main's key K2.
3. Read `selectNamedFiles(mainStore, mainId, mainRoot, mainRoot, [CORE])` without daemon-provided readers. The peer's closure is rejected because Kp differs from K2. Main has no K2 walk to supply the alternate evidence. The result is **`[D]`**, losing **A** itself.
4. On that same store, insert only the pre-lean K2 walk: the cached K1 import bytes and environment, at A/K2. Selection becomes **`[D, A]`**. This row is exactly what the pre-lean characterization in commit `fdf81539f5` proves is written. A registered main worktree holding K2 keeps it from walk pruning.
5. Delete that comparison row, open Vitest through `requestGroup("unit")`, and let it settle. Selection becomes **`[D, A]`** again. The loss is temporary, but it is selection loss, not merely promotion order.

The reader is used by `cli/wait/named.ts:119` and `cli/wait/snapshot.ts:118`. A live sync's supplied readers protect that path; unsupported/unavailable sync and snapshot fallback use the store reader above. This review proves the changed selection, not a new false-pass verdict from a shipped CLI process.

**Discriminating proof:** copied the candidate test's helpers up to its `describe` into `/tmp/squeal-wave11-selection-review.test.ts`, with imports resolved to the unchanged candidate. A temporary config imports the candidate Vitest config and replaces its project list/include with that single external test, preserving the fixed version define. Run:

```sh
timeout 300 pnpm exec vitest run /tmp/squeal-wave11-selection-review.test.ts \
  --config /tmp/squeal-wave11-selection-review.config.mts --maxWorkers=2
```

The exact test body to reproduce using those existing helpers is:

```ts
const { repo, side, k1, k1Bytes, k2 } = await afterShutEdit();
const selected = () => selectNamedFiles(
  side.store, side.worktreeId, repo.main, repo.main, [CORE],
).files.map(r => r.path).sort();
expect(selected()).toEqual([D, A].sort());
const conn = connectionOf(side.store);
const first = conn.get(
  "SELECT environment FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
  "", A, k1,
);
expect(first).not.toBeNull();
const peerRunner = new CatchUpRunner(VITEST_FILES);
const peer = catchUpSide(repo, repo.other, {
  files: VITEST_FILES,
  hostSlots: 4,
  policy: { ...DEFAULT_POLICY, ...RUN_MISSING },
  wrapRunner: () => createCompositeRunner([
    member(peerRunner, "vitest", new Map(), { files: VITEST_FILES }),
  ]),
});
peer.touch(CORE);
peer.touch(CORE);
await peer.scheduler.start();
await peer.quiet();
expect(keyOf(peer.store, peer.worktreeId, A)).not.toBe(k2);
expect(side.store.testFiles.get(REF_A)?.updatedBy).toBe(peer.worktreeId);
expect(walkBytes(side.store, REF_A, k2)).toBeNull();
expect(selected()).toEqual([D]);
conn.run(
  "INSERT INTO test_file_imports(project, path, key, environment, imports, recorded_at) VALUES (?, ?, ?, ?, ?, ?)",
  "", A, k2, first!.environment, k1Bytes, Date.now(),
);
expect(selected()).toEqual([D, A].sort());
conn.run(
  "DELETE FROM test_file_imports WHERE project = ? AND path = ? AND key = ?",
  "", A, k2,
);
await side.scheduler.requestGroup("unit");
await side.quiet();
expect(selected()).toEqual([D, A].sort());
```

**One-worker repair:** preserve worktree-specific closure-path evidence for named selection across another worktree's shared closure write, without presenting the pre-edit import walk as proven at K2. Add this peer-writer case to the existing deferred-cache tests. Do not repair it by restoring the cached imports at K2, by trusting a different-key peer's closure, or by waking a deferred runner for a snapshot: those violate the approved fix or existing contracts. If that requires ownership beyond this row, stop the landing and scope the repair with the coordinator.

## Should-fix and nits

None separate from B1. The unchanged spec/status header is not re-prosecuted here. The board records the human's K2 approval, which governs the older brief's blanket “nothing observable changes” sentence.

## What fits and reader audit

The full fresh closure is still returned to the open caller. The cached copy keeps `testFile`, `paths`, `packages` and `globs`; the no-import case keeps its identity. There is no new await, gate-state read or store read between the runner answer and `closures.set`. The new `imports` property read is the synchronous projection itself, not another scheduler/gate snapshot.

| Reader or consumer | What it reads and result |
| --- | --- |
| `CompositeGate` | `#of` initializes the map; open `closure` sets it; shut `closure` alone gets a cached closure. Environment/listing caches and invalidation bookkeeping are separate. No iterator, serialization, cache clear or other import reader. |
| `composite-runner.ts:162` and daemon wrappers | Forward the owning member's closure; no import read. |
| `scheduler/runner-work.ts` | Fetches closures for re-walk and passes them with `changedMeanwhile` to the apply callback. No closure import read. |
| `scheduler/import-rewalk.ts:108` | Tests `imports === undefined`, so skips the cached closure. The first key's stored bytes remain unchanged. The new same-key test also preserves direct/transitive `graphAffected` selection. |
| `scheduler/refinement.ts`, `edit-cut.ts` | Fetch/pass closures, apply `setClosure`, and read `testFile`/`paths` for selection and freshness. Storage delegates to `storeClosures` below. |
| `scheduler/keying.ts` | Already retains `Omit<RunnerClosure, "imports">`. Keys use paths, package identities, globs and observed/declared inputs, not closure imports. The new cache type matches it. |
| `scheduler/fresh-walks.ts` | Closure freshness uses test path and closure paths. Its import read concerns **environment** imports, which this row does not strip. |
| `revision.ts` `resolveClosures`, `fetchRunnerRetry`, `storeRunnerRetry`, `storeClosures` | Preserve keying, listing and stored closure paths. They also forward fetched closures to `recordImportGraph`. That function is a second relevant import reader, at `store/import-edges.ts:112`: it skips absent imports. The approved K2 change reaches both refinement and outage-retry storage here, not only `ImportRewalk.apply`. |
| `scheduler/outage-recovery.ts` | Fetch/key/store runner retry while intentionally waking no deferred runner. The new end-to-end scheduler case covers its cache-served K2 write suppression. No independent import read. |
| `scheduler/bootstrap.ts`, `proven-walks.ts` | Bootstrap keys stored paths; unresolved/unproven files ask the runner through revision helpers. A stored walk at a key is evidence to skip a fresh resolution. Absence of the incorrectly stamped K2 walk forces the fresh startup resolution in the approved wrong-pass fix. |
| `code/gate/*`, `ci/reuse.ts` | Evidence, prerun and part reuse consume closure paths; `FileReuse.closure` passes through the object. No consumer reads its imports. |
| Remote lanes and runner-host wrappers | Planning forwards closures from local/remote adapters; `lane.ts` run proof maps closures to paths. The outer composite gates member planning. No additional closure-import consumer was found. Protocol shape and remote wake decisions are unchanged. |
| `reach/*` | Reads the stored graph, not the cached `RunnerClosure`. The missing current-key row falls back to K1 and adds one stale walk; graph bytes remain the old walk until an open fetch. This and temporary direct-promotion loss are approved. |
| `stored-affected.ts` | Reads stored walks at the previous key. Same-key byte/selection pins pass. Missing K2 forces runner fallback rather than trusting stale imports; mixed node:test/Vitest already falls back. No fresh imports are lost from an open fetch. |
| CLI `StoredWalks`, named selection and promotion | Reads at the current key. Direct promotion loss is approved after the coordinator's clarification. Named selection is unchanged while the shared closure is main's, as the candidate test shows; a different-key peer writer breaks that fallback, B1. |

A repository-wide search of `RunnerClosure` consumers found no further closure-import read beyond the projection helpers, `ImportRewalk.apply` and `recordImportGraph`. Stored-walk readers still matter even though they never receive a `RunnerClosure` directly.

**Meanwhile pins:** the named concurrent-fetch test keeps last-completion-wins; the invalidation test runs invalidation after resolving the adapter's promise but before the awaiting continuation, and keeps the answer cached; the shutting test keeps V1 while V2 is in flight, then permits V2's original in-flight completion to overwrite it even though the runner shut. No new gate read changes those moments. The unchanged work-per-call and all three read-moments test files pass on both Node versions. Key-format and version-sensitive checks pass.

**Cache bounds, unchanged:** one `WeakMap` member entry per adapter object, one inner `Map` entry per `testFileId` (`project + NUL + path`) ever fetched for that member. Re-fetching the same id replaces its value. There is no count/byte/TTL cap and no eviction on invalidation, listing removal or project recreation. A retired adapter's cache can be collected once that adapter is no longer reachable; the whole cache also ends with its composite/daemon. Removing imports lowers entry weight but does not bound cardinality. The research's closure counts are not a new entry-per-edit policy.

**Test quality and proof limit:** the two restart scenarios in `deferred-closure-cache-walks.test.ts` exercise real scheduler bootstrap, revision processing and persistence with stand-in runners. They assert a fresh startup walk, a changed key, no runner `affected` fallback on the next edit, and A rerunning to a current failure. The pre-lean characterization commit `fdf81539f5` asserts zero startup walks, an unchanged key and a current pass after the same stand-in's graph changes. Together with `proven-walks.ts` this establishes the scheduler defect and the approved correction. It is not a shipped-daemon/live-Vitest reproduction: the harness supplies the post-edit graph and failure outcome. The candidate's “selection does not depend on K2” test compares the already-missing K2 with a deletion of that missing row; it does not prove all current-key readers are equivalent. B1's peer comparison supplies the missing discriminating case.

No new or modified test contains `vi.mock`; these daemon/scheduler tests run in the isolated project. The previously observed missing-`MOCKED` failure is not introduced here. Generated CLI bundles contain the same cache projection and the version change; CI's successful Node 24 job supplies bundle-drift verification without a prohibited local build.

## Inputs for the repair and next review

Keep the no-K2-write behavior and both restart regression tests. Preserve cached paths/packages/globs, one fresh caller's full imports, same-key walk bytes, every existing gate read moment, and the absence of an added yield before the cache write. Preserve source selection both with and without synced daemon readers when a peer writes a different-key closure, while leaving approved promotion deferral and stale reach reporting intact. Verify restoration on an explicit runner open.

The repair should own its new selection evidence and its reader together, add the peer-writer fixture above, and run the same targeted Node 26/22.19 checks. No full local suite is needed. The next review must cover B1, the repair delta, candidate full-suite CI, and the still-pending boat.dev benchmark/heap results. No other speculative correctness blocker was found.
