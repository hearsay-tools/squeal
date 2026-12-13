# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2356 MiB/s · 2026-12-13T11:37:20.067Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 90 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 76 | 96 | 100 | 82 | 96 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.810-r1 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.810-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.810-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.811-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.811-r2 | 500 | 1 | 0% | 0 | ✅ | 83 | 63 | 88 | 100 | 67 | 100 |
| ref@0.1.811-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| wt-3@0.1.810-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.810-r2 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.810-r3 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.811-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.811-r2 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.811-r3 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.810 | 3 | ✅ | 93 (92–97) |  |  |  |  |  |  |
| ref | 0.1.811 | 3 | ✅ | 86 (83–89) | -7 | -21 | -8 | +0 | -6 | +0 |
| wt-3 | 0.1.810 | 3 | ✅ | 90 (87–92) |  |  |  |  |  |  |
| wt-3 | 0.1.811 | 3 | ✅ | 90 (87–92) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 47 ms (41–56) | 72 ms (61–87) | +52% |
| ref | Hook before each tool call (slowest 5%) | 80 ms (66–98) | 126 ms (113–139) | +58% |
| ref | Hook after each batch of tool calls (median) | 65 ms (54–83) | 88 ms (79–101) | +36% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 102 ms (79–130) | 184 ms (140–207) | +81% |
| ref | Hook before each tool call (slowest 1%) | 91 ms (69–112) | 140 ms (118–171) | +54% |
| ref | Hook after each batch of tool calls (slowest 1%) | 128 ms (86–184) | 233 ms (178–292) | +82% noise |
| ref | Hook write wait for the daemon main thread (longest) | 14 ms (1–24) | 12 ms (7–19) | -10% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 87 ms (79–97) | 141 ms (115–163) | +62% |
| ref | `squeal status` (slowest 5%) | 169 ms (112–200) | 243 ms (206–269) | +43% |
| ref | Edit that breaks a test until the agent is told (median) | 1157 ms (1127–1204) | 1258 ms (1221–1280) | +9% |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.7 % core (0.5–1.1) | +105% |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.7–1.1) | 1.3 s (1.1–1.5) | +49% |
| ref | Daemon memory, peak | 348 MiB (316–384) | 348 MiB (333–363) | -0% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 982 MiB (964–995) | 968 MiB (962–977) | -1% noise |
| ref | Store process memory, peak | 144 MiB (141–148) | 152 MiB (147–161) | +5% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s (0.2–0.4) | +54% |
| ref | `squeal impact` memory, peak | 126 MiB (97–141) | 134 MiB (125–145) | +6% noise |
| wt-3 | Hook before each tool call (median) | 57 ms (46–72) | 55 ms (49–65) | -4% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 100 ms (82–117) | 112 ms (88–133) | +12% noise |
| wt-3 | Hook after each batch of tool calls (median) | 75 ms (59–94) | 74 ms (68–86) | -1% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 136 ms (101–169) | 146 ms (125–169) | +7% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 129 ms (89–158) | 139 ms (118–163) | +8% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 160 ms (123–205) | 209 ms (163–259) | +31% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 12 ms (7–19) | 19 ms (12–29) | +63% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 139 ms (97–196) | 168 ms (112–262) | +21% noise |
| wt-3 | `squeal status` (slowest 5%) | 181 ms (138–204) | 212 ms (166–236) | +17% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1187 ms (1141–1227) | 1183 ms (1161–1220) | -0% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.6) | 0.5 % core (0.4–0.7) | +28% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.4) | 0.3 s (0.2–0.3) | -13% noise |
| wt-3 | Daemon memory, peak | 332 MiB (315–365) | 341 MiB (307–364) | +3% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 622 MiB (603–645) | 669 MiB (640–703) | +8% noise |
| wt-3 | Store process memory, peak | 196 MiB (186–201) | 184 MiB (182–188) | -6% noise |
| wt-3 | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0.3 (0–1) | +0% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 275 ms | 267 ms | -3% |
| wt-3 | Logged lock holds, total | 0.1 s (0–0.3) | 0.1 s (0–0.3) | -3% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -22% |
| wt-3 | `squeal impact` memory, peak | 103 MiB (92–116) | 106 MiB (105–107) | +3% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 10 of 12 cells: ref@0.1.810-r3 98 ms ⚠️, ref@0.1.811-r1 139 ms ⚠️, ref@0.1.811-r2 127 ms ⚠️, ref@0.1.811-r3 113 ms ⚠️, wt-3@0.1.810-r1 101 ms ⚠️, wt-3@0.1.810-r2 117 ms ⚠️, wt-3@0.1.810-r3 82 ms ⚠️, wt-3@0.1.811-r1 133 ms ⚠️, wt-3@0.1.811-r2 88 ms ⚠️, wt-3@0.1.811-r3 114 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 11 of 12 cells: ref@0.1.810-r2 95 ms ⚠️, ref@0.1.810-r3 130 ms ⚠️, ref@0.1.811-r1 207 ms ❌, ref@0.1.811-r2 205 ms ❌, ref@0.1.811-r3 140 ms ⚠️, wt-3@0.1.810-r1 138 ms ⚠️, wt-3@0.1.810-r2 169 ms ⚠️, wt-3@0.1.810-r3 101 ms ⚠️, wt-3@0.1.811-r1 169 ms ⚠️, wt-3@0.1.811-r2 125 ms ⚠️, wt-3@0.1.811-r3 143 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 4 of 12 cells: ref@0.1.810-r2 1.49 x ⚠️, ref@0.1.811-r1 1.57 x ⚠️, ref@0.1.811-r2 1.56 x ⚠️, ref@0.1.811-r3 1.39 x ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 12 cells: ref@0.1.811-r2 1.1 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ref@0.1.810-r1 384 MiB ⚠️, ref@0.1.810-r2 344 MiB ⚠️, ref@0.1.810-r3 316 MiB ⚠️, ref@0.1.811-r1 333 MiB ⚠️, ref@0.1.811-r2 348 MiB ⚠️, ref@0.1.811-r3 363 MiB ⚠️, wt-3@0.1.810-r1 365 MiB ⚠️, wt-3@0.1.810-r2 315 MiB ⚠️, wt-3@0.1.810-r3 315 MiB ⚠️, wt-3@0.1.811-r1 364 MiB ⚠️, wt-3@0.1.811-r2 352 MiB ⚠️, wt-3@0.1.811-r3 307 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 2 of 12 cells: wt-3@0.1.810-r1 1 ⚠️, wt-3@0.1.811-r1 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.810-r1: SHA-256 2371→2401 MiB/s, steal 0.0%
- ref@0.1.810-r2: SHA-256 2448→2458 MiB/s, steal 0.2%
- ref@0.1.810-r3: SHA-256 2462→2422 MiB/s, steal 0.2%
- ref@0.1.811-r1: SHA-256 2449→2228 MiB/s, steal 4.2%
- ref@0.1.811-r2: SHA-256 2098→2404 MiB/s, steal 8.6%
- ref@0.1.811-r3: SHA-256 2429→2156 MiB/s, steal 3.2%
- wt-3@0.1.810-r1: SHA-256 2427→2279 MiB/s, steal 0.2%
- wt-3@0.1.810-r2: SHA-256 2336→2486 MiB/s, steal 0.6%
- wt-3@0.1.810-r3: SHA-256 2468→2501 MiB/s, steal 0.1%
- wt-3@0.1.811-r1: SHA-256 2222→2440 MiB/s, steal 2.0%
- wt-3@0.1.811-r2: SHA-256 2461→2409 MiB/s, steal 0.1%
- wt-3@0.1.811-r3: SHA-256 2414→2504 MiB/s, steal 0.2%

