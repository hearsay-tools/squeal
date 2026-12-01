# Squeal performance scorecard

Squeal 0.1.714 vs 0.1.718 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2574 MiB/s · 2026-12-01T12:55:02.726Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 87 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 65 | 94 | 99 | 83 | 94 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.714-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.714-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.714-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.718-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.718-r2 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.718-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| wt-3@0.1.714-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.714-r2 | 500 | 3 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| wt-3@0.1.714-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 63 | 100 | 90 | 83 | 75 |
| wt-3@0.1.718-r1 | 500 | 3 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| wt-3@0.1.718-r2 | 500 | 3 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| wt-3@0.1.718-r3 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |

## 0.1.714 compared with 0.1.718 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.714 | 3 | ✅ | 88 (87–89) |  |  |  |  |  |  |
| ref | 0.1.718 | 3 | ✅ | 87 (87–87) | -1 noise | -4 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.714 | 3 | ✅ | 86 (82–89) |  |  |  |  |  |  |
| wt-3 | 0.1.718 | 3 | ✅ | 88 (84–89) | +2 noise | -4 | +0 | +3 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.714 | 0.1.718 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 35 ms (35–36) | 36 ms (34–37) | +2% noise |
| ref | Hook before each tool call (slowest 5%) | 96 ms (62–128) | 112 ms (100–130) | +17% noise |
| ref | Hook after each batch of tool calls (median) | 42 ms (42–43) | 42 ms (41–43) | -0% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 531 ms (220–698) | 627 ms (561–678) | +18% noise |
| ref | Hook before each tool call (slowest 1%) | 120 ms (95–167) | 136 ms (101–185) | +13% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 764 ms (451–992) | 798 ms (761–871) | +4% noise |
| ref | Hook write wait for the daemon main thread (longest) | 741 ms (431–964) | 733 ms (692–806) | -1% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 2.3 (1–3) | 2.3 (2–3) | +0% noise |
| ref | Hook at session start (slowest) | 177 ms (135–201) | 231 ms (113–384) | +31% noise |
| ref | `squeal status` (slowest 5%) | 91 ms (85–98) | 92 ms (86–96) | +1% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1514 ms (1223–1677) | 1569 ms (1472–1670) | +4% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core | 0.2 % core (0.1–0.3) | -21% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.7 s | 0.7 s (0.6–0.7) | -4% |
| ref | Daemon memory, peak | 405 MiB (399–417) | 392 MiB (378–405) | -3% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1061 MiB (1041–1089) | 1063 MiB (1039–1096) | +0% noise |
| ref | Store process memory, peak | 153 MiB (147–156) | 150 MiB (148–153) | -1% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +3% noise |
| ref | `squeal impact` memory, peak | 118 MiB (115–123) | 115 MiB (114–117) | -3% noise |
| wt-3 | Hook before each tool call (median) | 37 ms (36–39) | 36 ms (35–37) | -2% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 138 ms (63–178) | 147 ms (135–162) | +7% noise |
| wt-3 | Hook after each batch of tool calls (median) | 51 ms (48–55) | 50 ms (47–54) | -1% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 606 ms (203–836) | 505 ms (359–583) | -17% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 195 ms (133–238) | 175 ms (154–195) | -10% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 1035 ms (1000–1062) | 1004 ms (942–1051) | -3% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 1142 ms (965–1292) | 1063 ms (890–1202) | -7% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 6 (4–8) | 5 (4–6) | -17% noise |
| wt-3 | Hook at session start (slowest) | 196 ms (119–240) | 211 ms (145–255) | +8% noise |
| wt-3 | `squeal status` (slowest 5%) | 124 ms (116–136) | 107 ms (90–125) | -13% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1437 ms (1190–1802) | 1217 ms (1159–1318) | -15% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.2–0.3) | 0.3 % core (0.2–0.3) | +9% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.3 s | -10% |
| wt-3 | Daemon memory, peak | 370 MiB (348–387) | 402 MiB (391–415) | +9% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 725 MiB (696–784) | 703 MiB (689–714) | -3% noise |
| wt-3 | Store process memory, peak | 224 MiB (216–234) | 220 MiB (209–238) | -2% noise |
| wt-3 | Store writes that held the lock over 250 ms | 1 (0–2) | 0.3 (0–1) | -67% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 315 ms (258–372) | 294 ms | -7% |
| wt-3 | Logged lock holds, total | 0.3 s (0–0.6) | 0.1 s (0–0.3) | -67% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s (0.1–0.2) | -16% |
| wt-3 | `squeal impact` memory, peak | 120 MiB (104–145) | 120 MiB (114–126) | -0% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 10 of 12 cells: ref@0.1.714-r1 128 ms ⚠️, ref@0.1.714-r3 97 ms ⚠️, ref@0.1.718-r1 106 ms ⚠️, ref@0.1.718-r2 130 ms ⚠️, ref@0.1.718-r3 100 ms ⚠️, wt-3@0.1.714-r2 172 ms ⚠️, wt-3@0.1.714-r3 178 ms ⚠️, wt-3@0.1.718-r1 162 ms ⚠️, wt-3@0.1.718-r2 144 ms ⚠️, wt-3@0.1.718-r3 135 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 12 of 12 cells: ref@0.1.714-r1 676 ms ❌, ref@0.1.714-r2 220 ms ❌, ref@0.1.714-r3 698 ms ❌, ref@0.1.718-r1 561 ms ❌, ref@0.1.718-r2 678 ms ❌, ref@0.1.718-r3 641 ms ❌, wt-3@0.1.714-r1 836 ms ❌, wt-3@0.1.714-r2 779 ms ❌, wt-3@0.1.714-r3 203 ms ❌, wt-3@0.1.718-r1 583 ms ❌, wt-3@0.1.718-r2 575 ms ❌, wt-3@0.1.718-r3 359 ms ❌
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 6 of 12 cells: ref@0.1.714-r1 1.35 x ⚠️, ref@0.1.714-r2 1.37 x ⚠️, ref@0.1.714-r3 1.39 x ⚠️, ref@0.1.718-r1 1.37 x ⚠️, ref@0.1.718-r2 1.34 x ⚠️, ref@0.1.718-r3 1.37 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 1 of 12 cells: wt-3@0.1.714-r3 10044 ms ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 12 cells: ref@0.1.714-r1 417 MiB ⚠️, ref@0.1.714-r2 399 MiB ⚠️, ref@0.1.714-r3 399 MiB ⚠️, ref@0.1.718-r1 405 MiB ⚠️, ref@0.1.718-r2 392 MiB ⚠️, ref@0.1.718-r3 378 MiB ⚠️, wt-3@0.1.714-r1 376 MiB ⚠️, wt-3@0.1.714-r2 348 MiB ⚠️, wt-3@0.1.714-r3 387 MiB ⚠️, wt-3@0.1.718-r1 415 MiB ⚠️, wt-3@0.1.718-r2 391 MiB ⚠️, wt-3@0.1.718-r3 401 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 3 of 12 cells: wt-3@0.1.714-r1 1 ⚠️, wt-3@0.1.714-r3 2 ⚠️, wt-3@0.1.718-r3 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.714-r1: SHA-256 2561→2582 MiB/s, steal 0.0%
- ref@0.1.714-r2: SHA-256 2582→2586 MiB/s, steal 0.0%
- ref@0.1.714-r3: SHA-256 2581→2580 MiB/s, steal 0.0%
- ref@0.1.718-r1: SHA-256 2583→2549 MiB/s, steal 0.0%
- ref@0.1.718-r2: SHA-256 2557→2584 MiB/s, steal 0.0%
- ref@0.1.718-r3: SHA-256 2586→2573 MiB/s, steal 0.0%
- wt-3@0.1.714-r1: SHA-256 2490→2580 MiB/s, steal 0.0%
- wt-3@0.1.714-r2: SHA-256 2578→2567 MiB/s, steal 0.0%
- wt-3@0.1.714-r3: SHA-256 2540→2561 MiB/s, steal 0.0%
- wt-3@0.1.718-r1: SHA-256 2584→2515 MiB/s, steal 0.0%
- wt-3@0.1.718-r2: SHA-256 2571→2570 MiB/s, steal 0.0%
- wt-3@0.1.718-r3: SHA-256 2575→2561 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.714-r1 | ref@0.1.714-r2 | ref@0.1.714-r3 | ref@0.1.718-r1 | ref@0.1.718-r2 | ref@0.1.718-r3 | wt-3@0.1.714-r1 | wt-3@0.1.714-r2 | wt-3@0.1.714-r3 | wt-3@0.1.718-r1 | wt-3@0.1.718-r2 | wt-3@0.1.718-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 36 ms | 35 ms | 35 ms | 34 ms | 37 ms | 36 ms | 36 ms | 36 ms | 39 ms | 36 ms | 35 ms | 37 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 128 ms ⚠️ | 62 ms ✅ | 97 ms ⚠️ | 106 ms ⚠️ | 130 ms ⚠️ | 100 ms ⚠️ | 63 ms ✅ | 172 ms ⚠️ | 178 ms ⚠️ | 162 ms ⚠️ | 144 ms ⚠️ | 135 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 42 ms | 43 ms | 42 ms | 42 ms | 43 ms | 41 ms | 48 ms | 48 ms | 55 ms | 47 ms | 51 ms | 54 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 676 ms ❌ | 220 ms ❌ | 698 ms ❌ | 561 ms ❌ | 678 ms ❌ | 641 ms ❌ | 836 ms ❌ | 779 ms ❌ | 203 ms ❌ | 583 ms ❌ | 575 ms ❌ | 359 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 167 ms | 95 ms | 98 ms | 121 ms | 185 ms | 101 ms | 133 ms | 212 ms | 238 ms | 177 ms | 195 ms | 154 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 176 ms | 103 ms | 98 ms | 125 ms | 199 ms | 101 ms | 163 ms | 254 ms | 250 ms | 180 ms | 223 ms | 157 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 850 ms | 451 ms | 992 ms | 763 ms | 761 ms | 871 ms | 1043 ms | 1000 ms | 1062 ms | 1019 ms | 942 ms | 1051 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 890 ms | 511 ms | 1044 ms | 765 ms | 765 ms | 889 ms | 1053 ms | 1049 ms | 1071 ms | 1046 ms | 970 ms | 1059 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 829 ms | 431 ms | 964 ms | 692 ms | 700 ms | 806 ms | 1168 ms | 965 ms | 1292 ms | 1202 ms | 890 ms | 1096 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 829 ms | 431 ms | 964 ms | 692 ms | 700 ms | 806 ms | 1168 ms | 965 ms | 1292 ms | 1202 ms | 890 ms | 1096 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 3 | 1 | 3 | 2 | 3 | 2 | 8 | 6 | 4 | 6 | 5 | 4 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 196 ms ✅ | 135 ms ✅ | 201 ms ✅ | 113 ms ✅ | 384 ms ✅ | 198 ms ✅ | 119 ms ✅ | 240 ms ✅ | 228 ms ✅ | 255 ms ✅ | 145 ms ✅ | 233 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 72 ms ✅ | 73 ms ✅ | 69 ms ✅ | 70 ms ✅ | 105 ms ✅ | 79 ms ✅ | 242 ms ✅ | 104 ms ✅ | 101 ms ✅ | 141 ms ✅ | 228 ms ✅ | 135 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 98 ms ✅ | 89 ms ✅ | 85 ms ✅ | 86 ms ✅ | 93 ms ✅ | 96 ms ✅ | 116 ms ✅ | 136 ms ✅ | 119 ms ✅ | 90 ms ✅ | 107 ms ✅ | 125 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 97 ms ✅ | 97 ms ✅ | 89 ms ✅ | 82 ms ✅ | 87 ms ✅ | 88 ms ✅ | 107 ms ✅ | 117 ms ✅ | 127 ms ✅ | 86 ms ✅ | 97 ms ✅ | 114 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 854 ms ✅ | 1135 ms ✅ | 1068 ms ✅ | 1069 ms ✅ | 680 ms ✅ | 1033 ms ✅ | 785 ms ✅ | 814 ms ✅ | 871 ms ✅ | 890 ms ✅ | 990 ms ✅ | 1107 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 274 ms ✅ | 195 ms ✅ | 264 ms ✅ | 185 ms ✅ | 197 ms ✅ | 209 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.35 x ⚠️ | 1.37 x ⚠️ | 1.39 x ⚠️ | 1.37 x ⚠️ | 1.34 x ⚠️ | 1.37 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 39 s | 37 s | 38 s | 37 s | 39 s | 37 s | 43 s | 37 s | 41 s | 38 s | 39 s | 40 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1677 ms ✅ | 1223 ms ✅ | 1641 ms ✅ | 1472 ms ✅ | 1670 ms ✅ | 1564 ms ✅ | 1802 ms ✅ | 1318 ms ✅ | 1190 ms ✅ | 1318 ms ✅ | 1159 ms ✅ | 1173 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1418 ms ✅ | 1409 ms ✅ | 1418 ms ✅ | 1411 ms ✅ | 1412 ms ✅ | 1412 ms ✅ | 510 ms ✅ | 1431 ms ✅ | 1433 ms ✅ | 955 ms ✅ | 1423 ms ✅ | 1406 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 9543 ms ✅ | 8434 ms ✅ | 7439 ms ✅ | 7437 ms ✅ | 7995 ms ✅ | 7988 ms ✅ | 9440 ms ✅ | 9444 ms ✅ | 10044 ms ⚠️ | 8993 ms ✅ | 9006 ms ✅ | 9467 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 37 s ✅ | 35 s ✅ | 35 s ✅ | 36 s ✅ | 35 s ✅ | 35 s ✅ | 98 s ✅ | 104 s ✅ | 99 s ✅ | 107 s ✅ | 103 s ✅ | 101 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 417 MiB ⚠️ | 399 MiB ⚠️ | 399 MiB ⚠️ | 405 MiB ⚠️ | 392 MiB ⚠️ | 378 MiB ⚠️ | 376 MiB ⚠️ | 348 MiB ⚠️ | 387 MiB ⚠️ | 415 MiB ⚠️ | 391 MiB ⚠️ | 401 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1089 MiB ✅ | 1052 MiB ✅ | 1041 MiB ✅ | 1096 MiB ✅ | 1039 MiB ✅ | 1053 MiB ✅ | 696 MiB ✅ | 696 MiB ✅ | 784 MiB ✅ | 708 MiB ✅ | 714 MiB ✅ | 689 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.7 s | 0.7 s | 0.7 s | 0.6 s | 0.7 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 1.6 s | 1.5 s | 1.7 s | 1.4 s | 1.5 s | 1.6 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 155 MiB | 147 MiB | 156 MiB | 151 MiB | 148 MiB | 153 MiB | 216 MiB | 223 MiB | 234 MiB | 212 MiB | 238 MiB | 209 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 2 ⚠️ | 0 ✅ | 0 ✅ | 1 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 22 MiB | 18 MiB | 18 MiB | 18 MiB | 21 MiB | 45 MiB | 38 MiB | 37 MiB | 41 MiB | 42 MiB | 42 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 383 ms | 256 ms | 277 ms | 387 ms | 328 ms | 298 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 16 s | 13 s | 14 s | 15 s | 14 s | 14 s | 44 s | 40 s | 44 s | 38 s | 37 s | 43 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.1 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 117 MiB | 123 MiB | 115 MiB | 114 MiB | 114 MiB | 117 MiB | 145 MiB | 104 MiB | 110 MiB | 119 MiB | 126 MiB | 114 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 258 ms | n/a | 372 ms | n/a | n/a | 294 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0.3 s | 0 s | 0.6 s | 0 s | 0 s | 0.3 s |
