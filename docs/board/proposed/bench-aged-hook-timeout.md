# bench-aged-hook-timeout PreToolUse exceeded the host deadline

| Task | Status | Scope | Done when |
|---|---|---|---|
| bench-aged-hook-timeout isolate a hook deadline miss on an aged store | proposed (priority correctness follow-up, coordinator `ef199983`, 2026-12-13) | [011-304 comparison](../../../bench/results/2026-12-13-0.1.810-vs-0.1.811-default-AMD-EPYC-5/scorecard.md): `store-7g@0.1.811-r1`, `session-wt0.jsonl` line 59. PreToolUse delivered 30 checks in 4,371 ms, beyond the 2 s host limit. The independent sampler also paused for 4,965 ms. This suggests a shared stall, not proof of its cause. The other 113 PreToolUse calls across these six runs took at most 196 ms. | Repeat the paired aged-store cell on a fresh machine. Compare hook CPU and elapsed time, sample gaps and daemon waits. Fix any proven product delay without losing delivery or relaxing the deadline. Keep the original failure visible. |
