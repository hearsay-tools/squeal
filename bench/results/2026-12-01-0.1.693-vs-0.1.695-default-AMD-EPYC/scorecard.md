# Squeal performance scorecard

Squeal 0.1.693 vs 0.1.695 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2521 MiB/s · 2026-11-30T23:47:44.516Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 82 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 69 | 92 | 98 | 77 | 75 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.693-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 63 | 88 | 100 | 83 | 100 |
| ref@0.1.693-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.693-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.695-r1 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.695-r2 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| ref@0.1.695-r3 | 500 | 1 | 0% | 0 | ✅ | 90 | 75 | 100 | 90 | 83 | 100 |
| size-l@0.1.693-r1 | 2000 | 1 | 0% | 0 | ✅ | 69 | 63 | 88 | 80 | 67 | 50 |
| size-l@0.1.693-r2 | 2000 | 1 | 0% | 0 | ✅ | 73 | 63 | 100 | 100 | 50 | 50 |
| size-l@0.1.693-r3 | 2000 | 1 | 0% | 0 | ✅ | 70 | 63 | 88 | 100 | 50 | 50 |
| size-l@0.1.695-r1 | 2000 | 1 | 0% | 0 | ✅ | 68 | 63 | 88 | 90 | 50 | 50 |
| size-l@0.1.695-r2 | 2000 | 1 | 0% | 0 | ✅ | 76 | 63 | 100 | 100 | 67 | 50 |
| size-l@0.1.695-r3 | 2000 | 1 | 0% | 0 | ✅ | 73 | 63 | 88 | 100 | 67 | 50 |
| wt-3@0.1.693-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.693-r2 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.693-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.695-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.695-r2 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.695-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| load-50@0.1.693-r1 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.693-r2 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.693-r3 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.695-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.695-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.695-r3 | 500 | 1 | 50% | 0 | ✅ | 80 | 63 | 88 | 90 | 83 | 75 |

