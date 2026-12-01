# Squeal performance scorecard

Squeal 0.1.710 vs 0.1.714 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2575 MiB/s · 2026-12-01T11:51:39.673Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 82 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 65 | 94 | 89 | 83 | 79 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.710-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.710-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.710-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.714-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.714-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.714-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| wt-3@0.1.710-r1 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.710-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 63 | 100 | 90 | 83 | 75 |
| wt-3@0.1.710-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.714-r1 | 500 | 3 | 0% | 0 | ✅ | 89 | 63 | 100 | 100 | 83 | 100 |
| wt-3@0.1.714-r2 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.714-r3 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| stress@0.1.710-r1 | 500 | 6 | 100% | 0 | ✅ | 71 | 63 | 88 | 70 | 83 | 50 |
| stress@0.1.710-r2 | 500 | 6 | 100% | 0 | ✅ | 73 | 63 | 100 | 70 | 83 | 50 |
| stress@0.1.710-r3 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.714-r1 | 500 | 6 | 100% | 0 | ✅ | 78 | 63 | 100 | 70 | 83 | 75 |
| stress@0.1.714-r2 | 500 | 6 | 100% | 0 | ✅ | 71 | 63 | 88 | 70 | 83 | 50 |
| stress@0.1.714-r3 | 500 | 6 | 100% | 0 | ✅ | 78 | 63 | 100 | 70 | 83 | 75 |

