# Squeal performance scorecard

Squeal 0.1.737 vs 0.1.741 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2559 MiB/s · 2026-12-02T13:52:33.592Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 76 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 60 | 88 | 89 | 82 | 61 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.737-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.737-r2 | 500 | 1 | 0% | 0 | ✅ | 80 | 63 | 88 | 90 | 83 | 75 |
| ref@0.1.737-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| ref@0.1.741-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| ref@0.1.741-r2 | 500 | 1 | 0% | 0 | ✅ | 80 | 63 | 88 | 90 | 83 | 75 |
| ref@0.1.741-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| wt-3@0.1.737-r1 | 500 | 3 | 0% | 0 | ✅ | 67 | 63 | 75 | 80 | 67 | 50 |
| wt-3@0.1.737-r2 | 500 | 3 | 0% | 0 | ✅ | 72 | 50 | 88 | 90 | 83 | 50 |
| wt-3@0.1.737-r3 | 500 | 3 | 0% | 0 | ✅ | 72 | 63 | 75 | 90 | 83 | 50 |
| wt-3@0.1.741-r1 | 500 | 3 | 0% | 0 | ✅ | 73 | 50 | 100 | 80 | 83 | 50 |
| wt-3@0.1.741-r2 | 500 | 3 | 0% | 0 | ✅ | 68 | 50 | 75 | 80 | 83 | 50 |
| wt-3@0.1.741-r3 | 500 | 3 | 0% | 0 | ✅ | 75 | 50 | 100 | 90 | 83 | 50 |
| wt-6@0.1.737-r1 | 500 | 6 | 0% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| wt-6@0.1.737-r2 | 500 | 6 | 0% | 0 | ✅ | 72 | 50 | 88 | 90 | 83 | 50 |
| wt-6@0.1.737-r3 | 500 | 6 | 0% | 0 | ✅ | 68 | 50 | 75 | 80 | 83 | 50 |
| wt-6@0.1.741-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.741-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.741-r3 | 500 | 6 | 0% | 0 | ✅ | 75 | 63 | 88 | 90 | 83 | 50 |

