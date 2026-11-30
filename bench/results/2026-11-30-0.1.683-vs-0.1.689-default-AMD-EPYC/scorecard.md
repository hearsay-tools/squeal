# Squeal performance scorecard

Squeal 0.1.683 vs 0.1.689 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2447 MiB/s · 2026-11-30T20:46:43.227Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 86 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 74 | 97 | 99 | 83 | 79 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.683-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.683-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.683-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| ref@0.1.689-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| ref@0.1.689-r2 | 500 | 1 | 0% | 0 | ✅ | 77 | 75 | 88 | 90 | 83 | 50 |
| ref@0.1.689-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| wt-3@0.1.683-r1 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.683-r2 | 500 | 3 | 0% | 0 | ✅ | 84 | 88 | 100 | 100 | 83 | 50 |
| wt-3@0.1.683-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.689-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.689-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.689-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |

## 0.1.683 compared with 0.1.689 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.683 | 3 | ✅ | 88 (82–92) |  |  |  |  |  |  |
| ref | 0.1.689 | 3 | ✅ | 85 (77–89) | -2 noise | +4 | -4 | -3 | +0 | -8 |
| wt-3 | 0.1.683 | 3 | ✅ | 87 (82–94) |  |  |  |  |  |  |
| wt-3 | 0.1.689 | 3 | ✅ | 87 (87–87) | +0 noise | -8 | +0 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.683 | 0.1.689 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 46 ms (43–49) | 52 ms (49–56) | +15% noise |
| ref | Hook before each tool call (slowest 5%) | 117 ms (82–161) | 102 ms (83–135) | -13% noise |
| ref | Hook after each batch of tool calls (median) | 59 ms (57–60) | 72 ms (68–75) | +22% |
| ref | Hook after each batch of tool calls (slowest 5%) | 179 ms (92–312) | 154 ms (99–242) | -14% noise |
| ref | Hook before each tool call (slowest 1%) | 146 ms (126–172) | 114 ms (98–145) | -22% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 583 ms (460–681) | 560 ms (419–630) | -4% noise |
| ref | Hook write wait for the daemon main thread (longest) | 641 ms (495–813) | 550 ms (268–727) | -14% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 1.3 (1–2) | 1 | -25% noise |
| ref | Hook at session start (slowest) | 638 ms (203–1491) | 226 ms (156–302) | -65% noise |
| ref | `squeal status` (slowest 5%) | 133 ms (113–155) | 155 ms (138–180) | +16% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1197 ms (1133–1295) | 1192 ms (1146–1249) | -0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core | 0.3 % core (0.2–0.4) | +2% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.9 s | 1.0 s (0.9–1.1) | +15% |
| ref | Daemon memory, peak | 367 MiB (346–402) | 413 MiB (373–467) | +13% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1026 MiB (977–1055) | 1061 MiB (1041–1084) | +4% noise |
| ref | Store process memory, peak | 160 MiB (149–167) | 158 MiB (149–166) | -1% noise |
| ref | Store writes that held the lock over 250 ms | 0.7 (0–2) | 2 (0–6) | +200% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 304 ms | 2074 ms | +582% |
| ref | Logged lock holds, total | 0.2 s (0–0.6) | 1.6 s (0–4.7) | +699% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s (0.2–0.3) | +0% noise |
| ref | `squeal impact` memory, peak | 123 MiB (104–147) | 127 MiB (113–146) | +3% noise |
| wt-3 | Hook before each tool call (median) | 40 ms (38–44) | 42 ms (39–46) | +5% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 77 ms (68–93) | 96 ms (87–107) | +25% noise |
| wt-3 | Hook after each batch of tool calls (median) | 57 ms (54–60) | 59 ms (55–63) | +3% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 123 ms (94–145) | 158 ms (114–189) | +29% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 106 ms (80–129) | 111 ms (99–126) | +5% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 450 ms (139–801) | 508 ms (209–823) | +13% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 433 ms (76–874) | 770 ms (445–1057) | +78% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 1.7 (0–3) | 1.7 (1–3) | +0% noise |
| wt-3 | Hook at session start (slowest) | 178 ms (149–228) | 194 ms (135–296) | +9% noise |
| wt-3 | `squeal status` (slowest 5%) | 130 ms (115–137) | 139 ms (129–146) | +7% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1147 ms (1140–1161) | 1165 ms (1152–1179) | +2% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.4 % core (0.3–0.5) | +30% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.4 s (0.3–0.5) | +27% |
| wt-3 | Daemon memory, peak | 368 MiB (363–379) | 401 MiB (383–417) | +9% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 699 MiB (668–737) | 706 MiB (664–738) | +1% noise |
| wt-3 | Store process memory, peak | 226 MiB (208–246) | 206 MiB (205–207) | -9% |
| wt-3 | Store writes that held the lock over 250 ms | 3.3 (0–6) | 2.7 (2–3) | -20% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 409 ms (279–539) | 472 ms (323–581) | +15% noise |
| wt-3 | Logged lock holds, total | 1.0 s (0–1.9) | 1.1 s (0.9–1.4) | +8% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -7% noise |
| wt-3 | `squeal impact` memory, peak | 107 MiB (93–125) | 132 MiB (116–147) | +24% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 10 of 12 cells: ref@0.1.683-r1 82 ms ⚠️, ref@0.1.683-r2 161 ms ⚠️, ref@0.1.683-r3 107 ms ⚠️, ref@0.1.689-r1 86 ms ⚠️, ref@0.1.689-r2 135 ms ⚠️, ref@0.1.689-r3 83 ms ⚠️, wt-3@0.1.683-r3 93 ms ⚠️, wt-3@0.1.689-r1 94 ms ⚠️, wt-3@0.1.689-r2 107 ms ⚠️, wt-3@0.1.689-r3 87 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 12 of 12 cells: ref@0.1.683-r1 92 ms ⚠️, ref@0.1.683-r2 134 ms ⚠️, ref@0.1.683-r3 312 ms ❌, ref@0.1.689-r1 242 ms ❌, ref@0.1.689-r2 99 ms ⚠️, ref@0.1.689-r3 121 ms ⚠️, wt-3@0.1.683-r1 94 ms ⚠️, wt-3@0.1.683-r2 129 ms ⚠️, wt-3@0.1.683-r3 145 ms ⚠️, wt-3@0.1.689-r1 189 ms ⚠️, wt-3@0.1.689-r2 172 ms ⚠️, wt-3@0.1.689-r3 114 ms ⚠️
- **Hooks · Hook at session start (slowest)** (healthy ≤ 750 ms): 1 of 12 cells: ref@0.1.683-r2 1491 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 3 of 12 cells: ref@0.1.683-r2 1.48 x ⚠️, ref@0.1.689-r2 1.31 x ⚠️, ref@0.1.689-r3 1.52 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 1 of 12 cells: ref@0.1.689-r2 12325 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ref@0.1.683-r1 354 MiB ⚠️, ref@0.1.683-r2 346 MiB ⚠️, ref@0.1.683-r3 402 MiB ⚠️, ref@0.1.689-r1 399 MiB ⚠️, ref@0.1.689-r2 373 MiB ⚠️, ref@0.1.689-r3 467 MiB ⚠️, wt-3@0.1.683-r1 363 MiB ⚠️, wt-3@0.1.683-r2 379 MiB ⚠️, wt-3@0.1.683-r3 364 MiB ⚠️, wt-3@0.1.689-r1 383 MiB ⚠️, wt-3@0.1.689-r2 403 MiB ⚠️, wt-3@0.1.689-r3 417 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 7 of 12 cells: ref@0.1.683-r2 2 ⚠️, ref@0.1.689-r2 6 ❌, wt-3@0.1.683-r2 6 ❌, wt-3@0.1.683-r3 4 ❌, wt-3@0.1.689-r1 3 ⚠️, wt-3@0.1.689-r2 3 ⚠️, wt-3@0.1.689-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.683-r1: SHA-256 2500→2458 MiB/s, steal 0.1%
- ref@0.1.683-r2: SHA-256 2335→2117 MiB/s, steal 0.6%
- ref@0.1.683-r3: SHA-256 2256→2328 MiB/s, steal 0.8%
- ref@0.1.689-r1: SHA-256 2486→2336 MiB/s, steal 0.4%
- ref@0.1.689-r2: SHA-256 2334→2359 MiB/s, steal 0.3%
- ref@0.1.689-r3: SHA-256 2418→2307 MiB/s, steal 0.7%
- wt-3@0.1.683-r1: SHA-256 2573→2573 MiB/s, steal 0.0%
- wt-3@0.1.683-r2: SHA-256 2573→2450 MiB/s, steal 0.2%
- wt-3@0.1.683-r3: SHA-256 2492→2418 MiB/s, steal 0.1%
- wt-3@0.1.689-r1: SHA-256 2326→2561 MiB/s, steal 0.5%
- wt-3@0.1.689-r2: SHA-256 2458→2433 MiB/s, steal 0.2%
- wt-3@0.1.689-r3: SHA-256 2461→2484 MiB/s, steal 0.1%

