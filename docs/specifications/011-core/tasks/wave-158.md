# Wave 158: a busy store never reads as a runner failure, and keying writes retry

Use `/worker`. Shape: slice.

## Row 011-498: keying and dormant-listing writes retry on a busy store (gh-371 slice 2, dormant-listing-busy-apply)

**Outcome:** A `database is locked` refusal during keying (refinement listing, the woken baseline, the dormant listing's apply) is retried under spec 021 D2 and never recorded as a runner failure, never loses the owed baseline, and never drops a listing that is still current.

**Read:** `docs/specifications/011-core/research/issue-371.md` (the 2026-12-11 addendum, findings 2 and 3), `docs/board/archived/triage.md` rows gh-371 and dormant-listing-busy-apply; spec 011 C4, C9, C15; spec 021 D2; spec 026 D28.1, D28.3.

**Starting seam (leads, not orders):**
1. `src/core/scheduler/omitted-test-files.ts`: `listTestFilesOf` returns `{ listed, omitted }` and writes nothing, as `fetchRunnerRetry` does (`revision.ts`). Callers `refinement.ts` (`fetchRunnerPart`) and `bootstrap.ts` (`baseline`) write `recordOmittedTestFiles` in their retried apply/commit step.
2. `baseline` (`bootstrap.ts`): its store writes before `commitLast` (`takeHeldFiles`, `readEnvironments`' environment and import-graph writes, `resolveClosures`' `trackUntracked`/`storeClosures`, `keys.reconcileRuntime`) retry with `retryWhileBusy` (`src/core/store/busy.ts`; `sliceMs`, `waits`, `stopped`), repeatable the way `applyRefinement` (`refine-apply.ts`) and `WorktreeKeys`' `#observedBefore`/`#unstored`/`#untracked` are. No runner call is made again because a write was refused.
3. `RunnerWakeOpen.#catchUp` (`runner-wake-open.ts`): `baselineOwed` and the owed edits (`forgetOwed`) are given back when `runBaseline` throws or is aborted, without a second baseline running at once and without a closed daemon running one.
4. `DormantListingTask.launch` (`dormant-listing.ts`) and `dormantLookup` (`bootstrap.ts`): an apply refused by a busy store is retried in a fresh lock turn once the store frees, each turn checking `controller.signal.aborted` and `ports.dropped(began)` first, so a listing made stale by a revision move, wake, install or close is dropped, never applied. (Superseded by the repair after review `wave-158.md` B1: the retries run in the same lock turn, after one staleness check at its start.)

**Files owned:** `src/core/scheduler/{omitted-test-files,refinement,refine-apply,bootstrap,dormant-listing,runner-wake-listing,runner-wake-open,scheduler,revision}.ts`, `src/core/keys/keying.ts` only if repeatability needs it, their tests under `test/scheduler/` (new files welcome). Leave alone: `src/cli/hold.ts`, `src/cli/start.ts`, `src/cli/hold-life.ts`, `src/core/scheduler/hold-rows.ts`, `src/core/scheduler/command-hold.ts` (row 011-497, a sibling coordinator's), `src/core/store/`, `src/core/daemon/`, `plugins/`. `recordTier`/`storeResults` already retry (`record.ts` `TierRecords.#landed`): read it, change it only for a proven gap.

**Done when (tests first, each failing before the fix):**
- A busy refusal of the omitted-count write in a refinement listing and in a baseline listing: no runner failure recorded, `ledger.broken` stays false, status never shows `no key, a runner call failed`; the count lands once the store frees.
- A busy refusal at each baseline write named in lead 2 in a woken baseline: the baseline completes once the store frees, files end keyed, the runner is called no more often than without the refusal.
- A woken baseline that still fails (a non-busy error, or a close mid-way): `baselineOwed` and the owed edits stay owed, the next wake runs the baseline; no two baselines overlap.
- A dormant listing whose apply meets a busy store is applied after the store frees, without a code edit; one whose revision moved (or a wake, install or close came) between the refusal and the retry is dropped with `dormant listing dropped:`.
- Concurrent cases (name them as tests): an edit's refinement arriving while a refused baseline or listing apply waits to retry; a close during the retry's backoff.
- `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed paths>`, and the touched tests on the Node 22.19 floor (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH pnpm exec vitest run <tests>`). Bound every direct vitest run with `timeout 900`. Do not run `pnpm run build`, a full suite or `squeal run --all`.
- Final message: the decisions the spec did not settle, any type change, and which retry boundary each write landed in.

**Benchmark (step 6c):** `@contention` paired with the base release, run by the coordinator before review.
