# Wave 148: retire deleted and moved tests before reporting regressions (`gh-117`, `gh-348`)

Coordinator `5db11c4b`. Approved by the human 2026-12-02 (`docs/board/approved/gh-117.md`) and 2026-12-03 (task `5db11c4b`, two-slice wave). Two disjoint slices. Neither slice touches `src/core/keys/key-index.ts` or `src/core/scheduler/store-decision.ts`; `KEY_FORMAT_VERSION` must stay unchanged.

## Row 011-485: scheduler, bootstrap and composite deletion retirement (slice 1)

Use `/worker`. Shape: **slice**.

**Outcome.** Deleted or moved test files are retired in `baseline()` (including after `deferredStart()`/`dormantLookup()`), in `dormantLookup()` for covered projects, and across composite/deferred listings, and are never queued, picked, or reported as current `ERR_MODULE_NOT_FOUND` regressions while inventory refresh waits or fails.

**Read.** Spec 011 C2, C4, C5, C6, C14; spec 026 D1.3, D1.4, D28.3; `docs/specifications/011-core/research/issue-117.md` and `issue-348.md`.

**Seams and leads.**
1. `src/core/scheduler/bootstrap.ts:173-180` (`baseline`): `deferredStart()` pre-populated `ledger.files`, so `if (ledger.file(row.testFile)) continue;` skips `ledger.removeFile()` for every deleted file on wake. Instead, retire every file in `ledger.files` and `previousKeys` absent from `listed` where `listsInFull(listed, ref)` holds (ensuring `file.checks` has `known.get(id)` so `sink.retire` clears `known_states`). Also retire absent files in `dormantLookup()` (`bootstrap.ts:371-409`) whose project is in `listing.environments`, without disturbing `026-101`'s `runtimeFiles` adoption logic.
2. `src/core/scheduler/revision.ts`, `ledger.ts`, `tier-pick.ts`, `refinement.ts`: never enqueue or pick a test file whose own path is known absent (`keys.cache.hashOf(ref.path) === null`): dequeue if queued, keep pending retirement (reappearing re-keys and queues normally); in `fetchRunnerPart()` (`refinement.ts:175-179`), pass `(reason, notRun) => failed(failures, null, reason, notRun)` to `tryRunner(..., "testFiles", ...)` and include `retrying` in `lists` so a failed listing or invalidate does not leave deleted files runnable.
3. `src/core/daemon/composite-gate.ts:55-69` & `composite-runner.ts:164-184`: when `shut !== null` in `CompositeGate.testFiles`, report `unlisted: shut` (do not mark a stale cached listing authoritative); in `CompositeRunner.testFiles`, ensure a removed/renamed project of an *open* runner still passes `listsInFull` even when another runner is unlisted.

**Ownership.** Owns `src/core/scheduler/{bootstrap,refinement,revision,tier-pick,tier-plan,ledger,scheduler}.ts`, `src/core/daemon/{composite-gate,composite-runner}.ts`, and their tests. Leave sibling-owned `src/core/runner-host/remote/lane.ts` and `src/runners/vitest/stale.ts` alone; leave `src/core/keys/key-index.ts` and `src/core/scheduler/store-decision.ts` alone.

**Done when.** Tests (TDD: failing first) prove:
- Dormant start (`deferredStart` + `dormantLookup` with prior passing checks) -> branch switch/fast-forward moving test files -> wake -> `baseline()` retires the moved old paths (`known_states`, `test_file_keys`, `ledger.queue`), runs only the new paths, leaves 0 `PASS -> FAIL` transitions, triggers no `interrupt.onRegression`, and reports 0 failures in commit summary.
- Absent test file (`hashOf(ref.path) === null`) is never queued/picked before listing completes or when `testFiles()` fails; if it reappears on disk it runs normally; real load/import errors in existing test files still fail as before.
- Shut runner with cached `testFiles` does not prevent retirement or falsely assert completeness; removed project on an open runner retires its files even alongside an unlisted deferred runner.
- `pnpm exec vitest run test/keys/key-format.test.ts` passes unchanged; lint, typecheck, `squeal status --wait 60000 <changed-paths>`, and targeted `vitest run --maxWorkers=2` pass on Node 26 and Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`). Do not run `pnpm run build` or a full suite. Benchmark cells (step 6c): coordinator evaluates `ref`/`wt-3` pair before review if start/edit paths moved.

## Row 011-486: remote delete invalidation preservation and Vitest stale-glob guard (slice 2)

Use `/worker`. Shape: **slice**.

**Outcome.** Remote-lane invalidation never loses a queued `delete`/`add` to coalescing or a non-host-gone error, and Vitest's `invalidateStructural` never aborts with `ENOENT` before `clearSpecificationsCache()` on deleted files.

**Read.** Spec 011 C14; spec 021 D10; spec 026 D8.3; `docs/specifications/011-core/research/issue-348.md`.

**Seams and leads.**
1. `src/core/runner-host/remote/lane.ts:407-410, 549-566`: in `queue()`, do not let `"change"` or `"touch"` overwrite a pending `"delete"` or `"add"` for the same path (preserve structural kind unless replaced by the opposite structural kind; `"change"` upgrades `"touch"`). In `sendPending()`, if `host.adapter.invalidate(queued)` rejects with a non-host-gone error, restore the failed `queued` entries back into `pending` (merging without clobbering newer entries added while in flight) so deletes are not dropped.
2. `src/runners/vitest/stale.ts:73-77`: `project.matchesTestGlob(p.abs, () => "")` passes a falsy source function, causing Vitest to `readFileSync(p.abs)` and throw `ENOENT` when a project configures `includeSource` and `p` is deleted, aborting before `vitest.clearSpecificationsCache()`. Guard `matchesTestGlob` against read errors on deleted paths (treating an unreadable/missing path safely so `clearSpecificationsCache()` still runs on structural deletes).

**Ownership.** Owns `src/core/runner-host/remote/lane.ts`, `src/runners/vitest/stale.ts`, and their tests (`test/runner-host/remote/`, `test/runners/vitest/`, plus any `test/keys/validity/` case only if required for `adapter:vitest` line coverage; do not bump `VITEST_ADAPTER_VERSION` or `KEY_FORMAT_VERSION`). Leave all Slice 1 scheduler/daemon files alone.

**Done when.** Tests (TDD: failing first) prove:
- Coalescing `delete` followed by `change` or `touch` in `RemoteLane` still sends `kind: "delete"` to the remote host (preserving `clearSpecificationsCache()`), and `delete` followed by `add` sends `"add"`.
- A non-host-gone rejection from `host.adapter.invalidate` in `sendPending` does not drop the queued deletes; the next `invalidate` or planning/run call delivers them.
- `invalidateStructural` on a deleted file in a project with `includeSource` does not throw `ENOENT` and still calls `vitest.clearSpecificationsCache()`.
- `pnpm exec vitest run test/keys/key-format.test.ts` passes unchanged; lint, typecheck, `squeal status --wait 60000 <changed-paths>`, and targeted `vitest run --maxWorkers=2` pass on Node 26 and Node 22.19 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`). Do not run `pnpm run build` or a full suite.
