# Wave 156: superseded revisions demote their covered `recentBy` entries

Use `/worker`. Shape: slice.

## Row 011-496: demote every revision a superseded refinement covers

**Outcome:** When `supersede()` merges queued refinements for rapid edits, applying the merged runner part demotes every covered revision from `entry.recentBy`, so non-kept transitive files move to catch-up instead of running in 4-file edit tiers.

**Spec sections:** `docs/specifications/011-core/spec.md` C4 step 4 (edit cut) and row 011-396 (`superseded.ts`).

**Starting seam:**
1. Add `readonly revision: RevisionNumber` to `RevisionEdit` in `src/core/scheduler/revision.ts`, populated in `editsOf()` (`src/core/scheduler/superseded.ts:87-95`). Update the fallback literal in `isCatchUpPart()` (`src/core/scheduler/refinement.ts:432`) to carry `revision: keyedAt`.
2. In `applyRunnerPart()` (`src/core/scheduler/refinement.ts:380-405`), compute `const covered = part.edits ? part.edits.map((e) => e.revision) : keyedAt === undefined ? [] : [keyedAt];` once (explicit list only; never demote `<= keyedAt`).
3. Demote every revision in `covered` in both the catch-up loop (`refinement.ts:380-383`) and `demote()` (`src/core/scheduler/edit-cut.ts:135-145`). Keep one cut over the union of changes.

**File ownership:** `src/core/scheduler/{revision,superseded,refinement,edit-cut}.ts`, `test/scheduler/superseded.test.ts`, new `test/scheduler/superseded-cut.test.ts`. Leave `src/core/status/`, `src/core/store/`, `src/core/lint/`, `src/core/daemon/`, and `plugins/` untouched.

**Done when (TDD):**
- Failing test first in `test/scheduler/superseded-cut.test.ts` (using `edit-cut-fixture.ts` and the held-runner-part helper from `catch-up-quiet-fixture.ts:36-60`): R1 touches a high-fanout file (~200 transitive tests) while a refinement is held; R2 supersedes it; after apply, far transitive files of R1 (both R1-only and R1 ∩ R2) are catch-up (`isRecent === false`) and run as a backlog tier, not 4-file edit tiers.
- Test that a newer R3 arriving mid-refinement keeps its files `recent` after R1+R2 applies.
- Test that superseded revisions turning out catch-up (keyed paths >= 10 after listing) demote all covered revisions.
- Lint (`pnpm run lint`), typecheck (`pnpm run typecheck`), and touched tests pass (both Node 26 and Node 22.19 floor). Do NOT run `pnpm run build`.
