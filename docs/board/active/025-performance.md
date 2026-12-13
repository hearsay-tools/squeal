# Open rows: Feature 025: performance

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/025-performance.md`.

## Feature 025: performance

### Wave 21: restore the CI fast-forward fixture (human, 2026-12-13; coordinator `ef199983`; [brief](../../specifications/025-performance/tasks/wave-21.md))

| Task | Status | Scope | Done when |
|---|---|---|---|
| 025-66 restore `ff-ci` after the input certification change (was `bench-ff-ci-export`) | running (Astra `b47cd8c5`, paired run owner `ef199983`: v0.1.810 `c7ea17bd2f` and v0.1.811 `97829ceaff`, `ff-ci` ×3 each) | Let upstream settle before recording. Stop the CI chain at the first failure and retain evidence. No product or certification changes. | Deterministic regression tests, historical scorecards readable and paired `ff-ci` on 0.1.810 and 0.1.811 with actual imports. |
