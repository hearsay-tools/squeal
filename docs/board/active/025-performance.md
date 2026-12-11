# Open rows: Feature 025: performance

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/025-performance.md`.

## Feature 025: performance

Spec folder `specifications/025-performance/` (stage: reopened 2026-12-11 for Wave 15; Waves 1 to 14 shipped, their rows in `archived/025-performance.md`). Coordinator `8cbd81f3` (Wave 15).

### Wave 15: a daemon restart repeats no work the store already holds (findings `specifications/025-performance/research/restart-profile.md`; rows drafted by task 70bcd4e5 and decided by the human 2026-12-11; spec D13 to D16; brief `specifications/025-performance/tasks/wave-15.md`; coordinator `8cbd81f3`)

| Task | Status | Scope | Done when |
|---|---|---|---|

### Wave 17: the start costs Wave 15 left (re-measurement `specifications/025-performance/research/restart-profile-after.md`, research `research/start-recheck-misses.md`; decided by the human 2026-12-11; spec D21 to D24; brief `specifications/025-performance/tasks/wave-17.md`; coordinator `8cbd81f3`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 025-58 a stored list that names a directory the stat cache has not listed yet can still be proven by this worktree's own walk | rebuild: on row 025-65's delete rule, released in 0.1.796 (a touched entry or a moved directory identity deletes the records naming the directory; the before/after rule removed); brief `tasks/025-58-rebuild.md`; was: held: waits for row 025-65, then rebuilt on its change-time rule (the human 2026-12-11: "Folder fix: Rebuild on the new rule"); was: held: repair 2 review FAIL (reviews/025-58-r2.md B1: equal before and after views certify a walk that read an intermediate state); decision with the human; candidate `cand/025-58r2` at `9aba28c96b` (worker f5bc93a2); was: planned: repair 2, one before/after rule for every proof a walk publishes (the human 2026-12-11: split again; brief tasks/025-58-repair-2.md); was: held: review 025-w18 FAIL B1 (package publication stamps a walk's imports with the directory's post-walk view); third repair of this mechanism, decision with the human; review: candidate `cand/025-w18` at `109f721b31` (0.1.793 label; CI 48754679028; reviewer 89bcf7a1 codex gpt-6.1-sol high); redo worker 2f7153f4 done (claude opus high): view fails closed at any symlink, JSON-hex encoding, `squeal-walk-view/4`; was: running (redo worker 2f7153f4, claude opus high); was: planned: redo, fail closed on any symlink, unambiguous encoding (the human 2026-12-11: split from 025-59; brief tasks/025-58-redo.md); was: held after review round 2 FAIL (reviews/025-w17-r2.md B2, B3) | D21. After Wave 15, 13 files are still walked at every normal start (`research/restart-profile-after.md`): their own-walk record is never written because `walkViews` (`src/core/scheduler/walk-view.ts`) returns no view while a listed directory path is not listed in the stat cache. One of them (`test/cli/setup/jest.test.ts`, 1,411 imports) costs 2.7 to 2.9 s. The view must read a listing path as the key does (list it on demand), for any repository and any directory; no path, runner or repository named in code. Provenance rules of 025-49 hold. | A list naming a directory not yet listed gets a view and, after one unchanged walk, is proven at the next no-change start (test with a generic fixture directory); adding or removing an entry in that directory forces a walk; restart probe (a) on boat.dev shows the walk phase gone or near zero. |
