# The 4,371 ms PreToolUse on `store-7g`

[Original scorecard](../../../../bench/results/2026-12-13-0.1.810-vs-0.1.811-default-AMD-EPYC-5/scorecard.md) **FAILED**: `hook.overTimeout 1`, `store-7g@0.1.811-r1`. Keep that result and the 2 s limit. The benchmark measured a deadline miss, not 4.37 s of hook CPU.

**Recommendation (inferred, 0.1.810 → 0.1.811).** Treat this as a non-reproduced deadline miss, not a demonstrated 011-304 regression. A shared scheduling or guest timing disturbance fits the two processes better than hook work alone. Do not change the product or dismiss the failure on this evidence.

## Did it repeat?

**Verified by experiment, both tags.** [Fresh scorecard](../../../../bench/results/2026-12-13-0.1.810-vs-0.1.811-default-AMD-EPYC-9/scorecard.md) **PASS**. `bench/boat-run.sh --ref v0.1.810 --ref v0.1.811 --cells store-7g --repeat 3` (plugins `c7ea17bd2f`, `97829ceaff`; harness `2f5f1c1744`). Same 500 files, 326 rounds of history, one worktree, no injected load. Each row pools 57 PreToolUse calls. All times in ms, rounded. Step 19 is the same 30-check output in each repeat. Queue is the maximum hook write wait across the three cells.

| Pair | Version | PreToolUse median / max | Step 19, r1 / r2 / r3 | Longest sample gap | Queue | Over 2 s |
|---|---|---:|---:|---:|---:|---:|
| Original | 0.1.810 | 105 / 196 | 158 / 196 / 184 | 1,027 | 47 | 0 |
| Original | 0.1.811 | 105 / 4,371 | 4,371 / 153 / 170 | 4,965 | 223 | 1 |
| Fresh | 0.1.810 | 47 / 176 | 96 / 73 / 95 | 1,020 | 25 | 0 |
| Fresh | 0.1.811 | 55 / 222 | 113 / 222 / 103 | 1,023 | 12 | 0 |

