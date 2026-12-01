# Squeal performance scorecard

Squeal 0.1.712 vs 0.1.715 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2566 MiB/s · 2026-12-01T12:01:13.230Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 80 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 65 | 90 | 88 | 83 | 74 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.712-r1 | 500 | 1 | 0% | 0 | ✅ | 85 | 63 | 88 | 90 | 83 | 100 |
| ref@0.1.712-r2 | 500 | 1 | 0% | 0 | ✅ | 80 | 63 | 88 | 90 | 83 | 75 |
| ref@0.1.712-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.715-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.715-r2 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| ref@0.1.715-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| wt-3@0.1.712-r1 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 100 | 90 | 83 | 50 |
| wt-3@0.1.712-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.712-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 63 | 100 | 90 | 83 | 100 |
| wt-3@0.1.715-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.715-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.715-r3 | 500 | 3 | 0% | 0 | ✅ | 89 | 88 | 100 | 100 | 83 | 75 |
| stress@0.1.712-r1 | 500 | 6 | 100% | 0 | ✅ | 71 | 63 | 88 | 70 | 83 | 50 |
| stress@0.1.712-r2 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.712-r3 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.715-r1 | 500 | 6 | 100% | 0 | ✅ | 73 | 63 | 100 | 70 | 83 | 50 |
| stress@0.1.715-r2 | 500 | 6 | 100% | 0 | ✅ | 71 | 63 | 88 | 70 | 83 | 50 |
| stress@0.1.715-r3 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |

## 0.1.712 compared with 0.1.715 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.712 | 3 | ✅ | 84 (80–87) |  |  |  |  |  |  |
| ref | 0.1.715 | 3 | ✅ | 88 (87–92) | +5 noise | +8 | +0 | +7 | +0 | +8 |
| wt-3 | 0.1.712 | 3 | ✅ | 84 (77–87) |  |  |  |  |  |  |
| wt-3 | 0.1.715 | 3 | ✅ | 88 (87–89) | +4 noise | +13 | +0 | +7 | +0 | +0 |
| stress | 0.1.712 | 3 | ✅ | 67 (66–71) |  |  |  |  |  |  |
| stress | 0.1.715 | 3 | ✅ | 70 (66–73) | +3 noise | +4 | +8 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.712 | 0.1.715 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 36 ms (35–37) | 42 ms (34–56) | +16% noise |
| ref | Hook before each tool call (slowest 5%) | 129 ms (125–134) | 104 ms (69–125) | -19% noise |
| ref | Hook after each batch of tool calls (median) | 44 ms (41–46) | 52 ms (44–68) | +20% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 466 ms (308–725) | 451 ms (117–887) | -3% noise |
| ref | Hook before each tool call (slowest 1%) | 147 ms (130–165) | 114 ms (91–126) | -22% |
| ref | Hook after each batch of tool calls (slowest 1%) | 874 ms (784–956) | 657 ms (456–1047) | -25% noise |
| ref | Hook write wait for the daemon main thread (longest) | 918 ms (839–993) | 679 ms (411–1109) | -26% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 2.3 (2–3) | 2 (1–3) | -14% noise |
| ref | Hook at session start (slowest) | 172 ms (140–229) | 177 ms (135–211) | +3% noise |
| ref | `squeal status` (slowest 5%) | 92 ms (87–97) | 112 ms (96–135) | +23% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1415 ms (1284–1674) | 1426 ms (1141–1827) | +1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.2) | 0.2 % core (0.1–0.3) | +13% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.7 s | 0.8 s (0.7–1.0) | +13% noise |
| ref | Daemon memory, peak | 397 MiB (384–413) | 381 MiB (346–399) | -4% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1058 MiB (1035–1076) | 1044 MiB (1031–1064) | -1% noise |
| ref | Store process memory, peak | 149 MiB (147–151) | 154 MiB (149–158) | +3% noise |
| ref | Store writes that held the lock over 250 ms | 0.7 (0–2) | 0 | -100% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 416 ms | n/a |  |
| ref | Logged lock holds, total | 0.2 s (0–0.7) | 0 s | -100% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +21% noise |
| ref | `squeal impact` memory, peak | 121 MiB (119–122) | 120 MiB (101–142) | -1% noise |
| wt-3 | Hook before each tool call (median) | 44 ms (41–46) | 43 ms (40–49) | -1% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 131 ms (112–157) | 94 ms (71–107) | -28% |
| wt-3 | Hook after each batch of tool calls (median) | 63 ms (60–66) | 59 ms (56–64) | -6% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 205 ms (143–257) | 143 ms (120–175) | -30% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 234 ms (149–303) | 120 ms (81–146) | -49% |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 717 ms (300–1105) | 413 ms (146–556) | -42% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 1000 ms (624–1422) | 329 ms (12–493) | -67% |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 2.7 (1–4) | 1.7 (0–3) | -37% noise |
| wt-3 | Hook at session start (slowest) | 249 ms (166–311) | 176 ms (109–284) | -29% noise |
| wt-3 | `squeal status` (slowest 5%) | 156 ms (133–196) | 154 ms (127–184) | -1% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1158 ms (1144–1184) | 1152 ms (1148–1158) | -1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.3–0.7) | 0.3 % core (0.2–0.3) | -40% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s | 0.3 s (0.2–0.4) | -5% noise |
| wt-3 | Daemon memory, peak | 384 MiB (355–401) | 390 MiB (377–411) | +2% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 712 MiB (681–749) | 709 MiB (693–724) | -0% noise |
| wt-3 | Store process memory, peak | 211 MiB (210–212) | 236 MiB (223–258) | +12% |
| wt-3 | Store writes that held the lock over 250 ms | 2.7 (0–5) | 1.3 (1–2) | -50% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 451 ms (327–574) | 302 ms (254–360) | -33% noise |
| wt-3 | Logged lock holds, total | 0.9 s (0–1.9) | 0.4 s (0.3–0.6) | -57% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s (0.2–0.3) | -6% noise |
| wt-3 | `squeal impact` memory, peak | 123 MiB (97–140) | 133 MiB (117–146) | +8% noise |
| stress | Hook before each tool call (median) | 98 ms (89–105) | 96 ms (93–99) | -2% noise |
| stress | Hook before each tool call (slowest 5%) | 213 ms (190–236) | 203 ms (172–248) | -5% noise |
| stress | Hook after each batch of tool calls (median) | 132 ms (110–146) | 131 ms (123–136) | -1% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 268 ms (263–271) | 265 ms (252–274) | -1% noise |
| stress | Hook before each tool call (slowest 1%) | 292 ms (261–325) | 284 ms (232–369) | -3% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 467 ms (372–624) | 473 ms (409–548) | +1% noise |
| stress | Hook write wait for the daemon main thread (longest) | 580 ms (358–779) | 446 ms (220–629) | -23% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 2.3 (1–4) | 1.7 (0–3) | -29% noise |
| stress | Hook at session start (slowest) | 313 ms (193–414) | 363 ms (332–414) | +16% noise |
| stress | `squeal status` (slowest 5%) | 352 ms (305–378) | 302 ms (276–327) | -14% noise |
| stress | Edit that breaks a test until the agent is told (median) | 2454 ms (2350–2516) | 2426 ms (2385–2460) | -1% noise |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.4) | 0.3 % core (0.3–0.4) | -2% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.5–1.1) | 0.6 s (0.5–0.8) | -31% noise |
| stress | Daemon memory, peak | 348 MiB (332–356) | 344 MiB (332–361) | -1% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 722 MiB (687–753) | 762 MiB (748–788) | +6% noise |
| stress | Store process memory, peak | 263 MiB (249–288) | 258 MiB (234–274) | -2% noise |
| stress | Store writes that held the lock over 250 ms | 10 (4–17) | 7 (4–10) | -30% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 679 ms (308–1117) | 405 ms (380–454) | -40% noise |
| stress | Logged lock holds, total | 4.2 s (1.1–8.3) | 2.3 s (1.3–3.5) | -45% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.3 s | -4% noise |
| stress | `squeal impact` memory, peak | 113 MiB (95–131) | 123 MiB (121–127) | +9% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 16 of 18 cells: ref@0.1.712-r1 134 ms ⚠️, ref@0.1.712-r2 125 ms ⚠️, ref@0.1.712-r3 129 ms ⚠️, ref@0.1.715-r1 125 ms ⚠️, ref@0.1.715-r3 119 ms ⚠️, wt-3@0.1.712-r1 112 ms ⚠️, wt-3@0.1.712-r2 124 ms ⚠️, wt-3@0.1.712-r3 157 ms ⚠️, wt-3@0.1.715-r1 103 ms ⚠️, wt-3@0.1.715-r2 107 ms ⚠️, stress@0.1.712-r1 190 ms ⚠️, stress@0.1.712-r2 212 ms ❌, stress@0.1.712-r3 236 ms ❌, stress@0.1.715-r1 188 ms ⚠️, stress@0.1.715-r2 172 ms ⚠️, stress@0.1.715-r3 248 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.712-r1 308 ms ❌, ref@0.1.712-r2 365 ms ❌, ref@0.1.712-r3 725 ms ❌, ref@0.1.715-r1 887 ms ❌, ref@0.1.715-r2 117 ms ⚠️, ref@0.1.715-r3 350 ms ❌, wt-3@0.1.712-r1 257 ms ❌, wt-3@0.1.712-r2 143 ms ⚠️, wt-3@0.1.712-r3 215 ms ❌, wt-3@0.1.715-r1 175 ms ⚠️, wt-3@0.1.715-r2 120 ms ⚠️, wt-3@0.1.715-r3 135 ms ⚠️, stress@0.1.712-r1 271 ms ❌, stress@0.1.712-r2 271 ms ❌, stress@0.1.712-r3 263 ms ❌, stress@0.1.715-r1 252 ms ❌, stress@0.1.715-r2 269 ms ❌, stress@0.1.715-r3 274 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 5 of 18 cells: stress@0.1.712-r1 305 ms ⚠️, stress@0.1.712-r2 378 ms ⚠️, stress@0.1.712-r3 373 ms ⚠️, stress@0.1.715-r2 327 ms ⚠️, stress@0.1.715-r3 301 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 18 cells: stress@0.1.712-r2 388 ms ⚠️, stress@0.1.712-r3 356 ms ⚠️, stress@0.1.715-r3 315 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 6 of 18 cells: ref@0.1.712-r1 1.38 x ⚠️, ref@0.1.712-r2 1.35 x ⚠️, ref@0.1.712-r3 1.41 x ⚠️, ref@0.1.715-r1 1.48 x ⚠️, ref@0.1.715-r2 1.41 x ⚠️, ref@0.1.715-r3 1.31 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 10 of 18 cells: ref@0.1.712-r1 10015 ms ⚠️, ref@0.1.712-r2 10441 ms ⚠️, wt-3@0.1.712-r1 10067 ms ⚠️, wt-3@0.1.712-r3 10102 ms ⚠️, stress@0.1.712-r1 17925 ms ⚠️, stress@0.1.712-r2 20104 ms ⚠️, stress@0.1.712-r3 21094 ms ⚠️, stress@0.1.715-r1 18883 ms ⚠️, stress@0.1.715-r2 17869 ms ⚠️, stress@0.1.715-r3 22051 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 18 cells: stress@0.1.712-r1 late ❌, stress@0.1.712-r2 late ❌, stress@0.1.712-r3 late ❌, stress@0.1.715-r1 late ❌, stress@0.1.715-r2 late ❌, stress@0.1.715-r3 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.712-r1 413 MiB ⚠️, ref@0.1.712-r2 393 MiB ⚠️, ref@0.1.712-r3 384 MiB ⚠️, ref@0.1.715-r1 397 MiB ⚠️, ref@0.1.715-r2 399 MiB ⚠️, ref@0.1.715-r3 346 MiB ⚠️, wt-3@0.1.712-r1 355 MiB ⚠️, wt-3@0.1.712-r2 396 MiB ⚠️, wt-3@0.1.712-r3 401 MiB ⚠️, wt-3@0.1.715-r1 411 MiB ⚠️, wt-3@0.1.715-r2 382 MiB ⚠️, wt-3@0.1.715-r3 377 MiB ⚠️, stress@0.1.712-r1 332 MiB ⚠️, stress@0.1.712-r2 354 MiB ⚠️, stress@0.1.712-r3 356 MiB ⚠️, stress@0.1.715-r1 332 MiB ⚠️, stress@0.1.715-r2 361 MiB ⚠️, stress@0.1.715-r3 338 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 12 of 18 cells: ref@0.1.712-r2 2 ⚠️, wt-3@0.1.712-r1 5 ❌, wt-3@0.1.712-r2 3 ⚠️, wt-3@0.1.715-r1 1 ⚠️, wt-3@0.1.715-r2 1 ⚠️, wt-3@0.1.715-r3 2 ⚠️, stress@0.1.712-r1 4 ❌, stress@0.1.712-r2 17 ❌, stress@0.1.712-r3 9 ❌, stress@0.1.715-r1 4 ❌, stress@0.1.715-r2 7 ❌, stress@0.1.715-r3 10 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.712-r1: SHA-256 2477→2561 MiB/s, steal 0.0%
- ref@0.1.712-r2: SHA-256 2564→2562 MiB/s, steal 0.0%
- ref@0.1.712-r3: SHA-256 2557→2562 MiB/s, steal 0.0%
- ref@0.1.715-r1: SHA-256 2560→2555 MiB/s, steal 0.0%
- ref@0.1.715-r2: SHA-256 2555→2559 MiB/s, steal 0.0%
- ref@0.1.715-r3: SHA-256 2553→2271 MiB/s, steal 0.1%
- wt-3@0.1.712-r1: SHA-256 2435→2321 MiB/s, steal 0.1%
- wt-3@0.1.712-r2: SHA-256 2351→2382 MiB/s, steal 0.3%
- wt-3@0.1.712-r3: SHA-256 2431→2429 MiB/s, steal 0.0%
- wt-3@0.1.715-r1: SHA-256 2330→2520 MiB/s, steal 0.0%
- wt-3@0.1.715-r2: SHA-256 2398→2473 MiB/s, steal 0.1%
- wt-3@0.1.715-r3: SHA-256 2463→2433 MiB/s, steal 0.0%
- stress@0.1.712-r1: SHA-256 2426→2516 MiB/s, steal 0.0%
- stress@0.1.712-r2: SHA-256 2472→2552 MiB/s, steal 0.0%
- stress@0.1.712-r3: SHA-256 2556→2531 MiB/s, steal 0.0%
- stress@0.1.715-r1: SHA-256 2494→2553 MiB/s, steal 0.0%
- stress@0.1.715-r2: SHA-256 2563→2517 MiB/s, steal 0.0%
- stress@0.1.715-r3: SHA-256 2530→2519 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.712-r1 | ref@0.1.712-r2 | ref@0.1.712-r3 | ref@0.1.715-r1 | ref@0.1.715-r2 | ref@0.1.715-r3 | wt-3@0.1.712-r1 | wt-3@0.1.712-r2 | wt-3@0.1.712-r3 | wt-3@0.1.715-r1 | wt-3@0.1.715-r2 | wt-3@0.1.715-r3 | stress@0.1.712-r1 | stress@0.1.712-r2 | stress@0.1.712-r3 | stress@0.1.715-r1 | stress@0.1.715-r2 | stress@0.1.715-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 37 ms | 37 ms | 35 ms | 34 ms | 36 ms | 56 ms | 41 ms | 46 ms | 44 ms | 41 ms | 49 ms | 40 ms | 89 ms | 101 ms | 105 ms | 96 ms | 93 ms | 99 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 134 ms ⚠️ | 125 ms ⚠️ | 129 ms ⚠️ | 125 ms ⚠️ | 69 ms ✅ | 119 ms ⚠️ | 112 ms ⚠️ | 124 ms ⚠️ | 157 ms ⚠️ | 103 ms ⚠️ | 107 ms ⚠️ | 71 ms ✅ | 190 ms ⚠️ | 212 ms ❌ | 236 ms ❌ | 188 ms ⚠️ | 172 ms ⚠️ | 248 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 46 ms | 44 ms | 41 ms | 44 ms | 46 ms | 68 ms | 60 ms | 66 ms | 64 ms | 57 ms | 64 ms | 56 ms | 110 ms | 146 ms | 141 ms | 133 ms | 123 ms | 136 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 308 ms ❌ | 365 ms ❌ | 725 ms ❌ | 887 ms ❌ | 117 ms ⚠️ | 350 ms ❌ | 257 ms ❌ | 143 ms ⚠️ | 215 ms ❌ | 175 ms ⚠️ | 120 ms ⚠️ | 135 ms ⚠️ | 271 ms ❌ | 271 ms ❌ | 263 ms ❌ | 252 ms ❌ | 269 ms ❌ | 274 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 145 ms | 130 ms | 165 ms | 126 ms | 91 ms | 125 ms | 303 ms | 149 ms | 251 ms | 146 ms | 132 ms | 81 ms | 290 ms | 261 ms | 325 ms | 232 ms | 250 ms | 369 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 148 ms | 131 ms | 175 ms | 126 ms | 97 ms | 126 ms | 512 ms | 163 ms | 252 ms | 167 ms | 134 ms | 84 ms | 443 ms | 474 ms | 332 ms | 330 ms | 271 ms | 401 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 784 ms | 881 ms | 956 ms | 1047 ms | 469 ms | 456 ms | 747 ms | 300 ms | 1105 ms | 556 ms | 146 ms | 537 ms | 624 ms | 405 ms | 372 ms | 461 ms | 409 ms | 548 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 916 ms | 1045 ms | 988 ms | 1050 ms | 589 ms | 484 ms | 1035 ms | 708 ms | 1153 ms | 571 ms | 154 ms | 592 ms | 744 ms | 490 ms | 951 ms | 488 ms | 720 ms | 775 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 839 ms | 993 ms | 922 ms | 1109 ms | 518 ms | 411 ms | 953 ms | 624 ms | 1422 ms | 493 ms | 12 ms | 482 ms | 602 ms | 358 ms | 779 ms | 220 ms | 489 ms | 629 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 839 ms | 993 ms | 922 ms | 1109 ms | 518 ms | 411 ms | 953 ms | 624 ms | 1422 ms | 493 ms | 12 ms | 482 ms | 602 ms | 358 ms | 779 ms | 220 ms | 489 ms | 629 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 2 | 2 | 3 | 3 | 1 | 2 | 4 | 1 | 3 | 3 | 0 | 2 | 4 | 2 | 1 | 0 | 2 | 3 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 140 ms ✅ | 147 ms ✅ | 229 ms ✅ | 211 ms ✅ | 183 ms ✅ | 135 ms ✅ | 166 ms ✅ | 311 ms ✅ | 269 ms ✅ | 284 ms ✅ | 137 ms ✅ | 109 ms ✅ | 332 ms ✅ | 414 ms ✅ | 193 ms ✅ | 342 ms ✅ | 414 ms ✅ | 332 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 69 ms ✅ | 68 ms ✅ | 70 ms ✅ | 83 ms ✅ | 73 ms ✅ | 106 ms ✅ | 160 ms ✅ | 121 ms ✅ | 147 ms ✅ | 90 ms ✅ | 162 ms ✅ | 183 ms ✅ | 220 ms ✅ | 241 ms ✅ | 168 ms ✅ | 245 ms ✅ | 176 ms ✅ | 232 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 91 ms ✅ | 97 ms ✅ | 87 ms ✅ | 105 ms ✅ | 96 ms ✅ | 135 ms ✅ | 133 ms ✅ | 140 ms ✅ | 196 ms ✅ | 151 ms ✅ | 184 ms ✅ | 127 ms ✅ | 305 ms ⚠️ | 378 ms ⚠️ | 373 ms ⚠️ | 276 ms ✅ | 327 ms ⚠️ | 301 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 89 ms ✅ | 93 ms ✅ | 89 ms ✅ | 103 ms ✅ | 96 ms ✅ | 128 ms ✅ | 145 ms ✅ | 163 ms ✅ | 163 ms ✅ | 136 ms ✅ | 158 ms ✅ | 119 ms ✅ | 263 ms ✅ | 388 ms ⚠️ | 356 ms ⚠️ | 292 ms ✅ | 271 ms ✅ | 315 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 661 ms ✅ | 717 ms ✅ | 936 ms ✅ | 996 ms ✅ | 815 ms ✅ | 579 ms ✅ | 1258 ms ✅ | 658 ms ✅ | 1395 ms ✅ | 1056 ms ✅ | 835 ms ✅ | 558 ms ✅ | 1386 ms ✅ | 1283 ms ✅ | 922 ms ✅ | 1145 ms ✅ | 721 ms ✅ | 866 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 373 ms ✅ | 285 ms ✅ | 205 ms ✅ | 252 ms ✅ | 276 ms ✅ | 193 ms ✅ | 691 ms ✅ | 559 ms ✅ | 576 ms ✅ | 496 ms ✅ | 660 ms ✅ | 574 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.38 x ⚠️ | 1.35 x ⚠️ | 1.41 x ⚠️ | 1.48 x ⚠️ | 1.41 x ⚠️ | 1.31 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 38 s | 37 s | 39 s | 40 s | 39 s | 36 s | 44 s | 53 s | 43 s | 40 s | 43 s | 39 s | 197 s | 179 s | 175 s | 142 s | 156 s | 170 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1287 ms ✅ | 1284 ms ✅ | 1674 ms ✅ | 1827 ms ✅ | 1141 ms ✅ | 1311 ms ✅ | 1144 ms ✅ | 1184 ms ✅ | 1147 ms ✅ | 1149 ms ✅ | 1148 ms ✅ | 1158 ms ✅ | 2350 ms ✅ | 2498 ms ✅ | 2516 ms ✅ | 2433 ms ✅ | 2385 ms ✅ | 2460 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1414 ms ✅ | 1417 ms ✅ | 1404 ms ✅ | 1917 ms ✅ | 1410 ms ✅ | 1049 ms ✅ | 1416 ms ✅ | 1450 ms ✅ | 1446 ms ✅ | 1429 ms ✅ | 1463 ms ✅ | 977 ms ✅ | 1706 ms ✅ | 2771 ms ✅ | 1914 ms ✅ | 2319 ms ✅ | 1777 ms ✅ | 1777 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 10015 ms ⚠️ | 10441 ms ⚠️ | 8992 ms ✅ | 8438 ms ✅ | 8010 ms ✅ | 6523 ms ✅ | 10067 ms ⚠️ | 9648 ms ✅ | 10102 ms ⚠️ | 8585 ms ✅ | 8117 ms ✅ | 7046 ms ✅ | 17925 ms ⚠️ | 20104 ms ⚠️ | 21094 ms ⚠️ | 18883 ms ⚠️ | 17869 ms ⚠️ | 22051 ms ⚠️ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 36 s ✅ | 37 s ✅ | 35 s ✅ | 36 s ✅ | 35 s ✅ | 46 s ✅ | 102 s ✅ | 108 s ✅ | 112 s ✅ | 109 s ✅ | 127 s ✅ | 125 s ✅ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.1 % core ✅ | 0.1 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.7 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 413 MiB ⚠️ | 393 MiB ⚠️ | 384 MiB ⚠️ | 397 MiB ⚠️ | 399 MiB ⚠️ | 346 MiB ⚠️ | 355 MiB ⚠️ | 396 MiB ⚠️ | 401 MiB ⚠️ | 411 MiB ⚠️ | 382 MiB ⚠️ | 377 MiB ⚠️ | 332 MiB ⚠️ | 354 MiB ⚠️ | 356 MiB ⚠️ | 332 MiB ⚠️ | 361 MiB ⚠️ | 338 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1076 MiB ✅ | 1035 MiB ✅ | 1062 MiB ✅ | 1038 MiB ✅ | 1064 MiB ✅ | 1031 MiB ✅ | 681 MiB ✅ | 705 MiB ✅ | 749 MiB ✅ | 693 MiB ✅ | 710 MiB ✅ | 724 MiB ✅ | 726 MiB ✅ | 753 MiB ✅ | 687 MiB ✅ | 752 MiB ✅ | 748 MiB ✅ | 788 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.7 s | 0.7 s | 0.7 s | 0.7 s | 1.0 s | 0.3 s | 0.3 s | 0.3 s | 0.2 s | 0.4 s | 0.3 s | 0.5 s | 1.1 s | 1.0 s | 0.8 s | 0.5 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 0.7 s | 0.6 s | 0.6 s | 0.6 s | 0.9 s | 2.0 s | 2.1 s | 2.1 s | 1.9 s | 2.4 s | 1.9 s | 2.5 s | 3.0 s | 3.2 s | 2.6 s | 2.6 s | 2.7 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 149 MiB | 147 MiB | 151 MiB | 155 MiB | 149 MiB | 158 MiB | 212 MiB | 212 MiB | 210 MiB | 258 MiB | 226 MiB | 223 MiB | 251 MiB | 288 MiB | 249 MiB | 265 MiB | 234 MiB | 274 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 2 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 5 ❌ | 3 ⚠️ | 0 ✅ | 1 ⚠️ | 1 ⚠️ | 2 ⚠️ | 4 ❌ | 17 ❌ | 9 ❌ | 4 ❌ | 7 ❌ | 10 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 17 MiB | 17 MiB | 20 MiB | 18 MiB | 18 MiB | 40 MiB | 46 MiB | 40 MiB | 43 MiB | 39 MiB | 39 MiB | 52 MiB | 59 MiB | 65 MiB | 49 MiB | 51 MiB | 57 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 11340 | 11123 | 11221 | 10507 | 11291 | 11172 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 4 ms | 0 ms | 0 ms | 0 ms | 897 ms | 301 ms | 303 ms | 340 ms | 411 ms | 213 ms | 485 ms | 3846 ms | 583 ms | 796 ms | 333 ms | 864 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 19 s | 19 s | 17 s | 18 s | 14 s | 11 s | 48 s | 46 s | 43 s | 26 s | 29 s | 27 s | 55 s | 89 s | 80 s | 54 s | 49 s | 82 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 122 MiB | 121 MiB | 119 MiB | 116 MiB | 101 MiB | 142 MiB | 133 MiB | 97 MiB | 140 MiB | 117 MiB | 135 MiB | 146 MiB | 95 MiB | 113 MiB | 131 MiB | 121 MiB | 121 MiB | 127 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 416 ms | n/a | n/a | n/a | n/a | 574 ms | 327 ms | n/a | 254 ms | 291 ms | 360 ms | 308 ms | 1117 ms | 613 ms | 381 ms | 380 ms | 454 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.7 s | 0 s | 0 s | 0 s | 0 s | 1.9 s | 0.9 s | 0 s | 0.3 s | 0.3 s | 0.6 s | 1.1 s | 8.3 s | 3.1 s | 1.3 s | 2.2 s | 3.5 s |