## 0.1.693 compared with 0.1.695 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.693 | 3 | ✅ | 87 (84–89) |  |  |  |  |  |  |
| ref | 0.1.695 | 3 | ✅ | 89 (89–90) | +3 noise | +4 | +4 | -3 | +0 | +8 |
| size-l | 0.1.693 | 3 | ✅ | 71 (69–73) |  |  |  |  |  |  |
| size-l | 0.1.695 | 3 | ✅ | 72 (68–76) | +2 noise | +0 | +0 | +3 | +6 | +0 |
| wt-3 | 0.1.693 | 3 | ✅ | 86 (84–87) |  |  |  |  |  |  |
| wt-3 | 0.1.695 | 3 | ✅ | 84 (79–87) | -2 noise | +0 | +0 | +0 | +0 | -8 |
| load-50 | 0.1.693 | 3 | ✅ | 83 (82–84) |  |  |  |  |  |  |
| load-50 | 0.1.695 | 3 | ✅ | 86 (80–89) | +3 noise | +0 | +0 | -3 | +0 | +17 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.693 | 0.1.695 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 37 ms (35–39) | 37 ms (34–39) | +0% noise |
| ref | Hook before each tool call (slowest 5%) | 108 ms (64–155) | 68 ms (58–79) | -37% noise |
| ref | Hook after each batch of tool calls (median) | 46 ms (44–49) | 44 ms (44–45) | -5% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 419 ms (81–658) | 360 ms (347–385) | -14% noise |
| ref | Hook before each tool call (slowest 1%) | 132 ms (95–173) | 87 ms (61–104) | -34% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 790 ms (711–939) | 621 ms (567–676) | -21% |
| ref | Hook write wait for the daemon main thread (longest) | 798 ms (639–899) | 606 ms (535–681) | -24% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 1.7 (1–2) | 2 | +20% noise |
| ref | Hook at session start (slowest) | 231 ms (138–397) | 132 ms (116–141) | -43% noise |
| ref | `squeal status` (slowest 5%) | 100 ms (93–104) | 95 ms (89–104) | -5% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1358 ms (1120–1507) | 1346 ms (1305–1400) | -1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.2 % core (0.1–0.3) | 0.2 % core (0.1–0.2) | -32% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 0.7 s | 0.7 s | -2% noise |
| ref | Daemon memory, peak | 387 MiB (368–407) | 422 MiB (353–477) | +9% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1050 MiB (1021–1071) | 1037 MiB (1001–1081) | -1% noise |
| ref | Store process memory, peak | 163 MiB (148–180) | 148 MiB (147–150) | -9% noise |
| ref | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0 | -100% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 327 ms | n/a |  |
| ref | Logged lock holds, total | 0.1 s (0–0.3) | 0 s | -100% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s | +1% noise |
| ref | `squeal impact` memory, peak | 114 MiB (113–116) | 112 MiB (101–120) | -2% noise |
| size-l | Hook before each tool call (median) | 47 ms (38–63) | 40 ms (37–46) | -13% noise |
| size-l | Hook before each tool call (slowest 5%) | 126 ms (103–161) | 110 ms (101–122) | -12% noise |
| size-l | Hook after each batch of tool calls (median) | 74 ms (56–104) | 62 ms (54–76) | -16% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 373 ms (249–580) | 481 ms (214–908) | +29% noise |
| size-l | Hook before each tool call (slowest 1%) | 151 ms (123–207) | 128 ms (112–144) | -15% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 574 ms (313–831) | 779 ms (295–1140) | +36% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 453 ms (81–735) | 780 ms (178–1110) | +72% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 1 (0–2) | 1.3 (0–3) | +33% noise |
| size-l | Hook at session start (slowest) | 250 ms (197–336) | 292 ms (213–391) | +17% noise |
| size-l | `squeal status` (slowest 5%) | 219 ms (123–291) | 143 ms (133–155) | -35% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1366 ms (1261–1495) | 1478 ms (1285–1818) | +8% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.3–0.7) | 0.4 % core (0.3–0.6) | -5% noise |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 2.4 s (1.7–2.9) | 1.8 s (1.7–2.0) | -24% noise |
| size-l | Daemon memory, peak | 601 MiB (569–631) | 593 MiB (548–667) | -1% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1411 MiB (1328–1486) | 1479 MiB (1393–1542) | +5% noise |
| size-l | Store process memory, peak | 256 MiB (236–268) | 269 MiB (256–282) | +5% noise |
| size-l | Store writes that held the lock over 250 ms | 7 (5–10) | 8 (7–10) | +14% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 1272 ms (1253–1301) | 1250 ms (1206–1279) | -2% noise |
| size-l | Logged lock holds, total | 3.3 s (2.3–4.8) | 3.7 s (2.9–4.6) | +12% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.7 s (0.4–1.3) | 0.4 s | -42% noise |
| size-l | `squeal impact` memory, peak | 240 MiB (234–247) | 227 MiB (216–234) | -5% |
| wt-3 | Hook before each tool call (median) | 47 ms (41–56) | 43 ms (38–54) | -9% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 111 ms (93–136) | 99 ms (71–127) | -11% noise |
| wt-3 | Hook after each batch of tool calls (median) | 63 ms (58–70) | 58 ms (48–70) | -7% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 170 ms (115–232) | 256 ms (180–307) | +51% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 190 ms (140–287) | 130 ms (126–136) | -32% |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 295 ms (162–365) | 894 ms (592–1047) | +203% |
| wt-3 | Hook write wait for the daemon main thread (longest) | 386 ms (84–573) | 1084 ms (874–1326) | +181% |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0.7 (0–1) | 3.3 (2–4) | +400% |
| wt-3 | Hook at session start (slowest) | 238 ms (157–330) | 281 ms (240–336) | +18% noise |
| wt-3 | `squeal status` (slowest 5%) | 182 ms (145–233) | 118 ms (105–142) | -35% |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1170 ms (1145–1198) | 1179 ms (1154–1212) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.3 % core (0.3–0.4) | -10% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.5 s (0.3–0.6) | 0.3 s (0.3–0.4) | -30% noise |
| wt-3 | Daemon memory, peak | 390 MiB (354–413) | 384 MiB (377–395) | -2% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 716 MiB (687–731) | 720 MiB (690–771) | +0% noise |
| wt-3 | Store process memory, peak | 208 MiB (201–214) | 206 MiB (204–209) | -1% noise |
| wt-3 | Store writes that held the lock over 250 ms | 1.7 (1–3) | 2.7 (1–4) | +60% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 296 ms (269–317) | 408 ms (267–664) | +38% noise |
| wt-3 | Logged lock holds, total | 0.5 s (0.3–0.9) | 0.9 s (0.3–1.4) | +91% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.2 s (0.2–0.3) | +18% noise |
| wt-3 | `squeal impact` memory, peak | 117 MiB (115–120) | 117 MiB (105–130) | +0% noise |
| load-50 | Hook before each tool call (median) | 55 ms (46–66) | 62 ms (56–70) | +14% noise |
| load-50 | Hook before each tool call (slowest 5%) | 138 ms (130–146) | 121 ms (85–155) | -12% noise |
| load-50 | Hook after each batch of tool calls (median) | 78 ms (61–92) | 94 ms (67–123) | +21% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 174 ms (148–226) | 204 ms (159–256) | +17% noise |
| load-50 | Hook before each tool call (slowest 1%) | 154 ms (147–164) | 140 ms (87–192) | -9% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 233 ms (180–284) | 343 ms (245–414) | +47% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 119 ms (3–189) | 234 ms (13–419) | +97% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0.7 (0–1) |  |
| load-50 | Hook at session start (slowest) | 188 ms (73–293) | 163 ms (149–176) | -13% noise |
| load-50 | `squeal status` (slowest 5%) | 166 ms (134–184) | 192 ms (164–223) | +15% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1204 ms (1196–1217) | 1283 ms (1217–1402) | +7% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.1–0.6) | 0.4 % core (0.3–0.5) | +12% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.9–1.2) | 1.2 s (1.0–1.4) | +16% noise |
| load-50 | Daemon memory, peak | 396 MiB (344–451) | 376 MiB (348–406) | -5% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1047 MiB (1021–1080) | 1069 MiB (1045–1096) | +2% noise |
| load-50 | Store process memory, peak | 151 MiB (151–152) | 156 MiB (150–167) | +3% noise |
| load-50 | Store writes that held the lock over 250 ms | 1 | 0.7 (0–2) | -33% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 267 ms (251–289) | 277 ms | +4% |
| load-50 | Logged lock holds, total | 0.3 s | 0.2 s (0–0.5) | -33% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.3–0.4) | 0.4 s (0.3–0.4) | +1% noise |
| load-50 | `squeal impact` memory, peak | 133 MiB (126–142) | 138 MiB (128–150) | +3% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 19 of 24 cells: ref@0.1.693-r1 106 ms ⚠️, ref@0.1.693-r3 155 ms ⚠️, size-l@0.1.693-r1 113 ms ⚠️, size-l@0.1.693-r2 161 ms ⚠️, size-l@0.1.693-r3 103 ms ⚠️, size-l@0.1.695-r1 101 ms ⚠️, size-l@0.1.695-r2 122 ms ⚠️, size-l@0.1.695-r3 108 ms ⚠️, wt-3@0.1.693-r1 93 ms ⚠️, wt-3@0.1.693-r2 136 ms ⚠️, wt-3@0.1.693-r3 104 ms ⚠️, wt-3@0.1.695-r1 127 ms ⚠️, wt-3@0.1.695-r2 101 ms ⚠️, load-50@0.1.693-r1 130 ms ⚠️, load-50@0.1.693-r2 139 ms ⚠️, load-50@0.1.693-r3 146 ms ⚠️, load-50@0.1.695-r1 85 ms ⚠️, load-50@0.1.695-r2 123 ms ⚠️, load-50@0.1.695-r3 155 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.693-r1 658 ms ❌, ref@0.1.693-r2 518 ms ❌, ref@0.1.693-r3 81 ms ⚠️, ref@0.1.695-r1 348 ms ❌, ref@0.1.695-r2 347 ms ❌, ref@0.1.695-r3 385 ms ❌, size-l@0.1.693-r1 580 ms ❌, size-l@0.1.693-r2 292 ms ❌, size-l@0.1.693-r3 249 ms ❌, size-l@0.1.695-r1 321 ms ❌, size-l@0.1.695-r2 908 ms ❌, size-l@0.1.695-r3 214 ms ❌, wt-3@0.1.693-r1 115 ms ⚠️, wt-3@0.1.693-r2 232 ms ❌, wt-3@0.1.693-r3 163 ms ⚠️, wt-3@0.1.695-r1 180 ms ⚠️, wt-3@0.1.695-r2 282 ms ❌, wt-3@0.1.695-r3 307 ms ❌, load-50@0.1.693-r1 226 ms ❌, load-50@0.1.693-r2 148 ms ⚠️, load-50@0.1.693-r3 148 ms ⚠️, load-50@0.1.695-r1 197 ms ⚠️, load-50@0.1.695-r2 159 ms ⚠️, load-50@0.1.695-r3 256 ms ❌
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 15 of 24 cells: ref@0.1.693-r1 1.32 x ⚠️, ref@0.1.693-r2 1.33 x ⚠️, ref@0.1.693-r3 1.47 x ⚠️, ref@0.1.695-r1 1.31 x ⚠️, ref@0.1.695-r2 1.50 x ⚠️, size-l@0.1.693-r1 1.33 x ⚠️, size-l@0.1.693-r3 1.35 x ⚠️, size-l@0.1.695-r1 1.30 x ⚠️, size-l@0.1.695-r3 1.43 x ⚠️, load-50@0.1.693-r1 1.52 x ⚠️, load-50@0.1.693-r2 1.46 x ⚠️, load-50@0.1.693-r3 1.90 x ⚠️, load-50@0.1.695-r1 1.80 x ⚠️, load-50@0.1.695-r2 1.36 x ⚠️, load-50@0.1.695-r3 1.52 x ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 4 of 24 cells: ref@0.1.695-r3 10748 ms ⚠️, size-l@0.1.693-r1 10059 ms ⚠️, size-l@0.1.695-r1 10656 ms ⚠️, load-50@0.1.695-r3 10303 ms ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 1 of 24 cells: size-l@0.1.693-r1 258 s ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.693-r1 407 MiB ⚠️, ref@0.1.693-r2 368 MiB ⚠️, ref@0.1.693-r3 388 MiB ⚠️, ref@0.1.695-r1 353 MiB ⚠️, ref@0.1.695-r2 477 MiB ⚠️, ref@0.1.695-r3 437 MiB ⚠️, size-l@0.1.693-r1 569 MiB ⚠️, size-l@0.1.693-r2 631 MiB ❌, size-l@0.1.693-r3 602 MiB ❌, size-l@0.1.695-r1 667 MiB ❌, size-l@0.1.695-r2 548 MiB ⚠️, size-l@0.1.695-r3 564 MiB ⚠️, wt-3@0.1.693-r1 404 MiB ⚠️, wt-3@0.1.693-r2 354 MiB ⚠️, wt-3@0.1.693-r3 413 MiB ⚠️, wt-3@0.1.695-r1 380 MiB ⚠️, wt-3@0.1.695-r2 377 MiB ⚠️, wt-3@0.1.695-r3 395 MiB ⚠️, load-50@0.1.693-r1 344 MiB ⚠️, load-50@0.1.693-r2 392 MiB ⚠️, load-50@0.1.693-r3 451 MiB ⚠️, load-50@0.1.695-r1 406 MiB ⚠️, load-50@0.1.695-r2 348 MiB ⚠️, load-50@0.1.695-r3 375 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.693-r1 1419 MiB ⚠️, size-l@0.1.693-r2 1328 MiB ⚠️, size-l@0.1.693-r3 1486 MiB ⚠️, size-l@0.1.695-r1 1542 MiB ⚠️, size-l@0.1.695-r2 1393 MiB ⚠️, size-l@0.1.695-r3 1503 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 17 of 24 cells: ref@0.1.693-r3 1 ⚠️, size-l@0.1.693-r1 10 ❌, size-l@0.1.693-r2 5 ❌, size-l@0.1.693-r3 6 ❌, size-l@0.1.695-r1 7 ❌, size-l@0.1.695-r2 10 ❌, size-l@0.1.695-r3 7 ❌, wt-3@0.1.693-r1 1 ⚠️, wt-3@0.1.693-r2 3 ⚠️, wt-3@0.1.693-r3 1 ⚠️, wt-3@0.1.695-r1 3 ⚠️, wt-3@0.1.695-r2 4 ❌, wt-3@0.1.695-r3 1 ⚠️, load-50@0.1.693-r1 1 ⚠️, load-50@0.1.693-r2 1 ⚠️, load-50@0.1.693-r3 1 ⚠️, load-50@0.1.695-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.693-r1: SHA-256 2501→2577 MiB/s, steal 0.0%
- ref@0.1.693-r2: SHA-256 2570→2569 MiB/s, steal 0.0%
- ref@0.1.693-r3: SHA-256 2578→2558 MiB/s, steal 0.0%
- ref@0.1.695-r1: SHA-256 2577→2576 MiB/s, steal 0.0%
- ref@0.1.695-r2: SHA-256 2574→2573 MiB/s, steal 0.0%
- ref@0.1.695-r3: SHA-256 2573→2546 MiB/s, steal 0.0%
- size-l@0.1.693-r1: SHA-256 2566→2231 MiB/s, steal 3.2%
- size-l@0.1.693-r2: SHA-256 2246→2555 MiB/s, steal 8.8%
- size-l@0.1.693-r3: SHA-256 2553→2551 MiB/s, steal 0.0%
- size-l@0.1.695-r1: SHA-256 2537→2576 MiB/s, steal 0.1%
- size-l@0.1.695-r2: SHA-256 2552→2543 MiB/s, steal 0.0%
- size-l@0.1.695-r3: SHA-256 2557→2538 MiB/s, steal 0.1%
- wt-3@0.1.693-r1: SHA-256 2553→2543 MiB/s, steal 0.0%
- wt-3@0.1.693-r2: SHA-256 2499→2560 MiB/s, steal 0.7%
- wt-3@0.1.693-r3: SHA-256 2565→2565 MiB/s, steal 0.0%
- wt-3@0.1.695-r1: SHA-256 2573→2536 MiB/s, steal 0.2%
- wt-3@0.1.695-r2: SHA-256 2576→2477 MiB/s, steal 0.1%
- wt-3@0.1.695-r3: SHA-256 2564→2458 MiB/s, steal 0.0%
- load-50@0.1.693-r1: SHA-256 1913→2127 MiB/s, steal 0.5%
- load-50@0.1.693-r2: SHA-256 2110→1830 MiB/s, steal 1.5%
- load-50@0.1.693-r3: SHA-256 2060→2125 MiB/s, steal 10.5%
- load-50@0.1.695-r1: SHA-256 2530→1915 MiB/s, steal 1.0%
- load-50@0.1.695-r2: SHA-256 1823→1850 MiB/s, steal 4.0%
- load-50@0.1.695-r3: SHA-256 1850→2023 MiB/s, steal 4.6%

