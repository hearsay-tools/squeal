# Squeal performance scorecard

Squeal 0.1.784 vs 0.1.785 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1930 MiB/s · 2026-12-11T04:08:08.546Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 88 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 77 | 100 | 100 | 83 | 81 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.784-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.784-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.784-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.785-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.785-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.785-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.784-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.784-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.784-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.785-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.785-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.785-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |

## 0.1.784 compared with 0.1.785 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.784 | 3 | ✅ | 93 (92–94) |  |  |  |  |  |  |
| ref | 0.1.785 | 3 | ✅ | 93 (92–94) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.784 | 3 | ✅ | 85 (82–87) |  |  |  |  |  |  |
| wt-3 | 0.1.785 | 3 | ✅ | 83 (82–87) | -2 noise | +0 | +0 | +0 | +0 | -8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.784 | 0.1.785 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 49 ms (44–54) | 51 ms (50–53) | +5% noise |
| ref | Hook before each tool call (slowest 5%) | 88 ms (74–99) | 85 ms (79–93) | -3% noise |
| ref | Hook after each batch of tool calls (median) | 61 ms (56–70) | 67 ms (64–73) | +9% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 91 ms (84–97) | 97 ms (96–99) | +7% noise |
| ref | Hook before each tool call (slowest 1%) | 100 ms (80–118) | 88 ms (81–96) | -12% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 100 ms (87–107) | 100 ms (97–103) | -0% noise |
| ref | Hook write wait for the daemon main thread (longest) | 2.7 ms (1–6) | 9 ms (1–25) | +238% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 120 ms (90–138) | 102 ms (93–108) | -15% noise |
| ref | `squeal status` (slowest 5%) | 151 ms (124–167) | 130 ms (120–137) | -14% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1142 ms (1137–1152) | 1145 ms (1141–1149) | +0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.3) | 0.2 % core (0.2–0.3) | -6% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.8–0.9) | 0.8 s | +0% noise |
| ref | Daemon memory, peak | 409 MiB (384–425) | 401 MiB (389–408) | -2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1062 MiB (1052–1071) | 1068 MiB (1056–1076) | +1% noise |
| ref | Store process memory, peak | 157 MiB (150–168) | 150 MiB (148–152) | -4% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s (0.2–0.3) | +8% noise |
| ref | `squeal impact` memory, peak | 123 MiB (115–129) | 136 MiB (128–145) | +10% noise |
| wt-3 | Hook before each tool call (median) | 57 ms (53–61) | 53 ms (49–58) | -8% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 97 ms (90–103) | 99 ms (92–113) | +2% noise |
| wt-3 | Hook after each batch of tool calls (median) | 75 ms (68–80) | 69 ms (64–78) | -7% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 124 ms (119–131) | 114 ms (105–129) | -8% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 118 ms (109–131) | 121 ms (117–124) | +2% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 146 ms (142–152) | 131 ms (113–142) | -10% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 14 ms (8–23) | 9 ms (5–17) | -36% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 128 ms (114–149) | 120 ms (110–138) | -6% noise |
| wt-3 | `squeal status` (slowest 5%) | 184 ms (165–220) | 181 ms (158–195) | -2% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1175 ms (1171–1183) | 1163 ms (1144–1189) | -1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.6) | 0.4 % core (0.4–0.5) | -8% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.3) | 0.2 s (0.2–0.3) | -13% noise |
| wt-3 | Daemon memory, peak | 407 MiB (365–442) | 414 MiB (396–424) | +2% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 710 MiB (674–738) | 727 MiB (694–770) | +2% noise |
| wt-3 | Store process memory, peak | 202 MiB (199–205) | 202 MiB (198–206) | +0% noise |
| wt-3 | Store writes that held the lock over 250 ms | 3 (2–4) | 3.7 (2–5) | +22% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 289 ms (268–312) | 276 ms (257–301) | -4% noise |
| wt-3 | Logged lock holds, total | 0.8 s (0.5–1.1) | 1.0 s (0.5–1.3) | +20% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.3) | 0.2 s (0.2–0.3) | -3% noise |
| wt-3 | `squeal impact` memory, peak | 133 MiB (128–139) | 141 MiB (130–150) | +6% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 10 of 12 cells: ref@0.1.784-r1 90 ms ⚠️, ref@0.1.784-r3 99 ms ⚠️, ref@0.1.785-r1 82 ms ⚠️, ref@0.1.785-r3 93 ms ⚠️, wt-3@0.1.784-r1 103 ms ⚠️, wt-3@0.1.784-r2 90 ms ⚠️, wt-3@0.1.784-r3 98 ms ⚠️, wt-3@0.1.785-r1 113 ms ⚠️, wt-3@0.1.785-r2 93 ms ⚠️, wt-3@0.1.785-r3 92 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 12 of 12 cells: ref@0.1.784-r1 97 ms ⚠️, ref@0.1.784-r2 84 ms ⚠️, ref@0.1.784-r3 91 ms ⚠️, ref@0.1.785-r1 96 ms ⚠️, ref@0.1.785-r2 99 ms ⚠️, ref@0.1.785-r3 96 ms ⚠️, wt-3@0.1.784-r1 119 ms ⚠️, wt-3@0.1.784-r2 123 ms ⚠️, wt-3@0.1.784-r3 131 ms ⚠️, wt-3@0.1.785-r1 129 ms ⚠️, wt-3@0.1.785-r2 105 ms ⚠️, wt-3@0.1.785-r3 108 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ref@0.1.784-r1 425 MiB ⚠️, ref@0.1.784-r2 418 MiB ⚠️, ref@0.1.784-r3 384 MiB ⚠️, ref@0.1.785-r1 407 MiB ⚠️, ref@0.1.785-r2 389 MiB ⚠️, ref@0.1.785-r3 408 MiB ⚠️, wt-3@0.1.784-r1 413 MiB ⚠️, wt-3@0.1.784-r2 442 MiB ⚠️, wt-3@0.1.784-r3 365 MiB ⚠️, wt-3@0.1.785-r1 424 MiB ⚠️, wt-3@0.1.785-r2 423 MiB ⚠️, wt-3@0.1.785-r3 396 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 12 cells: wt-3@0.1.784-r1 4 ❌, wt-3@0.1.784-r2 3 ⚠️, wt-3@0.1.784-r3 2 ⚠️, wt-3@0.1.785-r1 5 ❌, wt-3@0.1.785-r2 2 ⚠️, wt-3@0.1.785-r3 4 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.784-r1: SHA-256 1931→1910 MiB/s, steal 0.0%
- ref@0.1.784-r2: SHA-256 2020→2050 MiB/s, steal 0.0%
- ref@0.1.784-r3: SHA-256 2052→2006 MiB/s, steal 0.0%
- ref@0.1.785-r1: SHA-256 1906→1919 MiB/s, steal 0.0%
- ref@0.1.785-r2: SHA-256 1919→2043 MiB/s, steal 0.0%
- ref@0.1.785-r3: SHA-256 2034→1900 MiB/s, steal 0.0%
- wt-3@0.1.784-r1: SHA-256 1995→1957 MiB/s, steal 0.0%
- wt-3@0.1.784-r2: SHA-256 1967→1983 MiB/s, steal 0.0%
- wt-3@0.1.784-r3: SHA-256 1975→2014 MiB/s, steal 0.0%
- wt-3@0.1.785-r1: SHA-256 1945→1995 MiB/s, steal 0.0%
- wt-3@0.1.785-r2: SHA-256 1994→1977 MiB/s, steal 0.0%
- wt-3@0.1.785-r3: SHA-256 1955→1969 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.784-r1 | ref@0.1.784-r2 | ref@0.1.784-r3 | ref@0.1.785-r1 | ref@0.1.785-r2 | ref@0.1.785-r3 | wt-3@0.1.784-r1 | wt-3@0.1.784-r2 | wt-3@0.1.784-r3 | wt-3@0.1.785-r1 | wt-3@0.1.785-r2 | wt-3@0.1.785-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 54 ms | 44 ms | 48 ms | 53 ms | 51 ms | 50 ms | 61 ms | 53 ms | 58 ms | 58 ms | 51 ms | 49 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 90 ms ⚠️ | 74 ms ✅ | 99 ms ⚠️ | 82 ms ⚠️ | 79 ms ✅ | 93 ms ⚠️ | 103 ms ⚠️ | 90 ms ⚠️ | 98 ms ⚠️ | 113 ms ⚠️ | 93 ms ⚠️ | 92 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 70 ms | 56 ms | 58 ms | 65 ms | 64 ms | 73 ms | 80 ms | 68 ms | 76 ms | 78 ms | 64 ms | 66 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 97 ms ⚠️ | 84 ms ⚠️ | 91 ms ⚠️ | 96 ms ⚠️ | 99 ms ⚠️ | 96 ms ⚠️ | 119 ms ⚠️ | 123 ms ⚠️ | 131 ms ⚠️ | 129 ms ⚠️ | 105 ms ⚠️ | 108 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 118 ms | 80 ms | 102 ms | 88 ms | 81 ms | 96 ms | 115 ms | 109 ms | 131 ms | 124 ms | 121 ms | 117 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 125 ms | 82 ms | 103 ms | 89 ms | 82 ms | 97 ms | 121 ms | 132 ms | 160 ms | 132 ms | 127 ms | 120 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 107 ms | 87 ms | 106 ms | 99 ms | 103 ms | 97 ms | 144 ms | 142 ms | 152 ms | 138 ms | 113 ms | 142 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 110 ms | 88 ms | 112 ms | 99 ms | 104 ms | 97 ms | 152 ms | 148 ms | 187 ms | 155 ms | 124 ms | 163 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 6 ms | 1 ms | 25 ms | 1 ms | 1 ms | 23 ms | 11 ms | 8 ms | 5 ms | 5 ms | 17 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 6 ms | 1 ms | 25 ms | 1 ms | 1 ms | 23 ms | 11 ms | 8 ms | 5 ms | 5 ms | 17 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 138 ms ✅ | 132 ms ✅ | 90 ms ✅ | 108 ms ✅ | 93 ms ✅ | 105 ms ✅ | 120 ms ✅ | 114 ms ✅ | 149 ms ✅ | 138 ms ✅ | 113 ms ✅ | 110 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 118 ms ✅ | 99 ms ✅ | 102 ms ✅ | 151 ms ✅ | 108 ms ✅ | 113 ms ✅ | 150 ms ✅ | 119 ms ✅ | 137 ms ✅ | 112 ms ✅ | 129 ms ✅ | 159 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 167 ms ✅ | 124 ms ✅ | 163 ms ✅ | 134 ms ✅ | 120 ms ✅ | 137 ms ✅ | 220 ms ✅ | 165 ms ✅ | 168 ms ✅ | 195 ms ✅ | 158 ms ✅ | 190 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 139 ms ✅ | 126 ms ✅ | 139 ms ✅ | 130 ms ✅ | 116 ms ✅ | 131 ms ✅ | 185 ms ✅ | 181 ms ✅ | 177 ms ✅ | 174 ms ✅ | 145 ms ✅ | 165 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 387 ms ✅ | 414 ms ✅ | 363 ms ✅ | 413 ms ✅ | 393 ms ✅ | 380 ms ✅ | 455 ms ✅ | 374 ms ✅ | 472 ms ✅ | 472 ms ✅ | 393 ms ✅ | 388 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 290 ms ✅ | 280 ms ✅ | 297 ms ✅ | 304 ms ✅ | 282 ms ✅ | 305 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.29 x ✅ | 1.28 x ✅ | 1.25 x ✅ | 1.27 x ✅ | 1.20 x ✅ | 1.28 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 42 s | 40 s | 38 s | 42 s | 38 s | 39 s | 39 s | 43 s | 42 s | 41 s | 41 s | 40 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1152 ms ✅ | 1137 ms ✅ | 1138 ms ✅ | 1141 ms ✅ | 1147 ms ✅ | 1149 ms ✅ | 1171 ms ✅ | 1171 ms ✅ | 1183 ms ✅ | 1189 ms ✅ | 1144 ms ✅ | 1154 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1507 ms ✅ | 1464 ms ✅ | 1488 ms ✅ | 1512 ms ✅ | 1463 ms ✅ | 1522 ms ✅ | 1531 ms ✅ | 1501 ms ✅ | 1522 ms ✅ | 1540 ms ✅ | 1475 ms ✅ | 1485 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3518 ms ✅ | 3486 ms ✅ | 3505 ms ✅ | 3507 ms ✅ | 3506 ms ✅ | 3511 ms ✅ | 4557 ms ✅ | 4538 ms ✅ | 4538 ms ✅ | 4571 ms ✅ | 4073 ms ✅ | 4506 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 40 s ✅ | 37 s ✅ | 38 s ✅ | 39 s ✅ | 38 s ✅ | 39 s ✅ | 115 s ✅ | 117 s ✅ | 114 s ✅ | 110 s ✅ | 99 s ✅ | 112 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 425 MiB ⚠️ | 418 MiB ⚠️ | 384 MiB ⚠️ | 407 MiB ⚠️ | 389 MiB ⚠️ | 408 MiB ⚠️ | 413 MiB ⚠️ | 442 MiB ⚠️ | 365 MiB ⚠️ | 424 MiB ⚠️ | 423 MiB ⚠️ | 396 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1063 MiB ✅ | 1071 MiB ✅ | 1052 MiB ✅ | 1056 MiB ✅ | 1072 MiB ✅ | 1076 MiB ✅ | 718 MiB ✅ | 738 MiB ✅ | 674 MiB ✅ | 770 MiB ✅ | 694 MiB ✅ | 718 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.9 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.3 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.8 s | 0.7 s | 0.7 s | 0.7 s | 0.7 s | 0.8 s | 2.1 s | 1.8 s | 1.9 s | 2.0 s | 1.8 s | 1.9 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 168 MiB | 151 MiB | 150 MiB | 150 MiB | 148 MiB | 152 MiB | 201 MiB | 199 MiB | 205 MiB | 198 MiB | 206 MiB | 201 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 4 ❌ | 3 ⚠️ | 2 ⚠️ | 5 ❌ | 2 ⚠️ | 4 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 19 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 34 MiB | 38 MiB | 39 MiB | 40 MiB | 38 MiB | 36 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 1 ms | 0 ms | 1 ms | 42 ms | 45 ms | 22 ms | 40 ms | 57 ms | 53 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 0.9 s | 0.9 s | 0.9 s | 1.0 s | 1.3 s | 1.3 s | 2.7 s | 2.6 s | 2.8 s | 2.9 s | 2.4 s | 2.8 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.2 s | 0.3 s | 0.3 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 129 MiB | 126 MiB | 115 MiB | 145 MiB | 134 MiB | 128 MiB | 128 MiB | 139 MiB | 133 MiB | 130 MiB | 150 MiB | 143 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 287 ms | 312 ms | 268 ms | 270 ms | 257 ms | 301 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 1.1 s | 0.8 s | 0.5 s | 1.3 s | 0.5 s | 1.1 s |
