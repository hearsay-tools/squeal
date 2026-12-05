# keep-rerun-count-race the gate's "kept while the runs went on" count read 2 for 1 once in CI

## Triage

| Task | Status | Scope | Done when |
|---|---|---|---|
| keep-rerun-count-race `test/code/gate/keep-rerun.test.ts` "at the lookup's key, with the rerun's outcome" failed once on main CI: the note counted 2 files kept "while the runs went on" where 1 is expected | proposed (coordinator 3de607ac, 2026-12-05; reported by coordinator ac734b45; awaits the human) | Spec 020 rows 020-55 and 020-68, `src/core/code/gate/keep.ts`, `keep-wait.ts`, `keep-write.ts`. Main CI 47511875750 attempt 1 (Node 22 shard 6) at `2cb7cd1a3c` (0.1.755) failed it; candidate CI 47509570046 at the same commit passed it, and 0.1.755 changed no file under `src/core/code/gate/`, so inferred: a timing race in which the retried file's first pass is written before the run ends and counts as kept during the runs, not a break from 0.1.755. Not reproduced locally. | The race is named from the keeper's code with a test that orders the rerun's write against the run end (both orders); the note counts a retried file once during the runs whichever finishes first, or the test pins the order it checks; 50 repeated runs of the file pass on Node 22.19. |
