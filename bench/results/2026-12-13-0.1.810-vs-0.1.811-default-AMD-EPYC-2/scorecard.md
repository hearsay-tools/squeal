# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2401 MiB/s · 2026-12-13T13:02:33.603Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 90 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 85 | 97 | 100 | 83 | 83 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.810-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.810-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| ref@0.1.810-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.811-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.811-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.811-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| size-s@0.1.810-r1 | 100 | 1 | 0% | 0 | ✅ | 100 | 100 | 100 | 100 | 100 | 100 |
| size-s@0.1.810-r2 | 100 | 1 | 0% | 0 | ✅ | 100 | 100 | 100 | 100 | 100 | 100 |
| size-s@0.1.810-r3 | 100 | 1 | 0% | 0 | ✅ | 100 | 100 | 100 | 100 | 100 | 100 |
| size-s@0.1.811-r1 | 100 | 1 | 0% | 0 | ✅ | 100 | 100 | 100 | 100 | 100 | 100 |
| size-s@0.1.811-r2 | 100 | 1 | 0% | 0 | ✅ | 95 | 88 | 88 | 100 | 100 | 100 |
| size-s@0.1.811-r3 | 100 | 1 | 0% | 0 | ✅ | 98 | 100 | 88 | 100 | 100 | 100 |
| size-l@0.1.810-r1 | 2000 | 1 | 0% | 0 | ✅ | 78 | 88 | 88 | 100 | 67 | 50 |
| size-l@0.1.810-r2 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.810-r3 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.811-r1 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| size-l@0.1.811-r2 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| size-l@0.1.811-r3 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.810 | 3 | ✅ | 92 (89–94) |  |  |  |  |  |  |
| ref | 0.1.811 | 3 | ✅ | 91 (89–92) | -1 noise | +0 | -4 | +0 | +0 | +0 |
| size-s | 0.1.810 | 3 | ✅ | 100 (100–100) |  |  |  |  |  |  |
| size-s | 0.1.811 | 3 | ✅ | 98 (95–100) | -3 noise | -4 | -8 | +0 | +0 | +0 |
| size-l | 0.1.810 | 3 | ✅ | 80 (78–81) |  |  |  |  |  |  |
| size-l | 0.1.811 | 3 | ✅ | 78 (78–78) | -2 noise | -13 | +4 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 61 ms (47–73) | 58 ms (51–71) | -5% noise |
| ref | Hook before each tool call (slowest 5%) | 99 ms (74–112) | 92 ms (85–100) | -7% noise |
| ref | Hook after each batch of tool calls (median) | 79 ms (58–95) | 77 ms (64–94) | -3% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 145 ms (91–207) | 139 ms (114–159) | -4% noise |
| ref | Hook before each tool call (slowest 1%) | 118 ms (81–137) | 111 ms (95–126) | -5% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 157 ms (98–216) | 161 ms (117–199) | +2% noise |
| ref | Hook write wait for the daemon main thread (longest) | 10 ms (1–26) | 23 ms (9–41) | +133% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 111 ms (88–140) | 115 ms (104–134) | +4% noise |
| ref | `squeal status` (slowest 5%) | 174 ms (121–228) | 176 ms (152–222) | +2% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1207 ms (1137–1278) | 1171 ms (1137–1219) | -3% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.2–0.5) | 0.3 % core (0.1–0.4) | -20% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.1 s (0.8–1.4) | 1.0 s (0.9–1.2) | -7% noise |
| ref | Daemon memory, peak | 351 MiB (323–374) | 350 MiB (305–382) | -0% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 967 MiB (964–971) | 996 MiB (965–1016) | +3% noise |
| ref | Store process memory, peak | 145 MiB (143–147) | 143 MiB (140–147) | -1% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s (0.2–0.4) | +17% noise |
| ref | `squeal impact` memory, peak | 124 MiB (104–137) | 123 MiB (95–142) | -1% noise |
| size-s | Hook before each tool call (median) | 40 ms (37–44) | 45 ms (40–53) | +12% noise |
| size-s | Hook before each tool call (slowest 5%) | 48 ms (46–53) | 55 ms (51–64) | +15% noise |
| size-s | Hook after each batch of tool calls (median) | 47 ms (44–51) | 53 ms (47–64) | +13% noise |
| size-s | Hook after each batch of tool calls (slowest 5%) | 61 ms (53–70) | 70 ms (61–86) | +16% noise |
| size-s | Hook before each tool call (slowest 1%) | 50 ms (47–53) | 59 ms (53–72) | +18% noise |
| size-s | Hook after each batch of tool calls (slowest 1%) | 64 ms (57–76) | 85 ms (64–119) | +33% noise |
| size-s | Hook write wait for the daemon main thread (longest) | 1 ms | 1 ms | +0% noise |
| size-s | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-s | Hook at session start (slowest) | 67 ms (58–73) | 69 ms (62–74) | +4% noise |
| size-s | `squeal status` (slowest 5%) | 98 ms (84–117) | 108 ms (93–136) | +10% noise |
| size-s | Edit that breaks a test until the agent is told (median) | 1097 ms (1093–1105) | 1112 ms (1098–1135) | +1% noise |
| size-s | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-s | CPU with no edits: the busiest daemon, plus the store process | 0.1 % core (0.1–0.2) | 0.2 % core (0.2–0.3) | +86% noise |
| size-s | CPU per edit: daemons with their test runs, plus the store process | 0.2 s (0.2–0.3) | 0.3 s (0.2–0.3) | +12% noise |
| size-s | Daemon memory, peak | 215 MiB (212–219) | 216 MiB (211–222) | +0% noise |
| size-s | Daemon with its test runs, memory per worktree, peak | 758 MiB (734–774) | 747 MiB (696–786) | -1% noise |
| size-s | Store process memory, peak | 111 MiB (111–112) | 113 MiB (111–114) | +1% noise |
| size-s | Store writes that held the lock over 250 ms | 0 | 0 |  |
| size-s | Logged lock holds, total | 0 s | 0 s |  |
| size-s | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.1 s | 0.1 s | -13% noise |
| size-s | `squeal impact` memory, peak | 57 MiB (0–90) | 65 MiB (0–99) | +14% noise |
| size-l | Hook before each tool call (median) | 41 ms (38–45) | 51 ms (49–53) | +25% |
| size-l | Hook before each tool call (slowest 5%) | 70 ms (69–70) | 99 ms (80–131) | +42% |
| size-l | Hook after each batch of tool calls (median) | 60 ms (58–63) | 78 ms (74–82) | +29% |
| size-l | Hook after each batch of tool calls (slowest 5%) | 157 ms (149–171) | 204 ms (174–240) | +30% |
| size-l | Hook before each tool call (slowest 1%) | 129 ms (113–142) | 153 ms (143–170) | +18% |
| size-l | Hook after each batch of tool calls (slowest 1%) | 201 ms (161–261) | 231 ms (208–259) | +15% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 33 ms (3–55) | 37 ms (25–58) | +12% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 176 ms (173–181) | 167 ms (142–187) | -5% noise |
| size-l | `squeal status` (slowest 5%) | 141 ms (124–152) | 178 ms (166–188) | +25% |
| size-l | Edit that breaks a test until the agent is told (median) | 1212 ms (1198–1235) | 1256 ms (1225–1286) | +4% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.6) | 0.6 % core (0.4–0.9) | +43% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 1.7 s (1.5–2.0) | 1.9 s (1.8–2.0) | +12% noise |
| size-l | Daemon memory, peak | 579 MiB (559–599) | 556 MiB (519–583) | -4% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1348 MiB (1327–1363) | 1330 MiB (1300–1345) | -1% noise |
| size-l | Store process memory, peak | 265 MiB (252–286) | 253 MiB (212–305) | -5% noise |
| size-l | Store writes that held the lock over 250 ms | 12 (10–13) | 12 (11–13) | +3% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 911 ms (866–964) | 947 ms (915–1004) | +4% noise |
| size-l | Logged lock holds, total | 4.1 s (3.3–4.8) | 4.3 s (4.0–4.6) | +4% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.6) | 0.6 s (0.5–0.7) | +23% noise |
| size-l | `squeal impact` memory, peak | 225 MiB (216–231) | 232 MiB (230–235) | +3% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 7 of 18 cells: ref@0.1.810-r2 112 ms ⚠️, ref@0.1.810-r3 110 ms ⚠️, ref@0.1.811-r1 85 ms ⚠️, ref@0.1.811-r2 100 ms ⚠️, ref@0.1.811-r3 89 ms ⚠️, size-l@0.1.811-r1 131 ms ⚠️, size-l@0.1.811-r3 86 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 13 of 18 cells: ref@0.1.810-r1 91 ms ⚠️, ref@0.1.810-r2 207 ms ❌, ref@0.1.810-r3 138 ms ⚠️, ref@0.1.811-r1 145 ms ⚠️, ref@0.1.811-r2 159 ms ⚠️, ref@0.1.811-r3 114 ms ⚠️, size-s@0.1.811-r2 86 ms ⚠️, size-l@0.1.810-r1 171 ms ⚠️, size-l@0.1.810-r2 149 ms ⚠️, size-l@0.1.810-r3 153 ms ⚠️, size-l@0.1.811-r1 198 ms ⚠️, size-l@0.1.811-r2 240 ms ❌, size-l@0.1.811-r3 174 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 4 of 18 cells: ref@0.1.811-r3 1.32 x ⚠️, size-s@0.1.811-r2 1.31 x ⚠️, size-s@0.1.811-r3 1.41 x ⚠️, size-l@0.1.810-r1 1.30 x ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 18 cells: ref@0.1.810-r1 374 MiB ⚠️, ref@0.1.810-r2 356 MiB ⚠️, ref@0.1.810-r3 323 MiB ⚠️, ref@0.1.811-r1 382 MiB ⚠️, ref@0.1.811-r2 364 MiB ⚠️, ref@0.1.811-r3 305 MiB ⚠️, size-l@0.1.810-r1 559 MiB ⚠️, size-l@0.1.810-r2 578 MiB ⚠️, size-l@0.1.810-r3 599 MiB ⚠️, size-l@0.1.811-r1 566 MiB ⚠️, size-l@0.1.811-r2 519 MiB ⚠️, size-l@0.1.811-r3 583 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 18 cells: size-l@0.1.810-r1 1327 MiB ⚠️, size-l@0.1.810-r2 1355 MiB ⚠️, size-l@0.1.810-r3 1363 MiB ⚠️, size-l@0.1.811-r1 1344 MiB ⚠️, size-l@0.1.811-r2 1300 MiB ⚠️, size-l@0.1.811-r3 1345 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 18 cells: size-l@0.1.810-r1 13 ❌, size-l@0.1.810-r2 10 ❌, size-l@0.1.810-r3 12 ❌, size-l@0.1.811-r1 12 ❌, size-l@0.1.811-r2 11 ❌, size-l@0.1.811-r3 13 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.810-r1: SHA-256 2397→2335 MiB/s, steal 0.1%
- ref@0.1.810-r2: SHA-256 2233→2326 MiB/s, steal 1.7%
- ref@0.1.810-r3: SHA-256 2265→2280 MiB/s, steal 1.0%
- ref@0.1.811-r1: SHA-256 2325→2297 MiB/s, steal 0.4%
- ref@0.1.811-r2: SHA-256 2268→2238 MiB/s, steal 1.6%
- ref@0.1.811-r3: SHA-256 2273→2284 MiB/s, steal 0.5%
- size-s@0.1.810-r1: SHA-256 2374→2431 MiB/s, steal 0.0%
- size-s@0.1.810-r2: SHA-256 2413→2312 MiB/s, steal 0.0%
- size-s@0.1.810-r3: SHA-256 2412→2324 MiB/s, steal 0.0%
- size-s@0.1.811-r1: SHA-256 2318→2385 MiB/s, steal 0.0%
- size-s@0.1.811-r2: SHA-256 2282→2289 MiB/s, steal 0.1%
- size-s@0.1.811-r3: SHA-256 2338→2428 MiB/s, steal 0.0%
- size-l@0.1.810-r1: SHA-256 2352→2333 MiB/s, steal 0.3%
- size-l@0.1.810-r2: SHA-256 2317→2469 MiB/s, steal 0.1%
- size-l@0.1.810-r3: SHA-256 2474→2218 MiB/s, steal 0.3%
- size-l@0.1.811-r1: SHA-256 2352→2184 MiB/s, steal 0.5%
- size-l@0.1.811-r2: SHA-256 2210→2301 MiB/s, steal 1.3%
- size-l@0.1.811-r3: SHA-256 2137→2330 MiB/s, steal 1.5%

