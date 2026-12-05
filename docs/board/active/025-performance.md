# Open rows: Feature 025: performance

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/025-performance.md`.

## Feature 025: performance

Spec folder `specifications/025-performance/` (stage: shipped; reopened 2026-12-06 for Wave 14 by the human, task db598f09: "OK, start 1 and 2"). Coordinator `50ea5486`.

### Wave 14: a waiting named status wait burns CPU (research brief `research/status-wait-cpu-brief.md`, findings `research/status-wait-cpu.md`, brief `tasks/wave-14.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 025-47 a waiting `squeal status --wait <path>...` stops rebuilding the status header per named test file | running (research done 2026-12-06, `research/status-wait-cpu.md`: options A and B; approved by the human 2026-12-06, task db598f09) | On 0.1.759 a named wait that stays pending used 41 to 51% of a core: each 1 s read rebuilt the worktree's whole status header (all ~24k states, sorted through a temp B-tree) once per named test-file path, 61% of its CPU. A: ask "not run" only for a path that is not a listed test file. B: `unkeyedPath` reads the five listing facts from one read the header also uses. No visible change. | A pending named wait on test-file paths uses under 5% of a core, measured as the findings do (prototype: 56% to 2%), with the same output; a read-moment case with the named files on disk pins that no read lists the worktree's states; lint, typecheck, build, `test/keys/key-format.test.ts` and `test/version-sensitive.test.ts` pass; a Codex review passes on the candidate. |
| 025-48 a pending named wait keeps its selected files' states while the states marker stands | running (after 025-47; same worker; findings option C) | A source path that selects ~1,500 test files still costs 22 to 25% of a core after 025-47: its states and keys are read every second. Keep them across reads while the worktree's states marker stands, as `every-state.ts` does; read again on any marker move or untrusted marker. | A second read under an unchanged marker reads no states; a state write between two reads reaches the next read's verdict (tested, including a write between the marker read and the states read); the 1-source-path wait's CPU falls (target about 10%), measured as the findings do; the same checks and review as 025-47. |
