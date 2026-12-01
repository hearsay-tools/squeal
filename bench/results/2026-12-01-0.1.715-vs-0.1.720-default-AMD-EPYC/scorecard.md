# Squeal performance scorecard

Squeal 0.1.715 vs 0.1.720 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2545 MiB/s · 2026-12-01T12:54:14.921Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 79 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 64 | 92 | 88 | 83 | 69 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.715-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.715-r2 | 500 | 1 | 0% | 0 | ✅ | 75 | 63 | 88 | 90 | 83 | 50 |
| ref@0.1.715-r3 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.720-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.720-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.720-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| wt-3@0.1.715-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.715-r2 | 500 | 3 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| wt-3@0.1.715-r3 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.720-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 63 | 100 | 90 | 83 | 75 |
| wt-3@0.1.720-r2 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.720-r3 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| stress@0.1.715-r1 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.715-r2 | 500 | 6 | 100% | 0 | ✅ | 78 | 63 | 100 | 70 | 83 | 75 |
| stress@0.1.715-r3 | 500 | 6 | 100% | 0 | ✅ | 71 | 63 | 88 | 70 | 83 | 50 |
| stress@0.1.720-r1 | 500 | 6 | 100% | 0 | ✅ | 71 | 50 | 100 | 70 | 83 | 50 |
| stress@0.1.720-r2 | 500 | 6 | 100% | 0 | ✅ | 68 | 50 | 88 | 70 | 83 | 50 |
| stress@0.1.720-r3 | 500 | 6 | 100% | 0 | ✅ | 68 | 50 | 88 | 70 | 83 | 50 |

