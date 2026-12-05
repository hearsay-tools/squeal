# Squeal performance scorecard

Squeal 0.1.754 vs 0.1.755 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2480 MiB/s · 2026-12-05T10:02:27.994Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 91 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 86 | 96 | 88 | 83 | 100 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ff@0.1.754-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 88 | 100 | 75 | 83 | 100 |
| ff@0.1.754-r2 | 500 | 1 | 0% | 0 | ✅ | 87 | 88 | 88 | 75 | 83 | 100 |
| ff@0.1.754-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 88 | 100 | 75 | 83 | 100 |
| ff@0.1.755-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 75 | 83 | 100 |
| ff@0.1.755-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 88 | 100 | 75 | 83 | 100 |
| ff@0.1.755-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 88 | 100 | 75 | 83 | 100 |
| ff-ci@0.1.754-r1 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ff-ci@0.1.754-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ff-ci@0.1.754-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ff-ci@0.1.755-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ff-ci@0.1.755-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ff-ci@0.1.755-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |

## 0.1.754 compared with 0.1.755 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ff | 0.1.754 | 3 | ✅ | 88 (87–89) |  |  |  |  |  |  |
| ff | 0.1.755 | 3 | ✅ | 88 (84–89) | -1 noise | -4 | +0 | +0 | +0 | +0 |
| ff-ci | 0.1.754 | 3 | ✅ | 93 (89–97) |  |  |  |  |  |  |
| ff-ci | 0.1.755 | 3 | ✅ | 94 (94–94) | +2 noise | +0 | +8 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.754 | 0.1.755 | Δ% |
|---|---|---:|---:|---:|
| ff | Hook before each tool call (median) | 38 ms (38–39) | 46 ms (40–53) | +20% |
| ff | Hook before each tool call (slowest 5%) | 56 ms (50–62) | 75 ms (61–95) | +36% noise |
| ff | Hook after each batch of tool calls (median) | 55 ms (52–57) | 72 ms (61–89) | +30% |
| ff | Hook after each batch of tool calls (slowest 5%) | 107 ms (81–142) | 130 ms (98–183) | +21% noise |
| ff | Hook before each tool call (slowest 1%) | 62 ms (60–64) | 94 ms (74–126) | +51% |
| ff | Hook after each batch of tool calls (slowest 1%) | 179 ms (171–191) | 284 ms (250–310) | +58% |
| ff | Hook write wait for the daemon main thread (longest) | 34 ms (1–83) | 19 ms (3–44) | -43% noise |
| ff | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff | Hook at session start (slowest) | 100 ms (79–120) | 132 ms (84–223) | +32% noise |
| ff | `squeal status` (slowest 5%) | 132 ms (117–154) | 173 ms (141–212) | +31% noise |
| ff | Fast-forward: test files queued 3 s after it | 350 | 350 | +0% noise |
| ff | Fast-forward: hook outputs after it that report its files as not run yet | 7 | 7.3 (7–8) | +5% noise |
| ff | Fast-forward: the agent's own edits after it until their verdict (median) | 1439 ms (1430–1447) | 1474 ms (1455–1492) | +2% |
| ff | Edit that breaks a test until the agent is told (median) | 1125 ms (1121–1129) | 1164 ms (1142–1202) | +3% |
| ff | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.3) | 0.4 % core (0.3–0.7) | +111% noise |
| ff | CPU per edit: daemons with their test runs, plus the store process | 0.6 s (0.5–0.6) | 0.6 s (0.6–0.8) | +18% |
| ff | Daemon memory, peak | 413 MiB (393–431) | 419 MiB (381–464) | +1% noise |
| ff | Daemon with its test runs, memory per worktree, peak | 976 MiB (969–985) | 993 MiB (977–1006) | +2% noise |
| ff | Store process memory, peak | 151 MiB (147–153) | 153 MiB (149–157) | +1% noise |
| ff | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ff | Logged lock holds, total | 0 s | 0 s |  |
| ff | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -3% noise |
| ff | `squeal impact` memory, peak | 106 MiB (96–122) | 130 MiB (117–153) | +22% noise |
| ff-ci | Hook before each tool call (median) | 48 ms (36–62) | 41 ms (40–42) | -14% noise |
| ff-ci | Hook before each tool call (slowest 5%) | 68 ms (45–93) | 64 ms (62–66) | -6% noise |
| ff-ci | Hook after each batch of tool calls (median) | 68 ms (48–91) | 55 ms (54–56) | -18% noise |
| ff-ci | Hook after each batch of tool calls (slowest 5%) | 114 ms (77–155) | 86 ms (82–91) | -24% noise |
| ff-ci | Hook before each tool call (slowest 1%) | 74 ms (47–97) | 73 ms (73–74) | -0% noise |
| ff-ci | Hook after each batch of tool calls (slowest 1%) | 283 ms (178–441) | 208 ms (182–251) | -27% noise |
| ff-ci | Hook write wait for the daemon main thread (longest) | 4.7 ms (1–7) | 1.7 ms (1–2) | -64% noise |
| ff-ci | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff-ci | Hook at session start (slowest) | 104 ms (83–135) | 111 ms (78–159) | +7% noise |
| ff-ci | `squeal status` (slowest 5%) | 157 ms (106–232) | 157 ms (155–159) | +0% noise |
| ff-ci | Fast-forward: test files queued 3 s after it | 0 | 0 |  |
| ff-ci | Fast-forward: until no test file waits (polled before each later step) | 9.2 s (8.9–9.5) | 9.0 s (8.9–9.1) | -2% noise |
| ff-ci | Fast-forward: hook outputs after it that report its files as not run yet | 0 | 0 |  |
| ff-ci | Fast-forward: the agent's own edits after it until their verdict (median) | 1165 ms (435–1586) | 1098 ms (424–1444) | -6% noise |
| ff-ci | Edit that breaks a test until the agent is told (median) | 1161 ms (1114–1221) | 1129 ms (1121–1135) | -3% noise |
| ff-ci | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-ci | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.6) | 0.5 % core (0.4–0.5) | +9% noise |
| ff-ci | CPU per edit: daemons with their test runs, plus the store process | 0.6 s (0.4–0.8) | 0.5 s | -19% noise |
| ff-ci | Daemon memory, peak | 387 MiB (344–423) | 389 MiB (360–408) | +1% noise |
| ff-ci | Daemon with its test runs, memory per worktree, peak | 968 MiB (942–1001) | 972 MiB (947–985) | +0% noise |
| ff-ci | Store process memory, peak | 154 MiB (146–168) | 149 MiB (146–153) | -3% noise |
| ff-ci | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ff-ci | Logged lock holds, total | 0 s | 0 s |  |
| ff-ci | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.2 s (0.2–0.3) | -1% noise |
| ff-ci | `squeal impact` memory, peak | 119 MiB (99–132) | 140 MiB (135–146) | +17% |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 2 of 12 cells: ff@0.1.755-r1 95 ms ⚠️, ff-ci@0.1.754-r3 93 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 11 of 12 cells: ff@0.1.754-r1 81 ms ⚠️, ff@0.1.754-r2 142 ms ⚠️, ff@0.1.754-r3 98 ms ⚠️, ff@0.1.755-r1 183 ms ⚠️, ff@0.1.755-r2 98 ms ⚠️, ff@0.1.755-r3 108 ms ⚠️, ff-ci@0.1.754-r2 109 ms ⚠️, ff-ci@0.1.754-r3 155 ms ⚠️, ff-ci@0.1.755-r1 82 ms ⚠️, ff-ci@0.1.755-r2 84 ms ⚠️, ff-ci@0.1.755-r3 91 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 4 of 12 cells: ff@0.1.754-r2 1.47 x ⚠️, ff@0.1.755-r1 1.32 x ⚠️, ff-ci@0.1.754-r2 1.51 x ⚠️, ff-ci@0.1.754-r3 1.64 x ⚠️
- **Verdicts · Fast-forward: until no test file waits (polled before each later step)** (healthy ≤ 120 s): 6 of 12 cells: ff@0.1.754-r1 late ❌, ff@0.1.754-r2 late ❌, ff@0.1.754-r3 late ❌, ff@0.1.755-r1 late ❌, ff@0.1.755-r2 late ❌, ff@0.1.755-r3 late ❌
- **Verdicts · Fast-forward: hook outputs after it that report its files as not run yet** (healthy ≤ 0): 6 of 12 cells: ff@0.1.754-r1 7 ❌, ff@0.1.754-r2 7 ❌, ff@0.1.754-r3 7 ❌, ff@0.1.755-r1 8 ❌, ff@0.1.755-r2 7 ❌, ff@0.1.755-r3 7 ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ff@0.1.754-r1 414 MiB ⚠️, ff@0.1.754-r2 431 MiB ⚠️, ff@0.1.754-r3 393 MiB ⚠️, ff@0.1.755-r1 464 MiB ⚠️, ff@0.1.755-r2 381 MiB ⚠️, ff@0.1.755-r3 411 MiB ⚠️, ff-ci@0.1.754-r1 394 MiB ⚠️, ff-ci@0.1.754-r2 344 MiB ⚠️, ff-ci@0.1.754-r3 423 MiB ⚠️, ff-ci@0.1.755-r1 408 MiB ⚠️, ff-ci@0.1.755-r2 360 MiB ⚠️, ff-ci@0.1.755-r3 399 MiB ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ff@0.1.754-r1: SHA-256 2480→2219 MiB/s, steal 0.0%
- ff@0.1.754-r2: SHA-256 2489→2526 MiB/s, steal 0.1%
- ff@0.1.754-r3: SHA-256 2507→2392 MiB/s, steal 0.0%
- ff@0.1.755-r1: SHA-256 2273→2353 MiB/s, steal 0.3%
- ff@0.1.755-r2: SHA-256 2320→2513 MiB/s, steal 0.0%
- ff@0.1.755-r3: SHA-256 2398→2536 MiB/s, steal 0.0%
- ff-ci@0.1.754-r1: SHA-256 2362→2454 MiB/s, steal 0.0%
- ff-ci@0.1.754-r2: SHA-256 2439→2261 MiB/s, steal 0.1%
- ff-ci@0.1.754-r3: SHA-256 2315→2229 MiB/s, steal 0.9%
- ff-ci@0.1.755-r1: SHA-256 2523→2382 MiB/s, steal 0.0%
- ff-ci@0.1.755-r2: SHA-256 2245→2294 MiB/s, steal 0.0%
- ff-ci@0.1.755-r3: SHA-256 2268→2180 MiB/s, steal 0.1%

