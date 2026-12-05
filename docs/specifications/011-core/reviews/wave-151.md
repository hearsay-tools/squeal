# Wave 151: rows 011-489 and 011-490

## Verification

Candidate `cand/011-489-0.1.758`, HEAD exactly `041977d13046d028ff2169fc8da70a0cdac5b086`. Range `dac7bb24d8..041977d130`; the last commit raises the version and rebuilds bundles. The review worktree was clean during candidate checks. Product sources were never edited here. Parent-source substitutions and throwaway probes ran only in a boat.dev sandbox, and were removed afterwards.

Commands and actual results, 2026-12-05:

| Command | Result |
| --- | --- |
| `git rev-parse HEAD`; `git status --short` | Exact candidate above; clean |
| `pnpm install --frozen-lockfile` | Exit 0; lockfile up to date; 325 packages |
| `pnpm run lint` | Exit 0; 4,903 files checked; 3 warnings and 2 infos in unchanged files |
| `pnpm run typecheck` | Exit 0 |
| `timeout 180s pnpm exec vitest run test/scheduler/borrowed-list-moved-key.test.ts test/scheduler/proven-walks-rule.test.ts test/scheduler/borrowed-list-node-test.test.ts test/runners/node-test/graph-imports.test.ts test/runners/node-test/walk-readers.test.ts test/harness/work-per-call.test.ts --maxWorkers=2` | Node 26.13.0: 6 files, 22 tests passed, 13.69 s. Node 22.19.0: 6 files, 22 tests passed, 12.09 s |

An initial sandbox run on Node 24.22.1 also included `test/runners/jest/adapter.test.ts`, `test/runners/jest/graph/graph.test.ts`, `test/version-sensitive.test.ts` and `test/keys/key-format.test.ts`, with the same timeout and worker cap. Nine files passed: 80 tests passed, 12 skipped. The key-format file could not collect because the sandbox copy had no release-tag ancestry: **unverified**, not a candidate defect. Its current Squeal result below and the exact-candidate CI version-sensitive jobs provide that evidence. No `pnpm run build` or local full suite ran. The hook test builds its own disposable fixture bundles as designed.

Squeal commands used `~/.codex/plugins/data/squeal-hearsay/bin/squeal` (session runtime 0.1.757):

- `checks`: default edit-triggered tests, no typecheck/build coverage, `test/e2e/**` excluded.
- `status --wait 60000 src/core/store/list-walks.ts src/core/store/import-edges.ts src/core/scheduler/proven-walks.ts src/runners/node-test/adapter-project.ts`: timed out while the daemon had not listed files. This broad affected result is **unverified**.
- `status --wait 60000 test/scheduler/borrowed-list-moved-key.test.ts test/scheduler/proven-walks-rule.test.ts test/scheduler/borrowed-list-node-test.test.ts test/runners/node-test/graph-imports.test.ts test/runners/node-test/walk-readers.test.ts`: all 5 named files current, no known failures.
- `status --wait 60000 test/keys/key-format.test.ts test/version-sensitive.test.ts test/harness/work-per-call.test.ts`: all 3 named files current, no known failures.
- `status --wait 60000 test/scheduler/borrowed-list.test.ts test/scheduler/borrowed-list-dormant.test.ts test/scheduler/borrowed-list-deferred.test.ts test/scheduler/proven-walks.test.ts test/store/import-graph-repeats.test.ts`: all 5 named files current, no known failures. Worktree-wide, 893 of 2,644 files remained unknown. This is not full-suite evidence.