## Every metric

| Metric | Healthy | Warn | ref@0.1.810-r1 | ref@0.1.810-r2 | ref@0.1.810-r3 | ref@0.1.811-r1 | ref@0.1.811-r2 | ref@0.1.811-r3 | wt-3@0.1.810-r1 | wt-3@0.1.810-r2 | wt-3@0.1.810-r3 | wt-3@0.1.811-r1 | wt-3@0.1.811-r2 | wt-3@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 41 ms | 44 ms | 56 ms | 87 ms | 61 ms | 66 ms | 54 ms | 72 ms | 46 ms | 65 ms | 49 ms | 51 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 66 ms ✅ | 75 ms ✅ | 98 ms ⚠️ | 139 ms ⚠️ | 127 ms ⚠️ | 113 ms ⚠️ | 101 ms ⚠️ | 117 ms ⚠️ | 82 ms ⚠️ | 133 ms ⚠️ | 88 ms ⚠️ | 114 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 57 ms | 54 ms | 83 ms | 101 ms | 79 ms | 84 ms | 72 ms | 94 ms | 59 ms | 86 ms | 68 ms | 69 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 79 ms ✅ | 95 ms ⚠️ | 130 ms ⚠️ | 207 ms ❌ | 205 ms ❌ | 140 ms ⚠️ | 138 ms ⚠️ | 169 ms ⚠️ | 101 ms ⚠️ | 169 ms ⚠️ | 125 ms ⚠️ | 143 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 69 ms | 92 ms | 112 ms | 171 ms | 131 ms | 118 ms | 138 ms | 158 ms | 89 ms | 137 ms | 118 ms | 163 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 69 ms | 97 ms | 115 ms | 179 ms | 132 ms | 119 ms | 170 ms | 170 ms | 90 ms | 137 ms | 145 ms | 169 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 86 ms | 114 ms | 184 ms | 292 ms | 229 ms | 178 ms | 151 ms | 205 ms | 123 ms | 259 ms | 163 ms | 207 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 89 ms | 120 ms | 202 ms | 322 ms | 233 ms | 192 ms | 155 ms | 221 ms | 133 ms | 293 ms | 172 ms | 228 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 16 ms | 24 ms | 19 ms | 7 ms | 11 ms | 5 ms | 9 ms | 7 ms | 16 ms | 29 ms | 12 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 16 ms | 24 ms | 19 ms | 7 ms | 11 ms | 19 ms | 9 ms | 7 ms | 16 ms | 29 ms | 12 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 79 ms ✅ | 84 ms ✅ | 97 ms ✅ | 163 ms ✅ | 143 ms ✅ | 115 ms ✅ | 124 ms ✅ | 196 ms ✅ | 97 ms ✅ | 262 ms ✅ | 112 ms ✅ | 130 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 80 ms ✅ | 93 ms ✅ | 97 ms ✅ | 231 ms ✅ | 118 ms ✅ | 158 ms ✅ | 126 ms ✅ | 105 ms ✅ | 111 ms ✅ | 271 ms ✅ | 118 ms ✅ | 118 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 112 ms ✅ | 200 ms ✅ | 196 ms ✅ | 254 ms ✅ | 269 ms ✅ | 206 ms ✅ | 204 ms ✅ | 202 ms ✅ | 138 ms ✅ | 236 ms ✅ | 166 ms ✅ | 233 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 113 ms ✅ | 135 ms ✅ | 178 ms ✅ | 267 ms ✅ | 253 ms ✅ | 198 ms ✅ | 169 ms ✅ | 203 ms ✅ | 149 ms ✅ | 226 ms ✅ | 149 ms ✅ | 219 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 285 ms ✅ | 402 ms ✅ | 399 ms ✅ | 357 ms ✅ | 812 ms ✅ | 489 ms ✅ | 384 ms ✅ | 512 ms ✅ | 400 ms ✅ | 598 ms ✅ | 352 ms ✅ | 384 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 284 ms ✅ | 310 ms ✅ | 200 ms ✅ | 437 ms ✅ | 207 ms ✅ | 285 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.18 x ✅ | 1.49 x ⚠️ | 1.24 x ✅ | 1.57 x ⚠️ | 1.56 x ⚠️ | 1.39 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 35 s | 48 s | 39 s | 47 s | 87 s | 52 s | 39 s | 51 s | 39 s | 56 s | 40 s | 46 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1127 ms ✅ | 1139 ms ✅ | 1204 ms ✅ | 1280 ms ✅ | 1272 ms ✅ | 1221 ms ✅ | 1192 ms ✅ | 1227 ms ✅ | 1141 ms ✅ | 1220 ms ✅ | 1161 ms ✅ | 1167 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1006 ms ✅ | 1454 ms ✅ | 1549 ms ✅ | 1759 ms ✅ | 1725 ms ✅ | 1611 ms ✅ | 1481 ms ✅ | 1629 ms ✅ | 1452 ms ✅ | 1575 ms ✅ | 1438 ms ✅ | 1502 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3472 ms ✅ | 3511 ms ✅ | 4587 ms ✅ | 6359 ms ✅ | 5785 ms ✅ | 4632 ms ✅ | 4519 ms ✅ | 5640 ms ✅ | 3497 ms ✅ | 4647 ms ✅ | 4497 ms ✅ | 4480 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 36 s ✅ | 36 s ✅ | 43 s ✅ | 53 s ✅ | 39 s ✅ | 53 s ✅ | 129 s ✅ | 124 s ✅ | 105 s ✅ | 113 s ✅ | 113 s ✅ | 98 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 1.1 % core ⚠️ | 0.5 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.7 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 384 MiB ⚠️ | 344 MiB ⚠️ | 316 MiB ⚠️ | 333 MiB ⚠️ | 348 MiB ⚠️ | 363 MiB ⚠️ | 365 MiB ⚠️ | 315 MiB ⚠️ | 315 MiB ⚠️ | 364 MiB ⚠️ | 352 MiB ⚠️ | 307 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 995 MiB ✅ | 964 MiB ✅ | 988 MiB ✅ | 962 MiB ✅ | 965 MiB ✅ | 977 MiB ✅ | 619 MiB ✅ | 603 MiB ✅ | 645 MiB ✅ | 665 MiB ✅ | 640 MiB ✅ | 703 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.8 s | 1.1 s | 1.5 s | 1.1 s | 1.2 s | 0.3 s | 0.4 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.7 s | 1.0 s | 1.5 s | 1.1 s | 1.1 s | 2.2 s | 2.6 s | 1.6 s | 2.5 s | 1.9 s | 2.0 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 148 MiB | 141 MiB | 143 MiB | 161 MiB | 148 MiB | 147 MiB | 186 MiB | 201 MiB | 200 MiB | 182 MiB | 188 MiB | 182 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 19 MiB | 22 MiB | 19 MiB | 18 MiB | 22 MiB | 35 MiB | 39 MiB | 36 MiB | 38 MiB | 38 MiB | 38 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 4 ms | 3 ms | 1 ms | 41 ms | 73 ms | 27 ms | 68 ms | 129 ms | 31 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.8 s | 1.0 s | 1.1 s | 2.4 s | 1.9 s | 1.7 s | 2.8 s | 3.7 s | 2.2 s | 3.7 s | 3.0 s | 3.6 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.2 s | 0.3 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 97 MiB | 140 MiB | 141 MiB | 125 MiB | 132 MiB | 145 MiB | 116 MiB | 102 MiB | 92 MiB | 107 MiB | 107 MiB | 105 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 275 ms | n/a | n/a | 267 ms | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0.3 s | 0 s | 0 s | 0.3 s | 0 s | 0 s |
