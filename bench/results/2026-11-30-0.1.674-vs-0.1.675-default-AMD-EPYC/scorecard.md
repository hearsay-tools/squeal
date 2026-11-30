# Squeal performance scorecard

Squeal 0.1.674 vs 0.1.675 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2477 MiB/s · 2026-11-30T09:45:56.166Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 89 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 79 | 99 | 100 | 83 | 85 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.674-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.674-r2 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.674-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.675-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.675-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.675-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.674-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.674-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.674-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.675-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.675-r2 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.675-r3 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |

## 0.1.674 compared with 0.1.675 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.674 | 3 | ✅ | 93 (92–97) |  |  |  |  |  |  |
| ref | 0.1.675 | 3 | ✅ | 93 (92–94) | -1 noise | +0 | -4 | +0 | +0 | +0 |
| wt-3 | 0.1.674 | 3 | ✅ | 82 (82–82) |  |  |  |  |  |  |
| wt-3 | 0.1.675 | 3 | ✅ | 90 (87–92) | +8 | +0 | +0 | +0 | +0 | +42 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.674 | 0.1.675 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 49 ms (44–54) | 51 ms (46–56) | +4% noise |
| ref | Hook before each tool call (slowest 5%) | 84 ms (77–89) | 83 ms (72–99) | -1% noise |
| ref | Hook after each batch of tool calls (median) | 64 ms (56–69) | 66 ms (61–70) | +4% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 101 ms (79–125) | 107 ms (83–129) | +6% noise |
| ref | Hook before each tool call (slowest 1%) | 89 ms (78–103) | 92 ms (82–111) | +3% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 107 ms (81–136) | 113 ms (85–141) | +6% noise |
| ref | Hook write wait for the daemon main thread (longest) | 3.3 ms (1–7) | 1 ms | -70% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 99 ms (87–114) | 95 ms (92–101) | -4% noise |
| ref | `squeal status` (slowest 5%) | 143 ms (115–175) | 146 ms (127–176) | +2% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1152 ms (1129–1179) | 1156 ms (1139–1170) | +0% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.5) | 0.3 % core (0.2–0.4) | -36% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.1 s (0.9–1.2) | 1.1 s (1.0–1.3) | +6% noise |
| ref | Daemon memory, peak | 423 MiB (385–459) | 417 MiB (380–468) | -1% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1059 MiB (1053–1062) | 1075 MiB (1009–1154) | +2% noise |
| ref | Store process memory, peak | 149 MiB (147–151) | 155 MiB (150–163) | +4% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.3 s | +16% noise |
| ref | `squeal impact` memory, peak | 131 MiB (115–144) | 132 MiB (129–135) | +1% noise |
| wt-3 | Hook before each tool call (median) | 55 ms (48–59) | 54 ms (51–55) | -2% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 103 ms (99–109) | 110 ms (96–125) | +6% noise |
| wt-3 | Hook after each batch of tool calls (median) | 81 ms (74–84) | 75 ms (73–78) | -7% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 144 ms (138–149) | 146 ms (129–168) | +1% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 134 ms (103–181) | 148 ms (121–162) | +10% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 181 ms (167–195) | 186 ms (169–201) | +3% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 25 ms (8–34) | 9.7 ms (9–11) | -62% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 113 ms (95–138) | 119 ms (99–131) | +6% noise |
| wt-3 | `squeal status` (slowest 5%) | 177 ms (169–191) | 189 ms (180–204) | +6% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1190 ms (1174–1201) | 1182 ms (1163–1204) | -1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.6) | 0.4 % core (0.3–0.5) | -24% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.5) | 0.3 s (0.3–0.4) | -12% noise |
| wt-3 | Daemon memory, peak | 384 MiB (349–403) | 406 MiB (398–421) | +6% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 706 MiB (700–713) | 725 MiB (700–765) | +3% noise |
| wt-3 | Store process memory, peak | 207 MiB (203–211) | 209 MiB (203–212) | +1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 4.3 (4–5) | 0.3 (0–1) | -92% |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 371 ms (298–504) | 253 ms | -32% |
| wt-3 | Logged lock holds, total | 1.3 s (1.1–1.4) | 0.1 s (0–0.3) | -93% |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -5% noise |
| wt-3 | `squeal impact` memory, peak | 144 MiB (139–152) | 132 MiB (105–147) | -8% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 9 of 12 cells: ref@0.1.674-r1 85 ms ⚠️, ref@0.1.674-r3 89 ms ⚠️, ref@0.1.675-r2 99 ms ⚠️, wt-3@0.1.674-r1 109 ms ⚠️, wt-3@0.1.674-r2 102 ms ⚠️, wt-3@0.1.674-r3 99 ms ⚠️, wt-3@0.1.675-r1 125 ms ⚠️, wt-3@0.1.675-r2 96 ms ⚠️, wt-3@0.1.675-r3 109 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 11 of 12 cells: ref@0.1.674-r1 99 ms ⚠️, ref@0.1.674-r3 125 ms ⚠️, ref@0.1.675-r1 83 ms ⚠️, ref@0.1.675-r2 129 ms ⚠️, ref@0.1.675-r3 111 ms ⚠️, wt-3@0.1.674-r1 138 ms ⚠️, wt-3@0.1.674-r2 146 ms ⚠️, wt-3@0.1.674-r3 149 ms ⚠️, wt-3@0.1.675-r1 168 ms ⚠️, wt-3@0.1.675-r2 141 ms ⚠️, wt-3@0.1.675-r3 129 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 1 of 12 cells: ref@0.1.675-r1 1.38 x ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ref@0.1.674-r1 459 MiB ⚠️, ref@0.1.674-r2 425 MiB ⚠️, ref@0.1.674-r3 385 MiB ⚠️, ref@0.1.675-r1 405 MiB ⚠️, ref@0.1.675-r2 468 MiB ⚠️, ref@0.1.675-r3 380 MiB ⚠️, wt-3@0.1.674-r1 403 MiB ⚠️, wt-3@0.1.674-r2 349 MiB ⚠️, wt-3@0.1.674-r3 401 MiB ⚠️, wt-3@0.1.675-r1 398 MiB ⚠️, wt-3@0.1.675-r2 399 MiB ⚠️, wt-3@0.1.675-r3 421 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 4 of 12 cells: wt-3@0.1.674-r1 4 ❌, wt-3@0.1.674-r2 5 ❌, wt-3@0.1.674-r3 4 ❌, wt-3@0.1.675-r1 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.674-r1: SHA-256 2385→2541 MiB/s, steal 0.1%
- ref@0.1.674-r2: SHA-256 2432→2465 MiB/s, steal 0.0%
- ref@0.1.674-r3: SHA-256 2519→2363 MiB/s, steal 0.1%
- ref@0.1.675-r1: SHA-256 2459→2440 MiB/s, steal 0.1%
- ref@0.1.675-r2: SHA-256 2493→2404 MiB/s, steal 0.1%
- ref@0.1.675-r3: SHA-256 2480→2452 MiB/s, steal 0.1%
- wt-3@0.1.674-r1: SHA-256 2479→2493 MiB/s, steal 0.1%
- wt-3@0.1.674-r2: SHA-256 2477→2384 MiB/s, steal 0.2%
- wt-3@0.1.674-r3: SHA-256 2514→2471 MiB/s, steal 0.1%
- wt-3@0.1.675-r1: SHA-256 2459→2481 MiB/s, steal 0.1%
- wt-3@0.1.675-r2: SHA-256 2386→2467 MiB/s, steal 0.1%
- wt-3@0.1.675-r3: SHA-256 2498→2489 MiB/s, steal 0.1%