## 0.1.715 compared with 0.1.720 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.715 | 3 | ✅ | 82 (75–89) |  |  |  |  |  |  |
| ref | 0.1.720 | 3 | ✅ | 85 (84–87) | +3 noise | +4 | +0 | +3 | +0 | +8 |
| wt-3 | 0.1.715 | 3 | ✅ | 83 (77–89) |  |  |  |  |  |  |
| wt-3 | 0.1.720 | 3 | ✅ | 87 (82–94) | +4 noise | +4 | +0 | +0 | +0 | +17 |
| stress | 0.1.715 | 3 | ✅ | 72 (66–78) |  |  |  |  |  |  |
| stress | 0.1.720 | 3 | ✅ | 69 (68–71) | -3 noise | -8 | +4 | +0 | +0 | -8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.715 | 0.1.720 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 45 ms (35–53) | 39 ms (36–45) | -13% noise |
| ref | Hook before each tool call (slowest 5%) | 98 ms (63–142) | 117 ms (103–131) | +19% noise |
| ref | Hook after each batch of tool calls (median) | 58 ms (47–68) | 58 ms (50–67) | +0% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 401 ms (278–639) | 207 ms (114–354) | -48% noise |
| ref | Hook before each tool call (slowest 1%) | 120 ms (64–165) | 135 ms (119–147) | +13% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 824 ms (675–987) | 581 ms (436–807) | -29% noise |
| ref | Hook write wait for the daemon main thread (longest) | 846 ms (668–973) | 634 ms (423–1049) | -25% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 1.3 (1–2) | 1.3 (1–2) | +0% noise |
| ref | Hook at session start (slowest) | 155 ms (144–167) | 256 ms (150–311) | +66% noise |
| ref | `squeal status` (slowest 5%) | 126 ms (94–142) | 118 ms (98–150) | -6% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1378 ms (1265–1556) | 1230 ms (1147–1351) | -11% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.3) | 0.2 % core (0.2–0.3) | -11% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.7–0.9) | 0.8 s (0.8–0.9) | -6% noise |
| ref | Daemon memory, peak | 411 MiB (391–434) | 392 MiB (386–401) | -5% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1074 MiB (1063–1087) | 1064 MiB (1055–1074) | -1% noise |
| ref | Store process memory, peak | 157 MiB (149–162) | 155 MiB (148–168) | -1% noise |
| ref | Store writes that held the lock over 250 ms | 1.7 (0–4) | 0.7 (0–1) | -60% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 743 ms (303–1182) | 482 ms (374–589) | -35% noise |
| ref | Logged lock holds, total | 1.0 s (0–2.5) | 0.3 s (0–0.6) | -66% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -19% noise |
| ref | `squeal impact` memory, peak | 126 MiB (114–146) | 121 MiB (98–147) | -4% noise |
| wt-3 | Hook before each tool call (median) | 51 ms (40–56) | 37 ms (35–39) | -27% |
| wt-3 | Hook before each tool call (slowest 5%) | 129 ms (86–157) | 95 ms (75–107) | -26% noise |
| wt-3 | Hook after each batch of tool calls (median) | 66 ms (55–71) | 50 ms (47–54) | -25% |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 439 ms (164–920) | 217 ms (112–286) | -51% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 186 ms (161–214) | 188 ms (94–340) | +1% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 774 ms (407–1063) | 850 ms (724–1005) | +10% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 1023 ms (372–1691) | 1018 ms (828–1138) | -0% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 3.7 (1–7) | 3.7 (3–5) | +0% noise |
| wt-3 | Hook at session start (slowest) | 321 ms (115–565) | 162 ms (146–185) | -49% noise |
| wt-3 | `squeal status` (slowest 5%) | 169 ms (114–236) | 126 ms (118–143) | -25% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1317 ms (1158–1548) | 1187 ms (1122–1274) | -10% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.3 % core | +0% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.6) | 0.4 s (0.3–0.6) | -0% noise |
| wt-3 | Daemon memory, peak | 389 MiB (377–395) | 376 MiB (361–393) | -3% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 718 MiB (686–775) | 714 MiB (707–719) | -1% noise |
| wt-3 | Store process memory, peak | 218 MiB (200–231) | 214 MiB (199–233) | -2% noise |
| wt-3 | Store writes that held the lock over 250 ms | 4.3 (0–7) | 1 (0–2) | -77% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 717 ms (480–953) | 303 ms (260–345) | -58% |
| wt-3 | Logged lock holds, total | 1.8 s (0–3.0) | 0.3 s (0–0.5) | -84% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -26% |
| wt-3 | `squeal impact` memory, peak | 134 MiB (114–149) | 118 MiB (115–120) | -12% noise |
| stress | Hook before each tool call (median) | 90 ms (87–92) | 94 ms (83–104) | +4% noise |
| stress | Hook before each tool call (slowest 5%) | 183 ms (163–215) | 354 ms (237–514) | +94% |
| stress | Hook after each batch of tool calls (median) | 121 ms (116–125) | 132 ms (123–143) | +9% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 234 ms (208–247) | 489 ms (277–867) | +110% |
| stress | Hook before each tool call (slowest 1%) | 263 ms (192–299) | 681 ms (485–965) | +159% |
| stress | Hook after each batch of tool calls (slowest 1%) | 367 ms (314–420) | 747 ms (368–1140) | +104% noise |
| stress | Hook write wait for the daemon main thread (longest) | 621 ms (266–874) | 1595 ms (696–3088) | +157% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 2 (1–4) | 7.7 (2–15) | +283% noise |
| stress | Hook at session start (slowest) | 232 ms (184–272) | 237 ms (178–333) | +2% noise |
| stress | `squeal status` (slowest 5%) | 300 ms (264–334) | 339 ms (265–385) | +13% noise |
| stress | Edit that breaks a test until the agent is told (median) | 2398 ms (2372–2419) | 2453 ms (2404–2526) | +2% noise |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.3 % core (0.3–0.4) | -3% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.5 s (0.4–0.5) | 0.6 s (0.5–0.9) | +30% noise |
| stress | Daemon memory, peak | 338 MiB (316–351) | 352 MiB (345–362) | +4% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 738 MiB (716–753) | 709 MiB (698–728) | -4% noise |
| stress | Store process memory, peak | 259 MiB (256–262) | 270 MiB (261–277) | +4% noise |
| stress | Store writes that held the lock over 250 ms | 8 (2–15) | 26 (14–43) | +229% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 629 ms (344–927) | 1319 ms (1004–1907) | +110% |
| stress | Logged lock holds, total | 2.8 s (0.6–5.1) | 14 s (5.5–25) | +388% |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.4) | 0.3 s (0.3–0.4) | -14% noise |
| stress | `squeal impact` memory, peak | 133 MiB (131–136) | 122 MiB (116–132) | -8% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 16 of 18 cells: ref@0.1.715-r2 142 ms ⚠️, ref@0.1.715-r3 89 ms ⚠️, ref@0.1.720-r1 131 ms ⚠️, ref@0.1.720-r2 118 ms ⚠️, ref@0.1.720-r3 103 ms ⚠️, wt-3@0.1.715-r1 157 ms ⚠️, wt-3@0.1.715-r2 145 ms ⚠️, wt-3@0.1.715-r3 86 ms ⚠️, wt-3@0.1.720-r1 107 ms ⚠️, wt-3@0.1.720-r3 103 ms ⚠️, stress@0.1.715-r1 215 ms ❌, stress@0.1.715-r2 163 ms ⚠️, stress@0.1.715-r3 170 ms ⚠️, stress@0.1.720-r1 514 ms ❌, stress@0.1.720-r2 313 ms ❌, stress@0.1.720-r3 237 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.715-r1 639 ms ❌, ref@0.1.715-r2 278 ms ❌, ref@0.1.715-r3 286 ms ❌, ref@0.1.720-r1 114 ms ⚠️, ref@0.1.720-r2 152 ms ⚠️, ref@0.1.720-r3 354 ms ❌, wt-3@0.1.715-r1 164 ms ⚠️, wt-3@0.1.715-r2 234 ms ❌, wt-3@0.1.715-r3 920 ms ❌, wt-3@0.1.720-r1 254 ms ❌, wt-3@0.1.720-r2 112 ms ⚠️, wt-3@0.1.720-r3 286 ms ❌, stress@0.1.715-r1 247 ms ❌, stress@0.1.715-r2 208 ms ❌, stress@0.1.715-r3 245 ms ❌, stress@0.1.720-r1 867 ms ❌, stress@0.1.720-r2 324 ms ❌, stress@0.1.720-r3 277 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 4 of 18 cells: stress@0.1.715-r1 334 ms ⚠️, stress@0.1.715-r3 302 ms ⚠️, stress@0.1.720-r2 385 ms ⚠️, stress@0.1.720-r3 367 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 1 of 18 cells: stress@0.1.715-r1 326 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 6 of 18 cells: ref@0.1.715-r1 1.39 x ⚠️, ref@0.1.715-r2 1.36 x ⚠️, ref@0.1.715-r3 1.54 x ⚠️, ref@0.1.720-r1 1.32 x ⚠️, ref@0.1.720-r2 1.31 x ⚠️, ref@0.1.720-r3 1.36 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 1 of 18 cells: ref@0.1.715-r2 3115 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 8 of 18 cells: wt-3@0.1.715-r3 11572 ms ⚠️, wt-3@0.1.720-r1 10004 ms ⚠️, stress@0.1.715-r1 19813 ms ⚠️, stress@0.1.715-r2 15949 ms ⚠️, stress@0.1.715-r3 17875 ms ⚠️, stress@0.1.720-r1 24878 ms ⚠️, stress@0.1.720-r2 20826 ms ⚠️, stress@0.1.720-r3 21049 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 18 cells: stress@0.1.715-r1 late ❌, stress@0.1.715-r2 late ❌, stress@0.1.715-r3 late ❌, stress@0.1.720-r1 late ❌, stress@0.1.720-r2 late ❌, stress@0.1.720-r3 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.715-r1 391 MiB ⚠️, ref@0.1.715-r2 434 MiB ⚠️, ref@0.1.715-r3 409 MiB ⚠️, ref@0.1.720-r1 401 MiB ⚠️, ref@0.1.720-r2 386 MiB ⚠️, ref@0.1.720-r3 388 MiB ⚠️, wt-3@0.1.715-r1 377 MiB ⚠️, wt-3@0.1.715-r2 395 MiB ⚠️, wt-3@0.1.715-r3 395 MiB ⚠️, wt-3@0.1.720-r1 361 MiB ⚠️, wt-3@0.1.720-r2 373 MiB ⚠️, wt-3@0.1.720-r3 393 MiB ⚠️, stress@0.1.715-r1 348 MiB ⚠️, stress@0.1.715-r2 316 MiB ⚠️, stress@0.1.715-r3 351 MiB ⚠️, stress@0.1.720-r1 362 MiB ⚠️, stress@0.1.720-r2 345 MiB ⚠️, stress@0.1.720-r3 348 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 14 of 18 cells: ref@0.1.715-r2 4 ❌, ref@0.1.715-r3 1 ⚠️, ref@0.1.720-r1 1 ⚠️, ref@0.1.720-r2 1 ⚠️, wt-3@0.1.715-r1 7 ❌, wt-3@0.1.715-r3 6 ❌, wt-3@0.1.720-r1 1 ⚠️, wt-3@0.1.720-r3 2 ⚠️, stress@0.1.715-r1 15 ❌, stress@0.1.715-r2 2 ⚠️, stress@0.1.715-r3 7 ❌, stress@0.1.720-r1 43 ❌, stress@0.1.720-r2 22 ❌, stress@0.1.720-r3 14 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.715-r1: SHA-256 2523→2310 MiB/s, steal 0.0%
- ref@0.1.715-r2: SHA-256 2548→2526 MiB/s, steal 0.2%
- ref@0.1.715-r3: SHA-256 2557→2538 MiB/s, steal 0.3%
- ref@0.1.720-r1: SHA-256 2359→2536 MiB/s, steal 0.0%
- ref@0.1.720-r2: SHA-256 2447→2509 MiB/s, steal 0.6%
- ref@0.1.720-r3: SHA-256 2541→2552 MiB/s, steal 0.0%
- wt-3@0.1.715-r1: SHA-256 2568→2494 MiB/s, steal 7.2%
- wt-3@0.1.715-r2: SHA-256 2409→2516 MiB/s, steal 0.1%
- wt-3@0.1.715-r3: SHA-256 2564→2559 MiB/s, steal 1.0%
- wt-3@0.1.720-r1: SHA-256 2562→2565 MiB/s, steal 0.0%
- wt-3@0.1.720-r2: SHA-256 2450→2557 MiB/s, steal 0.0%
- wt-3@0.1.720-r3: SHA-256 2563→2564 MiB/s, steal 0.0%
- stress@0.1.715-r1: SHA-256 2560→2565 MiB/s, steal 0.0%
- stress@0.1.715-r2: SHA-256 2563→2545 MiB/s, steal 0.0%
- stress@0.1.715-r3: SHA-256 2554→2489 MiB/s, steal 0.0%
- stress@0.1.720-r1: SHA-256 2565→2566 MiB/s, steal 0.0%
- stress@0.1.720-r2: SHA-256 2557→2555 MiB/s, steal 0.0%
- stress@0.1.720-r3: SHA-256 2534→2469 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.715-r1 | ref@0.1.715-r2 | ref@0.1.715-r3 | ref@0.1.720-r1 | ref@0.1.720-r2 | ref@0.1.720-r3 | wt-3@0.1.715-r1 | wt-3@0.1.715-r2 | wt-3@0.1.715-r3 | wt-3@0.1.720-r1 | wt-3@0.1.720-r2 | wt-3@0.1.720-r3 | stress@0.1.715-r1 | stress@0.1.715-r2 | stress@0.1.715-r3 | stress@0.1.720-r1 | stress@0.1.720-r2 | stress@0.1.720-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 35 ms | 46 ms | 53 ms | 36 ms | 45 ms | 36 ms | 56 ms | 56 ms | 40 ms | 37 ms | 35 ms | 39 ms | 87 ms | 89 ms | 92 ms | 83 ms | 93 ms | 104 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 63 ms ✅ | 142 ms ⚠️ | 89 ms ⚠️ | 131 ms ⚠️ | 118 ms ⚠️ | 103 ms ⚠️ | 157 ms ⚠️ | 145 ms ⚠️ | 86 ms ⚠️ | 107 ms ⚠️ | 75 ms ✅ | 103 ms ⚠️ | 215 ms ❌ | 163 ms ⚠️ | 170 ms ⚠️ | 514 ms ❌ | 313 ms ❌ | 237 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 47 ms | 68 ms | 60 ms | 50 ms | 67 ms | 58 ms | 71 ms | 71 ms | 55 ms | 47 ms | 48 ms | 54 ms | 122 ms | 116 ms | 125 ms | 130 ms | 123 ms | 143 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 639 ms ❌ | 278 ms ❌ | 286 ms ❌ | 114 ms ⚠️ | 152 ms ⚠️ | 354 ms ❌ | 164 ms ⚠️ | 234 ms ❌ | 920 ms ❌ | 254 ms ❌ | 112 ms ⚠️ | 286 ms ❌ | 247 ms ❌ | 208 ms ❌ | 245 ms ❌ | 867 ms ❌ | 324 ms ❌ | 277 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 64 ms | 165 ms | 130 ms | 147 ms | 139 ms | 119 ms | 214 ms | 184 ms | 161 ms | 340 ms | 94 ms | 129 ms | 299 ms | 192 ms | 298 ms | 965 ms | 593 ms | 485 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 65 ms | 171 ms | 140 ms | 150 ms | 144 ms | 123 ms | 231 ms | 192 ms | 177 ms | 612 ms | 98 ms | 134 ms | 551 ms | 250 ms | 353 ms | 1072 ms | 1129 ms | 534 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 987 ms | 675 ms | 810 ms | 807 ms | 436 ms | 500 ms | 407 ms | 852 ms | 1063 ms | 821 ms | 724 ms | 1005 ms | 420 ms | 314 ms | 366 ms | 1140 ms | 733 ms | 368 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 1045 ms | 798 ms | 968 ms | 1046 ms | 531 ms | 513 ms | 439 ms | 1057 ms | 1103 ms | 905 ms | 1064 ms | 1053 ms | 1032 ms | 512 ms | 827 ms | 1670 ms | 916 ms | 857 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 973 ms | 668 ms | 898 ms | 1049 ms | 430 ms | 423 ms | 372 ms | 1005 ms | 1691 ms | 828 ms | 1138 ms | 1088 ms | 874 ms | 266 ms | 722 ms | 3088 ms | 1001 ms | 696 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 973 ms | 668 ms | 898 ms | 1049 ms | 430 ms | 423 ms | 372 ms | 1005 ms | 1691 ms | 828 ms | 1138 ms | 1088 ms | 874 ms | 266 ms | 722 ms | 3088 ms | 1001 ms | 696 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 2 | 1 | 1 | 1 | 1 | 2 | 1 | 3 | 7 | 5 | 3 | 3 | 4 | 1 | 1 | 15 | 6 | 2 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 144 ms ✅ | 152 ms ✅ | 167 ms ✅ | 311 ms ✅ | 307 ms ✅ | 150 ms ✅ | 284 ms ✅ | 115 ms ✅ | 565 ms ✅ | 146 ms ✅ | 156 ms ✅ | 185 ms ✅ | 184 ms ✅ | 272 ms ✅ | 240 ms ✅ | 333 ms ✅ | 178 ms ✅ | 201 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 128 ms ✅ | 132 ms ✅ | 80 ms ✅ | 95 ms ✅ | 76 ms ✅ | 88 ms ✅ | 199 ms ✅ | 92 ms ✅ | 88 ms ✅ | 92 ms ✅ | 80 ms ✅ | 156 ms ✅ | 179 ms ✅ | 262 ms ✅ | 208 ms ✅ | 195 ms ✅ | 249 ms ✅ | 228 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 94 ms ✅ | 142 ms ✅ | 142 ms ✅ | 98 ms ✅ | 150 ms ✅ | 106 ms ✅ | 236 ms ✅ | 159 ms ✅ | 114 ms ✅ | 143 ms ✅ | 118 ms ✅ | 118 ms ✅ | 334 ms ⚠️ | 264 ms ✅ | 302 ms ⚠️ | 265 ms ✅ | 385 ms ⚠️ | 367 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 95 ms ✅ | 142 ms ✅ | 145 ms ✅ | 96 ms ✅ | 141 ms ✅ | 110 ms ✅ | 182 ms ✅ | 173 ms ✅ | 105 ms ✅ | 131 ms ✅ | 126 ms ✅ | 100 ms ✅ | 326 ms ⚠️ | 272 ms ✅ | 268 ms ✅ | 218 ms ✅ | 262 ms ✅ | 297 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 739 ms ✅ | 887 ms ✅ | 921 ms ✅ | 612 ms ✅ | 901 ms ✅ | 552 ms ✅ | 583 ms ✅ | 708 ms ✅ | 521 ms ✅ | 596 ms ✅ | 849 ms ✅ | 476 ms ✅ | 701 ms ✅ | 1223 ms ✅ | 1336 ms ✅ | 1039 ms ✅ | 1859 ms ✅ | 1253 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 241 ms ✅ | 298 ms ✅ | 198 ms ✅ | 253 ms ✅ | 193 ms ✅ | 210 ms ✅ | 407 ms ✅ | 522 ms ✅ | 601 ms ✅ | 566 ms ✅ | 458 ms ✅ | 624 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.39 x ⚠️ | 1.36 x ⚠️ | 1.54 x ⚠️ | 1.32 x ⚠️ | 1.31 x ⚠️ | 1.36 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 39 s | 42 s | 46 s | 36 s | 41 s | 37 s | 36 s | 43 s | 37 s | 38 s | 38 s | 36 s | 169 s | 165 s | 167 s | 158 s | 147 s | 182 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1556 ms ✅ | 1265 ms ✅ | 1313 ms ✅ | 1147 ms ✅ | 1191 ms ✅ | 1351 ms ✅ | 1158 ms ✅ | 1244 ms ✅ | 1548 ms ✅ | 1167 ms ✅ | 1122 ms ✅ | 1274 ms ✅ | 2402 ms ✅ | 2372 ms ✅ | 2419 ms ✅ | 2404 ms ✅ | 2428 ms ✅ | 2526 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1416 ms ✅ | 3115 ms ⚠️ | 1475 ms ✅ | 1921 ms ✅ | 1959 ms ✅ | 964 ms ✅ | 1486 ms ✅ | 1514 ms ✅ | 1415 ms ✅ | 1411 ms ✅ | 1409 ms ✅ | 489 ms ✅ | 1787 ms ✅ | 1694 ms ✅ | 1794 ms ✅ | 1739 ms ✅ | 1776 ms ✅ | 1814 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 7433 ms ✅ | 8592 ms ✅ | 7632 ms ✅ | 8578 ms ✅ | 7025 ms ✅ | 6987 ms ✅ | 7522 ms ✅ | 8604 ms ✅ | 11572 ms ⚠️ | 10004 ms ⚠️ | 7992 ms ✅ | 7452 ms ✅ | 19813 ms ⚠️ | 15949 ms ⚠️ | 17875 ms ⚠️ | 24878 ms ⚠️ | 20826 ms ⚠️ | 21049 ms ⚠️ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 39 s ✅ | 44 s ✅ | 37 s ✅ | 41 s ✅ | 43 s ✅ | 35 s ✅ | 180 s ✅ | 116 s ✅ | 126 s ✅ | 106 s ✅ | 109 s ✅ | 98 s ✅ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 391 MiB ⚠️ | 434 MiB ⚠️ | 409 MiB ⚠️ | 401 MiB ⚠️ | 386 MiB ⚠️ | 388 MiB ⚠️ | 377 MiB ⚠️ | 395 MiB ⚠️ | 395 MiB ⚠️ | 361 MiB ⚠️ | 373 MiB ⚠️ | 393 MiB ⚠️ | 348 MiB ⚠️ | 316 MiB ⚠️ | 351 MiB ⚠️ | 362 MiB ⚠️ | 345 MiB ⚠️ | 348 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1073 MiB ✅ | 1063 MiB ✅ | 1087 MiB ✅ | 1055 MiB ✅ | 1062 MiB ✅ | 1074 MiB ✅ | 686 MiB ✅ | 695 MiB ✅ | 775 MiB ✅ | 707 MiB ✅ | 717 MiB ✅ | 719 MiB ✅ | 716 MiB ✅ | 744 MiB ✅ | 753 MiB ✅ | 703 MiB ✅ | 698 MiB ✅ | 728 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.9 s | 0.9 s | 0.8 s | 0.9 s | 0.8 s | 0.4 s | 0.3 s | 0.6 s | 0.3 s | 0.4 s | 0.6 s | 0.5 s | 0.4 s | 0.5 s | 0.9 s | 0.5 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 0.9 s | 0.9 s | 0.7 s | 0.9 s | 0.7 s | 2.9 s | 2.2 s | 2.0 s | 1.5 s | 1.6 s | 1.7 s | 2.7 s | 2.4 s | 2.6 s | 2.7 s | 3.1 s | 3.0 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 149 MiB | 162 MiB | 160 MiB | 151 MiB | 168 MiB | 148 MiB | 224 MiB | 200 MiB | 231 MiB | 199 MiB | 210 MiB | 233 MiB | 259 MiB | 262 MiB | 256 MiB | 261 MiB | 277 MiB | 271 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 4 ❌ | 1 ⚠️ | 1 ⚠️ | 1 ⚠️ | 0 ✅ | 7 ❌ | 0 ✅ | 6 ❌ | 1 ⚠️ | 0 ✅ | 2 ⚠️ | 15 ❌ | 2 ⚠️ | 7 ❌ | 43 ❌ | 22 ❌ | 14 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 19 MiB | 20 MiB | 17 MiB | 17 MiB | 21 MiB | 46 MiB | 42 MiB | 40 MiB | 39 MiB | 42 MiB | 37 MiB | 73 MiB | 58 MiB | 58 MiB | 101 MiB | 77 MiB | 79 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 11396 | 11179 | 11375 | 11277 | 11508 | 10962 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 251 ms | 418 ms | 1352 ms | 502 ms | 161 ms | 458 ms | 790 ms | 524 ms | 830 ms | 3578 ms | 2095 ms | 1718 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 14 s | 27 s | 12 s | 20 s | 17 s | 11 s | 33 s | 39 s | 62 s | 37 s | 29 s | 37 s | 110 s | 55 s | 63 s | 232 s | 151 s | 97 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.3 s | 0.4 s | 0.3 s | 0.3 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 118 MiB | 146 MiB | 114 MiB | 98 MiB | 116 MiB | 147 MiB | 139 MiB | 149 MiB | 114 MiB | 120 MiB | 118 MiB | 115 MiB | 131 MiB | 133 MiB | 136 MiB | 117 MiB | 116 MiB | 132 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 1182 ms | 303 ms | 374 ms | 589 ms | n/a | 480 ms | n/a | 953 ms | 345 ms | n/a | 260 ms | 927 ms | 344 ms | 616 ms | 1907 ms | 1004 ms | 1045 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 2.5 s | 0.3 s | 0.4 s | 0.6 s | 0 s | 2.6 s | 0 s | 3.0 s | 0.3 s | 0 s | 0.5 s | 5.1 s | 0.6 s | 2.7 s | 25 s | 10 s | 5.5 s |
