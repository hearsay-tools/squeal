# Squeal performance scorecard

Squeal 0.1.794 vs 0.1.795 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2150 MiB/s · 2026-12-11T13:54:40.150Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 69 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 58 | 75 | 81 | 70 | 63 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.794-r1 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.794-r2 | 500 | 1 | 0% | 0 | ✅ | 77 | 63 | 63 | 100 | 83 | 75 |
| ref@0.1.794-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.795-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.795-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.795-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| size-l@0.1.794-r1 | 2000 | 1 | 0% | 0 | ✅ | 56 | 50 | 63 | 50 | 67 | 50 |
| size-l@0.1.794-r2 | 2000 | 1 | 0% | 0 | ✅ | 57 | 50 | 75 | 60 | 50 | 50 |
| size-l@0.1.794-r3 | 2000 | 1 | 0% | 0 | ✅ | 59 | 50 | 63 | 80 | 50 | 50 |
| size-l@0.1.795-r1 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 88 | 90 | 67 | 50 |
| size-l@0.1.795-r2 | 2000 | 1 | 0% | 0 | ✅ | 64 | 63 | 63 | 80 | 67 | 50 |
| size-l@0.1.795-r3 | 2000 | 1 | 0% | 0 | ✅ | 58 | 63 | 63 | 80 | 33 | 50 |
| wt-3@0.1.794-r1 | 500 | 3 | 0% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| wt-3@0.1.794-r2 | 500 | 3 | 0% | 0 | ✅ | 61 | 50 | 63 | 60 | 83 | 50 |
| wt-3@0.1.794-r3 | 500 | 3 | 0% | 0 | ✅ | 66 | 50 | 75 | 90 | 67 | 50 |
| wt-3@0.1.795-r1 | 500 | 3 | 0% | 0 | ✅ | 56 | 50 | 63 | 50 | 67 | 50 |
| wt-3@0.1.795-r2 | 500 | 3 | 0% | 0 | ✅ | 64 | 50 | 75 | 80 | 67 | 50 |
| wt-3@0.1.795-r3 | 500 | 3 | 0% | 0 | ✅ | 60 | 50 | 75 | 60 | 67 | 50 |

