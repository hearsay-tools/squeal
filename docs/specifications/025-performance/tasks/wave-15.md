# Wave 15: a daemon restart repeats no work the store already holds (rows 025-49 to 025-51, 025-53)

Findings: `research/restart-profile.md` (read all of it, with `research/probes/restart-profile/raw/`). Spec 025 D13 to D15. Approved by the human 2026-12-11. Rows 025-49, 025-50 and 025-51 run in parallel, one worker each, on disjoint files; 025-53 is one researcher. 025-52 is held (re-measure first).

## For every worker row

- Read `docs/vision.md`, `docs/styleguide.md`, spec 025 D13 to D16 and the findings first. Test first.
- No user-visible change other than speed: same verdicts, same status text, same keys. A skipped walk or write must never let a result read current that a walk or write would have made stale (vision principle 2).
- Name concurrent cases as tests: a hook write or a file edit landing during the start step you change, and the step failing on `database is locked`.
- Do not measure on this host and do not use boat.dev; the coordinator measures the candidate with the restart probe. Count work in tests instead (walks, assemblies, rows written).
- Never `pnpm run build` in your worktree. Verify with `pnpm run lint`, `pnpm run typecheck`, `squeal status --wait 60000 <changed paths>`, and `pnpm exec vitest run test/keys/key-format.test.ts test/version-sensitive.test.ts`. No full suite. Give each direct vitest run a `timeout 600` and kill any you started before finishing.
- If you need a file another row owns, stop and ask the coordinator; do not edit it.
- Final message: commits, tests added, decisions the spec did not settle, any type or store-schema change.

## 025-49 (shape: slice; opus high): a start trusts a list its own walk returned unchanged

Outcome: a no-change restart walks none of the 53 files whose stored list names runtime-only paths, while a list from another worktree or branch is still walked.

- Seam: `src/core/scheduler/proven-walks.ts` (`listTrust`, `unprovenBy`, the `Unproven` type: "the one place a later row narrows"). Read its row 011-487 and 011-489 comments and `specifications/011-core/research/borrowed-closure-list.md` (the false pass of 2026-12-05) before editing.
- Lead: when a walk in this worktree returns a list equal to the stored one, record for this worktree the key, the list's hash and the set of its absent paths (`src/core/store/list-walks.ts` is the nearest record); `listTrust` proves the list when the current key, list hash and absent set all equal a record of this worktree. Where the walk result is stored: `storeClosures`/`resolveClosures` in `src/core/scheduler/revision.ts`.
- Owns: `proven-walks.ts`, `revision.ts`, `src/core/store/list-walks.ts`, a store migration if a table or column is needed, and their tests. Leave `bootstrap.ts`, `ledger.ts`, `keying.ts`, `key-index.ts`, `observed.ts` alone (siblings).
- Done when (tests): another worktree's equal or different list is still walked; creating or deleting one of the absent paths forces a walk; a second no-change start walks none of these files; a store from an earlier release (no record) walks as today.

## 025-50 (shape: slice; opus medium): each closure assembled once per start

Outcome: a dormant start with listing assembles each file's closure once, not three times, and `isObservedToolArtifact` costs little per path.

- Seam: `WorktreeKeys.#assemble` and `#reobserve` in `src/core/scheduler/keying.ts`; `KeyIndex.setClosure` in `src/core/keys/key-index.ts`; `isObservedToolArtifact` in `src/core/keys/observed.ts`.
- Lead: skip `#assemble` for a file whose inputs (its runner paths, the project's environment, the observed set, the runtime files) are the same as at its last assembly; reuse the artifact-filtered path list per input list; test a directory prefix once, not every segment of every path.
- Owns: those three files and their tests. Leave `bootstrap.ts` (025-51 owns it); if the fix needs the call order there, ask the coordinator.
- Done when (tests): keys and closures after a normal start and after a dormant start with listing equal today's for the same store; a changed environment, observed set or runtime file still re-assembles; an assembly counter shows one pass per file on the dormant-listing start.

## 025-51 (shape: slice; opus high): a start writes only what changed

Outcome: a dormant start writes no 48,324-row key clear that the listing undoes, and no start rewrites lookup results that did not change.

- Seam: `deferredStart` and `dormantLookup` in `src/core/scheduler/bootstrap.ts`; `Ledger.commit`, `#refresh`, `commitInSlices` in `src/core/scheduler/ledger.ts`. Read spec 026 D1.2, D1.3, D28.3 and row 026-101 (tentative keys).
- Lead: the rule "no file has a key, so each is unknown" must hold for readers until the listing applies, but need not be written as one row per check; find the smallest record readers already honour (a refined revision, a worktree marker) and skip known-state rows whose value does not change. In the lookup's commit, write a result row only when it differs from the stored state.
- Owns: `bootstrap.ts`, `ledger.ts` and their tests. Leave `proven-walks.ts`, `revision.ts`, `keying.ts`, `key-index.ts`, `observed.ts` alone.
- Done when (tests): a status read after `deferredStart` and before the listing shows no result current; the same when the listing fails or never comes; `deferredStart` on a keyed store writes no unchanged known-state row (row count); a lookup hit on the stored state writes no result row; a change made while no daemon ran still reaches its check; `test/harness/work-per-call.test.ts` still passes.

## 025-53 (shape: research; opus high): the 211 repeated misses

Brief: `research/start-recheck-misses-brief.md`. Use /researcher.

Use /worker.
