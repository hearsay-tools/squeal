# Squeal performance scorecard

Squeal 0.1.755 vs 0.1.756 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1991 MiB/s · 2026-12-05T11:01:13.053Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 86 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 79 | 100 | 97 | 83 | 71 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.755-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.755-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.755-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.756-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.756-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.756-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.755-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.755-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.755-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.756-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.756-r2 | 500 | 3 | 0% | 0 | ✅ | 84 | 88 | 100 | 100 | 83 | 50 |
| wt-3@0.1.756-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-6@0.1.755-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.755-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.755-r3 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.756-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.756-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.756-r3 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |

## 0.1.755 compared with 0.1.756 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.755 | 3 | ✅ | 93 (92–94) |  |  |  |  |  |  |
| ref | 0.1.756 | 3 | ✅ | 94 (94–94) | +1 noise | +4 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.755 | 3 | ✅ | 85 (82–87) |  |  |  |  |  |  |
| wt-3 | 0.1.756 | 3 | ✅ | 84 (82–87) | -1 noise | +4 | +0 | +0 | +0 | -8 |
| wt-6 | 0.1.755 | 3 | ✅ | 80 (80–80) |  |  |  |  |  |  |
| wt-6 | 0.1.756 | 3 | ✅ | 80 (80–80) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.755 | 0.1.756 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 47 ms (44–48) | 45 ms (43–50) | -3% noise |
| ref | Hook before each tool call (slowest 5%) | 78 ms (76–80) | 76 ms (71–78) | -3% noise |
| ref | Hook after each batch of tool calls (median) | 59 ms (55–62) | 60 ms (56–63) | +1% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 93 ms (85–98) | 90 ms (87–97) | -3% noise |
| ref | Hook before each tool call (slowest 1%) | 86 ms (83–89) | 85 ms (78–91) | -1% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 96 ms (88–101) | 97 ms (91–101) | +2% noise |
| ref | Hook write wait for the daemon main thread (longest) | 7.3 ms (1–17) | 10 ms (1–18) | +36% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 104 ms (95–109) | 115 ms (107–126) | +11% noise |
| ref | `squeal status` (slowest 5%) | 135 ms (123–147) | 130 ms (127–132) | -4% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1137 ms (1130–1148) | 1141 ms (1131–1153) | +0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.4 % core (0.4–0.5) | +33% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.8–0.9) | 0.8 s | -1% noise |
| ref | Daemon memory, peak | 402 MiB (372–459) | 396 MiB (390–404) | -2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1031 MiB (1000–1050) | 1058 MiB (1041–1078) | +3% noise |
| ref | Store process memory, peak | 151 MiB (150–153) | 150 MiB (149–151) | -1% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.3 s (0.2–0.3) | +3% noise |
| ref | `squeal impact` memory, peak | 136 MiB (131–139) | 134 MiB (125–143) | -1% noise |
| wt-3 | Hook before each tool call (median) | 48 ms (48–49) | 49 ms (47–51) | +2% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 86 ms (83–89) | 90 ms (78–96) | +5% noise |
| wt-3 | Hook after each batch of tool calls (median) | 62 ms (61–64) | 64 ms (59–67) | +3% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 102 ms (99–105) | 104 ms (95–111) | +1% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 103 ms (99–107) | 131 ms (93–187) | +27% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 115 ms (115–116) | 126 ms (111–140) | +9% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 8 ms (5–11) | 16 ms (11–21) | +100% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 114 ms (111–117) | 97 ms (94–102) | -15% |
| wt-3 | `squeal status` (slowest 5%) | 154 ms (151–156) | 157 ms (142–168) | +2% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1151 ms (1144–1161) | 1151 ms (1139–1161) | -0% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.4 % core | -4% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s | 0.2 s | +1% noise |
| wt-3 | Daemon memory, peak | 417 MiB (406–433) | 410 MiB (404–414) | -2% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 687 MiB (680–693) | 693 MiB (673–720) | +1% noise |
| wt-3 | Store process memory, peak | 191 MiB (182–199) | 204 MiB (200–211) | +7% |
| wt-3 | Store writes that held the lock over 250 ms | 3 (2–4) | 3.7 (3–4) | +22% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 280 ms (277–281) | 272 ms (257–286) | -3% noise |
| wt-3 | Logged lock holds, total | 0.8 s (0.5–1.1) | 1.0 s (0.8–1.1) | +20% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s (0.2–0.3) | -3% noise |
| wt-3 | `squeal impact` memory, peak | 140 MiB (132–149) | 143 MiB (138–147) | +3% noise |
| wt-6 | Hook before each tool call (median) | 50 ms (49–52) | 50 ms (49–51) | -0% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 93 ms (86–105) | 87 ms (81–91) | -7% noise |
| wt-6 | Hook after each batch of tool calls (median) | 67 ms (66–70) | 70 ms (67–72) | +4% noise |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 125 ms (122–131) | 122 ms (121–125) | -2% noise |
| wt-6 | Hook before each tool call (slowest 1%) | 119 ms (116–124) | 111 ms (110–112) | -7% |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 147 ms (142–153) | 145 ms (138–156) | -2% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 17 ms (5–24) | 12 ms (4–22) | -33% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-6 | Hook at session start (slowest) | 108 ms (101–120) | 119 ms (113–122) | +11% noise |
| wt-6 | `squeal status` (slowest 5%) | 177 ms (159–190) | 175 ms (170–183) | -1% noise |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1153 ms (1152–1155) | 1157 ms (1150–1166) | +0% noise |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.6) | 0.4 % core (0.4–0.5) | -8% noise |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s (0.1–0.3) | 0.3 s (0.2–0.4) | +38% noise |
| wt-6 | Daemon memory, peak | 415 MiB (405–422) | 401 MiB (338–466) | -3% noise |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 617 MiB (603–645) | 630 MiB (610–664) | +2% noise |
| wt-6 | Store process memory, peak | 274 MiB (260–290) | 268 MiB (250–295) | -2% noise |
| wt-6 | Store writes that held the lock over 250 ms | 12 (11–12) | 10 (9–11) | -14% noise |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 339 ms (330–346) | 319 ms (311–327) | -6% |
| wt-6 | Logged lock holds, total | 3.4 s (3.3–3.5) | 2.9 s (2.6–3.1) | -15% |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s (0.2–0.3) | +8% noise |
| wt-6 | `squeal impact` memory, peak | 143 MiB (133–148) | 141 MiB (130–155) | -1% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 12 of 18 cells: ref@0.1.755-r3 80 ms ⚠️, wt-3@0.1.755-r1 85 ms ⚠️, wt-3@0.1.755-r2 89 ms ⚠️, wt-3@0.1.755-r3 83 ms ⚠️, wt-3@0.1.756-r1 96 ms ⚠️, wt-3@0.1.756-r3 95 ms ⚠️, wt-6@0.1.755-r1 86 ms ⚠️, wt-6@0.1.755-r2 105 ms ⚠️, wt-6@0.1.755-r3 89 ms ⚠️, wt-6@0.1.756-r1 91 ms ⚠️, wt-6@0.1.756-r2 81 ms ⚠️, wt-6@0.1.756-r3 89 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.755-r1 98 ms ⚠️, ref@0.1.755-r2 85 ms ⚠️, ref@0.1.755-r3 96 ms ⚠️, ref@0.1.756-r1 87 ms ⚠️, ref@0.1.756-r2 87 ms ⚠️, ref@0.1.756-r3 97 ms ⚠️, wt-3@0.1.755-r1 102 ms ⚠️, wt-3@0.1.755-r2 105 ms ⚠️, wt-3@0.1.755-r3 99 ms ⚠️, wt-3@0.1.756-r1 104 ms ⚠️, wt-3@0.1.756-r2 95 ms ⚠️, wt-3@0.1.756-r3 111 ms ⚠️, wt-6@0.1.755-r1 122 ms ⚠️, wt-6@0.1.755-r2 131 ms ⚠️, wt-6@0.1.755-r3 122 ms ⚠️, wt-6@0.1.756-r1 122 ms ⚠️, wt-6@0.1.756-r2 125 ms ⚠️, wt-6@0.1.756-r3 121 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 18 cells: wt-6@0.1.755-r1 215 s ⚠️, wt-6@0.1.755-r2 216 s ⚠️, wt-6@0.1.755-r3 214 s ⚠️, wt-6@0.1.756-r1 212 s ⚠️, wt-6@0.1.756-r2 214 s ⚠️, wt-6@0.1.756-r3 212 s ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.755-r1 459 MiB ⚠️, ref@0.1.755-r2 372 MiB ⚠️, ref@0.1.755-r3 375 MiB ⚠️, ref@0.1.756-r1 392 MiB ⚠️, ref@0.1.756-r2 390 MiB ⚠️, ref@0.1.756-r3 404 MiB ⚠️, wt-3@0.1.755-r1 433 MiB ⚠️, wt-3@0.1.755-r2 406 MiB ⚠️, wt-3@0.1.755-r3 413 MiB ⚠️, wt-3@0.1.756-r1 414 MiB ⚠️, wt-3@0.1.756-r2 404 MiB ⚠️, wt-3@0.1.756-r3 411 MiB ⚠️, wt-6@0.1.755-r1 420 MiB ⚠️, wt-6@0.1.755-r2 405 MiB ⚠️, wt-6@0.1.755-r3 422 MiB ⚠️, wt-6@0.1.756-r1 401 MiB ⚠️, wt-6@0.1.756-r2 466 MiB ⚠️, wt-6@0.1.756-r3 338 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 12 of 18 cells: wt-3@0.1.755-r1 2 ⚠️, wt-3@0.1.755-r2 3 ⚠️, wt-3@0.1.755-r3 4 ❌, wt-3@0.1.756-r1 4 ❌, wt-3@0.1.756-r2 4 ❌, wt-3@0.1.756-r3 3 ⚠️, wt-6@0.1.755-r1 12 ❌, wt-6@0.1.755-r2 11 ❌, wt-6@0.1.755-r3 12 ❌, wt-6@0.1.756-r1 10 ❌, wt-6@0.1.756-r2 11 ❌, wt-6@0.1.756-r3 9 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.755-r1: SHA-256 2005→2054 MiB/s, steal 0.0%
- ref@0.1.755-r2: SHA-256 2044→2026 MiB/s, steal 0.0%
- ref@0.1.755-r3: SHA-256 2038→1914 MiB/s, steal 0.0%
- ref@0.1.756-r1: SHA-256 2045→2023 MiB/s, steal 0.0%
- ref@0.1.756-r2: SHA-256 2047→2039 MiB/s, steal 0.0%
- ref@0.1.756-r3: SHA-256 1915→1921 MiB/s, steal 0.0%
- wt-3@0.1.755-r1: SHA-256 1846→2051 MiB/s, steal 0.0%
- wt-3@0.1.755-r2: SHA-256 2048→2027 MiB/s, steal 0.0%
- wt-3@0.1.755-r3: SHA-256 2047→1999 MiB/s, steal 0.0%
- wt-3@0.1.756-r1: SHA-256 2045→1865 MiB/s, steal 0.0%
- wt-3@0.1.756-r2: SHA-256 2049→2041 MiB/s, steal 0.0%
- wt-3@0.1.756-r3: SHA-256 2051→2047 MiB/s, steal 0.0%
- wt-6@0.1.755-r1: SHA-256 2025→2024 MiB/s, steal 0.0%
- wt-6@0.1.755-r2: SHA-256 2052→2026 MiB/s, steal 0.0%
- wt-6@0.1.755-r3: SHA-256 2038→1972 MiB/s, steal 0.0%
- wt-6@0.1.756-r1: SHA-256 2023→2050 MiB/s, steal 0.0%
- wt-6@0.1.756-r2: SHA-256 2050→2036 MiB/s, steal 0.0%
- wt-6@0.1.756-r3: SHA-256 2025→1999 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.755-r1 | ref@0.1.755-r2 | ref@0.1.755-r3 | ref@0.1.756-r1 | ref@0.1.756-r2 | ref@0.1.756-r3 | wt-3@0.1.755-r1 | wt-3@0.1.755-r2 | wt-3@0.1.755-r3 | wt-3@0.1.756-r1 | wt-3@0.1.756-r2 | wt-3@0.1.756-r3 | wt-6@0.1.755-r1 | wt-6@0.1.755-r2 | wt-6@0.1.755-r3 | wt-6@0.1.756-r1 | wt-6@0.1.756-r2 | wt-6@0.1.756-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 48 ms | 44 ms | 48 ms | 43 ms | 43 ms | 50 ms | 49 ms | 48 ms | 48 ms | 51 ms | 47 ms | 50 ms | 52 ms | 50 ms | 49 ms | 51 ms | 49 ms | 51 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 79 ms ✅ | 76 ms ✅ | 80 ms ⚠️ | 71 ms ✅ | 78 ms ✅ | 78 ms ✅ | 85 ms ⚠️ | 89 ms ⚠️ | 83 ms ⚠️ | 96 ms ⚠️ | 78 ms ✅ | 95 ms ⚠️ | 86 ms ⚠️ | 105 ms ⚠️ | 89 ms ⚠️ | 91 ms ⚠️ | 81 ms ⚠️ | 89 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 62 ms | 55 ms | 61 ms | 63 ms | 56 ms | 61 ms | 64 ms | 61 ms | 62 ms | 66 ms | 59 ms | 67 ms | 70 ms | 66 ms | 66 ms | 72 ms | 67 ms | 71 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 98 ms ⚠️ | 85 ms ⚠️ | 96 ms ⚠️ | 87 ms ⚠️ | 87 ms ⚠️ | 97 ms ⚠️ | 102 ms ⚠️ | 105 ms ⚠️ | 99 ms ⚠️ | 104 ms ⚠️ | 95 ms ⚠️ | 111 ms ⚠️ | 122 ms ⚠️ | 131 ms ⚠️ | 122 ms ⚠️ | 122 ms ⚠️ | 125 ms ⚠️ | 121 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 83 ms | 86 ms | 89 ms | 78 ms | 91 ms | 87 ms | 99 ms | 104 ms | 107 ms | 187 ms | 93 ms | 114 ms | 116 ms | 124 ms | 118 ms | 112 ms | 111 ms | 110 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 84 ms | 89 ms | 92 ms | 80 ms | 94 ms | 89 ms | 115 ms | 111 ms | 113 ms | 208 ms | 97 ms | 118 ms | 132 ms | 126 ms | 126 ms | 118 ms | 113 ms | 136 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 101 ms | 88 ms | 99 ms | 91 ms | 101 ms | 100 ms | 116 ms | 115 ms | 115 ms | 140 ms | 111 ms | 128 ms | 147 ms | 142 ms | 153 ms | 138 ms | 156 ms | 140 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 101 ms | 88 ms | 99 ms | 92 ms | 106 ms | 101 ms | 122 ms | 124 ms | 121 ms | 164 ms | 119 ms | 135 ms | 273 ms | 148 ms | 169 ms | 203 ms | 325 ms | 153 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 17 ms | 4 ms | 1 ms | 18 ms | 11 ms | 11 ms | 8 ms | 2 ms | 16 ms | 11 ms | 21 ms | 5 ms | 24 ms | 23 ms | 9 ms | 4 ms | 22 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 17 ms | 4 ms | 1 ms | 18 ms | 11 ms | 11 ms | 8 ms | 5 ms | 16 ms | 11 ms | 21 ms | 5 ms | 24 ms | 23 ms | 9 ms | 4 ms | 22 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 107 ms ✅ | 95 ms ✅ | 109 ms ✅ | 126 ms ✅ | 111 ms ✅ | 107 ms ✅ | 117 ms ✅ | 111 ms ✅ | 114 ms ✅ | 102 ms ✅ | 94 ms ✅ | 94 ms ✅ | 120 ms ✅ | 103 ms ✅ | 101 ms ✅ | 122 ms ✅ | 113 ms ✅ | 122 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 105 ms ✅ | 130 ms ✅ | 95 ms ✅ | 124 ms ✅ | 136 ms ✅ | 122 ms ✅ | 132 ms ✅ | 109 ms ✅ | 129 ms ✅ | 329 ms ✅ | 122 ms ✅ | 131 ms ✅ | 120 ms ✅ | 164 ms ✅ | 131 ms ✅ | 132 ms ✅ | 112 ms ✅ | 189 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 147 ms ✅ | 134 ms ✅ | 123 ms ✅ | 130 ms ✅ | 127 ms ✅ | 132 ms ✅ | 156 ms ✅ | 151 ms ✅ | 154 ms ✅ | 168 ms ✅ | 142 ms ✅ | 160 ms ✅ | 182 ms ✅ | 159 ms ✅ | 190 ms ✅ | 183 ms ✅ | 170 ms ✅ | 172 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 135 ms ✅ | 118 ms ✅ | 123 ms ✅ | 128 ms ✅ | 119 ms ✅ | 135 ms ✅ | 144 ms ✅ | 137 ms ✅ | 149 ms ✅ | 150 ms ✅ | 143 ms ✅ | 155 ms ✅ | 187 ms ✅ | 164 ms ✅ | 176 ms ✅ | 165 ms ✅ | 152 ms ✅ | 172 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 394 ms ✅ | 369 ms ✅ | 363 ms ✅ | 341 ms ✅ | 379 ms ✅ | 378 ms ✅ | 421 ms ✅ | 453 ms ✅ | 407 ms ✅ | 465 ms ✅ | 416 ms ✅ | 396 ms ✅ | 385 ms ✅ | 370 ms ✅ | 447 ms ✅ | 490 ms ✅ | 444 ms ✅ | 397 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 274 ms ✅ | 276 ms ✅ | 278 ms ✅ | 275 ms ✅ | 263 ms ✅ | 278 ms ✅ | 374 ms ✅ | 296 ms ✅ | 355 ms ✅ | 372 ms ✅ | 377 ms ✅ | 354 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.27 x ✅ | 1.26 x ✅ | 1.26 x ✅ | 1.25 x ✅ | 1.24 x ✅ | 1.24 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 41 s | 38 s | 38 s | 38 s | 38 s | 39 s | 40 s | 39 s | 39 s | 40 s | 38 s | 39 s | 40 s | 39 s | 40 s | 39 s | 38 s | 39 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1148 ms ✅ | 1130 ms ✅ | 1134 ms ✅ | 1141 ms ✅ | 1131 ms ✅ | 1153 ms ✅ | 1147 ms ✅ | 1161 ms ✅ | 1144 ms ✅ | 1152 ms ✅ | 1139 ms ✅ | 1161 ms ✅ | 1152 ms ✅ | 1155 ms ✅ | 1154 ms ✅ | 1150 ms ✅ | 1156 ms ✅ | 1166 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1489 ms ✅ | 969 ms ✅ | 1471 ms ✅ | 999 ms ✅ | 1461 ms ✅ | 1503 ms ✅ | 1476 ms ✅ | 1477 ms ✅ | 1485 ms ✅ | 1474 ms ✅ | 1441 ms ✅ | 1489 ms ✅ | 1504 ms ✅ | 1496 ms ✅ | 1489 ms ✅ | 1515 ms ✅ | 1486 ms ✅ | 1501 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3520 ms ✅ | 3490 ms ✅ | 3491 ms ✅ | 3507 ms ✅ | 3494 ms ✅ | 3536 ms ✅ | 3516 ms ✅ | 4049 ms ✅ | 3491 ms ✅ | 5093 ms ✅ | 3489 ms ✅ | 4079 ms ✅ | 4637 ms ✅ | 4554 ms ✅ | 4614 ms ✅ | 5600 ms ✅ | 4505 ms ✅ | 4572 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 37 s ✅ | 36 s ✅ | 38 s ✅ | 37 s ✅ | 36 s ✅ | 37 s ✅ | 106 s ✅ | 93 s ✅ | 106 s ✅ | 111 s ✅ | 110 s ✅ | 105 s ✅ | 215 s ⚠️ | 216 s ⚠️ | 214 s ⚠️ | 212 s ⚠️ | 214 s ⚠️ | 212 s ⚠️ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 459 MiB ⚠️ | 372 MiB ⚠️ | 375 MiB ⚠️ | 392 MiB ⚠️ | 390 MiB ⚠️ | 404 MiB ⚠️ | 433 MiB ⚠️ | 406 MiB ⚠️ | 413 MiB ⚠️ | 414 MiB ⚠️ | 404 MiB ⚠️ | 411 MiB ⚠️ | 420 MiB ⚠️ | 405 MiB ⚠️ | 422 MiB ⚠️ | 401 MiB ⚠️ | 466 MiB ⚠️ | 338 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1050 MiB ✅ | 1044 MiB ✅ | 1000 MiB ✅ | 1055 MiB ✅ | 1078 MiB ✅ | 1041 MiB ✅ | 688 MiB ✅ | 680 MiB ✅ | 693 MiB ✅ | 720 MiB ✅ | 673 MiB ✅ | 685 MiB ✅ | 645 MiB ✅ | 604 MiB ✅ | 603 MiB ✅ | 664 MiB ✅ | 615 MiB ✅ | 610 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.1 s | 0.3 s | 0.2 s | 0.4 s | 0.2 s | 0.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.9 s | 0.7 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 1.9 s | 1.9 s | 1.9 s | 2.0 s | 1.9 s | 2.0 s | 3.6 s | 3.6 s | 3.5 s | 3.5 s | 3.4 s | 3.5 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 152 MiB | 150 MiB | 153 MiB | 150 MiB | 151 MiB | 149 MiB | 182 MiB | 199 MiB | 192 MiB | 200 MiB | 200 MiB | 211 MiB | 290 MiB | 273 MiB | 260 MiB | 260 MiB | 295 MiB | 250 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 2 ⚠️ | 3 ⚠️ | 4 ❌ | 4 ❌ | 4 ❌ | 3 ⚠️ | 12 ❌ | 11 ❌ | 12 ❌ | 10 ❌ | 11 ❌ | 9 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 36 MiB | 38 MiB | 37 MiB | 36 MiB | 40 MiB | 36 MiB | 60 MiB | 60 MiB | 62 MiB | 62 MiB | 60 MiB | 62 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 29414 | 29414 | 29414 | 29414 | 29414 | 29414 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 1 ms | 0 ms | 1 ms | 0 ms | 40 ms | 29 ms | 54 ms | 54 ms | 48 ms | 43 ms | 219 ms | 107 ms | 56 ms | 51 ms | 97 ms | 94 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.3 s | 1.2 s | 1.2 s | 1.3 s | 1.3 s | 1.3 s | 3.8 s | 3.1 s | 3.2 s | 4.1 s | 3.2 s | 3.3 s | 6.8 s | 6.1 s | 6.2 s | 6.2 s | 6.0 s | 6.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 136 MiB | 131 MiB | 139 MiB | 125 MiB | 143 MiB | 135 MiB | 149 MiB | 132 MiB | 138 MiB | 147 MiB | 144 MiB | 138 MiB | 133 MiB | 148 MiB | 147 MiB | 130 MiB | 138 MiB | 155 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 281 ms | 277 ms | 281 ms | 274 ms | 286 ms | 257 ms | 340 ms | 330 ms | 346 ms | 327 ms | 311 ms | 320 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0.5 s | 0.8 s | 1.1 s | 1.1 s | 1.1 s | 0.8 s | 3.5 s | 3.3 s | 3.4 s | 3.0 s | 3.1 s | 2.6 s |
