# Open rows: Feature 010: CI cost

The coordinator keeps this file (`docs/board.md`, Layout); workers do not edit it. A finished row moves to `docs/board/archived/010-ci-cost.md`.

## Feature 010: CI cost

Spec: `specifications/010-ci-cost/spec.md`. Sections D1 to D12. Step one approved by the human 2026-10-15 and landed; step two D8 to D11 is drafted and awaits 010-20's measurement before a decision. D12 issue intake landed; 010-32 remains open.

### Wave 3: issue intake

| Task | Status | Scope | Done when |
|---|---|---|---|
| 010-32 replay reports its coverage | planned | S1 of `reviews/wave-3.md`: the replay names evaluated against total issues and lists any issue Jev did not answer instead of dropping it. | A test with a partial answer set; the report's coverage line. |

### Wave 7: delivery reliability (D14, tasks/wave-7.md, human 2026-12-13; also 011-304)

| Task | Status | Scope | Done when |
|---|---|---|---|
| 010-42 Agent37 Git state (ci-48808019481) | running `ef1f4e25` | Locate the cost of the real Git operations in the amend/switch/detach test. | Bound the work without weakening assertions, 20 consecutive checks under contention including Node 22.19. |
| 010-43 Fresh hook latency (hook-latency-fresh-worktree) | running `18a53d0f` | Measure first and steady calls for four harnesses, test only. | Three quiet fresh measurements, preserve cold semantics and 80 ms bound, verify 20 fresh runs or document a product finding. |
| 010-44 Commit cap | running `6a7c6472` | Reproduce the 0.1.795 CI timing failure. | Distinguish product failure from fixture race; preserve cap checks under repeat load. |
| 010-45 Candidate version | running `20b7afda` | Single candidate preparation and verification command including installer. | Reject drift before push; tested idempotent on a scratch candidate. |
| 010-46 CI cost and reuse | running `b5820ef1` | Candidate and main run measurements. | Reproducible bounded comparison with provenance, timings and waste. |
| 010-47 Landing and release safety | running `6c2f510a` | Early adversarial assessment of queue and release preparation. | Concrete failure cases, proposed ownership and safe recovery. |
| 010-48 Landing queue | running `4a5b92e2` | Local clone FIFO with atomic ownership across worktrees and explicit recovery. | Race and stale-owner tests, no takeover on timeout, no external writes. |
| 010-49 Release preparation | running `6febac0b` | Produce and verify three exact-commit assets before publication. | Scratch tests reject stale installer, replacement objects and tampering. No tag or upload. |
| 010-50 Shard parity fixture | running `1c3f3e71` | Bound Vitest list startup separately from parity assertions (five CI timeouts including 49084844548). | Full file-set equality still required; report startup errors and verify under contention. |
