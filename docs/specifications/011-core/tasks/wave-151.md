# Wave 151: the start trust rule's writer walk and node:test lists (rows 011-489, 011-490)

Coordinator `ac734b45`. Approved by the human 2026-12-05 (task `ac734b45`: "Research and fix"). Both rows follow row 011-487 (released 0.1.757): spec 011 C3, paragraph "Amended 2026-12-05 ... row 011-487"; `research/borrowed-closure-list.md`; `tasks/011-487/notes.md`; `reviews/011-487-0.1.756.md` (S1). Two disjoint slices; each reproduces first and stops to message the coordinator if the reproduction fails or a choice outside its brief appears.

## W1: row 011-489, the writing walk must be the one that wrote the list

Use `/worker`. Shape: **slice** (reproduce, then fix).

**Outcome.** `listTrust` takes a stored walk as the list's writer only when that walk produced the stored list; otherwise `NO_WRITER_WALK` (walk at a lookup-only start, unknown until the wake when dormant).

**Seam.** `src/core/scheduler/proven-walks.ts` (`listTrust`, `writerKey`, `unprovenBy`). The window (review S1): B walks `src/x.js` and writes its list, then deletes `src/x.js`; `src/core/scheduler/batch.ts` re-keys content and commits before runner refinement, so B's current key can return to K0, whose unresolved walk A still holds, while the shared list still names `src/x.js`. Stall B before refinement, then start A with `src/x.ts`.

**Lead.** A walk matches a list when every listed path that is not a resolution candidate of the walk, a declared input, an observed entry or the snapshot path is a file the walk walked or resolved. Choose the simplest check that holds; no key-format or schema change without asking.

**Ownership.** `proven-walks.ts`, `test/scheduler/proven-walks-rule.test.ts`, `test/scheduler/borrowed-list*.test.ts` (add cases; keep existing ones). Leave `src/runners/**` to W2.

**Done when.** A test of the stalled sequence fails on main and passes with the fix, or the notes show the window cannot open and why (then a test pins that). Existing borrowed-list and proven-walks tests pass. Lint, typecheck, `squeal status --wait 60000 <changed paths>`, touched tests on Node 22.19.

## W2: row 011-490, node:test lists provable without a walk at every start

Use `/worker`. Shape: **slice** (survey, then fix).

**Outcome.** A lookup-only start of a worktree whose own node:test lists name an absent candidate walks no node:test file; a borrowed node:test list naming an absent resolved target is still refused.

**Seam.** How the node:test runner builds a closure (`src/runners/node-test/`), and where Vitest's walk is stored (`src/core/scheduler/revision.ts` `recordImportGraph`, `src/core/store/import-edges.ts`, `test_file_imports`). Lead: the node:test runner records its walk in `test_file_imports` as Vitest does, so `listTrust` reads it unchanged. If that is not possible, message the coordinator with the option you would take before writing product code; do not edit `proven-walks.ts` without that.

**Ownership.** `src/runners/node-test/**`, the store write path for the walk if needed, their tests, `test/scheduler/borrowed-list-node-test.test.ts`. Leave `proven-walks.ts` to W1.

**Done when.** The case in `borrowed-list-node-test.test.ts` still refuses the borrowed list; a new case shows a second lookup-only start with the worktree's own list walks no node:test file (fails on main). Report the before/after node:test walks per start on Squawk, read-only (`specifications/011-core/tasks/011-487/squawk-hits.ts` is the method). Lint, typecheck, Squeal status, Node 22.19.

Both: no `pnpm run build`, no full suite, vitest runs with `--maxWorkers=2` and a timeout; notes in `specifications/011-core/tasks/<row>/notes.md`. Benchmark: none expected beyond the start cells already measured; name any you think moved.
