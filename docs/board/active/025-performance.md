# Open rows: Feature 025: performance

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/025-performance.md`.

## Feature 025: performance

Spec folder `specifications/025-performance/` (stage: shipped; reopened 2026-12-06 for Wave 14 by the human, task db598f09: "OK, start 1 and 2"). Coordinator `50ea5486`.

### Wave 14: a waiting named status wait burns CPU (research brief `research/status-wait-cpu-brief.md`)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 025-47 a waiting `squeal status --wait <path>...` stops burning CPU | running (research; approved by the human 2026-12-06, task db598f09) | On 0.1.759 a named wait that stays pending used 41 to 51% of a core for minutes, against an expected 0 to 2% for a 1 s store poll and a 250 ms daemon poll. Research first (`research/status-wait-cpu.md`): the hot path per read, then a fix that keeps wait latency, wake responsiveness and verdicts. A fix that changes any of those goes to the human first. | The findings name the hot path with a profile; a test pins the per-read work of a pending named wait; a pending named wait's CPU, measured as the findings do, is under 5% of a core with no change in verdicts or wake time; lint, typecheck, build, `test/keys/key-format.test.ts` and `test/version-sensitive.test.ts` pass; a Codex review passes on the candidate. |
