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
| 023-104 `status --at` reads the working tree's side from the core's standing | proposed (coordinator ff9429e9, 2026-11-30, from card 3's design, "Not in scope"; may change a word `status --at` prints for the working tree, so the human decides) | `src/cli/status-at-now.ts`, `status-at-after.ts` `nowAfter`, `status-at-report.ts` `stateOf` work out the current side from raw records, apart from `src/core/status/standing.ts`. | Starts with a count of the test files whose current side the two readings word differently; then one reading. |
| 023-105 `status --at --run` reads its commit daemon's rows once | proposed (coordinator ff9429e9, 2026-11-30, from review `reviews/0.1.685.md` B1; changes what the command prints when a row changes during the call, so the human decides) | `src/cli/status-at-commit-rows.ts` reads the daemon's rows before its git read (each file's row and key) and again after it (why a queued file has no result). A row that changes in between gives the earlier key with a later reason, for example "the daemon stored it at key B, not at this call's A" beside a result that exists at B. | One read of the rows per call, after the git read; the file reads at its row's current key; the other-key reason is gone; a count of how often the two reads differed in a dogfood run comes first. |

### Architecture recount of 2026-12-01: pins for the proof's order rules (the human, 2026-12-01, task 8e9f68fe; evidence `specifications/011-core/research/architecture-recount-2026-12-01.md`, "Proof procedure"; design `specifications/023-results-at-commit/research/proof-order-pins.md`; brief `specifications/023-results-at-commit/tasks/wave-48.md`; coordinator 66d49005)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 023-106 pins for two order rules of `squeal proof` | approved (the human, 2026-12-01, task 8e9f68fe: "Build as before"); planned | Tests only: `test/cli/proof-order.test.ts` (new), `test/cli/proof-control.test.ts`. D5.7 (b): the commit daemon is asked for the green side before the red side's checkout; D5.7 (d): the control run comes after the green side. Nothing under `src/` changes. | Each test fails when its line in `prove()` (`src/cli/proof.ts`) is swapped and passes as the code is, on the development Node and on the floor; one real checkout for the first, the three a conditioned proof needs for the second. |