`gh run list --branch cand/011-489-0.1.758` and `gh run view 47533141130` identify exact-candidate [CI 47533141130](https://github.com/hearsay-tools/squeal/actions/runs/47533141130): Node 24 lint/typecheck/version-sensitive and Node 26 version-sensitive jobs passed; five Node 22 shards passed and shard 1/6 was still in progress at filing. Full-suite CI is **unverified** until complete. Exact-candidate [Private material 47533141131](https://github.com/hearsay-tools/squeal/actions/runs/47533141131) passed.

No paired benchmark at this candidate is recorded. W2 explicitly records none. The earlier `@worktrees` pair in `tasks/011-487/notes.md` measured `e0f560cd07`, not this commit: correctness passed, scores `ref` 93 to 94, `wt-3` 85 to 84, `wt-6` 80 to 80, all noise. It cannot verify this wave's added table reads/writes, retention or graph hashing. Missing candidate performance evidence is **unverified**, nonblocking.

## Verdict: FAIL

Two **proven** blockers, B1 and B2. One **proven** documentation suggestion, N1. No additional hook-work, key-format or node:test walk-content blocker found. CI completion and candidate performance remain unverified.

Inputs: wave 151 briefs; spec 011 C3's two 2026-12-05 paragraphs and C7's new table paragraph; both row notes and their saved probe outputs; prior review `011-487-0.1.756.md`, especially S1. This reviews the delta and the provenance mechanism it introduces. It does not reopen the prior review's settled scheduler-order questions or the documented alias-reverse gap.

Reproduction sources are preserved as Squawk task `3ee2461e-648b-40e4-a2f4-da0b8d5fb6dd`, artifact `a24a755e-619b-4790-949d-8576f98f9c8d`, `wave-151-reproduction.md`. They are disposable tests under `test/scheduler/`, using existing fixture helpers. No live Squawk store was read or written during this review; the row notes' Squawk estimates remain estimates from saved evidence.

## B1. Proven: a walkless rewrite with equal paths keeps another writer's proof

Locations: `src/core/store/list-walks.ts:98`, `src/core/scheduler/revision.ts:418`, `src/core/store/import-edges.ts:235`.

C3 requires: "the writing walk is the walk that wrote the stored list, recorded with it". `storeClosures` replaces every selected `test_files` row, but records provenance only for fetched closures carrying `imports`. It never clears an existing provenance row for a walkless write. The reader accepts that row whenever its path-list hash still matches.

Equal paths do not prove equal resolution roles. An unresolved candidate and a resolved target can occupy exactly the same path list. This needs no hash collision.

The full scheduler probe, `review-equal-list-scheduler.test.ts`, uses real git worktrees, store, scheduler and node:test adapters:

1. Both branches have `nt/test/package.json` with `type: module`, and N imports `./helper.mjs` with a passing fallback when absent. A runs without the helper. The new adapter records its unresolved walk at K0.
2. B adds `helper.mjs` exporting the passing value. Its adapter is wrapped to return exactly the earlier node:test contract, `{ testFile, paths, packages }`, without `imports`. The rest of the scheduler and store are unchanged candidate code. This models an older daemon sharing the store.
3. B runs and writes its resolved list. With the local `package.json`, its assembled list is byte-for-byte identical to A's:

   ```text
   nt/test/helper.mjs
   nt/test/n.test.mjs
   nt/test/package.json
   ```

4. B is the `test_files.updated_by` writer, but `test_file_list_walks.key` is still A's K0. A restarts lookup-only without the helper. It uses A's unresolved walk to prove B's resolved list and walks nothing.

Command: `timeout 90s pnpm exec vitest run test/scheduler/review-equal-list-scheduler.test.ts test/scheduler/review-provenance.test.ts --maxWorkers=2`, Node 26.13.0. Actual scheduler assertion:

```text
B resolved helper absent here; A must walk N:
expected [] to deeply equal [ 'nt/test/n.test.mjs' ]
```

The smaller store/graph probe independently gets `listTrust(...) === null`, where the walkless rewrite must give `NO_WRITER_WALK`. It uses the actual `storeClosures` walkless path. Its final version opens and prepares the older connection's `test_files` insert before the other connection creates the new table. The prepared write continues successfully after that schema change, and still leaves the stale proof. Thus the additive table itself does not stop older writers from opening this hole.

The new-only path has the same gap: `applyRunnerPart` writes closures even when `bindWalks` excludes their changed-meanwhile walks (`refinement.ts:355`); `endRecord` and `unprovenWalks` also call `storeClosures` without fetched walks. An equal-list rewrite leaves the row untouched. The scheduler reproduction above establishes the mixed-version case; the direct probe establishes the current walkless write behavior. Neither probe claims a new false result for its simple fallback fixture. They prove the forbidden borrowed-list acceptance and the writing-walk identity failure.

**One-worker fix:** invalidate provenance whenever `test_files` is replaced or removed, including equal-content writes by older releases. A database-side invalidation attached to those writes can cover older connections; clearing it only in the new `storeClosures` cannot. Restore a proof only with the verified writing walk in the same transaction. Preserve deliberate reuse only when the caller can prove it is reusing that same walk, rather than inferring it from equal path JSON. Add regressions for equal-path candidate/resolved rewrites, a connection opened before table creation, and a current walkless rewrite. Changed-hash tests alone do not cover this.

## B2. Proven: the recorded key can still name a different, first-stored walk

Locations: `src/core/store/import-edges.ts:424` and `:429`, `src/core/store/list-walks.ts:73`.

`writeImportGraph` records the new list's key before checking its walk. If a walk already exists at that key, it skips insertion and never compares its contents to the walk that produced the new list. `insertWalk` also uses `ON CONFLICT DO NOTHING`. The new record therefore asserts an identity the store did not establish.

The probe uses actual node:test graphs and `checkKey`, not invented colliding keys:

1. T contains `await import("./link.mjs")`. `x.mjs` exports 1 and `y.mjs` exports 2. Both x and y are declared inputs, so both enter the assembled list in either graph. The directory has a fixed `package.json`.
2. Build the first graph with `link.mjs -> x.mjs`, then the second with `link.mjs -> y.mjs`. The resolver follows symlinks. The walks differ: T imports x versus y. The assembled closure lists and the bytes at all their paths are equal. `link.mjs` itself is not a listed path in either graph.
3. `checkKey` returns the same key for both closures, `3684c5d4d3f2146e178e2d2c890d1590c54d4e66fea674ca28e889a790a483e4`, under one environment. This equality does not depend on the probe's choice of per-file digest algorithm: the keyed paths and their bytes did not change.
4. Call actual `storeClosures` with the first closure/walk, then with the second closure/walk. The second list record names that same key, but `test_file_imports` still contains the first walk, T to x.
5. Remove y to represent a reader where the second writer's resolved target is absent. `listTrust` approves the list using the retained T-to-x walk: `null`, rather than `resolved-target-absent` or no verified writing walk.

The final probe command, after changing the harness to call `storeClosures` for both writes:

```sh
timeout 90s pnpm exec vitest run test/scheduler/review-provenance.test.ts -t 'a recorded key' --maxWorkers=2
```

Actual: 1 failed, 1 skipped, 1.27 s; `AssertionError: expected null not to be null`. A subsequent combined store-probe run also failed both assertions. The graph and list diagnostics show the first x walk remaining beside the second writer's provenance record.

This finding is about the new provenance record treating a key as an immutable walk identity. It does not ask this wave to repair pre-existing symlink key coverage or prove a new end-to-end false pass. C3 already says that an equal key does not prove which target an import resolved to; this concrete pair confirms why that distinction matters here.

**One-worker fix:** establish that the stored walk at the recorded key equals the writing walk before publishing its provenance. On a conflict with different walk contents, leave the list unproven, or store its actual writing walk under an identity that distinguishes the walks. Do not overwrite the first stored walk to make the new assertion appear true: existing readers use that row at their keys. Test a genuine equal-key/different-walk pair, not only a moved key with distinct walk keys.

## Writers, interleavings and mixed versions

**Proven by source tracing:** searching all `closure_paths` SQL and `testFiles.put` calls finds two production write entrances: `storeClosures` and `transfer-rows.addClosures`, both through `repos/test-files.ts`. Refinement, retry, bootstrap resolution, run-observed growth, proven-miss reuse and cache-served closures all use `storeClosures`. CI/shared-result imports use `addClosures`, which inserts only if there is no existing list and supplies no walk. The cache's `test_file_closure_paths` is a different table, not a writing-walk record.

| Write or interleaving | Assessment at this candidate |
| --- | --- |
| Fresh closure and walk, previously unused key | List and provenance are in one `BEGIN IMMEDIATE` transaction. Safe as a pair. |
| Two new writers A and B write the same file | SQLite serializes their write transactions. The last commit supplies the list and its record. Distinct keys avoid a torn pair; same-key/different-walk writes have B2. |
| Walkless rewrite with different path JSON | Old row remains but the hash rejects it. Safe refusal. |
| Walkless rewrite with equal path JSON | Old row remains and the hash accepts it. B1. |
| Reader gets A's list; B commits a different list before the provenance read | Hash mismatch rejects the pair. Safe refusal. If B commits an equal list with a valid new proof, that proof belongs to the now-current identical list; B1/B2 still apply when it is stale or points at a different walk. |
| Reader gets A's provenance key; B changes the list and prunes A's unheld walk before the walk read | Missing walk gives `NO_WRITER_WALK`. Safe refusal. |
| Reader finishes reading A's walk before B changes/prunes it | The reader has the walk matching the list it read. Subsequent pruning cannot change those decoded bytes. Safe against this prune interleaving. |
| B walks without replacing the shared list | New prune keeps the walk named by the provenance row. The existing test exercises this. |
| Older daemon prunes a walk named only by the new table | It can remove that walk, but the new reader then refuses it. Conservative extra work. |
| Table appears after `listWalkKeys` was constructed without it | That reader stays conservative and returns no walk for the rest of that trust instance. A later instance sees the table. |
| Older daemon replaces an equal list after the table appears | Existing prepared SQL still works; it does not invalidate the new row. B1. No schema-version bump protects against this. |

The old-writer/table-appearance probe uses two connections with a controlled commit order. The transaction and prune assessment above follows the synchronous store code; no stress timing result is claimed.

## Tests and what fits

**S1's original window is repaired for its committed fixture.** Restoring `proven-walks.ts` and its `bootstrap.ts` caller from `9ea4a976a7^`, while retaining the candidate's new write mechanism and committed tests, makes the alias case fail at the intended assertion: zero walks with `K0, pass, current` instead of one walk. The relative control passes. This isolates the old reader behavior without making the new test fail early because its provenance table was never written.

The parent-source check command was `timeout 90s pnpm exec vitest run test/scheduler/borrowed-list-moved-key.test.ts test/scheduler/proven-walks-rule.test.ts --maxWorkers=2`: 3 failed, 11 passed, 5.32 s on Node 26.13.0. The other failures are the rule suite's positive recorded-walk case and its retained-walk trust assertion. No-row and changed-hash cases remain passing controls with the old reader; that is expected. The pruning assertion was not a mutation of the pruner in this run. W1's notes record that separate mutation; this review does not relabel it as independently rerun.

**W2's adapter behavior discriminates.** Restore only `adapter-project.ts` from `129cabd5bd^` and run the node-test scheduler, graph-imports and walk-readers files with `timeout 90s` and `--maxWorkers=2`: 4 failed, 3 passed, 4.88 s. Both scheduler cases walk N again; the complete adapter closure has undefined imports; the reader test finds zero stored walks. Its incomplete-closure control and the two direct graph cases still pass, since this substitution retained the graph implementation. Separately restoring `js-graph/{graph,modules}.ts` and `node-test/graph/index.ts` from that parent makes both direct graph cases fail with `graph.imports is not a function` (2 failed, 2 filtered skips, 479 ms). This proves the new API is required, not the strength of every individual edge assertion under arbitrary mutants. The added Jest assertion is a compatibility control and should pass before the fix too.

**Proven by source and candidate checks:**

- `FileImports.sha1` is the plain sha1 of the bytes read for that cached parse, not a git blob id. It is refreshed with reparsing, retained with that parse on reset, and never enters a key. The store's existing serialization omits it.
- Static and dynamic worktree targets are separated; a target reached both ways is static. Resolved leaf targets remain named by their importers even when no leaf entry is emitted. Absent resolution candidates are not import edges. Complete closures carry walks; computed-import/incomplete closures do not. Jest never calls the new walk API and still returns no imports.
- `readImportGraph`, `newestStoredWalk` and `StoredWalks` now expose node:test edges to impact, named selection and wait promotion. The committed reader test pins equal named file sets, direct-importer promotion gains and the accepted impact text/JSON route changes. `provenWalks` can now reuse a node:test walk, subject to the same list-trust rule. `storedAffected` still requires every listed runner to be Vitest; `ImportRewalk.unwalked` still filters non-Vitest runners. Neither silently starts applying its Vitest-only optimization to node:test.
- The new calls live in scheduler/store writes and start-time trust reads. There is no new hook caller of `storeClosures`, `recordImportGraph` or `listTrust`; `work-per-call.test.ts` passed unchanged on Node 26 and 22.19 with its committed limits.
- Closure path construction, dependency inputs, environment inputs and execution behavior are unchanged by the graph annotation. The key-format alarm is current and passing through Squeal; exact-candidate CI's Node 24 and 26 version-sensitive jobs passed. No evidence requires `KEY_FORMAT_VERSION` or `NODE_TEST_ADAPTER_VERSION` to move for the additive annotation. A repair that changes keyed meaning must reassess that separately.

## Suggestions and nits

N1, **proven**, nonblocking: `src/core/types/runner.ts:62` still lists node:test among runners that give no `RunnerClosure.imports`. Update that comment to describe complete node:test static closures and their incomplete-closure exclusion. No runtime change or new test is needed.

## Inputs for the repair wave

Keep the single C3 trust rule and the existing start/read/await order. Repair provenance at the write boundary, with older writers included. The required order is: replace the shared list and invalidate its previous proof; establish the actual writing walk's identity; record that proof; prune while keeping that exact identity; commit all of it together. A walkless write or differing existing walk must leave no invented proof, even when paths or keys are equal.

Retain W2's complete-closure annotation and the existing no-repeat-start tests. Add B1's equal-list mixed-version case and B2's equal-key/different-walk case to the committed regressions. Confirm current walkless refinement, cache-served lists and imported lists cannot retain a stale proof. Exercise rollback of first table creation and a connection opened before that creation. Keep hook work within the existing counted limits. Continue with targeted checks on Node 26 and 22.19, `--maxWorkers=2` and a timeout; no local full suite is needed.

Performance remains a follow-up evidence item, not a blocker: a paired store/start benchmark can measure the added SQL, hashing and retained-row cost. The previous identical-commit worktree pair cannot measure the divergent-list first-start costs, and the saved Squawk counts are not candidate timings.
