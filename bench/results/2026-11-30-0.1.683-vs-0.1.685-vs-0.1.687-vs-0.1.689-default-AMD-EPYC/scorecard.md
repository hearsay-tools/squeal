# Squeal performance scorecard

Squeal 0.1.683 vs 0.1.685 vs 0.1.687 vs 0.1.689 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2550 MiB/s · 2026-11-30T22:29:36.436Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 94 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 92 | 97 | 100 | 83 | 100 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.683-r1 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.683-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.683-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.685-r1 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.685-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.685-r3 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.687-r1 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.687-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.687-r3 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.689-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.689-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.689-r3 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |

## 0.1.683 compared with 0.1.685, 0.1.687, 0.1.689 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.683 | 3 | ✅ | 93 (92–97) |  |  |  |  |  |  |
| ref | 0.1.685 | 3 | ✅ | 96 (94–97) | +3 noise | +4 | +8 | +0 | +0 | +0 |
| ref | 0.1.687 | 3 | ✅ | 95 (94–97) | +2 noise | +0 | +8 | +0 | +0 | +0 |
| ref | 0.1.689 | 3 | ✅ | 93 (92–97) | +0 noise | -4 | +4 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.683 | 0.1.685 | 0.1.687 | 0.1.689 | Δ% 0.1.685 | Δ% 0.1.687 | Δ% 0.1.689 |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| ref | Hook before each tool call (median) | 41 ms (37–43) | 42 ms (38–43) | 45 ms (43–48) | 45 ms (39–53) | +2% noise | +10% | +11% noise |
| ref | Hook before each tool call (slowest 5%) | 70 ms (61–77) | 74 ms (68–77) | 70 ms (63–73) | 75 ms (65–94) | +6% noise | -0% noise | +8% noise |
| ref | Hook after each batch of tool calls (median) | 50 ms (45–54) | 53 ms (49–58) | 58 ms (55–64) | 61 ms (49–69) | +5% noise | +16% | +20% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 84 ms (70–100) | 78 ms (72–87) | 81 ms (79–84) | 98 ms (74–123) | -7% noise | -3% noise | +17% noise |
| ref | Hook before each tool call (slowest 1%) | 82 ms (63–107) | 80 ms (76–84) | 84 ms (70–105) | 84 ms (74–96) | -2% noise | +2% noise | +3% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 93 ms (82–112) | 81 ms (75–91) | 90 ms (86–98) | 117 ms (83–157) | -13% noise | -2% noise | +26% noise |
| ref | Hook write wait for the daemon main thread (longest) | 1.3 ms (1–2) | 1.7 ms (1–3) | 4 ms (1–10) | 8 ms (1–22) | +25% noise | +200% noise | +500% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 | 0 | 0 |  |  |  |
| ref | Hook at session start (slowest) | 96 ms (87–112) | 86 ms (76–92) | 90 ms (82–99) | 82 ms (78–85) | -10% noise | -6% noise | -14% |
| ref | `squeal status` (slowest 5%) | 117 ms (90–140) | 114 ms (112–115) | 118 ms (106–123) | 135 ms (103–180) | -2% noise | +1% noise | +16% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1123 ms (1114–1128) | 1123 ms (1115–1127) | 1126 ms (1122–1130) | 1142 ms (1119–1158) | -0% noise | +0% noise | +2% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | 100 % | 100 % | +0% noise | +0% noise | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.2–0.3) | 0.2 % core (0.1–0.3) | 0.2 % core (0.1–0.3) | 0.3 % core (0.1–0.3) | -14% noise | +0% noise | +7% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.7–0.9) | 0.8 s (0.8–0.9) | 0.9 s (0.8–1.0) | 1.0 s (0.8–1.2) | +3% noise | +12% noise | +21% noise |
| ref | Daemon memory, peak | 410 MiB (382–451) | 402 MiB (370–425) | 400 MiB (393–411) | 380 MiB (361–395) | -2% noise | -2% noise | -7% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1090 MiB (1077–1112) | 1077 MiB (1027–1108) | 1086 MiB (1081–1092) | 1054 MiB (1046–1068) | -1% noise | -0% noise | -3% |
| ref | Store process memory, peak | 152 MiB (150–154) | 151 MiB (149–156) | 151 MiB (148–153) | 159 MiB (154–167) | -0% noise | -1% noise | +5% |
| ref | Store writes that held the lock over 250 ms | 0 | 0 | 0 | 0 |  |  |  |
| ref | Logged lock holds, total | 0 s | 0 s | 0 s | 0 s |  |  |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | 0.2 s (0.2–0.3) | 0.2 s | +7% noise | +17% noise | +10% noise |
| ref | `squeal impact` memory, peak | 123 MiB (100–148) | 113 MiB (94–145) | 127 MiB (103–146) | 135 MiB (117–146) | -8% noise | +3% noise | +10% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 1 of 12 cells: ref@0.1.689-r1 94 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 7 of 12 cells: ref@0.1.683-r2 100 ms ⚠️, ref@0.1.683-r3 81 ms ⚠️, ref@0.1.685-r2 87 ms ⚠️, ref@0.1.687-r1 80 ms ⚠️, ref@0.1.687-r2 84 ms ⚠️, ref@0.1.689-r1 123 ms ⚠️, ref@0.1.689-r2 97 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 3 of 12 cells: ref@0.1.683-r2 1.34 x ⚠️, ref@0.1.683-r3 1.32 x ⚠️, ref@0.1.689-r2 1.31 x ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ref@0.1.683-r1 451 MiB ⚠️, ref@0.1.683-r2 382 MiB ⚠️, ref@0.1.683-r3 395 MiB ⚠️, ref@0.1.685-r1 412 MiB ⚠️, ref@0.1.685-r2 425 MiB ⚠️, ref@0.1.685-r3 370 MiB ⚠️, ref@0.1.687-r1 393 MiB ⚠️, ref@0.1.687-r2 411 MiB ⚠️, ref@0.1.687-r3 397 MiB ⚠️, ref@0.1.689-r1 386 MiB ⚠️, ref@0.1.689-r2 395 MiB ⚠️, ref@0.1.689-r3 361 MiB ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.683-r1: SHA-256 2524→2578 MiB/s, steal 0.0%
- ref@0.1.683-r2: SHA-256 2519→2459 MiB/s, steal 0.0%
- ref@0.1.683-r3: SHA-256 2488→2399 MiB/s, steal 0.0%
- ref@0.1.685-r1: SHA-256 2575→2464 MiB/s, steal 0.0%
- ref@0.1.685-r2: SHA-256 2459→2495 MiB/s, steal 0.0%
- ref@0.1.685-r3: SHA-256 2455→2490 MiB/s, steal 0.0%
- ref@0.1.687-r1: SHA-256 2420→2265 MiB/s, steal 0.0%
- ref@0.1.687-r2: SHA-256 2566→2386 MiB/s, steal 0.0%
- ref@0.1.687-r3: SHA-256 2469→2520 MiB/s, steal 0.0%
- ref@0.1.689-r1: SHA-256 2240→2438 MiB/s, steal 0.1%
- ref@0.1.689-r2: SHA-256 2452→2529 MiB/s, steal 0.1%
- ref@0.1.689-r3: SHA-256 2486→2373 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.683-r1 | ref@0.1.683-r2 | ref@0.1.683-r3 | ref@0.1.685-r1 | ref@0.1.685-r2 | ref@0.1.685-r3 | ref@0.1.687-r1 | ref@0.1.687-r2 | ref@0.1.687-r3 | ref@0.1.689-r1 | ref@0.1.689-r2 | ref@0.1.689-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 37 ms | 43 ms | 43 ms | 38 ms | 43 ms | 43 ms | 43 ms | 48 ms | 44 ms | 53 ms | 44 ms | 39 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 61 ms ✅ | 77 ms ✅ | 72 ms ✅ | 68 ms ✅ | 77 ms ✅ | 77 ms ✅ | 63 ms ✅ | 73 ms ✅ | 73 ms ✅ | 94 ms ⚠️ | 66 ms ✅ | 65 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 45 ms | 53 ms | 54 ms | 49 ms | 52 ms | 58 ms | 56 ms | 64 ms | 55 ms | 69 ms | 64 ms | 49 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 70 ms ✅ | 100 ms ⚠️ | 81 ms ⚠️ | 72 ms ✅ | 87 ms ⚠️ | 74 ms ✅ | 80 ms ⚠️ | 84 ms ⚠️ | 79 ms ✅ | 123 ms ⚠️ | 97 ms ⚠️ | 74 ms ✅ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 63 ms | 107 ms | 76 ms | 76 ms | 81 ms | 84 ms | 70 ms | 105 ms | 77 ms | 96 ms | 74 ms | 83 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 63 ms | 114 ms | 78 ms | 78 ms | 82 ms | 86 ms | 72 ms | 112 ms | 78 ms | 96 ms | 76 ms | 88 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 84 ms | 112 ms | 82 ms | 77 ms | 91 ms | 75 ms | 98 ms | 87 ms | 86 ms | 157 ms | 111 ms | 83 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 89 ms | 114 ms | 82 ms | 79 ms | 91 ms | 76 ms | 104 ms | 88 ms | 88 ms | 168 ms | 116 ms | 85 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 1 ms | 2 ms | 1 ms | 1 ms | 3 ms | 1 ms | 10 ms | 1 ms | 1 ms | 22 ms | 1 ms | 1 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 1 ms | 2 ms | 1 ms | 1 ms | 3 ms | 1 ms | 10 ms | 1 ms | 1 ms | 22 ms | 1 ms | 1 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 87 ms ✅ | 112 ms ✅ | 88 ms ✅ | 76 ms ✅ | 90 ms ✅ | 92 ms ✅ | 88 ms ✅ | 99 ms ✅ | 82 ms ✅ | 84 ms ✅ | 85 ms ✅ | 78 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 76 ms ✅ | 98 ms ✅ | 116 ms ✅ | 94 ms ✅ | 93 ms ✅ | 86 ms ✅ | 129 ms ✅ | 109 ms ✅ | 81 ms ✅ | 94 ms ✅ | 75 ms ✅ | 114 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 90 ms ✅ | 140 ms ✅ | 119 ms ✅ | 115 ms ✅ | 112 ms ✅ | 115 ms ✅ | 123 ms ✅ | 123 ms ✅ | 106 ms ✅ | 180 ms ✅ | 121 ms ✅ | 103 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 96 ms ✅ | 138 ms ✅ | 118 ms ✅ | 109 ms ✅ | 113 ms ✅ | 120 ms ✅ | 102 ms ✅ | 123 ms ✅ | 107 ms ✅ | 166 ms ✅ | 123 ms ✅ | 102 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 288 ms ✅ | 437 ms ✅ | 295 ms ✅ | 288 ms ✅ | 295 ms ✅ | 291 ms ✅ | 300 ms ✅ | 284 ms ✅ | 302 ms ✅ | 414 ms ✅ | 388 ms ✅ | 290 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.20 x ✅ | 1.34 x ⚠️ | 1.32 x ⚠️ | 1.26 x ✅ | 1.16 x ✅ | 1.13 x ✅ | 1.29 x ✅ | 1.27 x ✅ | 1.26 x ✅ | 1.26 x ✅ | 1.31 x ⚠️ | 1.19 x ✅ |
| Full run with Squeal (`cmd.runAll`) | report |  | 35 s | 41 s | 38 s | 36 s | 36 s | 37 s | 39 s | 36 s | 39 s | 45 s | 43 s | 36 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1114 ms ✅ | 1128 ms ✅ | 1127 ms ✅ | 1115 ms ✅ | 1127 ms ✅ | 1126 ms ✅ | 1125 ms ✅ | 1130 ms ✅ | 1122 ms ✅ | 1158 ms ✅ | 1149 ms ✅ | 1119 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 923 ms ✅ | 1484 ms ✅ | 1446 ms ✅ | 927 ms ✅ | 1436 ms ✅ | 1447 ms ✅ | 1458 ms ✅ | 1470 ms ✅ | 967 ms ✅ | 1554 ms ✅ | 1475 ms ✅ | 1442 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 3444 ms ✅ | 3478 ms ✅ | 3450 ms ✅ | 3438 ms ✅ | 3485 ms ✅ | 3448 ms ✅ | 3450 ms ✅ | 3487 ms ✅ | 3460 ms ✅ | 4080 ms ✅ | 4036 ms ✅ | 3455 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 34 s ✅ | 35 s ✅ | 39 s ✅ | 37 s ✅ | 37 s ✅ | 38 s ✅ | 39 s ✅ | 40 s ✅ | 34 s ✅ | 43 s ✅ | 41 s ✅ | 35 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 451 MiB ⚠️ | 382 MiB ⚠️ | 395 MiB ⚠️ | 412 MiB ⚠️ | 425 MiB ⚠️ | 370 MiB ⚠️ | 393 MiB ⚠️ | 411 MiB ⚠️ | 397 MiB ⚠️ | 386 MiB ⚠️ | 395 MiB ⚠️ | 361 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1112 MiB ✅ | 1080 MiB ✅ | 1077 MiB ✅ | 1097 MiB ✅ | 1108 MiB ✅ | 1027 MiB ✅ | 1085 MiB ✅ | 1092 MiB ✅ | 1081 MiB ✅ | 1068 MiB ✅ | 1048 MiB ✅ | 1046 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.9 s | 0.9 s | 0.8 s | 0.9 s | 0.9 s | 0.9 s | 1.0 s | 0.8 s | 1.2 s | 1.0 s | 0.8 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.7 s | 0.7 s | 0.6 s | 0.7 s | 0.7 s | 0.8 s | 0.8 s | 0.7 s | 1.0 s | 0.8 s | 0.6 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 150 MiB | 150 MiB | 154 MiB | 150 MiB | 149 MiB | 156 MiB | 148 MiB | 153 MiB | 151 MiB | 167 MiB | 156 MiB | 154 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 21 MiB | 18 MiB | 19 MiB | 18 MiB | 18 MiB | 18 MiB | 18 MiB | 19 MiB | 19 MiB | 20 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 1 ms | 0 ms | 0 ms | 0 ms | 1 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 1.1 s | 1.4 s | 2.5 s | 1.2 s | 1.2 s | 1.3 s | 1.3 s | 1.3 s | 1.3 s | 2.6 s | 1.4 s | 1.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 120 MiB | 100 MiB | 148 MiB | 101 MiB | 94 MiB | 145 MiB | 134 MiB | 146 MiB | 103 MiB | 143 MiB | 117 MiB | 146 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s |