## 0.1.737 compared with 0.1.741 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.737 | 3 | ✅ | 84 (80–89) |  |  |  |  |  |  |
| ref | 0.1.741 | 3 | ✅ | 84 (80–87) | -1 noise | -4 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.737 | 3 | ✅ | 70 (67–72) |  |  |  |  |  |  |
| wt-3 | 0.1.741 | 3 | ✅ | 72 (68–75) | +1 noise | -8 | +13 | -3 | +6 | +0 |
| wt-6 | 0.1.737 | 3 | ✅ | 68 (66–72) |  |  |  |  |  |  |
| wt-6 | 0.1.741 | 3 | ✅ | 78 (75–80) | +10 | +21 | +17 | +10 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.737 | 0.1.741 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 67 ms (37–86) | 71 ms (43–92) | +6% noise |
| ref | Hook before each tool call (slowest 5%) | 121 ms (74–151) | 156 ms (130–187) | +29% noise |
| ref | Hook after each batch of tool calls (median) | 84 ms (48–107) | 100 ms (68–121) | +19% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 343 ms (252–523) | 294 ms (203–355) | -14% noise |
| ref | Hook before each tool call (slowest 1%) | 167 ms (97–253) | 183 ms (160–210) | +10% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 505 ms (302–886) | 423 ms (217–564) | -16% noise |
| ref | Hook write wait for the daemon main thread (longest) | 397 ms (153–864) | 311 ms (30–540) | -22% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0.7 (0–2) | 0.7 (0–1) | +0% noise |
| ref | Hook at session start (slowest) | 231 ms (169–298) | 239 ms (194–307) | +3% noise |
| ref | `squeal status` (slowest 5%) | 181 ms (101–225) | 229 ms (201–274) | +27% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1369 ms (1298–1460) | 1353 ms (1253–1501) | -1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.2–0.6) | 0.4 % core (0.2–0.7) | -4% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.6 s (0.7–2.2) | 1.6 s (1.2–2.0) | -1% noise |
| ref | Daemon memory, peak | 385 MiB (371–410) | 372 MiB (322–398) | -3% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1069 MiB (1050–1098) | 1014 MiB (1003–1034) | -5% |
| ref | Store process memory, peak | 147 MiB (141–151) | 147 MiB (146–149) | -0% noise |
| ref | Store writes that held the lock over 250 ms | 0.7 (0–1) | 0.7 (0–1) | +0% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 306 ms (262–349) | 372 ms (286–458) | +22% noise |
| ref | Logged lock holds, total | 0.2 s (0–0.3) | 0.2 s (0–0.5) | +22% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.2–0.6) | 0.5 s (0.3–0.7) | +24% noise |
| ref | `squeal impact` memory, peak | 127 MiB (98–148) | 147 MiB (141–154) | +15% noise |
| wt-3 | Hook before each tool call (median) | 99 ms (90–108) | 93 ms (88–100) | -6% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 205 ms (187–233) | 213 ms (206–224) | +4% noise |
| wt-3 | Hook after each batch of tool calls (median) | 151 ms (135–166) | 137 ms (121–153) | -9% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 420 ms (361–524) | 326 ms (244–399) | -22% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 260 ms (215–301) | 273 ms (261–279) | +5% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 634 ms (461–888) | 583 ms (497–709) | -8% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 472 ms (357–698) | 587 ms (310–806) | +24% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 2.7 (1–4) | 2 | -25% noise |
| wt-3 | Hook at session start (slowest) | 309 ms (172–500) | 285 ms (205–333) | -8% noise |
| wt-3 | `squeal status` (slowest 5%) | 376 ms (283–468) | 296 ms (244–353) | -21% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1538 ms (1388–1821) | 1347 ms (1326–1388) | -12% |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 1.0 % core (0.9–1.1) | 0.9 % core (0.8–1.0) | -13% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.7–0.9) | 0.7 s (0.6–0.7) | -14% |
| wt-3 | Daemon memory, peak | 370 MiB (366–373) | 382 MiB (354–421) | +3% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 741 MiB (730–753) | 768 MiB (749–783) | +4% noise |
| wt-3 | Store process memory, peak | 177 MiB (166–183) | 203 MiB (190–213) | +15% |
| wt-3 | Store writes that held the lock over 250 ms | 8.7 (7–11) | 6 (5–7) | -31% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 671 ms (564–811) | 467 ms (397–584) | -30% noise |
| wt-3 | Logged lock holds, total | 3.5 s (2.9–4.5) | 2.3 s (1.7–3.1) | -34% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.3–0.7) | 0.5 s (0.4–0.6) | +12% noise |
| wt-3 | `squeal impact` memory, peak | 143 MiB (139–148) | 137 MiB (135–142) | -4% noise |
| wt-6 | Hook before each tool call (median) | 73 ms (46–122) | 45 ms (40–54) | -38% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 259 ms (211–300) | 122 ms (104–148) | -53% |
| wt-6 | Hook after each batch of tool calls (median) | 107 ms (67–181) | 62 ms (58–68) | -42% noise |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 401 ms (310–452) | 182 ms (141–254) | -55% |
| wt-6 | Hook before each tool call (slowest 1%) | 419 ms (302–633) | 197 ms (184–216) | -53% |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 811 ms (530–1068) | 445 ms (187–823) | -45% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 1201 ms (499–1676) | 885 ms (88–1566) | -26% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 4.3 (2–6) | 2.7 (0–6) | -38% noise |
| wt-6 | Hook at session start (slowest) | 343 ms (254–481) | 156 ms (87–252) | -55% |
| wt-6 | `squeal status` (slowest 5%) | 267 ms (169–455) | 155 ms (132–184) | -42% noise |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1315 ms (1217–1422) | 1160 ms (1138–1181) | -12% |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.4–0.9) | 0.3 % core (0.2–0.4) | -58% |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.9 s (0.3–1.7) | 0.3 s (0.3–0.4) | -64% noise |
| wt-6 | Daemon memory, peak | 390 MiB (372–411) | 376 MiB (362–398) | -3% noise |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 626 MiB (613–652) | 617 MiB (607–628) | -2% noise |
| wt-6 | Store process memory, peak | 263 MiB (245–277) | 291 MiB (278–301) | +11% |
| wt-6 | Store writes that held the lock over 250 ms | 38 (9–87) | 15 (9–20) | -61% noise |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 635 ms (355–1121) | 1178 ms (335–2690) | +86% noise |
| wt-6 | Logged lock holds, total | 14 s (2.5–33) | 5.9 s (2.5–8.8) | -58% noise |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.2 s | -26% |
| wt-6 | `squeal impact` memory, peak | 138 MiB (123–157) | 116 MiB (95–146) | -16% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 17 of 18 cells: ref@0.1.737-r2 139 ms ⚠️, ref@0.1.737-r3 151 ms ⚠️, ref@0.1.741-r1 130 ms ⚠️, ref@0.1.741-r2 187 ms ⚠️, ref@0.1.741-r3 150 ms ⚠️, wt-3@0.1.737-r1 196 ms ⚠️, wt-3@0.1.737-r2 233 ms ❌, wt-3@0.1.737-r3 187 ms ⚠️, wt-3@0.1.741-r1 206 ms ❌, wt-3@0.1.741-r2 224 ms ❌, wt-3@0.1.741-r3 208 ms ❌, wt-6@0.1.737-r1 266 ms ❌, wt-6@0.1.737-r2 211 ms ❌, wt-6@0.1.737-r3 300 ms ❌, wt-6@0.1.741-r1 115 ms ⚠️, wt-6@0.1.741-r2 104 ms ⚠️, wt-6@0.1.741-r3 148 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.737-r1 523 ms ❌, ref@0.1.737-r2 252 ms ❌, ref@0.1.737-r3 254 ms ❌, ref@0.1.741-r1 355 ms ❌, ref@0.1.741-r2 324 ms ❌, ref@0.1.741-r3 203 ms ❌, wt-3@0.1.737-r1 524 ms ❌, wt-3@0.1.737-r2 376 ms ❌, wt-3@0.1.737-r3 361 ms ❌, wt-3@0.1.741-r1 399 ms ❌, wt-3@0.1.741-r2 335 ms ❌, wt-3@0.1.741-r3 244 ms ❌, wt-6@0.1.737-r1 442 ms ❌, wt-6@0.1.737-r2 310 ms ❌, wt-6@0.1.737-r3 452 ms ❌, wt-6@0.1.741-r1 151 ms ⚠️, wt-6@0.1.741-r2 141 ms ⚠️, wt-6@0.1.741-r3 254 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 4 of 18 cells: wt-3@0.1.737-r1 468 ms ⚠️, wt-3@0.1.737-r3 377 ms ⚠️, wt-3@0.1.741-r2 353 ms ⚠️, wt-6@0.1.737-r1 455 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 5 of 18 cells: wt-3@0.1.737-r1 420 ms ⚠️, wt-3@0.1.737-r2 377 ms ⚠️, wt-3@0.1.737-r3 375 ms ⚠️, wt-3@0.1.741-r2 335 ms ⚠️, wt-6@0.1.737-r1 440 ms ⚠️
- **Commands · `squeal start` in the main worktree** (healthy ≤ 2000 ms): 3 of 18 cells: wt-6@0.1.737-r2 2022 ms ⚠️, wt-6@0.1.737-r3 5172 ms ❌, wt-6@0.1.741-r3 2587 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 4 of 18 cells: ref@0.1.737-r1 1.33 x ⚠️, ref@0.1.737-r2 1.41 x ⚠️, ref@0.1.741-r2 1.54 x ⚠️, ref@0.1.741-r3 1.35 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 7 of 18 cells: ref@0.1.737-r2 10764 ms ⚠️, ref@0.1.741-r2 13037 ms ⚠️, wt-3@0.1.737-r1 11500 ms ⚠️, wt-3@0.1.741-r1 10490 ms ⚠️, wt-3@0.1.741-r2 11840 ms ⚠️, wt-6@0.1.737-r1 11115 ms ⚠️, wt-6@0.1.737-r3 12668 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 12 of 18 cells: wt-3@0.1.737-r1 213 s ⚠️, wt-3@0.1.737-r2 199 s ⚠️, wt-3@0.1.737-r3 192 s ⚠️, wt-3@0.1.741-r1 216 s ⚠️, wt-3@0.1.741-r2 184 s ⚠️, wt-3@0.1.741-r3 192 s ⚠️, wt-6@0.1.737-r1 late ❌, wt-6@0.1.737-r2 214 s ⚠️, wt-6@0.1.737-r3 240 s ⚠️, wt-6@0.1.741-r1 234 s ⚠️, wt-6@0.1.741-r2 230 s ⚠️, wt-6@0.1.741-r3 210 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 18 cells: wt-3@0.1.737-r1 1.1 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.737-r1 410 MiB ⚠️, ref@0.1.737-r2 374 MiB ⚠️, ref@0.1.737-r3 371 MiB ⚠️, ref@0.1.741-r1 398 MiB ⚠️, ref@0.1.741-r2 322 MiB ⚠️, ref@0.1.741-r3 395 MiB ⚠️, wt-3@0.1.737-r1 373 MiB ⚠️, wt-3@0.1.737-r2 370 MiB ⚠️, wt-3@0.1.737-r3 366 MiB ⚠️, wt-3@0.1.741-r1 421 MiB ⚠️, wt-3@0.1.741-r2 371 MiB ⚠️, wt-3@0.1.741-r3 354 MiB ⚠️, wt-6@0.1.737-r1 372 MiB ⚠️, wt-6@0.1.737-r2 411 MiB ⚠️, wt-6@0.1.737-r3 387 MiB ⚠️, wt-6@0.1.741-r1 362 MiB ⚠️, wt-6@0.1.741-r2 398 MiB ⚠️, wt-6@0.1.741-r3 369 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 16 of 18 cells: ref@0.1.737-r2 1 ⚠️, ref@0.1.737-r3 1 ⚠️, ref@0.1.741-r1 1 ⚠️, ref@0.1.741-r2 1 ⚠️, wt-3@0.1.737-r1 11 ❌, wt-3@0.1.737-r2 7 ❌, wt-3@0.1.737-r3 8 ❌, wt-3@0.1.741-r1 7 ❌, wt-3@0.1.741-r2 6 ❌, wt-3@0.1.741-r3 5 ❌, wt-6@0.1.737-r1 18 ❌, wt-6@0.1.737-r2 9 ❌, wt-6@0.1.737-r3 87 ❌, wt-6@0.1.741-r1 20 ❌, wt-6@0.1.741-r2 15 ❌, wt-6@0.1.741-r3 9 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.737-r1: SHA-256 2560→2548 MiB/s, steal 0.0%
- ref@0.1.737-r2: SHA-256 2339→2360 MiB/s, steal 15.6%
- ref@0.1.737-r3: SHA-256 2331→2354 MiB/s, steal 14.3%
- ref@0.1.741-r1: SHA-256 2555→2355 MiB/s, steal 6.5%
- ref@0.1.741-r2: SHA-256 2363→2349 MiB/s, steal 15.9%
- ref@0.1.741-r3: SHA-256 2363→2343 MiB/s, steal 12.1%
- wt-3@0.1.737-r1: SHA-256 2389→2405 MiB/s, steal 24.8%
- wt-3@0.1.737-r2: SHA-256 2452→2350 MiB/s, steal 18.7%
- wt-3@0.1.737-r3: SHA-256 2396→2356 MiB/s, steal 17.3%
- wt-3@0.1.741-r1: SHA-256 2386→2305 MiB/s, steal 20.4%
- wt-3@0.1.741-r2: SHA-256 2384→2369 MiB/s, steal 19.4%
- wt-3@0.1.741-r3: SHA-256 2379→2358 MiB/s, steal 17.1%
- wt-6@0.1.737-r1: SHA-256 2357→2459 MiB/s, steal 17.6%
- wt-6@0.1.737-r2: SHA-256 2491→2463 MiB/s, steal 0.1%
- wt-6@0.1.737-r3: SHA-256 2500→2251 MiB/s, steal 0.6%
- wt-6@0.1.741-r1: SHA-256 2473→2524 MiB/s, steal 0.6%
- wt-6@0.1.741-r2: SHA-256 2496→2535 MiB/s, steal 0.8%
- wt-6@0.1.741-r3: SHA-256 2373→2530 MiB/s, steal 0.5%