## 0.1.794 compared with 0.1.795 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.794 | 3 | ✅ | 83 (77–89) |  |  |  |  |  |  |
| ref | 0.1.795 | 3 | ✅ | 88 (82–92) | +5 noise | +4 | +13 | +0 | +0 | +8 |
| size-l | 0.1.794 | 3 | ✅ | 57 (56–59) |  |  |  |  |  |  |
| size-l | 0.1.795 | 3 | ✅ | 64 (58–71) | +7 noise | +13 | +4 | +20 | +0 | +0 |
| wt-3 | 0.1.794 | 3 | ✅ | 64 (61–66) |  |  |  |  |  |  |
| wt-3 | 0.1.795 | 3 | ✅ | 60 (56–64) | -4 noise | +0 | +0 | -10 | -11 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.794 | 0.1.795 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 89 ms (56–123) | 64 ms (57–77) | -28% noise |
| ref | Hook before each tool call (slowest 5%) | 141 ms (103–180) | 103 ms (91–121) | -27% noise |
| ref | Hook after each batch of tool calls (median) | 120 ms (85–168) | 89 ms (75–115) | -26% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 199 ms (122–272) | 164 ms (125–241) | -17% noise |
| ref | Hook before each tool call (slowest 1%) | 157 ms (108–224) | 118 ms (106–125) | -25% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 207 ms (123–289) | 187 ms (126–292) | -10% noise |
| ref | Hook write wait for the daemon main thread (longest) | 38 ms (1–72) | 11 ms (3–27) | -70% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 230 ms (170–266) | 137 ms (108–177) | -41% noise |
| ref | `squeal status` (slowest 5%) | 274 ms (184–390) | 187 ms (157–233) | -32% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1258 ms (1181–1320) | 1199 ms (1170–1243) | -5% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.5–1.0) | 0.6 % core (0.4–0.9) | -9% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.6 s (1.1–2.2) | 1.2 s (1.0–1.5) | -26% noise |
| ref | Daemon memory, peak | 355 MiB (332–381) | 325 MiB (308–347) | -8% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1016 MiB (988–1045) | 964 MiB (949–985) | -5% |
| ref | Store process memory, peak | 141 MiB (138–144) | 146 MiB (137–160) | +3% noise |
| ref | Store writes that held the lock over 250 ms | 0.7 (0–1) | 0.3 (0–1) | -50% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 295 ms (273–317) | 320 ms | +8% |
| ref | Logged lock holds, total | 0.2 s (0–0.3) | 0.1 s (0–0.3) | -46% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.4–0.5) | 0.3 s (0.2–0.3) | -38% |
| ref | `squeal impact` memory, peak | 129 MiB (122–134) | 143 MiB (139–147) | +10% |
| size-l | Hook before each tool call (median) | 157 ms (150–165) | 87 ms (77–93) | -45% |
| size-l | Hook before each tool call (slowest 5%) | 274 ms (232–333) | 151 ms (132–172) | -45% |
| size-l | Hook after each batch of tool calls (median) | 297 ms (294–298) | 145 ms (126–158) | -51% |
| size-l | Hook after each batch of tool calls (slowest 5%) | 754 ms (680–805) | 414 ms (326–478) | -45% |
| size-l | Hook before each tool call (slowest 1%) | 404 ms (351–492) | 253 ms (193–340) | -37% |
| size-l | Hook after each batch of tool calls (slowest 1%) | 945 ms (824–1141) | 512 ms (429–574) | -46% |
| size-l | Hook write wait for the daemon main thread (longest) | 600 ms (29–1680) | 36 ms (35–37) | -94% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0 | -100% noise |
| size-l | Hook at session start (slowest) | 383 ms (279–571) | 385 ms (316–421) | +0% noise |
| size-l | `squeal status` (slowest 5%) | 550 ms (521–567) | 384 ms (240–487) | -30% |
| size-l | Edit that breaks a test until the agent is told (median) | 2678 ms (2450–3078) | 1502 ms (1429–1566) | -44% |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.3–1.0) | 0.9 % core (0.6–1.1) | +26% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 6.6 s (5.7–7.3) | 4.6 s (4.3–5.2) | -30% |
| size-l | Daemon memory, peak | 587 MiB (539–619) | 572 MiB (510–619) | -3% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1329 MiB (1318–1341) | 1303 MiB (1286–1326) | -2% noise |
| size-l | Store process memory, peak | 228 MiB (217–245) | 197 MiB (170–242) | -14% noise |
| size-l | Store writes that held the lock over 250 ms | 16 (14–21) | 15 (14–17) | -8% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1584 ms (1218–1867) | 1200 ms (1155–1265) | -24% noise |
| size-l | Logged lock holds, total | 8.0 s (7.1–9.3) | 7.4 s (6.8–7.8) | -7% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 1.6 s (0.8–2.6) | 2.0 s (1.5–3.1) | +27% noise |
| size-l | `squeal impact` memory, peak | 236 MiB (232–238) | 233 MiB (229–240) | -1% noise |
| wt-3 | Hook before each tool call (median) | 195 ms (90–284) | 220 ms (214–227) | +13% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 390 ms (202–504) | 453 ms (397–520) | +16% noise |
| wt-3 | Hook after each batch of tool calls (median) | 285 ms (132–436) | 324 ms (301–340) | +14% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 593 ms (332–799) | 670 ms (655–683) | +13% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 575 ms (257–770) | 547 ms (493–642) | -5% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 780 ms (365–1050) | 827 ms (765–930) | +6% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 304 ms (27–631) | 276 ms (210–339) | -9% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 1.3 (0–3) | 0.7 (0–1) | -50% noise |
| wt-3 | Hook at session start (slowest) | 361 ms (249–513) | 541 ms (388–675) | +50% noise |
| wt-3 | `squeal status` (slowest 5%) | 696 ms (399–960) | 888 ms (852–945) | +28% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 2805 ms (1413–4076) | 2993 ms (2755–3148) | +7% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 1.1 % core (0.8–1.6) | 1.9 % core (1.7–2.3) | +71% |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 2.2 s (0.5–3.3) | 1.4 s (1.3–1.5) | -37% noise |
| wt-3 | Daemon memory, peak | 367 MiB (332–411) | 335 MiB (301–358) | -9% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 688 MiB (657–726) | 684 MiB (636–742) | -1% noise |
| wt-3 | Store process memory, peak | 169 MiB (162–179) | 160 MiB (151–171) | -5% noise |
| wt-3 | Store writes that held the lock over 250 ms | 8.7 (5–12) | 13 (12–14) | +50% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 740 ms (379–942) | 598 ms (527–719) | -19% noise |
| wt-3 | Logged lock holds, total | 3.6 s (1.5–5.4) | 4.6 s (4.1–5.4) | +28% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 1.3 s (0.4–2.3) | 0.7 s (0.4–1.0) | -46% noise |
| wt-3 | `squeal impact` memory, peak | 141 MiB (133–147) | 136 MiB (123–144) | -4% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.794-r1 139 ms ⚠️, ref@0.1.794-r2 180 ms ⚠️, ref@0.1.794-r3 103 ms ⚠️, ref@0.1.795-r1 97 ms ⚠️, ref@0.1.795-r2 121 ms ⚠️, ref@0.1.795-r3 91 ms ⚠️, size-l@0.1.794-r1 333 ms ❌, size-l@0.1.794-r2 258 ms ❌, size-l@0.1.794-r3 232 ms ❌, size-l@0.1.795-r1 132 ms ⚠️, size-l@0.1.795-r2 172 ms ⚠️, size-l@0.1.795-r3 149 ms ⚠️, wt-3@0.1.794-r1 464 ms ❌, wt-3@0.1.794-r2 504 ms ❌, wt-3@0.1.794-r3 202 ms ❌, wt-3@0.1.795-r1 520 ms ❌, wt-3@0.1.795-r2 397 ms ❌, wt-3@0.1.795-r3 443 ms ❌
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: ref@0.1.794-r1 202 ms ❌, ref@0.1.794-r2 272 ms ❌, ref@0.1.794-r3 122 ms ⚠️, ref@0.1.795-r1 125 ms ⚠️, ref@0.1.795-r2 241 ms ❌, ref@0.1.795-r3 127 ms ⚠️, size-l@0.1.794-r1 805 ms ❌, size-l@0.1.794-r2 680 ms ❌, size-l@0.1.794-r3 778 ms ❌, size-l@0.1.795-r1 439 ms ❌, size-l@0.1.795-r2 326 ms ❌, size-l@0.1.795-r3 478 ms ❌, wt-3@0.1.794-r1 648 ms ❌, wt-3@0.1.794-r2 799 ms ❌, wt-3@0.1.794-r3 332 ms ❌, wt-3@0.1.795-r1 683 ms ❌, wt-3@0.1.795-r2 655 ms ❌, wt-3@0.1.795-r3 671 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 12 of 18 cells: ref@0.1.794-r2 390 ms ⚠️, size-l@0.1.794-r1 521 ms ⚠️, size-l@0.1.794-r2 561 ms ⚠️, size-l@0.1.794-r3 567 ms ⚠️, size-l@0.1.795-r2 426 ms ⚠️, size-l@0.1.795-r3 487 ms ⚠️, wt-3@0.1.794-r1 729 ms ⚠️, wt-3@0.1.794-r2 960 ms ⚠️, wt-3@0.1.794-r3 399 ms ⚠️, wt-3@0.1.795-r1 945 ms ⚠️, wt-3@0.1.795-r2 852 ms ⚠️, wt-3@0.1.795-r3 868 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 12 of 18 cells: ref@0.1.794-r2 327 ms ⚠️, size-l@0.1.794-r1 494 ms ⚠️, size-l@0.1.794-r2 562 ms ⚠️, size-l@0.1.794-r3 505 ms ⚠️, size-l@0.1.795-r2 357 ms ⚠️, size-l@0.1.795-r3 377 ms ⚠️, wt-3@0.1.794-r1 815 ms ⚠️, wt-3@0.1.794-r2 1151 ms ❌, wt-3@0.1.794-r3 379 ms ⚠️, wt-3@0.1.795-r1 1062 ms ❌, wt-3@0.1.795-r2 771 ms ⚠️, wt-3@0.1.795-r3 828 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 10 of 18 cells: ref@0.1.794-r1 1.55 x ⚠️, ref@0.1.794-r2 1.36 x ⚠️, ref@0.1.794-r3 1.34 x ⚠️, ref@0.1.795-r1 1.68 x ⚠️, ref@0.1.795-r2 1.56 x ⚠️, size-l@0.1.794-r1 1.37 x ⚠️, size-l@0.1.794-r3 1.76 x ⚠️, size-l@0.1.795-r1 1.33 x ⚠️, size-l@0.1.795-r2 1.32 x ⚠️, size-l@0.1.795-r3 1.32 x ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 4 of 18 cells: size-l@0.1.794-r1 3078 ms ⚠️, wt-3@0.1.794-r2 4076 ms ⚠️, wt-3@0.1.795-r1 3075 ms ⚠️, wt-3@0.1.795-r3 3148 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 5 of 18 cells: size-l@0.1.794-r1 4059 ms ⚠️, size-l@0.1.794-r2 3101 ms ⚠️, size-l@0.1.794-r3 3690 ms ⚠️, size-l@0.1.795-r3 3306 ms ⚠️, wt-3@0.1.795-r1 3085 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 7 of 18 cells: size-l@0.1.794-r1 11927 ms ⚠️, size-l@0.1.794-r2 11770 ms ⚠️, wt-3@0.1.794-r1 12706 ms ⚠️, wt-3@0.1.794-r2 22211 ms ⚠️, wt-3@0.1.795-r1 14508 ms ⚠️, wt-3@0.1.795-r2 13656 ms ⚠️, wt-3@0.1.795-r3 16435 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 12 of 18 cells: size-l@0.1.794-r1 late ❌, size-l@0.1.794-r2 late ❌, size-l@0.1.794-r3 244 s ⚠️, size-l@0.1.795-r1 263 s ⚠️, size-l@0.1.795-r2 late ❌, size-l@0.1.795-r3 266 s ⚠️, wt-3@0.1.794-r1 late ❌, wt-3@0.1.794-r2 late ❌, wt-3@0.1.794-r3 199 s ⚠️, wt-3@0.1.795-r1 late ❌, wt-3@0.1.795-r2 258 s ⚠️, wt-3@0.1.795-r3 late ❌
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 5 of 18 cells: size-l@0.1.795-r3 1.1 % core ⚠️, wt-3@0.1.794-r3 1.6 % core ⚠️, wt-3@0.1.795-r1 2.3 % core ⚠️, wt-3@0.1.795-r2 1.7 % core ⚠️, wt-3@0.1.795-r3 1.7 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.794-r1 332 MiB ⚠️, ref@0.1.794-r2 352 MiB ⚠️, ref@0.1.794-r3 381 MiB ⚠️, ref@0.1.795-r1 308 MiB ⚠️, ref@0.1.795-r2 319 MiB ⚠️, ref@0.1.795-r3 347 MiB ⚠️, size-l@0.1.794-r1 539 MiB ⚠️, size-l@0.1.794-r2 619 MiB ❌, size-l@0.1.794-r3 603 MiB ❌, size-l@0.1.795-r1 510 MiB ⚠️, size-l@0.1.795-r2 588 MiB ⚠️, size-l@0.1.795-r3 619 MiB ❌, wt-3@0.1.794-r1 411 MiB ⚠️, wt-3@0.1.794-r2 357 MiB ⚠️, wt-3@0.1.794-r3 332 MiB ⚠️, wt-3@0.1.795-r1 358 MiB ⚠️, wt-3@0.1.795-r2 348 MiB ⚠️, wt-3@0.1.795-r3 301 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 18 cells: size-l@0.1.794-r1 1328 MiB ⚠️, size-l@0.1.794-r2 1341 MiB ⚠️, size-l@0.1.794-r3 1318 MiB ⚠️, size-l@0.1.795-r1 1326 MiB ⚠️, size-l@0.1.795-r2 1298 MiB ⚠️, size-l@0.1.795-r3 1286 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 15 of 18 cells: ref@0.1.794-r1 1 ⚠️, ref@0.1.794-r2 1 ⚠️, ref@0.1.795-r2 1 ⚠️, size-l@0.1.794-r1 14 ❌, size-l@0.1.794-r2 14 ❌, size-l@0.1.794-r3 21 ❌, size-l@0.1.795-r1 14 ❌, size-l@0.1.795-r2 14 ❌, size-l@0.1.795-r3 17 ❌, wt-3@0.1.794-r1 9 ❌, wt-3@0.1.794-r2 12 ❌, wt-3@0.1.794-r3 5 ❌, wt-3@0.1.795-r1 14 ❌, wt-3@0.1.795-r2 12 ❌, wt-3@0.1.795-r3 13 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.794-r1: SHA-256 2136→2151 MiB/s, steal 3.2%
- ref@0.1.794-r2: SHA-256 2118→2131 MiB/s, steal 5.7%
- ref@0.1.794-r3: SHA-256 2126→2178 MiB/s, steal 0.7%
- ref@0.1.795-r1: SHA-256 2161→2210 MiB/s, steal 3.1%
- ref@0.1.795-r2: SHA-256 2245→2096 MiB/s, steal 1.5%
- ref@0.1.795-r3: SHA-256 2215→2234 MiB/s, steal 0.2%
- size-l@0.1.794-r1: SHA-256 2116→1968 MiB/s, steal 11.1%
- size-l@0.1.794-r2: SHA-256 1938→2077 MiB/s, steal 20.1%
- size-l@0.1.794-r3: SHA-256 2087→2150 MiB/s, steal 25.2%
- size-l@0.1.795-r1: SHA-256 2248→1966 MiB/s, steal 4.1%
- size-l@0.1.795-r2: SHA-256 2138→2087 MiB/s, steal 14.6%
- size-l@0.1.795-r3: SHA-256 2059→2038 MiB/s, steal 10.5%
- wt-3@0.1.794-r1: SHA-256 2162→2175 MiB/s, steal 31.6%
- wt-3@0.1.794-r2: SHA-256 1929→2128 MiB/s, steal 39.7%
- wt-3@0.1.794-r3: SHA-256 2125→2073 MiB/s, steal 10.3%
- wt-3@0.1.795-r1: SHA-256 2049→2026 MiB/s, steal 31.4%
- wt-3@0.1.795-r2: SHA-256 2048→2037 MiB/s, steal 22.2%
- wt-3@0.1.795-r3: SHA-256 2101→1952 MiB/s, steal 27.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.794-r1 | ref@0.1.794-r2 | ref@0.1.794-r3 | ref@0.1.795-r1 | ref@0.1.795-r2 | ref@0.1.795-r3 | size-l@0.1.794-r1 | size-l@0.1.794-r2 | size-l@0.1.794-r3 | size-l@0.1.795-r1 | size-l@0.1.795-r2 | size-l@0.1.795-r3 | wt-3@0.1.794-r1 | wt-3@0.1.794-r2 | wt-3@0.1.794-r3 | wt-3@0.1.795-r1 | wt-3@0.1.795-r2 | wt-3@0.1.795-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 89 ms | 123 ms | 56 ms | 57 ms | 77 ms | 58 ms | 150 ms | 165 ms | 158 ms | 77 ms | 93 ms | 90 ms | 209 ms | 284 ms | 90 ms | 218 ms | 214 ms | 227 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 139 ms ⚠️ | 180 ms ⚠️ | 103 ms ⚠️ | 97 ms ⚠️ | 121 ms ⚠️ | 91 ms ⚠️ | 333 ms ❌ | 258 ms ❌ | 232 ms ❌ | 132 ms ⚠️ | 172 ms ⚠️ | 149 ms ⚠️ | 464 ms ❌ | 504 ms ❌ | 202 ms ❌ | 520 ms ❌ | 397 ms ❌ | 443 ms ❌ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 107 ms | 168 ms | 85 ms | 76 ms | 115 ms | 75 ms | 298 ms | 294 ms | 298 ms | 126 ms | 158 ms | 153 ms | 287 ms | 436 ms | 132 ms | 340 ms | 301 ms | 332 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 202 ms ❌ | 272 ms ❌ | 122 ms ⚠️ | 125 ms ⚠️ | 241 ms ❌ | 127 ms ⚠️ | 805 ms ❌ | 680 ms ❌ | 778 ms ❌ | 439 ms ❌ | 326 ms ❌ | 478 ms ❌ | 648 ms ❌ | 799 ms ❌ | 332 ms ❌ | 683 ms ❌ | 655 ms ❌ | 671 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 140 ms | 224 ms | 108 ms | 106 ms | 124 ms | 125 ms | 492 ms | 351 ms | 367 ms | 193 ms | 340 ms | 225 ms | 770 ms | 697 ms | 257 ms | 642 ms | 493 ms | 505 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 140 ms | 235 ms | 109 ms | 108 ms | 125 ms | 133 ms | 532 ms | 375 ms | 401 ms | 208 ms | 382 ms | 244 ms | 1054 ms | 833 ms | 294 ms | 705 ms | 573 ms | 523 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 208 ms | 289 ms | 123 ms | 126 ms | 292 ms | 144 ms | 1141 ms | 824 ms | 870 ms | 534 ms | 429 ms | 574 ms | 1050 ms | 924 ms | 365 ms | 930 ms | 786 ms | 765 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 209 ms | 293 ms | 123 ms | 126 ms | 303 ms | 149 ms | 1255 ms | 875 ms | 878 ms | 565 ms | 467 ms | 593 ms | 1618 ms | 961 ms | 392 ms | 1048 ms | 798 ms | 837 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 72 ms | 40 ms | 1 ms | 4 ms | 27 ms | 3 ms | 1680 ms | 90 ms | 29 ms | 36 ms | 37 ms | 35 ms | 631 ms | 255 ms | 27 ms | 210 ms | 339 ms | 280 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 72 ms | 40 ms | 1 ms | 4 ms | 27 ms | 3 ms | 1680 ms | 90 ms | 29 ms | 36 ms | 37 ms | 35 ms | 631 ms | 255 ms | 27 ms | 210 ms | 339 ms | 280 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 3 | 1 | 0 | 0 | 1 | 1 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 266 ms ✅ | 255 ms ✅ | 170 ms ✅ | 125 ms ✅ | 177 ms ✅ | 108 ms ✅ | 571 ms ✅ | 300 ms ✅ | 279 ms ✅ | 316 ms ✅ | 419 ms ✅ | 421 ms ✅ | 513 ms ✅ | 249 ms ✅ | 320 ms ✅ | 675 ms ✅ | 388 ms ✅ | 561 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 171 ms ✅ | 207 ms ✅ | 172 ms ✅ | 100 ms ✅ | 167 ms ✅ | 124 ms ✅ | 544 ms ✅ | 753 ms ✅ | 310 ms ✅ | 640 ms ✅ | 650 ms ✅ | 1299 ms ✅ | 1009 ms ✅ | 1003 ms ✅ | 164 ms ✅ | 268 ms ✅ | 582 ms ✅ | 408 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 249 ms ✅ | 390 ms ⚠️ | 184 ms ✅ | 157 ms ✅ | 233 ms ✅ | 172 ms ✅ | 521 ms ⚠️ | 561 ms ⚠️ | 567 ms ⚠️ | 240 ms ✅ | 426 ms ⚠️ | 487 ms ⚠️ | 729 ms ⚠️ | 960 ms ⚠️ | 399 ms ⚠️ | 945 ms ⚠️ | 852 ms ⚠️ | 868 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 247 ms ✅ | 327 ms ⚠️ | 163 ms ✅ | 156 ms ✅ | 226 ms ✅ | 178 ms ✅ | 494 ms ⚠️ | 562 ms ⚠️ | 505 ms ⚠️ | 232 ms ✅ | 357 ms ⚠️ | 377 ms ⚠️ | 815 ms ⚠️ | 1151 ms ❌ | 379 ms ⚠️ | 1062 ms ❌ | 771 ms ⚠️ | 828 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 574 ms ✅ | 638 ms ✅ | 694 ms ✅ | 789 ms ✅ | 675 ms ✅ | 441 ms ✅ | 692 ms ✅ | 877 ms ✅ | 503 ms ✅ | 445 ms ✅ | 1020 ms ✅ | 886 ms ✅ | 663 ms ✅ | 1314 ms ✅ | 513 ms ✅ | 1444 ms ✅ | 703 ms ✅ | 627 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 517 ms ✅ | 1447 ms ✅ | 1077 ms ✅ | 1351 ms ✅ | 1586 ms ✅ | 1588 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.55 x ⚠️ | 1.36 x ⚠️ | 1.34 x ⚠️ | 1.68 x ⚠️ | 1.56 x ⚠️ | 1.18 x ✅ | 1.37 x ⚠️ | 1.15 x ✅ | 1.76 x ⚠️ | 1.33 x ⚠️ | 1.32 x ⚠️ | 1.32 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 66 s | 62 s | 59 s | 79 s | 62 s | 45 s | 273 s | 309 s | 554 s | 187 s | 332 s | 323 s | 68 s | 212 s | 89 s | 173 s | 95 s | 130 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1274 ms ✅ | 1320 ms ✅ | 1181 ms ✅ | 1183 ms ✅ | 1243 ms ✅ | 1170 ms ✅ | 3078 ms ⚠️ | 2505 ms ✅ | 2450 ms ✅ | 1566 ms ✅ | 1429 ms ✅ | 1511 ms ✅ | 2926 ms ✅ | 4076 ms ⚠️ | 1413 ms ✅ | 3075 ms ⚠️ | 2755 ms ✅ | 3148 ms ⚠️ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1702 ms ✅ | 2395 ms ✅ | 1596 ms ✅ | 1506 ms ✅ | 1657 ms ✅ | 1543 ms ✅ | 4059 ms ⚠️ | 3101 ms ⚠️ | 3690 ms ⚠️ | 2447 ms ✅ | 2805 ms ✅ | 3306 ms ⚠️ | 2684 ms ✅ | 2885 ms ✅ | 1813 ms ✅ | 3085 ms ⚠️ | 2540 ms ✅ | 2917 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 5389 ms ✅ | 7575 ms ✅ | 4548 ms ✅ | 4129 ms ✅ | 5804 ms ✅ | 4572 ms ✅ | 11927 ms ⚠️ | 11770 ms ⚠️ | 9551 ms ✅ | 5224 ms ✅ | 7091 ms ✅ | 6621 ms ✅ | 12706 ms ⚠️ | 22211 ms ⚠️ | 6227 ms ✅ | 14508 ms ⚠️ | 13656 ms ⚠️ | 16435 ms ⚠️ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 61 s ✅ | 71 s ✅ | 50 s ✅ | 44 s ✅ | 50 s ✅ | 45 s ✅ | late ❌ | late ❌ | 244 s ⚠️ | 263 s ⚠️ | late ❌ | 266 s ⚠️ | late ❌ | late ❌ | 199 s ⚠️ | late ❌ | 258 s ⚠️ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.5 % core ✅ | 1.0 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.9 % core ✅ | 0.4 % core ✅ | 1.0 % core ✅ | 0.7 % core ✅ | 0.3 % core ✅ | 0.8 % core ✅ | 0.6 % core ✅ | 1.1 % core ⚠️ | 0.8 % core ✅ | 1.0 % core ✅ | 1.6 % core ⚠️ | 2.3 % core ⚠️ | 1.7 % core ⚠️ | 1.7 % core ⚠️ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 332 MiB ⚠️ | 352 MiB ⚠️ | 381 MiB ⚠️ | 308 MiB ⚠️ | 319 MiB ⚠️ | 347 MiB ⚠️ | 539 MiB ⚠️ | 619 MiB ❌ | 603 MiB ❌ | 510 MiB ⚠️ | 588 MiB ⚠️ | 619 MiB ❌ | 411 MiB ⚠️ | 357 MiB ⚠️ | 332 MiB ⚠️ | 358 MiB ⚠️ | 348 MiB ⚠️ | 301 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1015 MiB ✅ | 988 MiB ✅ | 1045 MiB ✅ | 949 MiB ✅ | 958 MiB ✅ | 985 MiB ✅ | 1328 MiB ⚠️ | 1341 MiB ⚠️ | 1318 MiB ⚠️ | 1326 MiB ⚠️ | 1298 MiB ⚠️ | 1286 MiB ⚠️ | 657 MiB ✅ | 726 MiB ✅ | 680 MiB ✅ | 674 MiB ✅ | 636 MiB ✅ | 742 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.6 s | 2.2 s | 1.1 s | 1.0 s | 1.5 s | 1.1 s | 6.8 s | 7.3 s | 5.7 s | 4.4 s | 5.2 s | 4.3 s | 3.0 s | 3.3 s | 0.5 s | 1.4 s | 1.5 s | 1.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.4 s | 2.3 s | 1.0 s | 0.9 s | 1.4 s | 1.1 s | 13 s | 13 s | 9.3 s | 7.8 s | 9.6 s | 6.6 s | 8.0 s | 15 s | 4.2 s | 13 s | 11 s | 9.7 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 141 MiB | 144 MiB | 138 MiB | 137 MiB | 141 MiB | 160 MiB | 222 MiB | 245 MiB | 217 MiB | 242 MiB | 170 MiB | 178 MiB | 179 MiB | 162 MiB | 166 MiB | 158 MiB | 171 MiB | 151 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 1 ⚠️ | 1 ⚠️ | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 14 ❌ | 14 ❌ | 21 ❌ | 14 ❌ | 14 ❌ | 17 ❌ | 9 ❌ | 12 ❌ | 5 ❌ | 14 ❌ | 12 ❌ | 13 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 18 MiB | 19 MiB | 22 MiB | 18 MiB | 19 MiB | 56 MiB | 55 MiB | 57 MiB | 57 MiB | 56 MiB | 57 MiB | 32 MiB | 35 MiB | 39 MiB | 35 MiB | 36 MiB | 35 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 27622 | 24822 | 28994 | 28994 | 26222 | 28994 | 10822 | 14693 | 17038 | 17038 | 17038 | 15834 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 1 ms | 0 ms | 1 ms | 0 ms | 3 ms | 3 ms | 5 ms | 4 ms | 4 ms | 4 ms | 66 ms | 117 ms | 80 ms | 195 ms | 215 ms | 195 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.3 s | 3.6 s | 1.7 s | 1.8 s | 2.0 s | 1.2 s | 14 s | 18 s | 34 s | 8.3 s | 16 s | 15 s | 16 s | 30 s | 7.7 s | 25 s | 20 s | 19 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.4 s | 0.5 s | 0.4 s | 0.2 s | 0.3 s | 0.2 s | 1.4 s | 2.6 s | 0.8 s | 1.6 s | 1.5 s | 3.1 s | 2.3 s | 1.2 s | 0.4 s | 0.4 s | 1.0 s | 0.7 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 122 MiB | 132 MiB | 134 MiB | 142 MiB | 147 MiB | 139 MiB | 237 MiB | 238 MiB | 232 MiB | 229 MiB | 240 MiB | 231 MiB | 147 MiB | 145 MiB | 133 MiB | 123 MiB | 142 MiB | 144 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 273 ms | 317 ms | n/a | n/a | 320 ms | n/a | 1668 ms | 1867 ms | 1218 ms | 1155 ms | 1179 ms | 1265 ms | 942 ms | 899 ms | 379 ms | 719 ms | 548 ms | 527 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.3 s | 0.3 s | 0 s | 0 s | 0.3 s | 0 s | 7.1 s | 7.6 s | 9.3 s | 6.8 s | 7.7 s | 7.8 s | 3.9 s | 5.4 s | 1.5 s | 5.4 s | 4.1 s | 4.4 s |
