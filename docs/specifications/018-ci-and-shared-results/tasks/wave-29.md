# Wave 29: make `readImportsOf()` fast without changing the status contract

Use `/worker`. Shape: slice.

## Row 018-83: batch SQL filtering, O(1) identity lookup, and memoization in `readImportsOf()`

**Outcome:** Eliminate quadratic JS loops, per-import table-existence checks, unfiltered full-table reads, and repeated environment/result queries in `readImportsOf()` while keeping the exact `StatusSnapshot` output and the zero-import 71-statement budget unchanged.

**Spec sections:** `docs/specifications/018-ci-and-shared-results/spec.md` D5, D11, D19; `docs/specifications/025-performance/spec.md` D11.

**Starting seam:**
1. In `src/core/store/imports.ts`, add batch readers (leaving all existing exported reader signatures untouched so frozen fixture `test/status/fixtures/imports-0.1.753.ts` keeps working):
   - Check import table existence once per status read instead of per import.
   - Load `import_files`, `import_exported_files`, and `import_identities` rows filtered in SQL to this worktree's listed `(project, path)` pairs (e.g. joining `test_file_keys WHERE worktree_id = ?`), preserving lowest-slot ordering for identities.
2. In `src/core/status/imports.ts`:
   - Replace `further.find((f) => f.key === key && testFileId(f) === testFileId(stored))` (`imports.ts:198`) with a per-import `Map` keyed by `${testFileId}\0${key}` (keeping lowest-slot precedence on duplicates).
   - Pass the `local` environments already read in `hereOf()` into `environmentOf()` instead of calling `worktreeEnvironments(store, worktreeId)` per import.
   - Memoize `readEnvironment(store, hash)` and `here.stored(importId, key)` across imports within one `readImportsOf()` call.

**File ownership:** `src/core/status/imports.ts`, `src/core/store/imports.ts`, and tests under `test/status/` and `test/store/`. Leave `src/core/status/snapshot.ts`, `src/core/scheduler/`, `src/core/lint/`, `src/core/store/prune*.ts`, and `plugins/` untouched.

**Done when (TDD):**
- Tests pin: identical `ImportStatus[]` output vs existing behavior (including lowest-slot identity precedence, missing optional tables, and frozen fixture `test/status/fixtures/imports-0.1.753.ts`), zero-import SQL budget (`test/harness/work-per-call.test.ts` stays <= 71 statements), and a multi-hundred-import store test asserting low statement count and fast read.
- Lint (`pnpm run lint`), typecheck (`pnpm run typecheck`), and touched tests pass (both Node 26 and Node 22.19 floor). Do NOT run `pnpm run build`.
