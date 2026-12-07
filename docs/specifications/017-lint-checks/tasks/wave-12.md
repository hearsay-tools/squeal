# Wave 12: sliced pruning for `lint.sqlite`

Use `/worker`. Shape: slice.

## Row 017-42: prune dead worktrees, expired results, and orphan checks in `lint.sqlite`

**Outcome:** Add a sliced hourly pruner for `lint.sqlite` mirroring `src/core/code/store/{prune,prune-main}.ts` so dead worktrees, expired unreferenced lint results, and orphan checks are deleted in small write slices and pages are reclaimed via `incremental_vacuum`.

**Spec sections:** `docs/specifications/017-lint-checks/spec.md` D6, D8; `docs/specifications/021-remote-store-and-execution/spec.md` D3.

**Starting seam:**
1. In `src/core/lint/store/open.ts`, add an additive index step (mirroring `src/core/code/store/open.ts:90-115`) creating `views_by_check ON views (check_id)` on creating open without bumping `LINT_SCHEMA_VERSION`. Do NOT add `results_by_used_at` or `transitions_by_at`.
2. Add `src/core/lint/store/prune.ts` and `src/core/lint/store/prune-main.ts` reusing `DELETE_BATCH`, `VACUUM_PAGES`, `deleteByKey`, `hasIndexes`, `worktreeIdsOf`, and `vacuum` (`src/core/store/prune-*.ts`). Guard check-orphan deletion on `views_by_check` existing (`hasIndexes`).
   - Open with `{ create: false }`; skip cleanly when no `lint.sqlite` exists.
   - Rules: delete `states`, `transitions`, `views`, and worktree-scoped `meta` (`lint-*:<id>`, `oxlint.cache:<root>`) for dead worktrees not in `main.worktrees.list()`; delete `views` for unregistered consumers; delete `results` with `used_at < cutoff` not referenced by any live worktree's `states.judged_key`; delete orphan `checks`; finish with sliced `incremental_vacuum`.
3. In `src/core/daemon/lifecycle.ts` (`:519-528`), chain lint prune after code prune, gated on `turn.claimed` as its own `pruning.run(...)` call (separate from the main store's `storeFault` handler).

**File ownership:** new `src/core/lint/store/{prune,prune-main}.ts`, `src/core/lint/store/{schema,open,store,types}.ts`, `src/core/daemon/lifecycle.ts`, new `test/lint/prune.test.ts`. Leave `src/core/scheduler/`, `src/core/status/`, `src/core/store/`, and `plugins/` untouched.

**Done when (TDD):**
- `test/lint/prune.test.ts` covers: dead worktrees (`states`, `transitions`, `views`, `meta`), unregistered consumers, expired vs live-`judged_key`-protected `results`, orphan `checks`, missing-index safety on an older `lint.sqlite`, `incremental_vacuum` reclaiming pages, and a "two at once" race where a lint write lands for a worktree the prune just read as dead (recheck under lock prevents wiping live data).
- Lint (`pnpm run lint`), typecheck (`pnpm run typecheck`), and touched tests pass (both Node 26 and Node 22.19 floor). Do NOT run `pnpm run build`.