## 0.1.710 compared with 0.1.714 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.710 | 3 | ✅ | 88 (87–89) |  |  |  |  |  |  |
| ref | 0.1.714 | 3 | ✅ | 89 (89–89) | +1 noise | +0 | +4 | +0 | +0 | +0 |
| wt-3 | 0.1.710 | 3 | ✅ | 84 (82–87) |  |  |  |  |  |  |
| wt-3 | 0.1.714 | 3 | ✅ | 86 (84–89) | +2 noise | -4 | +0 | +3 | +0 | +8 |
| stress | 0.1.710 | 3 | ✅ | 70 (66–73) |  |  |  |  |  |  |
| stress | 0.1.714 | 3 | ✅ | 76 (71–78) | +6 noise | +4 | +8 | +0 | +0 | +17 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.710 | 0.1.714 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 38 ms (36–40) | 38 ms (35–40) | -0% noise |
| ref | Hook before each tool call (slowest 5%) | 108 ms (61–153) | 87 ms (65–125) | -19% noise |
| ref | Hook after each batch of tool calls (median) | 44 ms (42–46) | 48 ms (44–54) | +9% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 381 ms (92–701) | 507 ms (302–738) | +33% noise |
| ref | Hook before each tool call (slowest 1%) | 121 ms (65–176) | 115 ms (95–126) | -5% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 570 ms (296–902) | 931 ms (886–964) | +63% noise |
| ref | Hook write wait for the daemon main thread (longest) | 534 ms (295–827) | 997 ms (908–1050) | +87% |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 2 (1–3) | 2.3 (2–3) | +17% noise |
| ref | Hook at session start (slowest) | 172 ms (128–207) | 248 ms (129–400) | +44% noise |
| ref | `squeal status` (slowest 5%) | 99 ms (98–99) | 99 ms (88–109) | +1% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1378 ms (1114–1633) | 1454 ms (1287–1675) | +6% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.2) | 0.2 % core (0.1–0.3) | +10% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.7 s (0.7–0.8) | 0.7 s (0.7–0.8) | -1% noise |
| ref | Daemon memory, peak | 381 MiB (344–406) | 387 MiB (386–389) | +2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1056 MiB (1040–1073) | 1047 MiB (1028–1065) | -1% noise |
| ref | Store process memory, peak | 154 MiB (148–163) | 155 MiB (151–162) | +1% noise |
| ref | Store writes that held the lock over 250 ms | 0 | 0 |  |
| ref | Logged lock holds, total | 0 s | 0 s |  |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.1–0.3) | 0.2 s | -3% noise |
| ref | `squeal impact` memory, peak | 123 MiB (118–126) | 125 MiB (111–141) | +1% noise |
| wt-3 | Hook before each tool call (median) | 52 ms (37–66) | 45 ms (36–53) | -14% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 146 ms (140–149) | 131 ms (118–150) | -10% noise |
| wt-3 | Hook after each batch of tool calls (median) | 67 ms (45–88) | 59 ms (46–68) | -13% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 314 ms (185–458) | 492 ms (259–739) | +57% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 191 ms (181–205) | 215 ms (171–277) | +13% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 729 ms (550–985) | 902 ms (604–1060) | +24% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 835 ms (490–1211) | 1115 ms (931–1292) | +33% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 3.7 (2–6) | 4.7 (2–7) | +27% noise |
| wt-3 | Hook at session start (slowest) | 230 ms (198–272) | 230 ms (214–251) | -0% noise |
| wt-3 | `squeal status` (slowest 5%) | 170 ms (109–228) | 160 ms (112–215) | -6% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1232 ms (1192–1289) | 1342 ms (1215–1537) | +9% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.3) | 0.3 % core (0.2–0.4) | +9% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.4 s (0.3–0.4) | 0.5 s (0.3–0.7) | +41% noise |
| wt-3 | Daemon memory, peak | 389 MiB (383–399) | 351 MiB (346–358) | -10% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 760 MiB (744–770) | 752 MiB (703–822) | -1% noise |
| wt-3 | Store process memory, peak | 216 MiB (207–222) | 214 MiB (209–218) | -1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 1.3 (1–2) | 1.7 (0–3) | +25% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 282 ms (260–298) | 288 ms (269–307) | +2% noise |
| wt-3 | Logged lock holds, total | 0.4 s (0.3–0.6) | 0.5 s (0–0.9) | +25% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s (0.2–0.3) | +10% noise |
| wt-3 | `squeal impact` memory, peak | 127 MiB (106–153) | 121 MiB (115–129) | -5% noise |
| stress | Hook before each tool call (median) | 94 ms (89–98) | 87 ms (80–94) | -7% noise |
| stress | Hook before each tool call (slowest 5%) | 190 ms (167–232) | 189 ms (185–194) | -0% noise |
| stress | Hook after each batch of tool calls (median) | 126 ms (118–132) | 117 ms (109–131) | -8% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 234 ms (217–253) | 256 ms (248–266) | +9% noise |
| stress | Hook before each tool call (slowest 1%) | 324 ms (232–447) | 260 ms (252–273) | -20% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 344 ms (295–421) | 430 ms (313–578) | +25% noise |
| stress | Hook write wait for the daemon main thread (longest) | 221 ms (115–283) | 338 ms (271–464) | +53% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 1 (0–2) | 2 (1–3) | +100% noise |
| stress | Hook at session start (slowest) | 225 ms (214–241) | 249 ms (166–309) | +11% noise |
| stress | `squeal status` (slowest 5%) | 306 ms (265–351) | 275 ms (256–314) | -10% noise |
| stress | Edit that breaks a test until the agent is told (median) | 2419 ms (2365–2505) | 2390 ms (2373–2418) | -1% noise |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.4) | 0.3 % core | -5% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.6 s (0.5–0.8) | 0.6 s (0.4–0.7) | -6% noise |
| stress | Daemon memory, peak | 356 MiB (347–365) | 349 MiB (329–375) | -2% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 727 MiB (722–733) | 739 MiB (713–754) | +2% noise |
| stress | Store process memory, peak | 246 MiB (226–264) | 264 MiB (248–276) | +7% noise |
| stress | Store writes that held the lock over 250 ms | 9.3 (4–17) | 4 (3–6) | -57% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 929 ms (371–2029) | 303 ms (269–341) | -67% |
| stress | Logged lock holds, total | 4.2 s (1.3–8.9) | 1.1 s (0.8–1.8) | -73% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s (0.3–0.4) | +6% noise |
| stress | `squeal impact` memory, peak | 129 MiB (115–136) | 123 MiB (122–125) | -4% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 15 of 18 cells: ref@0.1.710-r2 109 ms ⚠️, ref@0.1.710-r3 153 ms ⚠️, ref@0.1.714-r3 125 ms ⚠️, wt-3@0.1.710-r1 140 ms ⚠️, wt-3@0.1.710-r2 148 ms ⚠️, wt-3@0.1.710-r3 149 ms ⚠️, wt-3@0.1.714-r1 126 ms ⚠️, wt-3@0.1.714-r2 150 ms ⚠️, wt-3@0.1.714-r3 118 ms ⚠️, stress@0.1.710-r1 170 ms ⚠️, stress@0.1.710-r2 167 ms ⚠️, stress@0.1.710-r3 232 ms ❌, stress@0.1.714-r1 188 ms ⚠️, stress@0.1.714-r2 185 ms ⚠️, stress@0.1.714-r3 194 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.710-r1 350 ms ❌, ref@0.1.710-r2 92 ms ⚠️, ref@0.1.710-r3 701 ms ❌, ref@0.1.714-r1 482 ms ❌, ref@0.1.714-r2 302 ms ❌, ref@0.1.714-r3 738 ms ❌, wt-3@0.1.710-r1 458 ms ❌, wt-3@0.1.710-r2 299 ms ❌, wt-3@0.1.710-r3 185 ms ⚠️, wt-3@0.1.714-r1 739 ms ❌, wt-3@0.1.714-r2 259 ms ❌, wt-3@0.1.714-r3 478 ms ❌, stress@0.1.710-r1 231 ms ❌, stress@0.1.710-r2 217 ms ❌, stress@0.1.710-r3 253 ms ❌, stress@0.1.714-r1 253 ms ❌, stress@0.1.714-r2 248 ms ❌, stress@0.1.714-r3 266 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 3 of 18 cells: stress@0.1.710-r1 303 ms ⚠️, stress@0.1.710-r3 351 ms ⚠️, stress@0.1.714-r2 314 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 1 of 18 cells: stress@0.1.710-r3 336 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 5 of 18 cells: ref@0.1.710-r1 1.33 x ⚠️, ref@0.1.710-r2 1.31 x ⚠️, ref@0.1.710-r3 1.40 x ⚠️, ref@0.1.714-r1 1.36 x ⚠️, ref@0.1.714-r2 1.41 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 7 of 18 cells: wt-3@0.1.710-r2 10125 ms ⚠️, stress@0.1.710-r1 18835 ms ⚠️, stress@0.1.710-r2 15895 ms ⚠️, stress@0.1.710-r3 23503 ms ⚠️, stress@0.1.714-r1 15879 ms ⚠️, stress@0.1.714-r2 21264 ms ⚠️, stress@0.1.714-r3 16974 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 18 cells: stress@0.1.710-r1 late ❌, stress@0.1.710-r2 late ❌, stress@0.1.710-r3 late ❌, stress@0.1.714-r1 late ❌, stress@0.1.714-r2 late ❌, stress@0.1.714-r3 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.710-r1 406 MiB ⚠️, ref@0.1.710-r2 344 MiB ⚠️, ref@0.1.710-r3 393 MiB ⚠️, ref@0.1.714-r1 386 MiB ⚠️, ref@0.1.714-r2 387 MiB ⚠️, ref@0.1.714-r3 389 MiB ⚠️, wt-3@0.1.710-r1 383 MiB ⚠️, wt-3@0.1.710-r2 399 MiB ⚠️, wt-3@0.1.710-r3 384 MiB ⚠️, wt-3@0.1.714-r1 358 MiB ⚠️, wt-3@0.1.714-r2 346 MiB ⚠️, wt-3@0.1.714-r3 348 MiB ⚠️, stress@0.1.710-r1 356 MiB ⚠️, stress@0.1.710-r2 365 MiB ⚠️, stress@0.1.710-r3 347 MiB ⚠️, stress@0.1.714-r1 375 MiB ⚠️, stress@0.1.714-r2 344 MiB ⚠️, stress@0.1.714-r3 329 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 11 of 18 cells: wt-3@0.1.710-r1 2 ⚠️, wt-3@0.1.710-r2 1 ⚠️, wt-3@0.1.710-r3 1 ⚠️, wt-3@0.1.714-r2 2 ⚠️, wt-3@0.1.714-r3 3 ⚠️, stress@0.1.710-r1 4 ❌, stress@0.1.710-r2 7 ❌, stress@0.1.710-r3 17 ❌, stress@0.1.714-r1 3 ⚠️, stress@0.1.714-r2 6 ❌, stress@0.1.714-r3 3 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.710-r1: SHA-256 2558→2581 MiB/s, steal 0.0%
- ref@0.1.710-r2: SHA-256 2560→2572 MiB/s, steal 0.0%
- ref@0.1.710-r3: SHA-256 2575→2347 MiB/s, steal 0.2%
- ref@0.1.714-r1: SHA-256 2569→2431 MiB/s, steal 0.0%
- ref@0.1.714-r2: SHA-256 2430→2537 MiB/s, steal 0.0%
- ref@0.1.714-r3: SHA-256 2358→2576 MiB/s, steal 0.3%
- wt-3@0.1.710-r1: SHA-256 2578→2532 MiB/s, steal 0.1%
- wt-3@0.1.710-r2: SHA-256 2536→2579 MiB/s, steal 0.3%
- wt-3@0.1.710-r3: SHA-256 2344→2512 MiB/s, steal 1.5%
- wt-3@0.1.714-r1: SHA-256 2579→2577 MiB/s, steal 0.0%
- wt-3@0.1.714-r2: SHA-256 2578→2581 MiB/s, steal 0.1%
- wt-3@0.1.714-r3: SHA-256 2582→2346 MiB/s, steal 0.2%
- stress@0.1.710-r1: SHA-256 2515→2572 MiB/s, steal 0.0%
- stress@0.1.710-r2: SHA-256 2575→2568 MiB/s, steal 0.0%
- stress@0.1.710-r3: SHA-256 2573→2458 MiB/s, steal 0.0%
- stress@0.1.714-r1: SHA-256 2563→2565 MiB/s, steal 0.0%
- stress@0.1.714-r2: SHA-256 2568→2570 MiB/s, steal 0.0%
- stress@0.1.714-r3: SHA-256 2452→2391 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.710-r1 | ref@0.1.710-r2 | ref@0.1.710-r3 | ref@0.1.714-r1 | ref@0.1.714-r2 | ref@0.1.714-r3 | wt-3@0.1.710-r1 | wt-3@0.1.710-r2 | wt-3@0.1.710-r3 | wt-3@0.1.714-r1 | wt-3@0.1.714-r2 | wt-3@0.1.714-r3 | stress@0.1.710-r1 | stress@0.1.710-r2 | stress@0.1.710-r3 | stress@0.1.714-r1 | stress@0.1.714-r2 | stress@0.1.714-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 36 ms | 37 ms | 40 ms | 38 ms | 40 ms | 35 ms | 37 ms | 54 ms | 66 ms | 36 ms | 53 ms | 46 ms | 95 ms | 89 ms | 98 ms | 80 ms | 94 ms | 88 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 61 ms ✅ | 109 ms ⚠️ | 153 ms ⚠️ | 65 ms ✅ | 73 ms ✅ | 125 ms ⚠️ | 140 ms ⚠️ | 148 ms ⚠️ | 149 ms ⚠️ | 126 ms ⚠️ | 150 ms ⚠️ | 118 ms ⚠️ | 170 ms ⚠️ | 167 ms ⚠️ | 232 ms ❌ | 188 ms ⚠️ | 185 ms ⚠️ | 194 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 42 ms | 45 ms | 46 ms | 47 ms | 54 ms | 44 ms | 45 ms | 70 ms | 88 ms | 46 ms | 68 ms | 63 ms | 130 ms | 118 ms | 132 ms | 109 ms | 131 ms | 110 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 350 ms ❌ | 92 ms ⚠️ | 701 ms ❌ | 482 ms ❌ | 302 ms ❌ | 738 ms ❌ | 458 ms ❌ | 299 ms ❌ | 185 ms ⚠️ | 739 ms ❌ | 259 ms ❌ | 478 ms ❌ | 231 ms ❌ | 217 ms ❌ | 253 ms ❌ | 253 ms ❌ | 248 ms ❌ | 266 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 65 ms | 123 ms | 176 ms | 95 ms | 125 ms | 126 ms | 205 ms | 186 ms | 181 ms | 171 ms | 199 ms | 277 ms | 232 ms | 291 ms | 447 ms | 255 ms | 252 ms | 273 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 66 ms | 127 ms | 182 ms | 103 ms | 138 ms | 126 ms | 226 ms | 202 ms | 181 ms | 200 ms | 224 ms | 293 ms | 341 ms | 449 ms | 536 ms | 277 ms | 415 ms | 312 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 511 ms | 296 ms | 902 ms | 943 ms | 886 ms | 964 ms | 985 ms | 652 ms | 550 ms | 1060 ms | 604 ms | 1041 ms | 295 ms | 421 ms | 315 ms | 578 ms | 401 ms | 313 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 565 ms | 366 ms | 916 ms | 1053 ms | 1057 ms | 989 ms | 1053 ms | 899 ms | 641 ms | 1074 ms | 1020 ms | 1043 ms | 462 ms | 443 ms | 599 ms | 613 ms | 471 ms | 487 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 481 ms | 295 ms | 827 ms | 1034 ms | 1050 ms | 908 ms | 1211 ms | 805 ms | 490 ms | 1121 ms | 931 ms | 1292 ms | 265 ms | 283 ms | 115 ms | 464 ms | 271 ms | 279 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 481 ms | 295 ms | 827 ms | 1034 ms | 1050 ms | 908 ms | 1211 ms | 805 ms | 490 ms | 1121 ms | 931 ms | 1292 ms | 265 ms | 283 ms | 115 ms | 464 ms | 271 ms | 279 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 2 | 1 | 3 | 2 | 2 | 3 | 6 | 3 | 2 | 7 | 2 | 5 | 1 | 2 | 0 | 3 | 1 | 2 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 180 ms ✅ | 207 ms ✅ | 128 ms ✅ | 129 ms ✅ | 400 ms ✅ | 215 ms ✅ | 272 ms ✅ | 198 ms ✅ | 220 ms ✅ | 214 ms ✅ | 251 ms ✅ | 223 ms ✅ | 214 ms ✅ | 220 ms ✅ | 241 ms ✅ | 309 ms ✅ | 271 ms ✅ | 166 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 111 ms ✅ | 82 ms ✅ | 157 ms ✅ | 98 ms ✅ | 104 ms ✅ | 71 ms ✅ | 152 ms ✅ | 84 ms ✅ | 264 ms ✅ | 79 ms ✅ | 87 ms ✅ | 144 ms ✅ | 197 ms ✅ | 203 ms ✅ | 178 ms ✅ | 148 ms ✅ | 172 ms ✅ | 273 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 98 ms ✅ | 99 ms ✅ | 99 ms ✅ | 109 ms ✅ | 102 ms ✅ | 88 ms ✅ | 109 ms ✅ | 173 ms ✅ | 228 ms ✅ | 112 ms ✅ | 215 ms ✅ | 153 ms ✅ | 303 ms ⚠️ | 265 ms ✅ | 351 ms ⚠️ | 256 ms ✅ | 314 ms ⚠️ | 256 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 85 ms ✅ | 93 ms ✅ | 100 ms ✅ | 92 ms ✅ | 102 ms ✅ | 85 ms ✅ | 99 ms ✅ | 176 ms ✅ | 204 ms ✅ | 121 ms ✅ | 196 ms ✅ | 134 ms ✅ | 299 ms ✅ | 254 ms ✅ | 336 ms ⚠️ | 245 ms ✅ | 287 ms ✅ | 254 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 612 ms ✅ | 1024 ms ✅ | 785 ms ✅ | 808 ms ✅ | 1178 ms ✅ | 1070 ms ✅ | 788 ms ✅ | 1109 ms ✅ | 1253 ms ✅ | 1168 ms ✅ | 1031 ms ✅ | 917 ms ✅ | 1273 ms ✅ | 925 ms ✅ | 838 ms ✅ | 1015 ms ✅ | 1341 ms ✅ | 1906 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 193 ms ✅ | 200 ms ✅ | 188 ms ✅ | 191 ms ✅ | 208 ms ✅ | 202 ms ✅ | 643 ms ✅ | 459 ms ✅ | 556 ms ✅ | 437 ms ✅ | 492 ms ✅ | 488 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.33 x ⚠️ | 1.31 x ⚠️ | 1.40 x ⚠️ | 1.36 x ⚠️ | 1.41 x ⚠️ | 1.23 x ✅ | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 36 s | 44 s | 38 s | 37 s | 43 s | 45 s | 38 s | 38 s | 51 s | 37 s | 38 s | 37 s | 192 s | 142 s | 162 s | 147 s | 145 s | 175 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1387 ms ✅ | 1114 ms ✅ | 1633 ms ✅ | 1401 ms ✅ | 1287 ms ✅ | 1675 ms ✅ | 1289 ms ✅ | 1217 ms ✅ | 1192 ms ✅ | 1537 ms ✅ | 1215 ms ✅ | 1275 ms ✅ | 2365 ms ✅ | 2388 ms ✅ | 2505 ms ✅ | 2373 ms ✅ | 2418 ms ✅ | 2380 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 908 ms ✅ | 1433 ms ✅ | 2041 ms ✅ | 1428 ms ✅ | 1945 ms ✅ | 1410 ms ✅ | 925 ms ✅ | 1544 ms ✅ | 1585 ms ✅ | 428 ms ✅ | 1509 ms ✅ | 1470 ms ✅ | 1864 ms ✅ | 1724 ms ✅ | 1789 ms ✅ | 1675 ms ✅ | 1734 ms ✅ | 1690 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 7085 ms ✅ | 9063 ms ✅ | 8443 ms ✅ | 8431 ms ✅ | 9049 ms ✅ | 8993 ms ✅ | 8462 ms ✅ | 10125 ms ⚠️ | 9771 ms ✅ | 8995 ms ✅ | 9569 ms ✅ | 9713 ms ✅ | 18835 ms ⚠️ | 15895 ms ⚠️ | 23503 ms ⚠️ | 15879 ms ⚠️ | 21264 ms ⚠️ | 16974 ms ⚠️ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 34 s ✅ | 35 s ✅ | 49 s ✅ | 39 s ✅ | 39 s ✅ | 36 s ✅ | 119 s ✅ | 99 s ✅ | 130 s ✅ | 97 s ✅ | 107 s ✅ | 130 s ✅ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.1 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 406 MiB ⚠️ | 344 MiB ⚠️ | 393 MiB ⚠️ | 386 MiB ⚠️ | 387 MiB ⚠️ | 389 MiB ⚠️ | 383 MiB ⚠️ | 399 MiB ⚠️ | 384 MiB ⚠️ | 358 MiB ⚠️ | 346 MiB ⚠️ | 348 MiB ⚠️ | 356 MiB ⚠️ | 365 MiB ⚠️ | 347 MiB ⚠️ | 375 MiB ⚠️ | 344 MiB ⚠️ | 329 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1073 MiB ✅ | 1040 MiB ✅ | 1054 MiB ✅ | 1065 MiB ✅ | 1049 MiB ✅ | 1028 MiB ✅ | 744 MiB ✅ | 766 MiB ✅ | 770 MiB ✅ | 731 MiB ✅ | 703 MiB ✅ | 822 MiB ✅ | 722 MiB ✅ | 733 MiB ✅ | 727 MiB ✅ | 713 MiB ✅ | 749 MiB ✅ | 754 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.8 s | 0.8 s | 0.8 s | 0.8 s | 0.7 s | 0.3 s | 0.4 s | 0.4 s | 0.5 s | 0.7 s | 0.3 s | 0.5 s | 0.5 s | 0.8 s | 0.4 s | 0.5 s | 0.7 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.6 s | 0.7 s | 0.7 s | 0.7 s | 0.8 s | 0.6 s | 1.6 s | 2.1 s | 2.7 s | 1.5 s | 2.1 s | 2.0 s | 2.7 s | 2.4 s | 2.8 s | 2.5 s | 2.6 s | 2.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 150 MiB | 163 MiB | 148 MiB | 151 MiB | 162 MiB | 151 MiB | 207 MiB | 222 MiB | 221 MiB | 218 MiB | 209 MiB | 213 MiB | 226 MiB | 264 MiB | 248 MiB | 269 MiB | 248 MiB | 276 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 2 ⚠️ | 1 ⚠️ | 1 ⚠️ | 0 ✅ | 2 ⚠️ | 3 ⚠️ | 4 ❌ | 7 ❌ | 17 ❌ | 3 ⚠️ | 6 ❌ | 3 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 19 MiB | 21 MiB | 18 MiB | 19 MiB | 18 MiB | 37 MiB | 40 MiB | 38 MiB | 40 MiB | 41 MiB | 42 MiB | 55 MiB | 53 MiB | 61 MiB | 58 MiB | 50 MiB | 52 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 11095 | 11326 | 10381 | 11389 | 11354 | 10388 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 1 ms | 1 ms | 0 ms | 215 ms | 352 ms | 197 ms | 220 ms | 273 ms | 274 ms | 304 ms | 930 ms | 4804 ms | 347 ms | 306 ms | 352 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 8.9 s | 18 s | 17 s | 13 s | 16 s | 16 s | 42 s | 45 s | 40 s | 40 s | 46 s | 43 s | 42 s | 50 s | 76 s | 58 s | 44 s | 59 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 1 | 0 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.1 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 118 MiB | 124 MiB | 126 MiB | 141 MiB | 111 MiB | 122 MiB | 153 MiB | 121 MiB | 106 MiB | 118 MiB | 115 MiB | 129 MiB | 115 MiB | 136 MiB | 135 MiB | 125 MiB | 122 MiB | 123 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | 298 ms | 260 ms | 289 ms | n/a | 269 ms | 307 ms | 371 ms | 386 ms | 2029 ms | 269 ms | 341 ms | 300 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0.6 s | 0.3 s | 0.3 s | 0 s | 0.5 s | 0.9 s | 1.3 s | 2.3 s | 8.9 s | 0.8 s | 1.8 s | 0.8 s |