## Every metric

| Metric | Healthy | Warn | ref@0.1.737-r1 | ref@0.1.737-r2 | ref@0.1.737-r3 | ref@0.1.741-r1 | ref@0.1.741-r2 | ref@0.1.741-r3 | wt-3@0.1.737-r1 | wt-3@0.1.737-r2 | wt-3@0.1.737-r3 | wt-3@0.1.741-r1 | wt-3@0.1.741-r2 | wt-3@0.1.741-r3 | wt-6@0.1.737-r1 | wt-6@0.1.737-r2 | wt-6@0.1.737-r3 | wt-6@0.1.741-r1 | wt-6@0.1.741-r2 | wt-6@0.1.741-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 37 ms | 86 ms | 78 ms | 43 ms | 92 ms | 80 ms | 108 ms | 90 ms | 100 ms | 88 ms | 100 ms | 89 ms | 122 ms | 46 ms | 52 ms | 40 ms | 54 ms | 40 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 74 ms ✅ | 139 ms ⚠️ | 151 ms ⚠️ | 130 ms ⚠️ | 187 ms ⚠️ | 150 ms ⚠️ | 196 ms ⚠️ | 233 ms ❌ | 187 ms ⚠️ | 206 ms ❌ | 224 ms ❌ | 208 ms ❌ | 266 ms ❌ | 211 ms ❌ | 300 ms ❌ | 115 ms ⚠️ | 104 ms ⚠️ | 148 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 48 ms | 107 ms | 97 ms | 68 ms | 121 ms | 111 ms | 166 ms | 135 ms | 151 ms | 121 ms | 153 ms | 138 ms | 181 ms | 67 ms | 72 ms | 59 ms | 68 ms | 58 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 523 ms ❌ | 252 ms ❌ | 254 ms ❌ | 355 ms ❌ | 324 ms ❌ | 203 ms ❌ | 524 ms ❌ | 376 ms ❌ | 361 ms ❌ | 399 ms ❌ | 335 ms ❌ | 244 ms ❌ | 442 ms ❌ | 310 ms ❌ | 452 ms ❌ | 151 ms ⚠️ | 141 ms ⚠️ | 254 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 97 ms | 151 ms | 253 ms | 180 ms | 210 ms | 160 ms | 301 ms | 264 ms | 215 ms | 278 ms | 279 ms | 261 ms | 323 ms | 302 ms | 633 ms | 184 ms | 192 ms | 216 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 102 ms | 154 ms | 278 ms | 192 ms | 216 ms | 162 ms | 306 ms | 272 ms | 226 ms | 298 ms | 299 ms | 285 ms | 328 ms | 692 ms | 1275 ms | 239 ms | 203 ms | 234 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 886 ms | 328 ms | 302 ms | 564 ms | 489 ms | 217 ms | 888 ms | 461 ms | 554 ms | 497 ms | 544 ms | 709 ms | 530 ms | 833 ms | 1068 ms | 326 ms | 187 ms | 823 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 957 ms | 351 ms | 319 ms | 621 ms | 544 ms | 222 ms | 896 ms | 552 ms | 560 ms | 514 ms | 975 ms | 850 ms | 737 ms | 1057 ms | 1285 ms | 1086 ms | 215 ms | 1244 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 864 ms | 153 ms | 174 ms | 540 ms | 364 ms | 30 ms | 698 ms | 357 ms | 362 ms | 310 ms | 806 ms | 645 ms | 499 ms | 1429 ms | 1676 ms | 1001 ms | 88 ms | 1566 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 864 ms | 153 ms | 174 ms | 540 ms | 364 ms | 30 ms | 698 ms | 357 ms | 362 ms | 310 ms | 806 ms | 645 ms | 499 ms | 1429 ms | 1676 ms | 1001 ms | 88 ms | 1566 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 2 | 0 | 0 | 1 | 1 | 0 | 4 | 1 | 3 | 2 | 2 | 2 | 2 | 5 | 6 | 2 | 0 | 6 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 298 ms ✅ | 169 ms ✅ | 228 ms ✅ | 194 ms ✅ | 307 ms ✅ | 215 ms ✅ | 500 ms ✅ | 172 ms ✅ | 254 ms ✅ | 205 ms ✅ | 333 ms ✅ | 317 ms ✅ | 294 ms ✅ | 254 ms ✅ | 481 ms ✅ | 129 ms ✅ | 87 ms ✅ | 252 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 79 ms ✅ | 158 ms ✅ | 195 ms ✅ | 202 ms ✅ | 339 ms ✅ | 241 ms ✅ | 374 ms ✅ | 278 ms ✅ | 251 ms ✅ | 404 ms ✅ | 371 ms ✅ | 365 ms ✅ | 573 ms ✅ | 132 ms ✅ | 190 ms ✅ | 139 ms ✅ | 240 ms ✅ | 154 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 101 ms ✅ | 216 ms ✅ | 225 ms ✅ | 214 ms ✅ | 274 ms ✅ | 201 ms ✅ | 468 ms ⚠️ | 283 ms ✅ | 377 ms ⚠️ | 244 ms ✅ | 353 ms ⚠️ | 290 ms ✅ | 455 ms ⚠️ | 169 ms ✅ | 176 ms ✅ | 148 ms ✅ | 184 ms ✅ | 132 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 101 ms ✅ | 212 ms ✅ | 214 ms ✅ | 197 ms ✅ | 287 ms ✅ | 187 ms ✅ | 420 ms ⚠️ | 377 ms ⚠️ | 375 ms ⚠️ | 266 ms ✅ | 335 ms ⚠️ | 249 ms ✅ | 440 ms ⚠️ | 175 ms ✅ | 204 ms ✅ | 130 ms ✅ | 201 ms ✅ | 125 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 522 ms ✅ | 914 ms ✅ | 1028 ms ✅ | 694 ms ✅ | 1042 ms ✅ | 862 ms ✅ | 1039 ms ✅ | 1093 ms ✅ | 1063 ms ✅ | 1031 ms ✅ | 1047 ms ✅ | 1153 ms ✅ | 845 ms ✅ | 2022 ms ⚠️ | 5172 ms ❌ | 970 ms ✅ | 770 ms ✅ | 2587 ms ⚠️ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 845 ms ✅ | 398 ms ✅ | 417 ms ✅ | 568 ms ✅ | 518 ms ✅ | 556 ms ✅ | 817 ms ✅ | 415 ms ✅ | 920 ms ✅ | 203 ms ✅ | 408 ms ✅ | 379 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.33 x ⚠️ | 1.41 x ⚠️ | 1.24 x ✅ | 1.29 x ✅ | 1.54 x ⚠️ | 1.35 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 38 s | 76 s | 72 s | 38 s | 76 s | 66 s | 96 s | 76 s | 72 s | 68 s | 68 s | 70 s | 70 s | 46 s | 70 s | 42 s | 50 s | 49 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1460 ms ✅ | 1298 ms ✅ | 1347 ms ✅ | 1253 ms ✅ | 1501 ms ✅ | 1306 ms ✅ | 1821 ms ✅ | 1388 ms ✅ | 1404 ms ✅ | 1326 ms ✅ | 1388 ms ✅ | 1328 ms ✅ | 1422 ms ✅ | 1217 ms ✅ | 1306 ms ✅ | 1138 ms ✅ | 1160 ms ✅ | 1181 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1439 ms ✅ | 2227 ms ✅ | 2158 ms ✅ | 2159 ms ✅ | 2213 ms ✅ | 2288 ms ✅ | 1943 ms ✅ | 1749 ms ✅ | 1901 ms ✅ | 1724 ms ✅ | 1794 ms ✅ | 1735 ms ✅ | 1948 ms ✅ | 1463 ms ✅ | 1517 ms ✅ | 1424 ms ✅ | 1479 ms ✅ | 1424 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 6455 ms ✅ | 10764 ms ⚠️ | 8771 ms ✅ | 6999 ms ✅ | 13037 ms ⚠️ | 9742 ms ✅ | 11500 ms ⚠️ | 8797 ms ✅ | 9982 ms ✅ | 10490 ms ⚠️ | 11840 ms ⚠️ | 9753 ms ✅ | 11115 ms ⚠️ | 9492 ms ✅ | 12668 ms ⚠️ | 7605 ms ✅ | 7514 ms ✅ | 9500 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 37 s ✅ | 69 s ✅ | 63 s ✅ | 72 s ✅ | 74 s ✅ | 61 s ✅ | 213 s ⚠️ | 199 s ⚠️ | 192 s ⚠️ | 216 s ⚠️ | 184 s ⚠️ | 192 s ⚠️ | late ❌ | 214 s ⚠️ | 240 s ⚠️ | 234 s ⚠️ | 230 s ⚠️ | 210 s ⚠️ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.2 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.2 % core ✅ | 0.7 % core ✅ | 0.3 % core ✅ | 1.1 % core ⚠️ | 0.9 % core ✅ | 0.9 % core ✅ | 1.0 % core ✅ | 0.8 % core ✅ | 0.8 % core ✅ | 0.9 % core ✅ | 0.4 % core ✅ | 0.7 % core ✅ | 0.2 % core ✅ | 0.4 % core ✅ | 0.2 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 410 MiB ⚠️ | 374 MiB ⚠️ | 371 MiB ⚠️ | 398 MiB ⚠️ | 322 MiB ⚠️ | 395 MiB ⚠️ | 373 MiB ⚠️ | 370 MiB ⚠️ | 366 MiB ⚠️ | 421 MiB ⚠️ | 371 MiB ⚠️ | 354 MiB ⚠️ | 372 MiB ⚠️ | 411 MiB ⚠️ | 387 MiB ⚠️ | 362 MiB ⚠️ | 398 MiB ⚠️ | 369 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1098 MiB ✅ | 1057 MiB ✅ | 1050 MiB ✅ | 1034 MiB ✅ | 1006 MiB ✅ | 1003 MiB ✅ | 730 MiB ✅ | 739 MiB ✅ | 753 MiB ✅ | 772 MiB ✅ | 783 MiB ✅ | 749 MiB ✅ | 652 MiB ✅ | 614 MiB ✅ | 613 MiB ✅ | 616 MiB ✅ | 628 MiB ✅ | 607 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 2.2 s | 2.0 s | 1.2 s | 2.0 s | 1.6 s | 0.9 s | 0.8 s | 0.7 s | 0.7 s | 0.7 s | 0.6 s | 0.7 s | 1.7 s | 0.3 s | 0.4 s | 0.4 s | 0.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 2.7 s | 2.3 s | 1.7 s | 2.8 s | 2.3 s | 7.0 s | 5.7 s | 5.1 s | 6.4 s | 6.3 s | 5.5 s | 7.5 s | 3.0 s | 3.8 s | 3.3 s | 3.5 s | 3.1 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 151 MiB | 149 MiB | 141 MiB | 149 MiB | 146 MiB | 146 MiB | 166 MiB | 183 MiB | 180 MiB | 213 MiB | 190 MiB | 206 MiB | 245 MiB | 267 MiB | 277 MiB | 301 MiB | 293 MiB | 278 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 1 ⚠️ | 1 ⚠️ | 1 ⚠️ | 1 ⚠️ | 0 ✅ | 11 ❌ | 7 ❌ | 8 ❌ | 7 ❌ | 6 ❌ | 5 ❌ | 18 ❌ | 9 ❌ | 87 ❌ | 20 ❌ | 15 ❌ | 9 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 18 MiB | 18 MiB | 18 MiB | 20 MiB | 20 MiB | 37 MiB | 44 MiB | 36 MiB | 37 MiB | 36 MiB | 39 MiB | 64 MiB | 74 MiB | 74 MiB | 72 MiB | 65 MiB | 78 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 28070 | 29414 | 29414 | 29414 | 29414 | 29414 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 3 ms | 4 ms | 1 ms | 1 ms | 1 ms | 847 ms | 191 ms | 448 ms | 208 ms | 194 ms | 168 ms | 285 ms | 530 ms | 3486 ms | 560 ms | 4936 ms | 1132 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 11 s | 20 s | 18 s | 17 s | 27 s | 16 s | 61 s | 35 s | 38 s | 40 s | 44 s | 37 s | 53 s | 67 s | 159 s | 64 s | 53 s | 77 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.4 s | 0.6 s | 0.3 s | 0.7 s | 0.5 s | 0.7 s | 0.3 s | 0.4 s | 0.6 s | 0.4 s | 0.5 s | 0.3 s | 0.3 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 98 MiB | 148 MiB | 135 MiB | 154 MiB | 145 MiB | 141 MiB | 139 MiB | 141 MiB | 148 MiB | 135 MiB | 142 MiB | 135 MiB | 157 MiB | 134 MiB | 123 MiB | 146 MiB | 95 MiB | 107 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 349 ms | 262 ms | 458 ms | 286 ms | n/a | 637 ms | 811 ms | 564 ms | 584 ms | 421 ms | 397 ms | 428 ms | 355 ms | 1121 ms | 509 ms | 2690 ms | 335 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.3 s | 0.3 s | 0.5 s | 0.3 s | 0 s | 4.5 s | 2.9 s | 3.1 s | 3.1 s | 2.1 s | 1.7 s | 6.5 s | 2.5 s | 33 s | 6.3 s | 8.8 s | 2.5 s |