## Every metric

| Metric | Healthy | Warn | ref@0.1.683-r1 | ref@0.1.683-r2 | ref@0.1.683-r3 | ref@0.1.689-r1 | ref@0.1.689-r2 | ref@0.1.689-r3 | wt-3@0.1.683-r1 | wt-3@0.1.683-r2 | wt-3@0.1.683-r3 | wt-3@0.1.689-r1 | wt-3@0.1.689-r2 | wt-3@0.1.689-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 43 ms | 49 ms | 44 ms | 52 ms | 49 ms | 56 ms | 38 ms | 38 ms | 44 ms | 39 ms | 46 ms | 42 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 82 ms ⚠️ | 161 ms ⚠️ | 107 ms ⚠️ | 86 ms ⚠️ | 135 ms ⚠️ | 83 ms ⚠️ | 70 ms ✅ | 68 ms ✅ | 93 ms ⚠️ | 94 ms ⚠️ | 107 ms ⚠️ | 87 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 57 ms | 60 ms | 59 ms | 68 ms | 71 ms | 75 ms | 54 ms | 57 ms | 60 ms | 55 ms | 63 ms | 58 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 92 ms ⚠️ | 134 ms ⚠️ | 312 ms ❌ | 242 ms ❌ | 99 ms ⚠️ | 121 ms ⚠️ | 94 ms ⚠️ | 129 ms ⚠️ | 145 ms ⚠️ | 189 ms ⚠️ | 172 ms ⚠️ | 114 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 126 ms | 172 ms | 140 ms | 98 ms | 145 ms | 100 ms | 108 ms | 80 ms | 129 ms | 108 ms | 126 ms | 99 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 137 ms | 175 ms | 148 ms | 101 ms | 147 ms | 104 ms | 118 ms | 84 ms | 133 ms | 113 ms | 136 ms | 100 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 681 ms | 460 ms | 608 ms | 630 ms | 630 ms | 419 ms | 139 ms | 410 ms | 801 ms | 823 ms | 491 ms | 209 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 888 ms | 570 ms | 683 ms | 748 ms | 817 ms | 523 ms | 183 ms | 435 ms | 947 ms | 875 ms | 1057 ms | 504 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 813 ms | 495 ms | 614 ms | 656 ms | 727 ms | 268 ms | 76 ms | 348 ms | 874 ms | 809 ms | 1057 ms | 445 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 813 ms | 495 ms | 614 ms | 656 ms | 727 ms | 268 ms | 76 ms | 348 ms | 874 ms | 809 ms | 1057 ms | 445 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 1 | 1 | 2 | 1 | 1 | 1 | 0 | 2 | 3 | 3 | 1 | 1 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 219 ms ✅ | 1491 ms ⚠️ | 203 ms ✅ | 156 ms ✅ | 220 ms ✅ | 302 ms ✅ | 228 ms ✅ | 159 ms ✅ | 149 ms ✅ | 150 ms ✅ | 296 ms ✅ | 135 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 104 ms ✅ | 110 ms ✅ | 136 ms ✅ | 99 ms ✅ | 99 ms ✅ | 153 ms ✅ | 87 ms ✅ | 142 ms ✅ | 166 ms ✅ | 91 ms ✅ | 112 ms ✅ | 93 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 155 ms ✅ | 130 ms ✅ | 113 ms ✅ | 180 ms ✅ | 145 ms ✅ | 138 ms ✅ | 137 ms ✅ | 137 ms ✅ | 115 ms ✅ | 129 ms ✅ | 146 ms ✅ | 141 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 152 ms ✅ | 102 ms ✅ | 134 ms ✅ | 160 ms ✅ | 140 ms ✅ | 154 ms ✅ | 145 ms ✅ | 111 ms ✅ | 124 ms ✅ | 144 ms ✅ | 133 ms ✅ | 129 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 853 ms ✅ | 940 ms ✅ | 758 ms ✅ | 877 ms ✅ | 693 ms ✅ | 885 ms ✅ | 1068 ms ✅ | 484 ms ✅ | 883 ms ✅ | 665 ms ✅ | 730 ms ✅ | 609 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 204 ms ✅ | 200 ms ✅ | 280 ms ✅ | 384 ms ✅ | 280 ms ✅ | 251 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.23 x ✅ | 1.48 x ⚠️ | 1.26 x ✅ | 1.27 x ✅ | 1.31 x ⚠️ | 1.52 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 38 s | 48 s | 45 s | 42 s | 44 s | 50 s | 40 s | 37 s | 43 s | 51 s | 46 s | 43 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1133 ms ✅ | 1162 ms ✅ | 1295 ms ✅ | 1249 ms ✅ | 1146 ms ✅ | 1181 ms ✅ | 1140 ms ✅ | 1140 ms ✅ | 1161 ms ✅ | 1152 ms ✅ | 1179 ms ✅ | 1164 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1945 ms ✅ | 1941 ms ✅ | 1451 ms ✅ | 2017 ms ✅ | 2438 ms ✅ | 2044 ms ✅ | 1410 ms ✅ | 1414 ms ✅ | 1428 ms ✅ | 1422 ms ✅ | 990 ms ✅ | 501 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 9613 ms ✅ | 8512 ms ✅ | 8106 ms ✅ | 9079 ms ✅ | 12325 ms ⚠️ | 8102 ms ✅ | 7470 ms ✅ | 7042 ms ✅ | 7482 ms ✅ | 8077 ms ✅ | 8082 ms ✅ | 8090 ms ✅ |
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
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 39 s ✅ | 46 s ✅ | 43 s ✅ | 45 s ✅ | 43 s ✅ | 46 s ✅ | 97 s ✅ | 127 s ✅ | 116 s ✅ | 110 s ✅ | 118 s ✅ | 108 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 354 MiB ⚠️ | 346 MiB ⚠️ | 402 MiB ⚠️ | 399 MiB ⚠️ | 373 MiB ⚠️ | 467 MiB ⚠️ | 363 MiB ⚠️ | 379 MiB ⚠️ | 364 MiB ⚠️ | 383 MiB ⚠️ | 403 MiB ⚠️ | 417 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1044 MiB ✅ | 977 MiB ✅ | 1055 MiB ✅ | 1060 MiB ✅ | 1041 MiB ✅ | 1084 MiB ✅ | 737 MiB ✅ | 668 MiB ✅ | 693 MiB ✅ | 664 MiB ✅ | 717 MiB ✅ | 738 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.9 s | 0.9 s | 1.0 s | 0.9 s | 1.1 s | 0.3 s | 0.3 s | 0.3 s | 0.5 s | 0.3 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.9 s | 0.9 s | 0.8 s | 0.9 s | 1.0 s | 1.0 s | 1.6 s | 1.7 s | 1.8 s | 1.7 s | 2.2 s | 1.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 149 MiB | 163 MiB | 167 MiB | 166 MiB | 160 MiB | 149 MiB | 246 MiB | 208 MiB | 223 MiB | 205 MiB | 207 MiB | 205 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 2 ⚠️ | 0 ✅ | 0 ✅ | 6 ❌ | 0 ✅ | 0 ✅ | 6 ❌ | 4 ❌ | 3 ⚠️ | 3 ⚠️ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 18 MiB | 18 MiB | 19 MiB | 19 MiB | 17 MiB | 42 MiB | 40 MiB | 40 MiB | 40 MiB | 38 MiB | 40 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 1 ms | 1 ms | 1 ms | 1 ms | 329 ms | 640 ms | 517 ms | 894 ms | 480 ms | 311 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 21 s | 20 s | 18 s | 19 s | 40 s | 15 s | 28 s | 31 s | 33 s | 45 s | 31 s | 32 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 104 MiB | 147 MiB | 117 MiB | 146 MiB | 113 MiB | 123 MiB | 103 MiB | 125 MiB | 93 MiB | 116 MiB | 134 MiB | 147 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 304 ms | n/a | n/a | 2074 ms | n/a | n/a | 539 ms | 279 ms | 581 ms | 323 ms | 511 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.6 s | 0 s | 0 s | 4.7 s | 0 s | 0 s | 1.9 s | 1.1 s | 1.4 s | 0.9 s | 0.9 s |
