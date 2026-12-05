# Open rows: Feature 023: results at a commit

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/023-results-at-commit.md`.

## Feature 023: results at a commit

Spec folder `specifications/023-results-at-commit/` (stage: shipped 2026-11-25, the human after round 12: "Ship it"; last code in 0.1.624; open rows proposed; approved 2026-11-16; the human, 2026-11-16: an agent asks Squeal for the results at a commit, the checks with no result there, and has Squeal run those; chose one slice with auto-run, retention stays 7 days). First finding `specifications/018-ci-and-shared-results/research/results-at-commit.md`. Coordinator d36c4d53.

### Later waves (approved 2026-11-16)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 023-27 keep a commit's keys once computed (Q3); directory paths for `squeal run` (Q8) | proposed (later, the human 2026-11-19) | D2 | after 023-24 |
| 023-43 `proof` red sides on per-overlay worktrees, only if 023-40's measurements justify the start cost (D7.6) | proposed | D7 | after 023-42 |

### Card 3: commit side, one reader with two adapters (the human, 2026-11-30, task 8e9f68fe; evidence `specifications/011-core/research/architecture-review-2026-11-30.md`, card 3; design `specifications/023-results-at-commit/research/commit-side.md`; briefs `specifications/023-results-at-commit/tasks/wave-44.md`, `wave-45.md`, `wave-46.md`, `wave-47.md`; coordinator ff9429e9)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 023-105 `status --at --run` reads its commit daemon's rows once | proposed (coordinator ff9429e9, 2026-11-30, from review `reviews/0.1.685.md` B1; changes what the command prints when a row changes during the call, so the human decides) | `src/cli/status-at-commit-rows.ts` reads the daemon's rows before its git read (each file's row and key) and again after it (why a queued file has no result). A row that changes in between gives the earlier key with a later reason, for example "the daemon stored it at key B, not at this call's A" beside a result that exists at B. | One read of the rows per call, after the git read; the file reads at its row's current key; the other-key reason is gone; a count of how often the two reads differed in a dogfood run comes first. |

### Wave 50: proof's green side admits a folder the commit tracks (gh-282, 023-82's evidence; brief `specifications/023-results-at-commit/tasks/wave-50.md`; coordinator f1319906)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 023-108 `squeal proof`'s green side applies the commit daemon's folder rule (023-64) before it asks, so a test that lists a folder the commit tracks gets green evidence at the commit (gh-282) | planned (approved as gh-282 by the human, 2026-12-02, digest `triage/2026-12-02-digest.md` group E; taken by coordinator f1319906, 2026-12-05) | [#282](https://github.com/hearsay-tools/squeal/issues/282), [research/issue-282.md](../../specifications/023-results-at-commit/research/issue-282.md); D4.9, D5.1, D7.6, rows 023-64, 023-70. Cause read in source on 0.1.759: `greenNeeds` (`src/cli/proof-green-steps.ts`) calls `needsOf` with no `listed` rule, so a tracked folder read reads `needs <dir>/`; the commit daemon's own `needs` port passes `listingsHeld`. All six recurrences name folders git tracks (`packages/cezar/src/runners/`, `.ai/scripts/`, and `packages/cezar/scripts/mock-skill-data/`, which squawk tracks with 6 files although the 2026-12-04 report called it ignored). Not in scope: a working-tree result counting at the commit (023-82's ask, which D5.1 refuses), 023-81 (approved, separate), the red side's checkout. | A folder whose names on the commit daemon's disk equal the commit's tracked names is admitted and the daemon is asked; a stored result another tree wrote for that file is not read as green (023-70 `ownOnly`); an extra ignored name in the folder, a missing closure and a late result read as today; the commit side's key, clean-checkout provenance and exit codes unchanged. |