## Every metric

| Metric | Healthy | Warn | ref@0.1.693-r1 | ref@0.1.693-r2 | ref@0.1.693-r3 | ref@0.1.695-r1 | ref@0.1.695-r2 | ref@0.1.695-r3 | size-l@0.1.693-r1 | size-l@0.1.693-r2 | size-l@0.1.693-r3 | size-l@0.1.695-r1 | size-l@0.1.695-r2 | size-l@0.1.695-r3 | wt-3@0.1.693-r1 | wt-3@0.1.693-r2 | wt-3@0.1.693-r3 | wt-3@0.1.695-r1 | wt-3@0.1.695-r2 | wt-3@0.1.695-r3 | load-50@0.1.693-r1 | load-50@0.1.693-r2 | load-50@0.1.693-r3 | load-50@0.1.695-r1 | load-50@0.1.695-r2 | load-50@0.1.695-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 36 ms | 35 ms | 39 ms | 34 ms | 39 ms | 37 ms | 38 ms | 63 ms | 39 ms | 37 ms | 39 ms | 46 ms | 41 ms | 56 ms | 45 ms | 54 ms | 38 ms | 38 ms | 52 ms | 46 ms | 66 ms | 60 ms | 56 ms | 70 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 106 ms ⚠️ | 64 ms ✅ | 155 ms ⚠️ | 58 ms ✅ | 79 ms ✅ | 67 ms ✅ | 113 ms ⚠️ | 161 ms ⚠️ | 103 ms ⚠️ | 101 ms ⚠️ | 122 ms ⚠️ | 108 ms ⚠️ | 93 ms ⚠️ | 136 ms ⚠️ | 104 ms ⚠️ | 127 ms ⚠️ | 101 ms ⚠️ | 71 ms ✅ | 130 ms ⚠️ | 139 ms ⚠️ | 146 ms ⚠️ | 85 ms ⚠️ | 123 ms ⚠️ | 155 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 49 ms | 44 ms | 47 ms | 44 ms | 45 ms | 44 ms | 56 ms | 104 ms | 61 ms | 54 ms | 57 ms | 76 ms | 58 ms | 70 ms | 61 ms | 70 ms | 48 ms | 57 ms | 82 ms | 61 ms | 92 ms | 94 ms | 67 ms | 123 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 658 ms ❌ | 518 ms ❌ | 81 ms ⚠️ | 348 ms ❌ | 347 ms ❌ | 385 ms ❌ | 580 ms ❌ | 292 ms ❌ | 249 ms ❌ | 321 ms ❌ | 908 ms ❌ | 214 ms ❌ | 115 ms ⚠️ | 232 ms ❌ | 163 ms ⚠️ | 180 ms ⚠️ | 282 ms ❌ | 307 ms ❌ | 226 ms ❌ | 148 ms ⚠️ | 148 ms ⚠️ | 197 ms ⚠️ | 159 ms ⚠️ | 256 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 129 ms | 95 ms | 173 ms | 61 ms | 104 ms | 96 ms | 123 ms | 207 ms | 124 ms | 112 ms | 127 ms | 144 ms | 140 ms | 287 ms | 142 ms | 136 ms | 126 ms | 128 ms | 164 ms | 149 ms | 147 ms | 87 ms | 140 ms | 192 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 134 ms | 103 ms | 178 ms | 62 ms | 110 ms | 104 ms | 125 ms | 219 ms | 129 ms | 115 ms | 129 ms | 153 ms | 156 ms | 415 ms | 160 ms | 142 ms | 150 ms | 170 ms | 173 ms | 152 ms | 148 ms | 87 ms | 145 ms | 201 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 939 ms | 711 ms | 719 ms | 567 ms | 618 ms | 676 ms | 831 ms | 313 ms | 577 ms | 901 ms | 1140 ms | 295 ms | 162 ms | 360 ms | 365 ms | 592 ms | 1045 ms | 1047 ms | 284 ms | 235 ms | 180 ms | 245 ms | 414 ms | 369 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 973 ms | 719 ms | 943 ms | 615 ms | 674 ms | 763 ms | 865 ms | 316 ms | 689 ms | 1100 ms | 1144 ms | 319 ms | 193 ms | 594 ms | 681 ms | 937 ms | 1048 ms | 1048 ms | 298 ms | 259 ms | 190 ms | 258 ms | 502 ms | 403 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 899 ms | 639 ms | 856 ms | 535 ms | 602 ms | 681 ms | 735 ms | 81 ms | 543 ms | 1110 ms | 1051 ms | 178 ms | 84 ms | 501 ms | 573 ms | 874 ms | 1053 ms | 1326 ms | 164 ms | 189 ms | 3 ms | 13 ms | 419 ms | 271 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 899 ms | 639 ms | 856 ms | 535 ms | 602 ms | 681 ms | 735 ms | 81 ms | 543 ms | 1110 ms | 1051 ms | 178 ms | 84 ms | 501 ms | 573 ms | 874 ms | 1053 ms | 1326 ms | 164 ms | 189 ms | 3 ms | 13 ms | 419 ms | 271 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 2 | 2 | 1 | 2 | 2 | 2 | 2 | 0 | 1 | 1 | 3 | 0 | 0 | 1 | 1 | 2 | 4 | 4 | 0 | 0 | 0 | 0 | 1 | 1 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 160 ms ✅ | 138 ms ✅ | 397 ms ✅ | 141 ms ✅ | 140 ms ✅ | 116 ms ✅ | 197 ms ✅ | 336 ms ✅ | 217 ms ✅ | 391 ms ✅ | 273 ms ✅ | 213 ms ✅ | 228 ms ✅ | 330 ms ✅ | 157 ms ✅ | 266 ms ✅ | 240 ms ✅ | 336 ms ✅ | 198 ms ✅ | 73 ms ✅ | 293 ms ✅ | 164 ms ✅ | 176 ms ✅ | 149 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 82 ms ✅ | 74 ms ✅ | 82 ms ✅ | 65 ms ✅ | 69 ms ✅ | 69 ms ✅ | 422 ms ✅ | 236 ms ✅ | 157 ms ✅ | 139 ms ✅ | 220 ms ✅ | 155 ms ✅ | 148 ms ✅ | 99 ms ✅ | 90 ms ✅ | 178 ms ✅ | 212 ms ✅ | 161 ms ✅ | 118 ms ✅ | 223 ms ✅ | 130 ms ✅ | 110 ms ✅ | 160 ms ✅ | 180 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 104 ms ✅ | 93 ms ✅ | 102 ms ✅ | 92 ms ✅ | 104 ms ✅ | 89 ms ✅ | 123 ms ✅ | 291 ms ✅ | 244 ms ✅ | 141 ms ✅ | 133 ms ✅ | 155 ms ✅ | 169 ms ✅ | 233 ms ✅ | 145 ms ✅ | 142 ms ✅ | 106 ms ✅ | 105 ms ✅ | 180 ms ✅ | 134 ms ✅ | 184 ms ✅ | 164 ms ✅ | 188 ms ✅ | 223 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 94 ms ✅ | 88 ms ✅ | 92 ms ✅ | 87 ms ✅ | 112 ms ✅ | 91 ms ✅ | 119 ms ✅ | 298 ms ✅ | 233 ms ✅ | 118 ms ✅ | 130 ms ✅ | 154 ms ✅ | 176 ms ✅ | 201 ms ✅ | 136 ms ✅ | 140 ms ✅ | 115 ms ✅ | 113 ms ✅ | 147 ms ✅ | 124 ms ✅ | 178 ms ✅ | 143 ms ✅ | 163 ms ✅ | 209 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 878 ms ✅ | 815 ms ✅ | 1733 ms ✅ | 663 ms ✅ | 634 ms ✅ | 713 ms ✅ | 771 ms ✅ | 1197 ms ✅ | 789 ms ✅ | 668 ms ✅ | 557 ms ✅ | 759 ms ✅ | 608 ms ✅ | 839 ms ✅ | 644 ms ✅ | 477 ms ✅ | 528 ms ✅ | 508 ms ✅ | 802 ms ✅ | 741 ms ✅ | 1764 ms ✅ | 713 ms ✅ | 1385 ms ✅ | 1105 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 252 ms ✅ | 274 ms ✅ | 201 ms ✅ | 189 ms ✅ | 209 ms ✅ | 192 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.32 x ⚠️ | 1.33 x ⚠️ | 1.47 x ⚠️ | 1.31 x ⚠️ | 1.50 x ⚠️ | 1.29 x ✅ | 1.33 x ⚠️ | 1.30 x ✅ | 1.35 x ⚠️ | 1.30 x ⚠️ | 1.30 x ✅ | 1.43 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | 1.52 x ⚠️ | 1.46 x ⚠️ | 1.90 x ⚠️ | 1.80 x ⚠️ | 1.36 x ⚠️ | 1.52 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 44 s | 37 s | 40 s | 36 s | 42 s | 36 s | 150 s | 260 s | 157 s | 157 s | 149 s | 162 s | 37 s | 46 s | 37 s | 36 s | 36 s | 36 s | 58 s | 62 s | 107 s | 65 s | 69 s | 68 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1507 ms ✅ | 1447 ms ✅ | 1120 ms ✅ | 1334 ms ✅ | 1305 ms ✅ | 1400 ms ✅ | 1495 ms ✅ | 1341 ms ✅ | 1261 ms ✅ | 1333 ms ✅ | 1818 ms ✅ | 1285 ms ✅ | 1145 ms ✅ | 1198 ms ✅ | 1167 ms ✅ | 1212 ms ✅ | 1171 ms ✅ | 1154 ms ✅ | 1198 ms ✅ | 1196 ms ✅ | 1217 ms ✅ | 1230 ms ✅ | 1217 ms ✅ | 1402 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1444 ms ✅ | 1409 ms ✅ | 1921 ms ✅ | 1916 ms ✅ | 949 ms ✅ | 1411 ms ✅ | 2022 ms ✅ | 2358 ms ✅ | 2213 ms ✅ | 2496 ms ✅ | 2032 ms ✅ | 2057 ms ✅ | 1422 ms ✅ | 1491 ms ✅ | 1445 ms ✅ | 1474 ms ✅ | 1402 ms ✅ | 1408 ms ✅ | 2076 ms ✅ | 2010 ms ✅ | 2171 ms ✅ | 2104 ms ✅ | 2078 ms ✅ | 2903 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 8554 ms ✅ | 6436 ms ✅ | 8556 ms ✅ | 6987 ms ✅ | 7007 ms ✅ | 10748 ms ⚠️ | 10059 ms ⚠️ | 8972 ms ✅ | 8092 ms ✅ | 10656 ms ⚠️ | 9623 ms ✅ | 8177 ms ✅ | 6516 ms ✅ | 8617 ms ✅ | 7507 ms ✅ | 7560 ms ✅ | 8021 ms ✅ | 7513 ms ✅ | 9160 ms ✅ | 9054 ms ✅ | 8247 ms ✅ | 8780 ms ✅ | 9673 ms ✅ | 10303 ms ⚠️ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 34 s ✅ | 36 s ✅ | 38 s ✅ | 36 s ✅ | 34 s ✅ | 35 s ✅ | 258 s ⚠️ | 153 s ✅ | 150 s ✅ | 152 s ✅ | 150 s ✅ | 151 s ✅ | 114 s ✅ | 122 s ✅ | 119 s ✅ | 117 s ✅ | 116 s ✅ | 112 s ✅ | 54 s ✅ | 76 s ✅ | 67 s ✅ | 59 s ✅ | 71 s ✅ | 73 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.3 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.7 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 407 MiB ⚠️ | 368 MiB ⚠️ | 388 MiB ⚠️ | 353 MiB ⚠️ | 477 MiB ⚠️ | 437 MiB ⚠️ | 569 MiB ⚠️ | 631 MiB ❌ | 602 MiB ❌ | 667 MiB ❌ | 548 MiB ⚠️ | 564 MiB ⚠️ | 404 MiB ⚠️ | 354 MiB ⚠️ | 413 MiB ⚠️ | 380 MiB ⚠️ | 377 MiB ⚠️ | 395 MiB ⚠️ | 344 MiB ⚠️ | 392 MiB ⚠️ | 451 MiB ⚠️ | 406 MiB ⚠️ | 348 MiB ⚠️ | 375 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1071 MiB ✅ | 1021 MiB ✅ | 1060 MiB ✅ | 1029 MiB ✅ | 1081 MiB ✅ | 1001 MiB ✅ | 1419 MiB ⚠️ | 1328 MiB ⚠️ | 1486 MiB ⚠️ | 1542 MiB ⚠️ | 1393 MiB ⚠️ | 1503 MiB ⚠️ | 730 MiB ✅ | 731 MiB ✅ | 687 MiB ✅ | 771 MiB ✅ | 690 MiB ✅ | 698 MiB ✅ | 1021 MiB ✅ | 1038 MiB ✅ | 1080 MiB ✅ | 1068 MiB ✅ | 1096 MiB ✅ | 1045 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.7 s | 0.7 s | 0.7 s | 0.7 s | 0.7 s | 0.7 s | 2.9 s | 2.5 s | 1.7 s | 1.8 s | 1.7 s | 2.0 s | 0.3 s | 0.4 s | 0.6 s | 0.4 s | 0.3 s | 0.3 s | 1.0 s | 0.9 s | 1.2 s | 1.2 s | 1.0 s | 1.4 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 0.7 s | 0.6 s | 0.7 s | 0.6 s | 0.7 s | 0.6 s | 4.0 s | 2.8 s | 2.0 s | 1.7 s | 2.0 s | 2.1 s | 1.7 s | 2.4 s | 1.9 s | 2.1 s | 1.8 s | 1.6 s | 0.9 s | 0.8 s | 1.1 s | 1.0 s | 1 s | 1.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 161 MiB | 148 MiB | 180 MiB | 150 MiB | 147 MiB | 148 MiB | 266 MiB | 236 MiB | 268 MiB | 282 MiB | 256 MiB | 269 MiB | 214 MiB | 211 MiB | 201 MiB | 209 MiB | 206 MiB | 204 MiB | 151 MiB | 152 MiB | 151 MiB | 150 MiB | 151 MiB | 167 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 10 ❌ | 5 ❌ | 6 ❌ | 7 ❌ | 10 ❌ | 7 ❌ | 1 ⚠️ | 3 ⚠️ | 1 ⚠️ | 3 ⚠️ | 4 ❌ | 1 ⚠️ | 1 ⚠️ | 1 ⚠️ | 1 ⚠️ | 0 ✅ | 0 ✅ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 19 MiB | 22 MiB | 19 MiB | 18 MiB | 18 MiB | 20 MiB | 63 MiB | 61 MiB | 63 MiB | 56 MiB | 62 MiB | 56 MiB | 39 MiB | 39 MiB | 41 MiB | 38 MiB | 38 MiB | 39 MiB | 19 MiB | 18 MiB | 18 MiB | 18 MiB | 19 MiB | 19 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 0 ms | 3 ms | 3 ms | 0 ms | 0 ms | 1 ms | 0 ms | 400 ms | 363 ms | 338 ms | 243 ms | 399 ms | 272 ms | 1 ms | 3 ms | 0 ms | 1 ms | 0 ms | 5 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 16 s | 14 s | 26 s | 11 s | 10 s | 13 s | 48 s | 28 s | 20 s | 51 s | 35 s | 26 s | 27 s | 39 s | 26 s | 29 s | 30 s | 34 s | 20 s | 19 s | 15 s | 14 s | 22 s | 19 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 1.3 s | 0.4 s | 0.5 s | 0.4 s | 0.4 s | 0.4 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 0.3 s | 0.4 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 113 MiB | 114 MiB | 116 MiB | 120 MiB | 101 MiB | 114 MiB | 238 MiB | 247 MiB | 234 MiB | 216 MiB | 232 MiB | 234 MiB | 115 MiB | 116 MiB | 120 MiB | 116 MiB | 105 MiB | 130 MiB | 126 MiB | 132 MiB | 142 MiB | 128 MiB | 135 MiB | 150 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | n/a | 327 ms | n/a | n/a | n/a | 1261 ms | 1253 ms | 1301 ms | 1206 ms | 1265 ms | 1279 ms | 317 ms | 302 ms | 269 ms | 664 ms | 293 ms | 267 ms | 251 ms | 289 ms | 262 ms | n/a | n/a | 277 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0 s | 0.3 s | 0 s | 0 s | 0 s | 4.8 s | 2.3 s | 2.7 s | 3.5 s | 4.6 s | 2.9 s | 0.3 s | 0.9 s | 0.3 s | 1.4 s | 1.1 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0 s | 0 s | 0.5 s |
