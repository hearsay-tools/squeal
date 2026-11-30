# Squeal performance scorecard

Squeal 0.1.678 vs 0.1.680 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2554 MiB/s · 2026-11-30T17:02:00.405Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 85 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 69 | 94 | 98 | 83 | 81 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.678-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.678-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.678-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.680-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.680-r2 | 500 | 1 | 0% | 0 | ✅ | 80 | 63 | 88 | 90 | 83 | 75 |
| ref@0.1.680-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| wt-3@0.1.678-r1 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.678-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.678-r3 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.680-r1 | 500 | 3 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| wt-3@0.1.680-r2 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.680-r3 | 500 | 3 | 0% | 0 | ✅ | 75 | 50 | 100 | 90 | 83 | 50 |

## 0.1.678 compared with 0.1.680 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.678 | 3 | ✅ | 87 (84–89) |  |  |  |  |  |  |
| ref | 0.1.680 | 3 | ✅ | 84 (80–87) | -2 noise | -8 | +0 | -3 | +0 | +0 |
| wt-3 | 0.1.678 | 3 | ✅ | 88 (82–92) |  |  |  |  |  |  |
| wt-3 | 0.1.680 | 3 | ✅ | 80 (75–89) | -8 noise | -8 | +0 | -7 | +0 | -25 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.678 | 0.1.680 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 37 ms (36–39) | 37 ms (36–38) | +0% noise |
| ref | Hook before each tool call (slowest 5%) | 96 ms (77–109) | 116 ms (103–137) | +21% noise |
| ref | Hook after each batch of tool calls (median) | 44 ms (43–45) | 49 ms (43–57) | +10% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 341 ms (80–473) | 534 ms (427–739) | +57% noise |
| ref | Hook before each tool call (slowest 1%) | 128 ms (95–179) | 186 ms (120–266) | +46% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 576 ms (338–718) | 814 ms (519–1053) | +41% noise |
| ref | Hook write wait for the daemon main thread (longest) | 545 ms (365–672) | 916 ms (472–1392) | +68% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 1.7 (1–2) | 2.3 (2–3) | +40% noise |
| ref | Hook at session start (slowest) | 154 ms (131–175) | 172 ms (114–248) | +12% noise |
| ref | `squeal status` (slowest 5%) | 96 ms (92–98) | 95 ms (86–107) | -1% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1301 ms (1106–1400) | 1477 ms (1379–1602) | +14% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.2) | 0.2 % core (0.1–0.3) | +19% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.7 s | 0.7 s (0.7–0.8) | +5% noise |
| ref | Daemon memory, peak | 392 MiB (370–403) | 382 MiB (360–394) | -2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1048 MiB (1043–1053) | 1029 MiB (1016–1042) | -2% |
| ref | Store process memory, peak | 154 MiB (153–155) | 149 MiB (148–150) | -3% |
| ref | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0.3 (0–1) | +0% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 409 ms | 310 ms | -24% |
| ref | Logged lock holds, total | 0.1 s (0–0.4) | 0.1 s (0–0.3) | -24% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | -2% noise |
| ref | `squeal impact` memory, peak | 109 MiB (93–117) | 112 MiB (103–119) | +3% noise |
| wt-3 | Hook before each tool call (median) | 40 ms (36–44) | 37 ms (36–39) | -5% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 96 ms (73–135) | 148 ms (79–216) | +53% noise |
| wt-3 | Hook after each batch of tool calls (median) | 53 ms (48–61) | 50 ms (46–57) | -6% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 223 ms (142–340) | 530 ms (97–896) | +137% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 145 ms (104–204) | 401 ms (121–706) | +176% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 755 ms (555–947) | 943 ms (736–1048) | +25% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 1024 ms (798–1199) | 1554 ms (756–2683) | +52% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 3 (2–4) | 7.3 (3–10) | +144% noise |
| wt-3 | Hook at session start (slowest) | 249 ms (158–403) | 200 ms (131–299) | -20% noise |
| wt-3 | `squeal status` (slowest 5%) | 129 ms (101–170) | 121 ms (109–143) | -7% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1194 ms (1144–1265) | 1454 ms (1135–1683) | +22% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.3) | 0.3 % core (0.2–0.3) | -13% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.4) | 0.4 s (0.3–0.5) | +52% noise |
| wt-3 | Daemon memory, peak | 402 MiB (346–446) | 400 MiB (393–412) | -1% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 711 MiB (683–728) | 731 MiB (694–766) | +3% noise |
| wt-3 | Store process memory, peak | 220 MiB (196–241) | 208 MiB (205–212) | -5% noise |
| wt-3 | Store writes that held the lock over 250 ms | 1.3 (0–4) | 3.7 (1–6) | +175% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 617 ms | 587 ms (256–794) | -5% |
| wt-3 | Logged lock holds, total | 0.5 s (0–1.5) | 1.5 s (0.3–2.3) | +209% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +7% noise |
| wt-3 | `squeal impact` memory, peak | 115 MiB (108–123) | 108 MiB (104–113) | -6% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 9 of 12 cells: ref@0.1.678-r2 109 ms ⚠️, ref@0.1.678-r3 101 ms ⚠️, ref@0.1.680-r1 108 ms ⚠️, ref@0.1.680-r2 137 ms ⚠️, ref@0.1.680-r3 103 ms ⚠️, wt-3@0.1.678-r1 81 ms ⚠️, wt-3@0.1.678-r2 135 ms ⚠️, wt-3@0.1.680-r2 148 ms ⚠️, wt-3@0.1.680-r3 216 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 12 of 12 cells: ref@0.1.678-r1 469 ms ❌, ref@0.1.678-r2 80 ms ⚠️, ref@0.1.678-r3 473 ms ❌, ref@0.1.680-r1 437 ms ❌, ref@0.1.680-r2 739 ms ❌, ref@0.1.680-r3 427 ms ❌, wt-3@0.1.678-r1 142 ms ⚠️, wt-3@0.1.678-r2 188 ms ⚠️, wt-3@0.1.678-r3 340 ms ❌, wt-3@0.1.680-r1 97 ms ⚠️, wt-3@0.1.680-r2 896 ms ❌, wt-3@0.1.680-r3 598 ms ❌
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 6 of 12 cells: ref@0.1.678-r1 1.39 x ⚠️, ref@0.1.678-r2 1.40 x ⚠️, ref@0.1.678-r3 1.41 x ⚠️, ref@0.1.680-r1 1.42 x ⚠️, ref@0.1.680-r2 1.36 x ⚠️, ref@0.1.680-r3 1.32 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 3 of 12 cells: ref@0.1.680-r2 10586 ms ⚠️, wt-3@0.1.680-r2 11447 ms ⚠️, wt-3@0.1.680-r3 10993 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ref@0.1.678-r1 401 MiB ⚠️, ref@0.1.678-r2 370 MiB ⚠️, ref@0.1.678-r3 403 MiB ⚠️, ref@0.1.680-r1 394 MiB ⚠️, ref@0.1.680-r2 360 MiB ⚠️, ref@0.1.680-r3 394 MiB ⚠️, wt-3@0.1.678-r1 346 MiB ⚠️, wt-3@0.1.678-r2 446 MiB ⚠️, wt-3@0.1.678-r3 414 MiB ⚠️, wt-3@0.1.680-r1 395 MiB ⚠️, wt-3@0.1.680-r2 393 MiB ⚠️, wt-3@0.1.680-r3 412 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 6 of 12 cells: ref@0.1.678-r2 1 ⚠️, ref@0.1.680-r2 1 ⚠️, wt-3@0.1.678-r2 4 ❌, wt-3@0.1.680-r1 1 ⚠️, wt-3@0.1.680-r2 6 ❌, wt-3@0.1.680-r3 4 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.678-r1: SHA-256 2547→2527 MiB/s, steal 0.0%
- ref@0.1.678-r2: SHA-256 2517→2559 MiB/s, steal 0.0%
- ref@0.1.678-r3: SHA-256 2559→2557 MiB/s, steal 0.0%
- ref@0.1.680-r1: SHA-256 2548→2528 MiB/s, steal 0.0%
- ref@0.1.680-r2: SHA-256 2524→2535 MiB/s, steal 0.0%
- ref@0.1.680-r3: SHA-256 2560→2464 MiB/s, steal 0.0%
- wt-3@0.1.678-r1: SHA-256 2552→2554 MiB/s, steal 0.0%
- wt-3@0.1.678-r2: SHA-256 2560→2453 MiB/s, steal 0.0%
- wt-3@0.1.678-r3: SHA-256 2534→2533 MiB/s, steal 0.0%
- wt-3@0.1.680-r1: SHA-256 2479→2553 MiB/s, steal 0.0%
- wt-3@0.1.680-r2: SHA-256 2443→2518 MiB/s, steal 0.0%
- wt-3@0.1.680-r3: SHA-256 2547→2542 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.678-r1 | ref@0.1.678-r2 | ref@0.1.678-r3 | ref@0.1.680-r1 | ref@0.1.680-r2 | ref@0.1.680-r3 | wt-3@0.1.678-r1 | wt-3@0.1.678-r2 | wt-3@0.1.678-r3 | wt-3@0.1.680-r1 | wt-3@0.1.680-r2 | wt-3@0.1.680-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 36 ms | 39 ms | 37 ms | 37 ms | 38 ms | 36 ms | 39 ms | 44 ms | 36 ms | 36 ms | 39 ms | 37 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 77 ms ✅ | 109 ms ⚠️ | 101 ms ⚠️ | 108 ms ⚠️ | 137 ms ⚠️ | 103 ms ⚠️ | 81 ms ⚠️ | 135 ms ⚠️ | 73 ms ✅ | 79 ms ✅ | 148 ms ⚠️ | 216 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 43 ms | 44 ms | 45 ms | 43 ms | 57 ms | 47 ms | 50 ms | 61 ms | 48 ms | 46 ms | 57 ms | 46 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 469 ms ❌ | 80 ms ⚠️ | 473 ms ❌ | 437 ms ❌ | 739 ms ❌ | 427 ms ❌ | 142 ms ⚠️ | 188 ms ⚠️ | 340 ms ❌ | 97 ms ⚠️ | 896 ms ❌ | 598 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 95 ms | 179 ms | 109 ms | 120 ms | 173 ms | 266 ms | 127 ms | 204 ms | 104 ms | 121 ms | 376 ms | 706 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 99 ms | 196 ms | 111 ms | 123 ms | 182 ms | 306 ms | 128 ms | 220 ms | 113 ms | 125 ms | 583 ms | 1021 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 673 ms | 338 ms | 718 ms | 519 ms | 1053 ms | 871 ms | 555 ms | 947 ms | 762 ms | 736 ms | 1048 ms | 1044 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 683 ms | 427 ms | 743 ms | 533 ms | 1064 ms | 979 ms | 1052 ms | 1042 ms | 872 ms | 825 ms | 1061 ms | 1049 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 599 ms | 365 ms | 672 ms | 472 ms | 1392 ms | 885 ms | 1199 ms | 1074 ms | 798 ms | 756 ms | 2683 ms | 1222 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 599 ms | 365 ms | 672 ms | 472 ms | 1392 ms | 885 ms | 1199 ms | 1074 ms | 798 ms | 756 ms | 2683 ms | 1222 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 2 | 1 | 2 | 3 | 2 | 2 | 2 | 3 | 4 | 3 | 10 | 9 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 157 ms ✅ | 175 ms ✅ | 131 ms ✅ | 114 ms ✅ | 248 ms ✅ | 156 ms ✅ | 158 ms ✅ | 184 ms ✅ | 403 ms ✅ | 131 ms ✅ | 299 ms ✅ | 170 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 90 ms ✅ | 82 ms ✅ | 72 ms ✅ | 87 ms ✅ | 79 ms ✅ | 88 ms ✅ | 88 ms ✅ | 160 ms ✅ | 103 ms ✅ | 99 ms ✅ | 92 ms ✅ | 97 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 92 ms ✅ | 98 ms ✅ | 97 ms ✅ | 92 ms ✅ | 107 ms ✅ | 86 ms ✅ | 116 ms ✅ | 170 ms ✅ | 101 ms ✅ | 110 ms ✅ | 143 ms ✅ | 109 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 89 ms ✅ | 92 ms ✅ | 99 ms ✅ | 89 ms ✅ | 114 ms ✅ | 86 ms ✅ | 102 ms ✅ | 176 ms ✅ | 105 ms ✅ | 116 ms ✅ | 158 ms ✅ | 114 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 674 ms ✅ | 913 ms ✅ | 903 ms ✅ | 696 ms ✅ | 532 ms ✅ | 767 ms ✅ | 749 ms ✅ | 560 ms ✅ | 930 ms ✅ | 796 ms ✅ | 833 ms ✅ | 632 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 268 ms ✅ | 198 ms ✅ | 190 ms ✅ | 246 ms ✅ | 413 ms ✅ | 188 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.39 x ⚠️ | 1.40 x ⚠️ | 1.41 x ⚠️ | 1.42 x ⚠️ | 1.36 x ⚠️ | 1.32 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 39 s | 42 s | 41 s | 42 s | 39 s | 36 s | 38 s | 36 s | 36 s | 39 s | 45 s | 39 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1395 ms ✅ | 1106 ms ✅ | 1400 ms ✅ | 1450 ms ✅ | 1602 ms ✅ | 1379 ms ✅ | 1144 ms ✅ | 1173 ms ✅ | 1265 ms ✅ | 1135 ms ✅ | 1683 ms ✅ | 1544 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1927 ms ✅ | 949 ms ✅ | 1911 ms ✅ | 1411 ms ✅ | 2435 ms ✅ | 919 ms ✅ | 958 ms ✅ | 1439 ms ✅ | 926 ms ✅ | 913 ms ✅ | 1419 ms ✅ | 458 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 8002 ms ✅ | 6973 ms ✅ | 7450 ms ✅ | 7990 ms ✅ | 10586 ms ⚠️ | 6436 ms ✅ | 6472 ms ✅ | 8501 ms ✅ | 7463 ms ✅ | 7011 ms ✅ | 11447 ms ⚠️ | 10993 ms ⚠️ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 36 s ✅ | 35 s ✅ | 35 s ✅ | 36 s ✅ | 39 s ✅ | 36 s ✅ | 109 s ✅ | 119 s ✅ | 109 s ✅ | 112 s ✅ | 98 s ✅ | 99 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.1 % core ✅ | 0.1 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 401 MiB ⚠️ | 370 MiB ⚠️ | 403 MiB ⚠️ | 394 MiB ⚠️ | 360 MiB ⚠️ | 394 MiB ⚠️ | 346 MiB ⚠️ | 446 MiB ⚠️ | 414 MiB ⚠️ | 395 MiB ⚠️ | 393 MiB ⚠️ | 412 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1053 MiB ✅ | 1049 MiB ✅ | 1043 MiB ✅ | 1016 MiB ✅ | 1028 MiB ✅ | 1042 MiB ✅ | 728 MiB ✅ | 683 MiB ✅ | 723 MiB ✅ | 694 MiB ✅ | 766 MiB ✅ | 733 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.7 s | 0.7 s | 0.7 s | 0.8 s | 0.7 s | 0.2 s | 0.4 s | 0.3 s | 0.3 s | 0.5 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.7 s | 0.7 s | 0.7 s | 0.8 s | 0.6 s | 1.6 s | 2.3 s | 1.6 s | 1.6 s | 1.6 s | 1.8 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 154 MiB | 153 MiB | 155 MiB | 150 MiB | 148 MiB | 148 MiB | 196 MiB | 241 MiB | 223 MiB | 212 MiB | 205 MiB | 208 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 4 ❌ | 0 ✅ | 1 ⚠️ | 6 ❌ | 4 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 19 MiB | 18 MiB | 18 MiB | 17 MiB | 22 MiB | 37 MiB | 37 MiB | 40 MiB | 42 MiB | 50 MiB | 40 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 231 ms | 245 ms | 349 ms | 281 ms | 632 ms | 711 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 12 s | 17 s | 14 s | 14 s | 35 s | 12 s | 30 s | 37 s | 33 s | 28 s | 70 s | 72 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 93 MiB | 117 MiB | 117 MiB | 103 MiB | 113 MiB | 119 MiB | 123 MiB | 115 MiB | 108 MiB | 104 MiB | 109 MiB | 113 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 409 ms | n/a | n/a | 310 ms | n/a | n/a | 617 ms | n/a | 256 ms | 712 ms | 794 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.4 s | 0 s | 0 s | 0.3 s | 0 s | 0 s | 1.5 s | 0 s | 0.3 s | 2.3 s | 2.0 s |
