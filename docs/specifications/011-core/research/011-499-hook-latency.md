# 011-499 (#375): Antigravity hook latency, 2026-12-12

**Recommendation (inferred, Wave 159):** Keep the 80 ms gate. Do not block #375 on the Proxmox readings alone. Record them in the landing note. The candidate did not reproduce the budget failures, but two pairs cannot clear it of a smaller slowdown.

| Question | Finding | Evidence |
| --- | --- | --- |
| Does candidate B (`a6e6ef067c`, 0.1.807) breach the budget where base A (`9368075cf5`, 0.1.806) passes? | No on this machine. All 32 case-rounds passed first try. Highest launched p95: A 58 ms, B 59 ms. | verified by experiment, A and B |
| Did the reported hooks slow down? | Session-start p95 fell 5 ms in both pairs. Delivering Stop rose 5 and 2 ms. Its p50 moved +3 and −1 ms. | verified by experiment, A and B |
| Did #375 put promoted scheduling on the measured path? | No. Hook initialization creates one more function but never calls it. | read in source code, A to B |
| What caused the Proxmox misses? | Not determined. The cached A pass from another worktree is not a paired timing. CI does not enforce this budget. | inferred, A and B, from the verification brief and test |

## Paired measurements (verified by experiment, A and B)

One fresh boat.dev sandbox, `--no-env`, 4 vCPU, AMD EPYC family 26 model 68, Node 26.13.0, pnpm 12.15.0, Vitest 5.0.3. Separate `git archive` inputs and `pnpm install --frozen-lockfile` per commit. In each sandbox copy of `test/harness/antigravity/helpers.ts`, `buildAntigravityBundles` copied `plugins/antigravity/dist` recursively to its normal temporary directory instead of rebuilding with `buildDist`. All five top-level `.mjs` blob IDs per tree matched git. No changes to the test or launcher.

`CI` unset. Ran only `pnpm exec vitest run test/harness/antigravity/latency.test.ts` sequentially A/B then B/A. Four exits 0, one test passed each. One-minute load before/after: 0.28/0.61, 0.61/0.70, 0.70/0.91, 0.91/0.85. Deleted the sandbox.

Warm `hooks/run` **p50/p95 in ms**, in execution order:

| Case | A1 | B1 | B2 | A2 |
| --- | ---: | ---: | ---: | ---: |
| Session-start | 45/56 | 45/51 | 44/51 | 47/56 |
| Pre-invocation, first | 42/44 | 42/45 | 48/57 | 46/48 |
| After tools, delivering | 43/46 | 49/59 | 49/58 | 45/48 |
| After tools, silent | 37/39 | 45/49 | 43/48 | 40/45 |
| Pre-tool-use, deny write | 43/47 | 48/54 | 44/48 | 44/48 |
| Pre-tool-use, silent command | 35/47 | 35/41 | 37/40 | 34/38 |
| Stop, delivering | 47/50 | 50/55 | 46/53 | 47/51 |
| Stop, silent | 49/53 | 45/49 | 51/58 | 50/58 |

## Paths and limits

**Read in source code, [A to B](https://github.com/hearsay-tools/squeal/compare/9368075cf5...a6e6ef067c).** `plugins/antigravity/hooks/run` and the latency test are unchanged. Each top-level hook bundle differs only in the version literal and the `promotedRunsRemotely` closure in `declareTraits` (`src/core/types/runner-traits.ts`). `NO_TRAITS = declareTraits()` allocates it. The call in `src/core/scheduler/tiers.ts` and remote decision in `src/core/runner-host/remote/lane.ts` are not in the timed hooks. `test/harness/bundle-helpers.ts:liveSocket` accepts and closes connections. This is not a running scheduler under promoted work.

**Read in source code, A and B.** `test/harness/antigravity/latency.test.ts` warms the compile cache once per case. The launched p95 is sample 19 of 20 sorted times, rounded for the strict `<80` assertion. Up to three rounds are allowed. The direct uncached column is diagnostic only (A1 session-start p95 115 ms). CI or initial load above 4 selects five runs without budget assertions. High final load also skips assertions.

**Inferred, A and B.** Proxmox reported Stop 81 and session-start 87 then 81 ms (verification brief). Host variation is plausible, not proven. Delivering Stop and both after-tools p95 ranges do not overlap between versions. The strongest signal is after-tools delivery (+13, +10 ms), not session-start. Both B runs occupied the middle of one short series, so a temporary slowdown could affect both. If the differences persist, repeat with B/A then A/B on the affected host before assigning cause. The separate Claude Code benchmark (`bench/README.md`) does not measure these Antigravity cases.
