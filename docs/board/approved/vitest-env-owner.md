# vitest-env-owner `src/core/runner-host/channel.ts` imports `takeWorkersCeiling` from `src/runners/vitest/width.ts`

| Task | Status | Scope | Done when |
|---|---|---|---|
| vitest-env-owner `src/core/runner-host/channel.ts` imports `takeWorkersCeiling` from `src/runners/vitest/width.ts` | approved (the human, 2026-12-02, digest card 4 of coordinator 95b12144, digest `triage/2026-12-02-digest.md` group L, "As recommended (Recommended)"); was: proposed (found by coordinator 96504e70 in wave 132, 2026-11-28) (review `011-core/reviews/0.1.669.md` S1, nonblocking) | The generic runner channel owns one runner's environment rule; owner 011 | A shared process-environment module both use; the width and environment proofs still fail with the guard removed |