## Every metric

| Metric | Healthy | Warn | ff@0.1.754-r1 | ff@0.1.754-r2 | ff@0.1.754-r3 | ff@0.1.755-r1 | ff@0.1.755-r2 | ff@0.1.755-r3 | ff-ci@0.1.754-r1 | ff-ci@0.1.754-r2 | ff-ci@0.1.754-r3 | ff-ci@0.1.755-r1 | ff-ci@0.1.755-r2 | ff-ci@0.1.755-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 39 ms | 38 ms | 38 ms | 53 ms | 40 ms | 45 ms | 36 ms | 44 ms | 62 ms | 40 ms | 42 ms | 41 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 62 ms ✅ | 54 ms ✅ | 50 ms ✅ | 95 ms ⚠️ | 61 ms ✅ | 71 ms ✅ | 45 ms ✅ | 66 ms ✅ | 93 ms ⚠️ | 64 ms ✅ | 62 ms ✅ | 66 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 52 ms | 57 ms | 57 ms | 89 ms | 61 ms | 65 ms | 48 ms | 64 ms | 91 ms | 55 ms | 56 ms | 54 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 81 ms ⚠️ | 142 ms ⚠️ | 98 ms ⚠️ | 183 ms ⚠️ | 98 ms ⚠️ | 108 ms ⚠️ | 77 ms ✅ | 109 ms ⚠️ | 155 ms ⚠️ | 82 ms ⚠️ | 84 ms ⚠️ | 91 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 64 ms | 63 ms | 60 ms | 126 ms | 82 ms | 74 ms | 47 ms | 77 ms | 97 ms | 74 ms | 73 ms | 73 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 65 ms | 65 ms | 62 ms | 133 ms | 87 ms | 75 ms | 48 ms | 80 ms | 98 ms | 76 ms | 76 ms | 74 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 171 ms | 191 ms | 177 ms | 310 ms | 250 ms | 292 ms | 178 ms | 232 ms | 441 ms | 182 ms | 251 ms | 190 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 204 ms | 201 ms | 201 ms | 356 ms | 307 ms | 359 ms | 213 ms | 274 ms | 545 ms | 218 ms | 313 ms | 226 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 83 ms | 18 ms | 44 ms | 11 ms | 3 ms | 1 ms | 6 ms | 7 ms | 2 ms | 1 ms | 2 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 83 ms | 18 ms | 44 ms | 11 ms | 3 ms | 1 ms | 6 ms | 7 ms | 2 ms | 1 ms | 2 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 100 ms ✅ | 120 ms ✅ | 79 ms ✅ | 223 ms ✅ | 89 ms ✅ | 84 ms ✅ | 83 ms ✅ | 94 ms ✅ | 135 ms ✅ | 78 ms ✅ | 97 ms ✅ | 159 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 86 ms ✅ | 71 ms ✅ | 103 ms ✅ | 91 ms ✅ | 72 ms ✅ | 66 ms ✅ | 86 ms ✅ | 130 ms ✅ | 117 ms ✅ | 94 ms ✅ | 100 ms ✅ | 104 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 124 ms ✅ | 154 ms ✅ | 117 ms ✅ | 212 ms ✅ | 141 ms ✅ | 168 ms ✅ | 106 ms ✅ | 133 ms ✅ | 232 ms ✅ | 158 ms ✅ | 155 ms ✅ | 159 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 120 ms ✅ | 118 ms ✅ | 121 ms ✅ | 211 ms ✅ | 133 ms ✅ | 171 ms ✅ | 102 ms ✅ | 131 ms ✅ | 258 ms ✅ | 140 ms ✅ | 148 ms ✅ | 159 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 302 ms ✅ | 480 ms ✅ | 294 ms ✅ | 545 ms ✅ | 300 ms ✅ | 290 ms ✅ | 381 ms ✅ | 405 ms ✅ | 503 ms ✅ | 317 ms ✅ | 369 ms ✅ | 379 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.26 x ✅ | 1.47 x ⚠️ | 1.23 x ✅ | 1.32 x ⚠️ | 1.15 x ✅ | 1.19 x ✅ | 1.20 x ✅ | 1.51 x ⚠️ | 1.64 x ⚠️ | 1.25 x ✅ | 1.18 x ✅ | 1.28 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 37 s | 47 s | 35 s | 44 s | 37 s | 35 s | 42 s | 47 s | 55 s | 37 s | 38 s | 45 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1125 ms ✅ | 1129 ms ✅ | 1121 ms ✅ | 1202 ms ✅ | 1142 ms ✅ | 1147 ms ✅ | 1114 ms ✅ | 1148 ms ✅ | 1221 ms ✅ | 1121 ms ✅ | 1135 ms ✅ | 1133 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1442 ms ✅ | 1420 ms ✅ | 1422 ms ✅ | 1514 ms ✅ | 1451 ms ✅ | 1472 ms ✅ | 439 ms ✅ | 1473 ms ✅ | 1583 ms ✅ | 944 ms ✅ | 521 ms ✅ | 1448 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 1481 ms ✅ | 1519 ms ✅ | 1507 ms ✅ | 1756 ms ✅ | 1516 ms ✅ | 1558 ms ✅ | 1447 ms ✅ | 1545 ms ✅ | 2213 ms ✅ | 1495 ms ✅ | 1497 ms ✅ | 1515 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 57 s ✅ | 53 s ✅ | 56 s ✅ | 60 s ✅ | 54 s ✅ | 54 s ✅ | 35 s ✅ | 41 s ✅ | 47 s ✅ | 39 s ✅ | 37 s ✅ | 37 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | 350 | 350 | 350 | 350 | 350 | 350 | 0 | 0 | 0 | 0 | 0 | 0 |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 0.3 s | 0.3 s | 0.5 s | 0.3 s | 0.3 s | 0.5 s |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | 8.9 s ✅ | 9.0 s ✅ | 9.5 s ✅ | 8.9 s ✅ | 9.1 s ✅ | 9.0 s ✅ |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | 7 ❌ | 7 ❌ | 7 ❌ | 8 ❌ | 7 ❌ | 7 ❌ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | 1441 ms ✅ | 1430 ms ✅ | 1447 ms ✅ | 1492 ms ✅ | 1455 ms ✅ | 1473 ms ✅ | 435 ms ✅ | 1475 ms ✅ | 1586 ms ✅ | 1426 ms ✅ | 424 ms ✅ | 1444 ms ✅ |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.1 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.7 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 414 MiB ⚠️ | 431 MiB ⚠️ | 393 MiB ⚠️ | 464 MiB ⚠️ | 381 MiB ⚠️ | 411 MiB ⚠️ | 394 MiB ⚠️ | 344 MiB ⚠️ | 423 MiB ⚠️ | 408 MiB ⚠️ | 360 MiB ⚠️ | 399 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 969 MiB ✅ | 974 MiB ✅ | 985 MiB ✅ | 1006 MiB ✅ | 977 MiB ✅ | 995 MiB ✅ | 960 MiB ✅ | 942 MiB ✅ | 1001 MiB ✅ | 985 MiB ✅ | 947 MiB ✅ | 985 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.6 s | 0.6 s | 0.5 s | 0.8 s | 0.6 s | 0.6 s | 0.4 s | 0.6 s | 0.8 s | 0.5 s | 0.5 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.7 s | 0.6 s | 1.0 s | 0.7 s | 0.7 s | 0.5 s | 0.6 s | 1.0 s | 0.6 s | 0.6 s | 0.6 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 153 MiB | 147 MiB | 153 MiB | 154 MiB | 149 MiB | 157 MiB | 146 MiB | 168 MiB | 148 MiB | 153 MiB | 149 MiB | 146 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 21 MiB | 19 MiB | 18 MiB | 18 MiB | 20 MiB | 20 MiB | 18 MiB | 19 MiB | 21 MiB | 19 MiB |
| Result rows in the store (`store.results`) | report |  | 8911 | 9632 | 8981 | 8547 | 8736 | 8617 | 9863 | 9863 | 9863 | 9863 | 9863 | 9863 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 2 ms | 2 ms | 0 ms | 4 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.0 s | 1.3 s | 0.9 s | 1.3 s | 1.0 s | 1.0 s | 1.0 s | 1.1 s | 1.7 s | 1.0 s | 1.0 s | 1.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 100 MiB | 122 MiB | 96 MiB | 153 MiB | 117 MiB | 119 MiB | 99 MiB | 126 MiB | 132 MiB | 146 MiB | 135 MiB | 139 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s |