## Every metric

| Metric | Healthy | Warn | ref@0.1.674-r1 | ref@0.1.674-r2 | ref@0.1.674-r3 | ref@0.1.675-r1 | ref@0.1.675-r2 | ref@0.1.675-r3 | wt-3@0.1.674-r1 | wt-3@0.1.674-r2 | wt-3@0.1.674-r3 | wt-3@0.1.675-r1 | wt-3@0.1.675-r2 | wt-3@0.1.675-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 50 ms | 44 ms | 54 ms | 46 ms | 56 ms | 53 ms | 57 ms | 59 ms | 48 ms | 55 ms | 54 ms | 51 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 85 ms ⚠️ | 77 ms ✅ | 89 ms ⚠️ | 78 ms ✅ | 99 ms ⚠️ | 72 ms ✅ | 109 ms ⚠️ | 102 ms ⚠️ | 99 ms ⚠️ | 125 ms ⚠️ | 96 ms ⚠️ | 109 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 69 ms | 56 ms | 68 ms | 61 ms | 70 ms | 68 ms | 84 ms | 84 ms | 74 ms | 78 ms | 73 ms | 73 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 99 ms ⚠️ | 79 ms ✅ | 125 ms ⚠️ | 83 ms ⚠️ | 129 ms ⚠️ | 111 ms ⚠️ | 138 ms ⚠️ | 146 ms ⚠️ | 149 ms ⚠️ | 168 ms ⚠️ | 141 ms ⚠️ | 129 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 87 ms | 78 ms | 103 ms | 83 ms | 111 ms | 82 ms | 118 ms | 103 ms | 181 ms | 160 ms | 121 ms | 162 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 88 ms | 79 ms | 106 ms | 84 ms | 113 ms | 84 ms | 123 ms | 104 ms | 198 ms | 187 ms | 147 ms | 190 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 103 ms | 81 ms | 136 ms | 85 ms | 141 ms | 114 ms | 167 ms | 181 ms | 195 ms | 201 ms | 169 ms | 186 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 104 ms | 81 ms | 138 ms | 86 ms | 143 ms | 114 ms | 236 ms | 207 ms | 216 ms | 213 ms | 172 ms | 190 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 7 ms | 2 ms | 1 ms | 1 ms | 1 ms | 34 ms | 34 ms | 8 ms | 9 ms | 9 ms | 11 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 7 ms | 2 ms | 1 ms | 1 ms | 1 ms | 34 ms | 34 ms | 8 ms | 9 ms | 9 ms | 11 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 95 ms ✅ | 87 ms ✅ | 114 ms ✅ | 92 ms ✅ | 92 ms ✅ | 101 ms ✅ | 138 ms ✅ | 105 ms ✅ | 95 ms ✅ | 128 ms ✅ | 131 ms ✅ | 99 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 98 ms ✅ | 115 ms ✅ | 117 ms ✅ | 108 ms ✅ | 92 ms ✅ | 107 ms ✅ | 195 ms ✅ | 305 ms ✅ | 135 ms ✅ | 141 ms ✅ | 113 ms ✅ | 213 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 138 ms ✅ | 115 ms ✅ | 175 ms ✅ | 127 ms ✅ | 176 ms ✅ | 136 ms ✅ | 171 ms ✅ | 169 ms ✅ | 191 ms ✅ | 182 ms ✅ | 204 ms ✅ | 180 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 143 ms ✅ | 123 ms ✅ | 154 ms ✅ | 116 ms ✅ | 158 ms ✅ | 136 ms ✅ | 181 ms ✅ | 173 ms ✅ | 194 ms ✅ | 189 ms ✅ | 193 ms ✅ | 186 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 451 ms ✅ | 392 ms ✅ | 297 ms ✅ | 378 ms ✅ | 364 ms ✅ | 389 ms ✅ | 372 ms ✅ | 370 ms ✅ | 383 ms ✅ | 354 ms ✅ | 360 ms ✅ | 356 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 303 ms ✅ | 299 ms ✅ | 270 ms ✅ | 282 ms ✅ | 331 ms ✅ | 206 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.14 x ✅ | 1.27 x ✅ | 1.17 x ✅ | 1.38 x ⚠️ | 1.24 x ✅ | 1.23 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 45 s | 42 s | 39 s | 45 s | 43 s | 41 s | 44 s | 41 s | 42 s | 46 s | 46 s | 40 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1149 ms ✅ | 1129 ms ✅ | 1179 ms ✅ | 1139 ms ✅ | 1160 ms ✅ | 1170 ms ✅ | 1201 ms ✅ | 1196 ms ✅ | 1174 ms ✅ | 1204 ms ✅ | 1179 ms ✅ | 1163 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1476 ms ✅ | 1441 ms ✅ | 1508 ms ✅ | 1438 ms ✅ | 1498 ms ✅ | 1536 ms ✅ | 1530 ms ✅ | 1496 ms ✅ | 1472 ms ✅ | 1514 ms ✅ | 1531 ms ✅ | 1481 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4086 ms ✅ | 3464 ms ✅ | 4608 ms ✅ | 3472 ms ✅ | 4540 ms ✅ | 3556 ms ✅ | 4564 ms ✅ | 4645 ms ✅ | 4055 ms ✅ | 4596 ms ✅ | 4568 ms ✅ | 4543 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 37 s ✅ | 38 s ✅ | 42 s ✅ | 38 s ✅ | 48 s ✅ | 45 s ✅ | 126 s ✅ | 145 s ✅ | 125 s ✅ | 125 s ✅ | 120 s ✅ | 122 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 459 MiB ⚠️ | 425 MiB ⚠️ | 385 MiB ⚠️ | 405 MiB ⚠️ | 468 MiB ⚠️ | 380 MiB ⚠️ | 403 MiB ⚠️ | 349 MiB ⚠️ | 401 MiB ⚠️ | 398 MiB ⚠️ | 399 MiB ⚠️ | 421 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1053 MiB ✅ | 1062 MiB ✅ | 1061 MiB ✅ | 1063 MiB ✅ | 1154 MiB ✅ | 1009 MiB ✅ | 700 MiB ✅ | 713 MiB ✅ | 704 MiB ✅ | 708 MiB ✅ | 765 MiB ✅ | 700 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.1 s | 0.9 s | 1.2 s | 1.0 s | 1.3 s | 1.2 s | 0.4 s | 0.5 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.9 s | 0.7 s | 1.1 s | 0.8 s | 1.1 s | 1.0 s | 2.7 s | 2.7 s | 2.3 s | 2.5 s | 2.5 s | 2.3 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 151 MiB | 147 MiB | 149 MiB | 152 MiB | 163 MiB | 150 MiB | 211 MiB | 206 MiB | 203 MiB | 212 MiB | 203 MiB | 211 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 4 ❌ | 5 ❌ | 4 ❌ | 1 ⚠️ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 22 MiB | 21 MiB | 18 MiB | 21 MiB | 20 MiB | 21 MiB | 41 MiB | 39 MiB | 39 MiB | 38 MiB | 40 MiB | 36 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 1 ms | 0 ms | 0 ms | 2 ms | 50 ms | 36 ms | 317 ms | 23 ms | 54 ms | 32 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.7 s | 1.4 s | 1.6 s | 1.5 s | 1.7 s | 1.7 s | 4.5 s | 4.7 s | 8.5 s | 4.5 s | 4.1 s | 3.9 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 144 MiB | 115 MiB | 135 MiB | 129 MiB | 133 MiB | 135 MiB | 139 MiB | 141 MiB | 152 MiB | 147 MiB | 144 MiB | 105 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 298 ms | 312 ms | 504 ms | 253 ms | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 1.1 s | 1.4 s | 1.3 s | 0.3 s | 0 s | 0 s |