All 288 fresh hooks finished within 266 ms. The 2,817 sample intervals ranged from 973 to 1,023 ms. Neither version logged a lock failure. Code-store queue waits peaked at 6 ms. The fresh score changed from 86 to 80, within the [benchmark's overlap rule](../../../../bench/README.md#the-comparison). Compare versions within each pair: both used Node 24.22.1 and four vCPUs, but fresh SHA-256 calibration was 2,577 versus 1,371 MiB/s. A quicker sandbox and three repeats per tag cannot rule out a rare delay.

## Evidence at the miss

**Verified by experiment, 0.1.811, original.** [Session lines 55–64](../../../../bench/results/2026-12-13-0.1.810-vs-0.1.811-default-AMD-EPYC-5/cells/store-7g@0.1.811-r1/session-wt0.jsonl#L55), `samples.json` indices 600–603 (zero-based), `cell.json` and `logs/` beside it. Times relative to line 59's completion stamp `1797170350437` (ms):

| Offset (ms) | Observation |
|---:|---|
| −7,398 | Step 18, break `m402`, settled as expected. Its PreToolUse took 105 ms. |
| −5,241 | Last sample before the gap. |
| ≈−4,371 | Estimated start of PreToolUse before step 19's fix. |
| −276, −247 | Sampler returns after 4,965 ms, then again after 29 ms. Next interval 993 ms. |
| 0 | Script records exit 0 and 4,370.913 ms. Script captures “30 checks changed” at revision 15. |
| +171 | First PostToolBatch completes in 171 ms. Step 19 eventually settles PASS. Next PreToolUse takes 105 ms. |

**Read in source code, both tags.** `bench/session.mjs` (`hook`, `edit`, `record`) and `bench/lib.mjs` (`timed`) time the wrapper from before `execFile` to its callback with `performance.now()`, then parse and stamp output with `Date.now()`. This includes process startup and any delay scheduling the observer. The script allows 30 s and writes even when `denied` is true. It saw output, not proof a live host with [timeout 2](../../../../plugins/claude-code/hooks/hooks.json#L91) would receive it. Neither trace records hook CPU or when the child finished relative to the callback.

**Read in source code, both tags.** `bench/run-cell.mjs:122–150,293–342` samples every second in the parent while `session.mjs` runs in a separate Node process. The sampler neither waits for the hook nor queries SQLite. It reads `/proc/stat`, then scans `/proc` synchronously for daemon trees and store processes, then stamps the sample. Independent event loops, shared guest and clocks. `storeCpuS` counts only store processes. Daemon CPU including reaped children is a session total, not a hook measurement.

**Verified by experiment, 0.1.811, original.** Store CPU stayed at 2.64 s across the gap. The daemon reported 17 hook writes with maximum queue wait 5 ms in the minute containing the miss. Its cell maximum, 223 ms, came later. Both logged write holds over 250 ms (844, 703) came more than a minute later. No lock failure. Code-store queue maxima were 0 ms in the surrounding minute, 13 ms cell-wide. The hook queue measures posting to main-thread pickup, not execution or end-to-end wait (`src/core/daemon/write-wait.ts`).

**Inferred, 0.1.811.** Assuming consistent clocks, about 4,095 ms of the measured hook overlapped the gap. Subtracting elapsed from the record stamp leaves 3,027 ms after step 18, against 3,018–3,022 for its five peers. A `Date.now()` jump alone cannot explain the separate elapsed timer. The gap is not a measured VM pause, and subtracting it from hook time would be wrong. The sample stamped 29 ms later reports `busy=0.9724540901502504` (1,165/1,198). The integer counter deltas require at least 1,198 total ticks between CPU reads, about 3 s at the benchmark's nominal 4 × 100 ticks/s. Those reads need not align with the end stamps. `busy` includes steal (`bench/lib.mjs:145`, `bench/machine.mjs`). Cell-wide steal was 0.417% versus 0.025–0.098% for the five peers. Calibration was 1,342 → 1,345 MiB/s. Neither locates a stall. Fresh 0.1.811-r3 had higher steal (0.525%) without a comparable gap.

**Verified by experiment, both tags, original expansion.** Count `pre-tool-use` in `cells/*/session-wt*.jsonl` and difference consecutive `samples.json` stamps within each cell. Use `bench/results/2026-12-13-0.1.810-vs-0.1.811-default-AMD-EPYC-{2..8}`, omitting the five `ff-known` cells in `-6` replaced by `-8`. Across 108 cells, 72 of 3,876 PreToolUse events contained “30 checks changed”. The next slowest of those was 423.23 ms. Only two of 62,131 sample intervals exceeded 1,166 ms. The other, 3,002 ms on the same sandbox (`store-1.7g@0.1.811-r1`, sample 77), fell during `run --all`, before sessions. A hook is not necessary for such a gap.

**Read in source code, both tags.** [011-304 release diff](https://github.com/hearsay-tools/squeal/compare/v0.1.810...v0.1.811): `src/cli/start.ts` is the only changed file under `src/`. The bundled `dist/pre-tool-use.mjs` differs only in the version literal. The [C9 handoff](../spec.md#c9-daemon-lifecycle) change is to explicit `squeal start`. `run-cell.mjs` starts the aged daemon before idle. PID 118913 was serving over three minutes before this hook, with no logged handoff or restart around it.

## What remains unknown?

**Not determined, both tags.** The traces cannot separate hook execution, a wait outside the logged queues, descheduling of the hook or observer, and a guest clock disturbance. No independent host clock, per-hook CPU, scheduler trace or time-local steal counter was recorded. Even the second sampler gap does not establish a common cause. A repeat with those measurements would be needed to assign the missing seconds to a component.
