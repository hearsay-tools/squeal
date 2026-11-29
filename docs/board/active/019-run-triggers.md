# Open rows: Feature 019: run triggers

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/019-run-triggers.md`.

## Feature 019: run triggers

Spec `specifications/019-run-triggers/` (stage: shipped in 0.1.402, 2026-11-04; coordinator 14c91259; open: 019-32, 019-44). The human, 2026-11-02: research a per-runner choice between running after each edit and at Stop only (slow tests included), a configurable checkpoint at commit, and a longer Stop wait that could require every slow test (`stop.requireSlowSuite` with `stop.slowWaitMs` already covers part of it).

### Wave 5: what the dogfood found (briefs `specifications/019-run-triggers/tasks/wave-5.md`; `lessons.md` Round 1 P1 to P7; defaults taken: P2 (a), P5 (a))

| Task | Status | Scope | Done when |
|---|---|---|---|
| 019-32 `merge-hold.test.ts` on the current Codex runtime: "Squeal saw your edit" right after "validation on hold" | proposed (found by 019-31, 2026-11-04; review 0.1.400 reproduced it on 0.1.399 too: pre-existing, not caused by spec 019) | 1 failure in 14 runs on the release runtime, 8 of 8 on the seed 0.1.368 (`tasks/019-31/notes.md`): the step after the hold said "Squeal saw your edit ... results arrive with later tool calls", which contradicts the hold. The seed had hidden it; owner likely 015 (merge hold) or 011 (delivery). | Reproduced or explained; owner named. |

### Wave 8: dogfood Round 3 (the human, 2026-11-04: "Round 3 first"; brief `specifications/019-run-triggers/tasks/wave-8.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 019-44 the first commit on a new store re-keys every lint file (P13) | proposed (Round 3, 2026-11-04) | `lessons.md` Round 3 P13: cezarion's lint config inputs are known only after the first run, so the first commit re-keys 2,283 files (about 10 s). A second commit did not repeat it; a daemon restart not tested. | The first commit's lint result arrives without a full re-key. |

### Wave 9: lint groups at `pause` and `stop` (the human, 2026-11-05: "Fix: Yes, build and release"; brief `specifications/019-run-triggers/tasks/wave-9.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 019-48 light mode: a group's catch-up waits for a later moment | parked (the human, 2026-11-05, after 019-46: catch-up at pause or Stop saves at most 0.8% of squeal and 1.0% of cezar, since a Stop already precedes 99% and 76% of catch-up seconds; `research/load-split.md` 4b) | The human's "light" mode: after an edit, a group runs its edit work (edited tests, namesakes, direct importers, 011 C4 step 4) at once and its catch-up (transitive importers) at a moment it names (`pause`, `stop`, `commit`, `manual`), not after 120 s quiet. Catch-up is never dropped: 11 of 75 first new failures came from it (`011-core/research/edit-cut.md`). Design from 019-46's numbers. | Spec 019 amended and approved by the human; rows for the slices. |
| 019-50 a check group runs at several moments, such as after each edit and at Stop | proposed (the human, 2026-11-06, task 54167838: "Add a row to allow multiple checkpoints for each type"; human decision needed) | Today a group has one `at` (D1), and Stop waits only for a group whose `at` is `stop` (`stopRequires: group.at === "stop"`, `src/core/daemon/check-groups.ts:115`). So a project cannot have unit tests after each edit and also make Stop wait for them; only the default `slow` group can, through `stop.requireSlowSuite` with `slow.trigger: "continuous"` (D2). The human wanted exactly that for cezarion's unit tests and node:test on 2026-11-06 and kept them at `edit` instead (cezarion PR hearsay-tools/cezarion#2808). Let `at` take a list of moments for test and lint groups, for example `"at": ["edit", "stop"]` or `["pause", "commit"]`: the group runs at each, and Stop waits for it when the list holds `stop`. Decide: `manual` with another moment (refuse, since every group runs on request); `after` and `quietMs` across moments; what Stop queues for an `edit` and `stop` group under `lookup-only` (D4 step 1 queues every file not current, misses included); how the primer, `status` and the commit report name a group with several moments (D6). Coordinate with 019-49, which rewrites the same D6 texts. | Spec 019 D1, D4 and D6 amended and approved by the human; loader, scheduler, Stop and text tests for a group with several moments in Vitest, node:test and lint; the skill's `policy.md` in every plugin. |
