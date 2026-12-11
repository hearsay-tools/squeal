# Squeal performance scorecard

Squeal 0.1.786 vs 0.1.788 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2047 MiB/s · 2026-12-11T06:46:42.739Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 87 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 83 | 100 | 100 | 76 | 78 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.786-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.786-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.786-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.788-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.788-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.788-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| size-l@0.1.786-r1 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.786-r2 | 2000 | 1 | 0% | 0 | ✅ | 78 | 88 | 100 | 100 | 50 | 50 |
| size-l@0.1.786-r3 | 2000 | 1 | 0% | 0 | ✅ | 78 | 88 | 100 | 100 | 50 | 50 |
| size-l@0.1.788-r1 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| size-l@0.1.788-r2 | 2000 | 1 | 0% | 0 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| size-l@0.1.788-r3 | 2000 | 1 | 0% | 0 | ✅ | 81 | 88 | 100 | 100 | 67 | 50 |
| wt-3@0.1.786-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.786-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.786-r3 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.788-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.788-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.788-r3 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |

## 0.1.786 compared with 0.1.788 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.786 | 3 | ✅ | 94 (94–94) |  |  |  |  |  |  |
| ref | 0.1.788 | 3 | ✅ | 94 (94–94) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| size-l | 0.1.786 | 3 | ✅ | 79 (78–81) |  |  |  |  |  |  |
| size-l | 0.1.788 | 3 | ✅ | 80 (78–81) | +1 noise | -4 | +0 | +0 | +11 | +0 |
| wt-3 | 0.1.786 | 3 | ✅ | 88 (87–92) |  |  |  |  |  |  |
| wt-3 | 0.1.788 | 3 | ✅ | 89 (87–94) | +1 noise | +4 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.786 | 0.1.788 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 46 ms (43–50) | 47 ms (45–51) | +3% noise |
| ref | Hook before each tool call (slowest 5%) | 75 ms (73–76) | 76 ms (72–79) | +1% noise |
| ref | Hook after each batch of tool calls (median) | 56 ms (52–59) | 65 ms (54–75) | +17% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 83 ms (83–84) | 89 ms (82–97) | +7% noise |
| ref | Hook before each tool call (slowest 1%) | 78 ms (78–79) | 83 ms (78–88) | +5% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 96 ms (85–115) | 98 ms (89–109) | +2% noise |
| ref | Hook write wait for the daemon main thread (longest) | 15 ms (1–22) | 9.7 ms (1–24) | -34% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 94 ms (85–105) | 94 ms (90–101) | +0% noise |
| ref | `squeal status` (slowest 5%) | 129 ms (120–146) | 124 ms (117–138) | -4% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1133 ms (1131–1136) | 1140 ms (1134–1149) | +1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.3) | 0.3 % core (0.2–0.4) | +20% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.7–0.8) | 0.8 s (0.8–0.9) | +6% noise |
| ref | Daemon memory, peak | 386 MiB (368–408) | 379 MiB (361–409) | -2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1030 MiB (1005–1050) | 998 MiB (996–1000) | -3% |
| ref | Store process memory, peak | 150 MiB (148–152) | 146 MiB (145–148) | -3% |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -15% noise |
| ref | `squeal impact` memory, peak | 122 MiB (98–138) | 113 MiB (93–145) | -7% noise |
| size-l | Hook before each tool call (median) | 45 ms (44–47) | 44 ms (43–45) | -2% noise |
| size-l | Hook before each tool call (slowest 5%) | 68 ms (64–74) | 70 ms (62–82) | +2% noise |
| size-l | Hook after each batch of tool calls (median) | 69 ms (66–71) | 65 ms (63–68) | -6% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 169 ms (163–175) | 167 ms (157–177) | -1% noise |
| size-l | Hook before each tool call (slowest 1%) | 134 ms (127–142) | 143 ms (135–152) | +6% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 175 ms (167–180) | 178 ms (160–201) | +2% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 21 ms (1–47) | 17 ms (4–31) | -20% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 168 ms (163–174) | 190 ms (178–209) | +14% |
| size-l | `squeal status` (slowest 5%) | 165 ms (161–168) | 150 ms (147–152) | -9% |
| size-l | Edit that breaks a test until the agent is told (median) | 1227 ms (1216–1235) | 1228 ms (1218–1242) | +0% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.4 % core (0.3–0.4) | +19% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 1.7 s (1.7–1.8) | 1.7 s (1.6–1.7) | -2% noise |
| size-l | Daemon memory, peak | 589 MiB (563–602) | 513 MiB (469–563) | -13% |
| size-l | Daemon with its test runs, memory per worktree, peak | 1396 MiB (1368–1432) | 1294 MiB (1268–1331) | -7% |
| size-l | Store process memory, peak | 273 MiB (243–315) | 277 MiB (245–317) | +1% noise |
| size-l | Store writes that held the lock over 250 ms | 11 | 12 (11–12) | +6% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1693 ms (1633–1799) | 1608 ms (1577–1664) | -5% noise |
| size-l | Logged lock holds, total | 4.6 s (4.5–4.8) | 4.9 s (4.8–5.1) | +7% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s | 0.5 s | -4% noise |
| size-l | `squeal impact` memory, peak | 215 MiB (195–235) | 218 MiB (201–231) | +1% noise |
| wt-3 | Hook before each tool call (median) | 45 ms (44–46) | 47 ms (46–48) | +4% |
| wt-3 | Hook before each tool call (slowest 5%) | 85 ms (80–88) | 81 ms (77–85) | -4% noise |
| wt-3 | Hook after each batch of tool calls (median) | 58 ms (57–60) | 62 ms (60–64) | +6% |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 100 ms (97–103) | 102 ms (94–114) | +2% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 98 ms (94–103) | 100 ms (97–104) | +2% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 117 ms (108–125) | 120 ms (108–134) | +3% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 8.3 ms (5–14) | 13 ms (4–27) | +56% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 89 ms (84–92) | 98 ms (95–100) | +10% |
| wt-3 | `squeal status` (slowest 5%) | 148 ms (144–155) | 135 ms (127–140) | -9% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1143 ms (1138–1145) | 1149 ms (1143–1157) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.4 % core (0.3–0.5) | +23% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s | 0.2 s | +2% noise |
| wt-3 | Daemon memory, peak | 411 MiB (403–416) | 411 MiB (398–430) | -0% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 699 MiB (671–714) | 653 MiB (643–660) | -7% |
| wt-3 | Store process memory, peak | 207 MiB (202–210) | 220 MiB (200–252) | +6% noise |
| wt-3 | Store writes that held the lock over 250 ms | 1.7 (0–3) | 1.7 (0–3) | +0% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 256 ms (253–258) | 265 ms (257–272) | +4% noise |
| wt-3 | Logged lock holds, total | 0.4 s (0–0.8) | 0.4 s (0–0.8) | +1% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -1% noise |
| wt-3 | `squeal impact` memory, peak | 118 MiB (103–148) | 126 MiB (98–146) | +7% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 6 of 18 cells: size-l@0.1.788-r2 82 ms ⚠️, wt-3@0.1.786-r1 88 ms ⚠️, wt-3@0.1.786-r2 80 ms ⚠️, wt-3@0.1.786-r3 86 ms ⚠️, wt-3@0.1.788-r1 85 ms ⚠️, wt-3@0.1.788-r2 82 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.786-r1 84 ms ⚠️, ref@0.1.786-r2 83 ms ⚠️, ref@0.1.786-r3 83 ms ⚠️, ref@0.1.788-r1 82 ms ⚠️, ref@0.1.788-r2 88 ms ⚠️, ref@0.1.788-r3 97 ms ⚠️, size-l@0.1.786-r1 163 ms ⚠️, size-l@0.1.786-r2 168 ms ⚠️, size-l@0.1.786-r3 175 ms ⚠️, size-l@0.1.788-r1 177 ms ⚠️, size-l@0.1.788-r2 166 ms ⚠️, size-l@0.1.788-r3 157 ms ⚠️, wt-3@0.1.786-r1 97 ms ⚠️, wt-3@0.1.786-r2 103 ms ⚠️, wt-3@0.1.786-r3 100 ms ⚠️, wt-3@0.1.788-r1 94 ms ⚠️, wt-3@0.1.788-r2 114 ms ⚠️, wt-3@0.1.788-r3 99 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.786-r1 408 MiB ⚠️, ref@0.1.786-r2 382 MiB ⚠️, ref@0.1.786-r3 368 MiB ⚠️, ref@0.1.788-r1 368 MiB ⚠️, ref@0.1.788-r2 409 MiB ⚠️, ref@0.1.788-r3 361 MiB ⚠️, size-l@0.1.786-r1 563 MiB ⚠️, size-l@0.1.786-r2 602 MiB ❌, size-l@0.1.786-r3 602 MiB ❌, size-l@0.1.788-r1 563 MiB ⚠️, size-l@0.1.788-r2 469 MiB ⚠️, size-l@0.1.788-r3 507 MiB ⚠️, wt-3@0.1.786-r1 416 MiB ⚠️, wt-3@0.1.786-r2 403 MiB ⚠️, wt-3@0.1.786-r3 415 MiB ⚠️, wt-3@0.1.788-r1 398 MiB ⚠️, wt-3@0.1.788-r2 404 MiB ⚠️, wt-3@0.1.788-r3 430 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 18 cells: size-l@0.1.786-r1 1368 MiB ⚠️, size-l@0.1.786-r2 1388 MiB ⚠️, size-l@0.1.786-r3 1432 MiB ⚠️, size-l@0.1.788-r1 1331 MiB ⚠️, size-l@0.1.788-r2 1268 MiB ⚠️, size-l@0.1.788-r3 1284 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 10 of 18 cells: size-l@0.1.786-r1 11 ❌, size-l@0.1.786-r2 11 ❌, size-l@0.1.786-r3 11 ❌, size-l@0.1.788-r1 11 ❌, size-l@0.1.788-r2 12 ❌, size-l@0.1.788-r3 12 ❌, wt-3@0.1.786-r1 2 ⚠️, wt-3@0.1.786-r2 3 ⚠️, wt-3@0.1.788-r1 2 ⚠️, wt-3@0.1.788-r2 3 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.786-r1: SHA-256 2048→2049 MiB/s, steal 0.0%
- ref@0.1.786-r2: SHA-256 2040→2044 MiB/s, steal 0.0%
- ref@0.1.786-r3: SHA-256 2029→2051 MiB/s, steal 0.0%
- ref@0.1.788-r1: SHA-256 2045→2043 MiB/s, steal 0.0%
- ref@0.1.788-r2: SHA-256 2046→2019 MiB/s, steal 0.0%
- ref@0.1.788-r3: SHA-256 2051→2045 MiB/s, steal 0.0%
- size-l@0.1.786-r1: SHA-256 1987→2016 MiB/s, steal 0.0%
- size-l@0.1.786-r2: SHA-256 2043→2045 MiB/s, steal 0.0%
- size-l@0.1.786-r3: SHA-256 2054→2047 MiB/s, steal 0.0%
- size-l@0.1.788-r1: SHA-256 2051→1992 MiB/s, steal 0.0%
- size-l@0.1.788-r2: SHA-256 2048→2051 MiB/s, steal 0.0%
- size-l@0.1.788-r3: SHA-256 2047→2051 MiB/s, steal 0.0%
- wt-3@0.1.786-r1: SHA-256 2054→2053 MiB/s, steal 0.0%
- wt-3@0.1.786-r2: SHA-256 2040→2049 MiB/s, steal 0.0%
- wt-3@0.1.786-r3: SHA-256 2027→2050 MiB/s, steal 0.0%
- wt-3@0.1.788-r1: SHA-256 2056→2047 MiB/s, steal 0.0%
- wt-3@0.1.788-r2: SHA-256 2042→2021 MiB/s, steal 0.0%
- wt-3@0.1.788-r3: SHA-256 2050→2026 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.786-r1 | ref@0.1.786-r2 | ref@0.1.786-r3 | ref@0.1.788-r1 | ref@0.1.788-r2 | ref@0.1.788-r3 | size-l@0.1.786-r1 | size-l@0.1.786-r2 | size-l@0.1.786-r3 | size-l@0.1.788-r1 | size-l@0.1.788-r2 | size-l@0.1.788-r3 | wt-3@0.1.786-r1 | wt-3@0.1.786-r2 | wt-3@0.1.786-r3 | wt-3@0.1.788-r1 | wt-3@0.1.788-r2 | wt-3@0.1.788-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 50 ms | 43 ms | 44 ms | 46 ms | 45 ms | 51 ms | 45 ms | 44 ms | 47 ms | 45 ms | 44 ms | 43 ms | 44 ms | 46 ms | 45 ms | 48 ms | 47 ms | 46 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 76 ms ✅ | 76 ms ✅ | 73 ms ✅ | 76 ms ✅ | 79 ms ✅ | 72 ms ✅ | 74 ms ✅ | 64 ms ✅ | 68 ms ✅ | 62 ms ✅ | 82 ms ⚠️ | 65 ms ✅ | 88 ms ⚠️ | 80 ms ⚠️ | 86 ms ⚠️ | 85 ms ⚠️ | 82 ms ⚠️ | 77 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 59 ms | 52 ms | 56 ms | 54 ms | 66 ms | 75 ms | 66 ms | 70 ms | 71 ms | 68 ms | 65 ms | 63 ms | 58 ms | 60 ms | 57 ms | 60 ms | 64 ms | 62 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 84 ms ⚠️ | 83 ms ⚠️ | 83 ms ⚠️ | 82 ms ⚠️ | 88 ms ⚠️ | 97 ms ⚠️ | 163 ms ⚠️ | 168 ms ⚠️ | 175 ms ⚠️ | 177 ms ⚠️ | 166 ms ⚠️ | 157 ms ⚠️ | 97 ms ⚠️ | 103 ms ⚠️ | 100 ms ⚠️ | 94 ms ⚠️ | 114 ms ⚠️ | 99 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 79 ms | 79 ms | 78 ms | 78 ms | 82 ms | 88 ms | 142 ms | 135 ms | 127 ms | 135 ms | 142 ms | 152 ms | 103 ms | 98 ms | 94 ms | 100 ms | 104 ms | 97 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 79 ms | 79 ms | 79 ms | 78 ms | 82 ms | 92 ms | 159 ms | 153 ms | 141 ms | 153 ms | 157 ms | 174 ms | 113 ms | 119 ms | 97 ms | 108 ms | 116 ms | 98 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 85 ms | 87 ms | 115 ms | 95 ms | 89 ms | 109 ms | 167 ms | 177 ms | 180 ms | 201 ms | 172 ms | 160 ms | 125 ms | 108 ms | 118 ms | 108 ms | 117 ms | 134 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 85 ms | 88 ms | 126 ms | 100 ms | 90 ms | 112 ms | 168 ms | 179 ms | 180 ms | 208 ms | 174 ms | 161 ms | 129 ms | 109 ms | 118 ms | 125 ms | 123 ms | 165 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 21 ms | 22 ms | 4 ms | 24 ms | 1 ms | 1 ms | 16 ms | 47 ms | 4 ms | 16 ms | 31 ms | 5 ms | 14 ms | 6 ms | 3 ms | 8 ms | 27 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 21 ms | 22 ms | 4 ms | 24 ms | 1 ms | 1 ms | 16 ms | 47 ms | 4 ms | 16 ms | 31 ms | 5 ms | 14 ms | 6 ms | 4 ms | 8 ms | 27 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 105 ms ✅ | 92 ms ✅ | 85 ms ✅ | 92 ms ✅ | 101 ms ✅ | 90 ms ✅ | 165 ms ✅ | 163 ms ✅ | 174 ms ✅ | 178 ms ✅ | 184 ms ✅ | 209 ms ✅ | 92 ms ✅ | 89 ms ✅ | 84 ms ✅ | 98 ms ✅ | 95 ms ✅ | 100 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 105 ms ✅ | 136 ms ✅ | 97 ms ✅ | 88 ms ✅ | 147 ms ✅ | 94 ms ✅ | 211 ms ✅ | 204 ms ✅ | 273 ms ✅ | 204 ms ✅ | 225 ms ✅ | 239 ms ✅ | 116 ms ✅ | 129 ms ✅ | 147 ms ✅ | 114 ms ✅ | 132 ms ✅ | 145 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 146 ms ✅ | 120 ms ✅ | 121 ms ✅ | 119 ms ✅ | 117 ms ✅ | 138 ms ✅ | 168 ms ✅ | 165 ms ✅ | 161 ms ✅ | 151 ms ✅ | 152 ms ✅ | 147 ms ✅ | 144 ms ✅ | 147 ms ✅ | 155 ms ✅ | 137 ms ✅ | 127 ms ✅ | 140 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 122 ms ✅ | 115 ms ✅ | 119 ms ✅ | 116 ms ✅ | 120 ms ✅ | 132 ms ✅ | 167 ms ✅ | 164 ms ✅ | 166 ms ✅ | 157 ms ✅ | 142 ms ✅ | 146 ms ✅ | 141 ms ✅ | 144 ms ✅ | 134 ms ✅ | 128 ms ✅ | 141 ms ✅ | 133 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 371 ms ✅ | 380 ms ✅ | 374 ms ✅ | 374 ms ✅ | 374 ms ✅ | 364 ms ✅ | 370 ms ✅ | 384 ms ✅ | 376 ms ✅ | 366 ms ✅ | 402 ms ✅ | 366 ms ✅ | 381 ms ✅ | 453 ms ✅ | 378 ms ✅ | 378 ms ✅ | 390 ms ✅ | 378 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 262 ms ✅ | 272 ms ✅ | 264 ms ✅ | 258 ms ✅ | 260 ms ✅ | 254 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.24 x ✅ | 1.20 x ✅ | 1.22 x ✅ | 1.23 x ✅ | 1.27 x ✅ | 1.24 x ✅ | 1.21 x ✅ | 1.24 x ✅ | 1.24 x ✅ | 1.25 x ✅ | 1.26 x ✅ | 1.24 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 39 s | 38 s | 37 s | 38 s | 39 s | 37 s | 151 s | 150 s | 150 s | 150 s | 154 s | 150 s | 38 s | 38 s | 38 s | 37 s | 38 s | 38 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1136 ms ✅ | 1131 ms ✅ | 1132 ms ✅ | 1134 ms ✅ | 1138 ms ✅ | 1149 ms ✅ | 1216 ms ✅ | 1230 ms ✅ | 1235 ms ✅ | 1242 ms ✅ | 1224 ms ✅ | 1218 ms ✅ | 1138 ms ✅ | 1145 ms ✅ | 1144 ms ✅ | 1147 ms ✅ | 1157 ms ✅ | 1143 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1463 ms ✅ | 1444 ms ✅ | 967 ms ✅ | 1445 ms ✅ | 1475 ms ✅ | 1499 ms ✅ | 1590 ms ✅ | 1599 ms ✅ | 1593 ms ✅ | 1598 ms ✅ | 1601 ms ✅ | 1570 ms ✅ | 1447 ms ✅ | 1443 ms ✅ | 1444 ms ✅ | 1450 ms ✅ | 1450 ms ✅ | 1445 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3523 ms ✅ | 3478 ms ✅ | 3490 ms ✅ | 3502 ms ✅ | 3474 ms ✅ | 3517 ms ✅ | 4131 ms ✅ | 3572 ms ✅ | 3649 ms ✅ | 3577 ms ✅ | 3566 ms ✅ | 3566 ms ✅ | 3518 ms ✅ | 3493 ms ✅ | 3508 ms ✅ | 3469 ms ✅ | 3501 ms ✅ | 3504 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 36 s ✅ | 36 s ✅ | 36 s ✅ | 37 s ✅ | 39 s ✅ | 36 s ✅ | 147 s ✅ | 148 s ✅ | 149 s ✅ | 149 s ✅ | 149 s ✅ | 147 s ✅ | 103 s ✅ | 93 s ✅ | 107 s ✅ | 104 s ✅ | 109 s ✅ | 106 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 408 MiB ⚠️ | 382 MiB ⚠️ | 368 MiB ⚠️ | 368 MiB ⚠️ | 409 MiB ⚠️ | 361 MiB ⚠️ | 563 MiB ⚠️ | 602 MiB ❌ | 602 MiB ❌ | 563 MiB ⚠️ | 469 MiB ⚠️ | 507 MiB ⚠️ | 416 MiB ⚠️ | 403 MiB ⚠️ | 415 MiB ⚠️ | 398 MiB ⚠️ | 404 MiB ⚠️ | 430 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1005 MiB ✅ | 1036 MiB ✅ | 1050 MiB ✅ | 998 MiB ✅ | 1000 MiB ✅ | 996 MiB ✅ | 1368 MiB ⚠️ | 1388 MiB ⚠️ | 1432 MiB ⚠️ | 1331 MiB ⚠️ | 1268 MiB ⚠️ | 1284 MiB ⚠️ | 713 MiB ✅ | 671 MiB ✅ | 714 MiB ✅ | 660 MiB ✅ | 654 MiB ✅ | 643 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.8 s | 0.7 s | 0.8 s | 0.8 s | 0.8 s | 0.9 s | 1.7 s | 1.7 s | 1.8 s | 1.7 s | 1.7 s | 1.6 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.6 s | 0.6 s | 0.7 s | 0.6 s | 0.8 s | 2.1 s | 2.3 s | 2.3 s | 2.2 s | 2.1 s | 2.1 s | 1.6 s | 1.5 s | 1.6 s | 1.7 s | 1.6 s | 1.5 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 150 MiB | 152 MiB | 148 MiB | 146 MiB | 148 MiB | 145 MiB | 243 MiB | 261 MiB | 315 MiB | 245 MiB | 269 MiB | 317 MiB | 202 MiB | 209 MiB | 210 MiB | 252 MiB | 200 MiB | 209 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 11 ❌ | 11 ❌ | 11 ❌ | 11 ❌ | 12 ❌ | 12 ❌ | 2 ⚠️ | 3 ⚠️ | 0 ✅ | 2 ⚠️ | 3 ⚠️ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 20 MiB | 57 MiB | 57 MiB | 57 MiB | 56 MiB | 57 MiB | 57 MiB | 36 MiB | 37 MiB | 35 MiB | 35 MiB | 37 MiB | 36 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 0 ms | 2 ms | 0 ms | 1 ms | 1 ms | 1 ms | 0 ms | 0 ms | 3 ms | 0 ms | 39 ms | 37 ms | 40 ms | 40 ms | 38 ms | 38 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 0.9 s | 0.8 s | 0.8 s | 0.9 s | 1.5 s | 1.2 s | 2.7 s | 3.2 s | 2.8 s | 2.7 s | 2.9 s | 2.8 s | 2.2 s | 2.3 s | 2.5 s | 2.3 s | 2.8 s | 2.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.5 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 138 MiB | 132 MiB | 98 MiB | 102 MiB | 93 MiB | 145 MiB | 195 MiB | 235 MiB | 215 MiB | 231 MiB | 201 MiB | 222 MiB | 103 MiB | 104 MiB | 148 MiB | 146 MiB | 134 MiB | 98 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 1648 ms | 1633 ms | 1799 ms | 1577 ms | 1664 ms | 1583 ms | 258 ms | 253 ms | n/a | 257 ms | 272 ms | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 4.5 s | 4.6 s | 4.8 s | 4.8 s | 5.1 s | 5.0 s | 0.5 s | 0.8 s | 0 s | 0.5 s | 0.8 s | 0 s |
