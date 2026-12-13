# hook-warm-budget-010-43 Hook latency after warm-up

| Task | Status | Scope | Done when |
|---|---|---|---|
| hook-warm-budget-010-43 hook calls exceed 80 ms even after warm-up | proposed (2026-12-13, 010-43 measurement, beyond test-only approval) | See `docs/specifications/010-ci-cost/research/010-43.md`. Serial boat.dev measurements include warm failures across four harnesses, not evidence of a regression by themselves. Compare launcher, process startup, delivery and store costs against the same machine and baseline before assigning a product change. | Identify the owner of the excess, measure the fix against the baseline and verify the existing budgets on 20 fresh worktrees. Retain the first-call distinction and the 80 ms limit. |