## Every metric

| Metric | Healthy | Warn | ref@0.1.810-r1 | ref@0.1.810-r2 | ref@0.1.810-r3 | ref@0.1.811-r1 | ref@0.1.811-r2 | ref@0.1.811-r3 | size-s@0.1.810-r1 | size-s@0.1.810-r2 | size-s@0.1.810-r3 | size-s@0.1.811-r1 | size-s@0.1.811-r2 | size-s@0.1.811-r3 | size-l@0.1.810-r1 | size-l@0.1.810-r2 | size-l@0.1.810-r3 | size-l@0.1.811-r1 | size-l@0.1.811-r2 | size-l@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 47 ms | 73 ms | 63 ms | 52 ms | 71 ms | 51 ms | 37 ms | 44 ms | 39 ms | 40 ms | 53 ms | 41 ms | 45 ms | 38 ms | 40 ms | 50 ms | 53 ms | 49 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 74 ms ✅ | 112 ms ⚠️ | 110 ms ⚠️ | 85 ms ⚠️ | 100 ms ⚠️ | 89 ms ⚠️ | 46 ms ✅ | 53 ms ✅ | 47 ms ✅ | 51 ms ✅ | 64 ms ✅ | 51 ms ✅ | 70 ms ✅ | 70 ms ✅ | 69 ms ✅ | 131 ms ⚠️ | 80 ms ✅ | 86 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 58 ms | 95 ms | 83 ms | 73 ms | 94 ms | 64 ms | 44 ms | 51 ms | 45 ms | 47 ms | 64 ms | 48 ms | 63 ms | 59 ms | 58 ms | 74 ms | 82 ms | 78 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 91 ms ⚠️ | 207 ms ❌ | 138 ms ⚠️ | 145 ms ⚠️ | 159 ms ⚠️ | 114 ms ⚠️ | 53 ms ✅ | 70 ms ✅ | 58 ms ✅ | 63 ms ✅ | 86 ms ⚠️ | 61 ms ✅ | 171 ms ⚠️ | 149 ms ⚠️ | 153 ms ⚠️ | 198 ms ⚠️ | 240 ms ❌ | 174 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 81 ms | 134 ms | 137 ms | 112 ms | 126 ms | 95 ms | 47 ms | 53 ms | 50 ms | 53 ms | 72 ms | 53 ms | 132 ms | 142 ms | 113 ms | 143 ms | 170 ms | 144 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 83 ms | 140 ms | 144 ms | 119 ms | 133 ms | 96 ms | 48 ms | 53 ms | 51 ms | 53 ms | 74 ms | 54 ms | 148 ms | 161 ms | 124 ms | 146 ms | 193 ms | 159 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 98 ms | 216 ms | 158 ms | 199 ms | 166 ms | 117 ms | 57 ms | 76 ms | 59 ms | 64 ms | 119 ms | 73 ms | 261 ms | 161 ms | 181 ms | 208 ms | 259 ms | 225 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 100 ms | 219 ms | 165 ms | 216 ms | 167 ms | 118 ms | 58 ms | 79 ms | 59 ms | 65 ms | 130 ms | 77 ms | 292 ms | 165 ms | 190 ms | 209 ms | 265 ms | 242 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 26 ms | 3 ms | 9 ms | 41 ms | 20 ms | 1 ms | 1 ms | 1 ms | 1 ms | 1 ms | 1 ms | 55 ms | 40 ms | 3 ms | 58 ms | 25 ms | 27 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 26 ms | 3 ms | 9 ms | 41 ms | 20 ms | 1 ms | 1 ms | 1 ms | 1 ms | 1 ms | 1 ms | 55 ms | 40 ms | 3 ms | 58 ms | 25 ms | 27 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 88 ms ✅ | 140 ms ✅ | 107 ms ✅ | 104 ms ✅ | 134 ms ✅ | 108 ms ✅ | 58 ms ✅ | 68 ms ✅ | 73 ms ✅ | 62 ms ✅ | 74 ms ✅ | 72 ms ✅ | 176 ms ✅ | 181 ms ✅ | 173 ms ✅ | 142 ms ✅ | 187 ms ✅ | 172 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 103 ms ✅ | 173 ms ✅ | 102 ms ✅ | 86 ms ✅ | 248 ms ✅ | 95 ms ✅ | 59 ms ✅ | 81 ms ✅ | 63 ms ✅ | 62 ms ✅ | 65 ms ✅ | 54 ms ✅ | 198 ms ✅ | 205 ms ✅ | 179 ms ✅ | 305 ms ✅ | 216 ms ✅ | 206 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 121 ms ✅ | 228 ms ✅ | 171 ms ✅ | 152 ms ✅ | 222 ms ✅ | 155 ms ✅ | 84 ms ✅ | 117 ms ✅ | 93 ms ✅ | 93 ms ✅ | 136 ms ✅ | 94 ms ✅ | 149 ms ✅ | 124 ms ✅ | 152 ms ✅ | 166 ms ✅ | 179 ms ✅ | 188 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 124 ms ✅ | 220 ms ✅ | 183 ms ✅ | 131 ms ✅ | 189 ms ✅ | 131 ms ✅ | 82 ms ✅ | 111 ms ✅ | 85 ms ✅ | 90 ms ✅ | 144 ms ✅ | 103 ms ✅ | 160 ms ✅ | 125 ms ✅ | 132 ms ✅ | 175 ms ✅ | 194 ms ✅ | 175 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 402 ms ✅ | 558 ms ✅ | 450 ms ✅ | 370 ms ✅ | 372 ms ✅ | 556 ms ✅ | 303 ms ✅ | 298 ms ✅ | 301 ms ✅ | 403 ms ✅ | 390 ms ✅ | 406 ms ✅ | 388 ms ✅ | 362 ms ✅ | 297 ms ✅ | 358 ms ✅ | 470 ms ✅ | 591 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.23 x ✅ | 1.29 x ✅ | 1.27 x ✅ | 1.27 x ✅ | 1.25 x ✅ | 1.32 x ⚠️ | 1.27 x ✅ | 1.25 x ✅ | 1.22 x ✅ | 1.30 x ✅ | 1.31 x ⚠️ | 1.41 x ⚠️ | 1.30 x ⚠️ | 1.13 x ✅ | 1.28 x ✅ | 1.26 x ✅ | 1.18 x ✅ | 1.15 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 40 s | 52 s | 44 s | 40 s | 46 s | 48 s | 7.8 s | 7.9 s | 7.8 s | 9.0 s | 9.0 s | 10 s | 158 s | 144 s | 147 s | 153 s | 185 s | 172 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1137 ms ✅ | 1278 ms ✅ | 1206 ms ✅ | 1137 ms ✅ | 1219 ms ✅ | 1157 ms ✅ | 1094 ms ✅ | 1105 ms ✅ | 1093 ms ✅ | 1098 ms ✅ | 1135 ms ✅ | 1104 ms ✅ | 1235 ms ✅ | 1201 ms ✅ | 1198 ms ✅ | 1257 ms ✅ | 1286 ms ✅ | 1225 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1438 ms ✅ | 1621 ms ✅ | 1598 ms ✅ | 1076 ms ✅ | 1550 ms ✅ | 1476 ms ✅ | 404 ms ✅ | 434 ms ✅ | 402 ms ✅ | 410 ms ✅ | 1434 ms ✅ | 409 ms ✅ | 1598 ms ✅ | 1562 ms ✅ | 1543 ms ✅ | 1614 ms ✅ | 1703 ms ✅ | 1706 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3503 ms ✅ | 5783 ms ✅ | 4102 ms ✅ | 3487 ms ✅ | 5206 ms ✅ | 4623 ms ✅ | 1946 ms ✅ | 1982 ms ✅ | 1963 ms ✅ | 1965 ms ✅ | 2011 ms ✅ | 2008 ms ✅ | 4627 ms ✅ | 3521 ms ✅ | 3502 ms ✅ | 6303 ms ✅ | 4697 ms ✅ | 3581 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 38 s ✅ | 44 s ✅ | 48 s ✅ | 43 s ✅ | 50 s ✅ | 38 s ✅ | 7.5 s ✅ | 8.5 s ✅ | 7.4 s ✅ | 7.4 s ✅ | 8.5 s ✅ | 7.4 s ✅ | 156 s ✅ | 138 s ✅ | 161 s ✅ | 154 s ✅ | 156 s ✅ | 154 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.2 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.4 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.9 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 374 MiB ⚠️ | 356 MiB ⚠️ | 323 MiB ⚠️ | 382 MiB ⚠️ | 364 MiB ⚠️ | 305 MiB ⚠️ | 219 MiB ✅ | 212 MiB ✅ | 216 MiB ✅ | 216 MiB ✅ | 222 MiB ✅ | 211 MiB ✅ | 559 MiB ⚠️ | 578 MiB ⚠️ | 599 MiB ⚠️ | 566 MiB ⚠️ | 519 MiB ⚠️ | 583 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 964 MiB ✅ | 971 MiB ✅ | 967 MiB ✅ | 1007 MiB ✅ | 1016 MiB ✅ | 965 MiB ✅ | 734 MiB ✅ | 766 MiB ✅ | 774 MiB ✅ | 760 MiB ✅ | 786 MiB ✅ | 696 MiB ✅ | 1327 MiB ⚠️ | 1355 MiB ⚠️ | 1363 MiB ⚠️ | 1344 MiB ⚠️ | 1300 MiB ⚠️ | 1345 MiB ⚠️ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.8 s | 1.4 s | 1.1 s | 1.0 s | 1.2 s | 0.9 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 2.0 s | 1.5 s | 1.7 s | 2.0 s | 2.0 s | 1.8 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 1.3 s | 1.1 s | 0.9 s | 1.1 s | 0.8 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.4 s | 0.3 s | 2.4 s | 1.7 s | 2.1 s | 2.8 s | 2.6 s | 2.2 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 143 MiB | 145 MiB | 147 MiB | 143 MiB | 140 MiB | 147 MiB | 112 MiB | 111 MiB | 111 MiB | 111 MiB | 113 MiB | 114 MiB | 252 MiB | 286 MiB | 259 MiB | 241 MiB | 212 MiB | 305 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 13 ❌ | 10 ❌ | 12 ❌ | 12 ❌ | 11 ❌ | 13 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 21 MiB | 18 MiB | 19 MiB | 22 MiB | 19 MiB | 19 MiB | 6.7 MiB | 8.1 MiB | 6.7 MiB | 7.8 MiB | 7.7 MiB | 7.6 MiB | 57 MiB | 63 MiB | 57 MiB | 57 MiB | 57 MiB | 56 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 1722 | 1722 | 1722 | 1722 | 1722 | 1722 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 0.9 s | 1.8 s | 2.7 s | 1.1 s | 1.9 s | 1.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 3.8 s | 2.8 s | 3.0 s | 6.5 s | 4.3 s | 5.6 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.2 s | 0.1 s | 0.1 s | 0.1 s | 0.1 s | 0.1 s | 0.1 s | 0.5 s | 0.4 s | 0.6 s | 0.7 s | 0.5 s | 0.5 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 104 MiB | 137 MiB | 131 MiB | 95 MiB | 132 MiB | 142 MiB | 0 MiB | 82 MiB | 90 MiB | 99 MiB | 98 MiB | 0 MiB | 216 MiB | 231 MiB | 228 MiB | 230 MiB | 235 MiB | 231 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 964 ms | 866 ms | 902 ms | 922 ms | 915 ms | 1004 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 4.8 s | 3.3 s | 4.3 s | 4.2 s | 4.0 s | 4.6 s |
