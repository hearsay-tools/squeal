# Squeal performance scorecard

Squeal 0.1.700 vs 0.1.701 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1840 MiB/s · 2026-12-01T00:52:43.504Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 80 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 70 | 89 | 98 | 75 | 67 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.700-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.700-r2 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.700-r3 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.701-r1 | 500 | 1 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| ref@0.1.701-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.701-r3 | 500 | 1 | 0% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| size-l@0.1.700-r1 | 2000 | 1 | 0% | 0 | ✅ | 68 | 63 | 88 | 90 | 50 | 50 |
| size-l@0.1.700-r2 | 2000 | 1 | 0% | 0 | ✅ | 68 | 63 | 88 | 90 | 50 | 50 |
| size-l@0.1.700-r3 | 2000 | 1 | 0% | 0 | ✅ | 62 | 63 | 75 | 90 | 33 | 50 |
| size-l@0.1.701-r1 | 2000 | 1 | 0% | 0 | ✅ | 71 | 63 | 88 | 90 | 67 | 50 |
| size-l@0.1.701-r2 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| size-l@0.1.701-r3 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| wt-3@0.1.700-r1 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |
| wt-3@0.1.700-r2 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.700-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.701-r1 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.701-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.701-r3 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| load-50@0.1.700-r1 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.700-r2 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.700-r3 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.701-r1 | 500 | 1 | 50% | 0 | ✅ | 89 | 75 | 88 | 100 | 83 | 100 |
| load-50@0.1.701-r2 | 500 | 1 | 50% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| load-50@0.1.701-r3 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |

## 0.1.700 compared with 0.1.701 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.700 | 3 | ✅ | 86 (84–87) |  |  |  |  |  |  |
| ref | 0.1.701 | 3 | ✅ | 88 (84–92) | +3 noise | +0 | -4 | +0 | +0 | +17 |
| size-l | 0.1.700 | 3 | ✅ | 66 (62–68) |  |  |  |  |  |  |
| size-l | 0.1.701 | 3 | ✅ | 66 (63–71) | -0 noise | +0 | -13 | +0 | +11 | +0 |
| wt-3 | 0.1.700 | 3 | ✅ | 79 (77–82) |  |  |  |  |  |  |
| wt-3 | 0.1.701 | 3 | ✅ | 82 (82–82) | +3 noise | +8 | +4 | +0 | +0 | +0 |
| load-50 | 0.1.700 | 3 | ✅ | 86 (84–89) |  |  |  |  |  |  |
| load-50 | 0.1.701 | 3 | ✅ | 85 (82–89) | -1 noise | -4 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.700 | 0.1.701 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 80 ms (78–85) | 74 ms (65–83) | -8% noise |
| ref | Hook before each tool call (slowest 5%) | 138 ms (122–158) | 113 ms (103–122) | -18% |
| ref | Hook after each batch of tool calls (median) | 105 ms (103–107) | 100 ms (88–107) | -5% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 185 ms (178–195) | 167 ms (140–185) | -9% noise |
| ref | Hook before each tool call (slowest 1%) | 154 ms (141–177) | 127 ms (120–133) | -18% |
| ref | Hook after each batch of tool calls (slowest 1%) | 213 ms (196–241) | 180 ms (167–191) | -16% |
| ref | Hook write wait for the daemon main thread (longest) | 7.7 ms (2–14) | 6.7 ms (5–9) | -13% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 155 ms (117–197) | 164 ms (140–184) | +6% noise |
| ref | `squeal status` (slowest 5%) | 240 ms (224–263) | 237 ms (202–261) | -1% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1277 ms (1259–1296) | 1252 ms (1216–1270) | -2% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core | 0.5 % core (0.5–0.6) | -10% |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.6 s (1.5–1.7) | 1.5 s (1.3–1.6) | -8% noise |
| ref | Daemon memory, peak | 452 MiB (403–480) | 410 MiB (364–448) | -9% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1069 MiB (1049–1082) | 1050 MiB (1019–1068) | -2% noise |
| ref | Store process memory, peak | 155 MiB (147–163) | 150 MiB (144–156) | -3% noise |
| ref | Store writes that held the lock over 250 ms | 1.3 (1–2) | 0.3 (0–1) | -75% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 303 ms (297–311) | 275 ms | -9% |
| ref | Logged lock holds, total | 0.4 s (0.3–0.6) | 0.1 s (0–0.3) | -77% |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.4) | 0.4 s (0.3–0.4) | +6% noise |
| ref | `squeal impact` memory, peak | 136 MiB (134–137) | 137 MiB (119–147) | +1% noise |
| size-l | Hook before each tool call (median) | 68 ms (67–70) | 73 ms (70–78) | +6% noise |
| size-l | Hook before each tool call (slowest 5%) | 116 ms (104–129) | 110 ms (96–134) | -5% noise |
| size-l | Hook after each batch of tool calls (median) | 119 ms (117–124) | 122 ms (116–133) | +2% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 315 ms (309–326) | 326 ms (291–350) | +3% noise |
| size-l | Hook before each tool call (slowest 1%) | 230 ms (216–248) | 184 ms (99–236) | -20% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 528 ms (316–920) | 359 ms (315–387) | -32% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 835 ms (39–2421) | 46 ms (35–56) | -94% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0 | -100% noise |
| size-l | Hook at session start (slowest) | 284 ms (271–305) | 321 ms (277–373) | +13% noise |
| size-l | `squeal status` (slowest 5%) | 282 ms (247–326) | 304 ms (272–330) | +8% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1373 ms (1340–1394) | 1428 ms (1370–1473) | +4% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 1.0 % core (0.8–1.1) | 0.6 % core (0.5–0.6) | -39% |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 3.2 s (3.0–3.3) | 3.3 s (3.1–3.5) | +3% noise |
| size-l | Daemon memory, peak | 642 MiB (593–679) | 602 MiB (544–649) | -6% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1385 MiB (1325–1417) | 1388 MiB (1374–1406) | +0% noise |
| size-l | Store process memory, peak | 231 MiB (223–243) | 242 MiB (238–245) | +5% noise |
| size-l | Store writes that held the lock over 250 ms | 15 | 17 (16–17) | +11% |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 2386 ms (2360–2413) | 2361 ms (2071–2769) | -1% noise |
| size-l | Logged lock holds, total | 7.6 s (7.4–7.8) | 8.2 s (7.3–9.2) | +7% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.9 s (0.8–1.0) | 1.0 s (0.8–1.1) | +4% noise |
| size-l | `squeal impact` memory, peak | 238 MiB (233–246) | 232 MiB (225–238) | -2% noise |
| wt-3 | Hook before each tool call (median) | 69 ms (61–77) | 69 ms (68–71) | +1% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 130 ms (108–143) | 130 ms (123–139) | -0% noise |
| wt-3 | Hook after each batch of tool calls (median) | 98 ms (82–115) | 98 ms (90–106) | -0% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 191 ms (155–211) | 175 ms (168–181) | -9% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 170 ms (145–198) | 180 ms (144–242) | +6% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 224 ms (168–273) | 208 ms (184–230) | -7% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 36 ms (8–66) | 19 ms (11–29) | -47% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 168 ms (147–195) | 152 ms (126–179) | -9% noise |
| wt-3 | `squeal status` (slowest 5%) | 253 ms (215–325) | 245 ms (227–262) | -3% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1257 ms (1203–1288) | 1232 ms (1206–1247) | -2% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.4–0.9) | 0.6 % core (0.5–0.6) | -15% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.5 s (0.3–0.6) | 0.5 s (0.4–0.6) | -1% noise |
| wt-3 | Daemon memory, peak | 405 MiB (380–433) | 409 MiB (388–433) | +1% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 727 MiB (678–774) | 756 MiB (709–810) | +4% noise |
| wt-3 | Store process memory, peak | 201 MiB (199–203) | 207 MiB (203–212) | +3% |
| wt-3 | Store writes that held the lock over 250 ms | 5.3 (5–6) | 6.7 (6–8) | +25% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 438 ms (376–515) | 385 ms (348–405) | -12% noise |
| wt-3 | Logged lock holds, total | 1.8 s (1.5–2.3) | 2.2 s (1.9–2.7) | +19% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s | 0.4 s (0.3–0.4) | +16% |
| wt-3 | `squeal impact` memory, peak | 127 MiB (123–136) | 133 MiB (133–134) | +5% noise |
| load-50 | Hook before each tool call (median) | 68 ms (65–72) | 63 ms | -8% |
| load-50 | Hook before each tool call (slowest 5%) | 105 ms (101–110) | 109 ms (107–114) | +4% noise |
| load-50 | Hook after each batch of tool calls (median) | 97 ms (95–100) | 85 ms (81–91) | -12% |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 175 ms (151–187) | 186 ms (160–208) | +6% noise |
| load-50 | Hook before each tool call (slowest 1%) | 123 ms (110–147) | 121 ms (108–132) | -1% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 201 ms (188–214) | 212 ms (170–238) | +5% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 19 ms (6–42) | 14 ms (4–31) | -28% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 165 ms (121–211) | 127 ms (116–140) | -23% noise |
| load-50 | `squeal status` (slowest 5%) | 195 ms (186–208) | 192 ms (177–214) | -2% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1241 ms (1233–1253) | 1222 ms (1209–1248) | -2% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.4 % core (0.3–0.5) | -4% noise |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.3 s | 1.3 s (1.2–1.3) | -1% noise |
| load-50 | Daemon memory, peak | 400 MiB (375–437) | 370 MiB (358–381) | -8% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1052 MiB (1012–1085) | 1046 MiB (1027–1059) | -1% noise |
| load-50 | Store process memory, peak | 146 MiB (141–155) | 152 MiB (149–155) | +4% noise |
| load-50 | Store writes that held the lock over 250 ms | 0.7 (0–1) | 1 (0–2) | +50% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 255 ms (252–257) | 270 ms (269–270) | +6% |
| load-50 | Logged lock holds, total | 0.2 s (0–0.3) | 0.3 s (0–0.5) | +56% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s | 0.4 s | +6% noise |
| load-50 | `squeal impact` memory, peak | 132 MiB (127–137) | 140 MiB (130–150) | +6% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.700-r1 158 ms ⚠️, ref@0.1.700-r2 133 ms ⚠️, ref@0.1.700-r3 122 ms ⚠️, ref@0.1.701-r1 113 ms ⚠️, ref@0.1.701-r2 122 ms ⚠️, ref@0.1.701-r3 103 ms ⚠️, size-l@0.1.700-r1 129 ms ⚠️, size-l@0.1.700-r2 114 ms ⚠️, size-l@0.1.700-r3 104 ms ⚠️, size-l@0.1.701-r1 100 ms ⚠️, size-l@0.1.701-r2 96 ms ⚠️, size-l@0.1.701-r3 134 ms ⚠️, wt-3@0.1.700-r1 141 ms ⚠️, wt-3@0.1.700-r2 143 ms ⚠️, wt-3@0.1.700-r3 108 ms ⚠️, wt-3@0.1.701-r1 139 ms ⚠️, wt-3@0.1.701-r2 128 ms ⚠️, wt-3@0.1.701-r3 123 ms ⚠️, load-50@0.1.700-r1 110 ms ⚠️, load-50@0.1.700-r2 105 ms ⚠️, load-50@0.1.700-r3 101 ms ⚠️, load-50@0.1.701-r1 107 ms ⚠️, load-50@0.1.701-r2 114 ms ⚠️, load-50@0.1.701-r3 107 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.700-r1 195 ms ⚠️, ref@0.1.700-r2 181 ms ⚠️, ref@0.1.700-r3 178 ms ⚠️, ref@0.1.701-r1 185 ms ⚠️, ref@0.1.701-r2 177 ms ⚠️, ref@0.1.701-r3 140 ms ⚠️, size-l@0.1.700-r1 310 ms ❌, size-l@0.1.700-r2 326 ms ❌, size-l@0.1.700-r3 309 ms ❌, size-l@0.1.701-r1 337 ms ❌, size-l@0.1.701-r2 350 ms ❌, size-l@0.1.701-r3 291 ms ❌, wt-3@0.1.700-r1 207 ms ❌, wt-3@0.1.700-r2 211 ms ❌, wt-3@0.1.700-r3 155 ms ⚠️, wt-3@0.1.701-r1 168 ms ⚠️, wt-3@0.1.701-r2 175 ms ⚠️, wt-3@0.1.701-r3 181 ms ⚠️, load-50@0.1.700-r1 186 ms ⚠️, load-50@0.1.700-r2 187 ms ⚠️, load-50@0.1.700-r3 151 ms ⚠️, load-50@0.1.701-r1 160 ms ⚠️, load-50@0.1.701-r2 188 ms ⚠️, load-50@0.1.701-r3 208 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 4 of 24 cells: size-l@0.1.700-r3 326 ms ⚠️, size-l@0.1.701-r2 330 ms ⚠️, size-l@0.1.701-r3 311 ms ⚠️, wt-3@0.1.700-r1 325 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 24 cells: size-l@0.1.700-r3 313 ms ⚠️, size-l@0.1.701-r2 318 ms ⚠️, size-l@0.1.701-r3 316 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 14 of 24 cells: ref@0.1.700-r1 1.36 x ⚠️, ref@0.1.701-r2 1.46 x ⚠️, ref@0.1.701-r3 1.40 x ⚠️, size-l@0.1.700-r1 1.33 x ⚠️, size-l@0.1.700-r2 1.31 x ⚠️, size-l@0.1.701-r1 1.33 x ⚠️, size-l@0.1.701-r2 1.57 x ⚠️, size-l@0.1.701-r3 1.36 x ⚠️, load-50@0.1.700-r1 1.51 x ⚠️, load-50@0.1.700-r2 1.52 x ⚠️, load-50@0.1.700-r3 1.34 x ⚠️, load-50@0.1.701-r1 1.40 x ⚠️, load-50@0.1.701-r2 1.49 x ⚠️, load-50@0.1.701-r3 1.37 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 24 cells: size-l@0.1.700-r1 198 s ⚠️, size-l@0.1.700-r2 202 s ⚠️, size-l@0.1.700-r3 210 s ⚠️, size-l@0.1.701-r1 197 s ⚠️, size-l@0.1.701-r2 212 s ⚠️, size-l@0.1.701-r3 200 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 2 of 24 cells: size-l@0.1.700-r2 1.1 % core ⚠️, size-l@0.1.700-r3 1.1 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.700-r1 480 MiB ⚠️, ref@0.1.700-r2 403 MiB ⚠️, ref@0.1.700-r3 472 MiB ⚠️, ref@0.1.701-r1 364 MiB ⚠️, ref@0.1.701-r2 448 MiB ⚠️, ref@0.1.701-r3 418 MiB ⚠️, size-l@0.1.700-r1 679 MiB ❌, size-l@0.1.700-r2 593 MiB ⚠️, size-l@0.1.700-r3 654 MiB ❌, size-l@0.1.701-r1 544 MiB ⚠️, size-l@0.1.701-r2 649 MiB ❌, size-l@0.1.701-r3 613 MiB ❌, wt-3@0.1.700-r1 380 MiB ⚠️, wt-3@0.1.700-r2 401 MiB ⚠️, wt-3@0.1.700-r3 433 MiB ⚠️, wt-3@0.1.701-r1 404 MiB ⚠️, wt-3@0.1.701-r2 388 MiB ⚠️, wt-3@0.1.701-r3 433 MiB ⚠️, load-50@0.1.700-r1 389 MiB ⚠️, load-50@0.1.700-r2 375 MiB ⚠️, load-50@0.1.700-r3 437 MiB ⚠️, load-50@0.1.701-r1 371 MiB ⚠️, load-50@0.1.701-r2 358 MiB ⚠️, load-50@0.1.701-r3 381 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.700-r1 1413 MiB ⚠️, size-l@0.1.700-r2 1325 MiB ⚠️, size-l@0.1.700-r3 1417 MiB ⚠️, size-l@0.1.701-r1 1384 MiB ⚠️, size-l@0.1.701-r2 1374 MiB ⚠️, size-l@0.1.701-r3 1406 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 20 of 24 cells: ref@0.1.700-r1 2 ⚠️, ref@0.1.700-r2 1 ⚠️, ref@0.1.700-r3 1 ⚠️, ref@0.1.701-r2 1 ⚠️, size-l@0.1.700-r1 15 ❌, size-l@0.1.700-r2 15 ❌, size-l@0.1.700-r3 15 ❌, size-l@0.1.701-r1 16 ❌, size-l@0.1.701-r2 17 ❌, size-l@0.1.701-r3 17 ❌, wt-3@0.1.700-r1 5 ❌, wt-3@0.1.700-r2 6 ❌, wt-3@0.1.700-r3 5 ❌, wt-3@0.1.701-r1 6 ❌, wt-3@0.1.701-r2 6 ❌, wt-3@0.1.701-r3 8 ❌, load-50@0.1.700-r1 1 ⚠️, load-50@0.1.700-r3 1 ⚠️, load-50@0.1.701-r2 2 ⚠️, load-50@0.1.701-r3 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.700-r1: SHA-256 1832→1662 MiB/s, steal 0.3%
- ref@0.1.700-r2: SHA-256 1727→1828 MiB/s, steal 0.5%
- ref@0.1.700-r3: SHA-256 1824→1815 MiB/s, steal 0.4%
- ref@0.1.701-r1: SHA-256 1711→1838 MiB/s, steal 0.6%
- ref@0.1.701-r2: SHA-256 1831→1701 MiB/s, steal 0.8%
- ref@0.1.701-r3: SHA-256 1807→1821 MiB/s, steal 0.1%
- size-l@0.1.700-r1: SHA-256 1816→1840 MiB/s, steal 0.1%
- size-l@0.1.700-r2: SHA-256 1836→1830 MiB/s, steal 0.2%
- size-l@0.1.700-r3: SHA-256 1796→1734 MiB/s, steal 0.4%
- size-l@0.1.701-r1: SHA-256 1832→1825 MiB/s, steal 0.1%
- size-l@0.1.701-r2: SHA-256 1831→1840 MiB/s, steal 1.1%
- size-l@0.1.701-r3: SHA-256 1797→1766 MiB/s, steal 1.0%
- wt-3@0.1.700-r1: SHA-256 1729→1842 MiB/s, steal 0.5%
- wt-3@0.1.700-r2: SHA-256 1596→1823 MiB/s, steal 0.2%
- wt-3@0.1.700-r3: SHA-256 1815→1836 MiB/s, steal 0.1%
- wt-3@0.1.701-r1: SHA-256 1853→1840 MiB/s, steal 0.1%
- wt-3@0.1.701-r2: SHA-256 1845→1462 MiB/s, steal 0.1%
- wt-3@0.1.701-r3: SHA-256 1840→1814 MiB/s, steal 0.2%
- load-50@0.1.700-r1: SHA-256 1835→1821 MiB/s, steal 0.0%
- load-50@0.1.700-r2: SHA-256 1824→1837 MiB/s, steal 0.0%
- load-50@0.1.700-r3: SHA-256 1834→1823 MiB/s, steal 0.1%
- load-50@0.1.701-r1: SHA-256 1794→1837 MiB/s, steal 0.0%
- load-50@0.1.701-r2: SHA-256 1820→1825 MiB/s, steal 0.0%
- load-50@0.1.701-r3: SHA-256 1783→1828 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.700-r1 | ref@0.1.700-r2 | ref@0.1.700-r3 | ref@0.1.701-r1 | ref@0.1.701-r2 | ref@0.1.701-r3 | size-l@0.1.700-r1 | size-l@0.1.700-r2 | size-l@0.1.700-r3 | size-l@0.1.701-r1 | size-l@0.1.701-r2 | size-l@0.1.701-r3 | wt-3@0.1.700-r1 | wt-3@0.1.700-r2 | wt-3@0.1.700-r3 | wt-3@0.1.701-r1 | wt-3@0.1.701-r2 | wt-3@0.1.701-r3 | load-50@0.1.700-r1 | load-50@0.1.700-r2 | load-50@0.1.700-r3 | load-50@0.1.701-r1 | load-50@0.1.701-r2 | load-50@0.1.701-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 85 ms | 78 ms | 78 ms | 83 ms | 73 ms | 65 ms | 67 ms | 68 ms | 70 ms | 71 ms | 78 ms | 70 ms | 77 ms | 69 ms | 61 ms | 68 ms | 70 ms | 71 ms | 72 ms | 65 ms | 67 ms | 63 ms | 63 ms | 63 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 158 ms ⚠️ | 133 ms ⚠️ | 122 ms ⚠️ | 113 ms ⚠️ | 122 ms ⚠️ | 103 ms ⚠️ | 129 ms ⚠️ | 114 ms ⚠️ | 104 ms ⚠️ | 100 ms ⚠️ | 96 ms ⚠️ | 134 ms ⚠️ | 141 ms ⚠️ | 143 ms ⚠️ | 108 ms ⚠️ | 139 ms ⚠️ | 128 ms ⚠️ | 123 ms ⚠️ | 110 ms ⚠️ | 105 ms ⚠️ | 101 ms ⚠️ | 107 ms ⚠️ | 114 ms ⚠️ | 107 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 107 ms | 103 ms | 105 ms | 107 ms | 104 ms | 88 ms | 117 ms | 124 ms | 117 ms | 116 ms | 133 ms | 118 ms | 115 ms | 97 ms | 82 ms | 97 ms | 90 ms | 106 ms | 100 ms | 95 ms | 95 ms | 91 ms | 81 ms | 81 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 195 ms ⚠️ | 181 ms ⚠️ | 178 ms ⚠️ | 185 ms ⚠️ | 177 ms ⚠️ | 140 ms ⚠️ | 310 ms ❌ | 326 ms ❌ | 309 ms ❌ | 337 ms ❌ | 350 ms ❌ | 291 ms ❌ | 207 ms ❌ | 211 ms ❌ | 155 ms ⚠️ | 168 ms ⚠️ | 175 ms ⚠️ | 181 ms ⚠️ | 186 ms ⚠️ | 187 ms ⚠️ | 151 ms ⚠️ | 160 ms ⚠️ | 188 ms ⚠️ | 208 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 177 ms | 141 ms | 144 ms | 128 ms | 133 ms | 120 ms | 216 ms | 248 ms | 226 ms | 236 ms | 99 ms | 217 ms | 198 ms | 166 ms | 145 ms | 242 ms | 144 ms | 154 ms | 147 ms | 111 ms | 110 ms | 123 ms | 132 ms | 108 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 181 ms | 144 ms | 149 ms | 131 ms | 136 ms | 124 ms | 238 ms | 282 ms | 256 ms | 270 ms | 100 ms | 238 ms | 236 ms | 171 ms | 148 ms | 294 ms | 149 ms | 175 ms | 157 ms | 113 ms | 112 ms | 127 ms | 136 ms | 109 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 241 ms | 196 ms | 203 ms | 191 ms | 182 ms | 167 ms | 920 ms | 347 ms | 316 ms | 387 ms | 375 ms | 315 ms | 273 ms | 230 ms | 168 ms | 184 ms | 230 ms | 210 ms | 202 ms | 214 ms | 188 ms | 170 ms | 238 ms | 229 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 256 ms | 199 ms | 210 ms | 193 ms | 183 ms | 175 ms | 1132 ms | 347 ms | 317 ms | 404 ms | 383 ms | 322 ms | 335 ms | 248 ms | 172 ms | 194 ms | 231 ms | 283 ms | 206 ms | 222 ms | 201 ms | 171 ms | 254 ms | 236 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 14 ms | 2 ms | 7 ms | 9 ms | 6 ms | 5 ms | 2421 ms | 39 ms | 44 ms | 35 ms | 56 ms | 48 ms | 66 ms | 33 ms | 8 ms | 11 ms | 29 ms | 17 ms | 42 ms | 6 ms | 9 ms | 31 ms | 6 ms | 4 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 14 ms | 2 ms | 7 ms | 9 ms | 6 ms | 5 ms | 2421 ms | 39 ms | 44 ms | 35 ms | 56 ms | 48 ms | 66 ms | 33 ms | 8 ms | 11 ms | 29 ms | 17 ms | 42 ms | 6 ms | 9 ms | 31 ms | 6 ms | 4 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 197 ms ✅ | 150 ms ✅ | 117 ms ✅ | 140 ms ✅ | 167 ms ✅ | 184 ms ✅ | 274 ms ✅ | 305 ms ✅ | 271 ms ✅ | 277 ms ✅ | 313 ms ✅ | 373 ms ✅ | 195 ms ✅ | 147 ms ✅ | 164 ms ✅ | 179 ms ✅ | 152 ms ✅ | 126 ms ✅ | 211 ms ✅ | 121 ms ✅ | 165 ms ✅ | 116 ms ✅ | 126 ms ✅ | 140 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 162 ms ✅ | 120 ms ✅ | 142 ms ✅ | 112 ms ✅ | 177 ms ✅ | 164 ms ✅ | 285 ms ✅ | 320 ms ✅ | 479 ms ✅ | 251 ms ✅ | 429 ms ✅ | 374 ms ✅ | 251 ms ✅ | 157 ms ✅ | 133 ms ✅ | 168 ms ✅ | 221 ms ✅ | 210 ms ✅ | 178 ms ✅ | 141 ms ✅ | 158 ms ✅ | 183 ms ✅ | 173 ms ✅ | 145 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 263 ms ✅ | 234 ms ✅ | 224 ms ✅ | 248 ms ✅ | 261 ms ✅ | 202 ms ✅ | 247 ms ✅ | 272 ms ✅ | 326 ms ⚠️ | 272 ms ✅ | 330 ms ⚠️ | 311 ms ⚠️ | 325 ms ⚠️ | 219 ms ✅ | 215 ms ✅ | 227 ms ✅ | 262 ms ✅ | 247 ms ✅ | 208 ms ✅ | 186 ms ✅ | 189 ms ✅ | 214 ms ✅ | 177 ms ✅ | 184 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 248 ms ✅ | 220 ms ✅ | 231 ms ✅ | 244 ms ✅ | 247 ms ✅ | 184 ms ✅ | 218 ms ✅ | 256 ms ✅ | 313 ms ⚠️ | 281 ms ✅ | 318 ms ⚠️ | 316 ms ⚠️ | 298 ms ✅ | 259 ms ✅ | 199 ms ✅ | 211 ms ✅ | 253 ms ✅ | 260 ms ✅ | 170 ms ✅ | 176 ms ✅ | 194 ms ✅ | 205 ms ✅ | 174 ms ✅ | 187 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 507 ms ✅ | 491 ms ✅ | 554 ms ✅ | 654 ms ✅ | 635 ms ✅ | 668 ms ✅ | 565 ms ✅ | 493 ms ✅ | 537 ms ✅ | 395 ms ✅ | 481 ms ✅ | 530 ms ✅ | 733 ms ✅ | 475 ms ✅ | 486 ms ✅ | 464 ms ✅ | 495 ms ✅ | 500 ms ✅ | 487 ms ✅ | 480 ms ✅ | 474 ms ✅ | 610 ms ✅ | 491 ms ✅ | 623 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 427 ms ✅ | 403 ms ✅ | 435 ms ✅ | 383 ms ✅ | 292 ms ✅ | 391 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.36 x ⚠️ | 1.16 x ✅ | 1.23 x ✅ | 1.12 x ✅ | 1.46 x ⚠️ | 1.40 x ⚠️ | 1.33 x ⚠️ | 1.31 x ⚠️ | 1.26 x ✅ | 1.33 x ⚠️ | 1.57 x ⚠️ | 1.36 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | 1.51 x ⚠️ | 1.52 x ⚠️ | 1.34 x ⚠️ | 1.40 x ⚠️ | 1.49 x ⚠️ | 1.37 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 49 s | 51 s | 49 s | 51 s | 63 s | 54 s | 203 s | 199 s | 207 s | 191 s | 235 s | 225 s | 54 s | 52 s | 50 s | 47 s | 49 s | 50 s | 68 s | 68 s | 70 s | 71 s | 68 s | 69 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1296 ms ✅ | 1276 ms ✅ | 1259 ms ✅ | 1269 ms ✅ | 1270 ms ✅ | 1216 ms ✅ | 1384 ms ✅ | 1340 ms ✅ | 1394 ms ✅ | 1441 ms ✅ | 1473 ms ✅ | 1370 ms ✅ | 1288 ms ✅ | 1281 ms ✅ | 1203 ms ✅ | 1206 ms ✅ | 1247 ms ✅ | 1244 ms ✅ | 1253 ms ✅ | 1233 ms ✅ | 1238 ms ✅ | 1248 ms ✅ | 1210 ms ✅ | 1209 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1652 ms ✅ | 1203 ms ✅ | 1626 ms ✅ | 1639 ms ✅ | 1639 ms ✅ | 1542 ms ✅ | 2346 ms ✅ | 2392 ms ✅ | 1818 ms ✅ | 1811 ms ✅ | 2513 ms ✅ | 1841 ms ✅ | 1673 ms ✅ | 1565 ms ✅ | 1542 ms ✅ | 1569 ms ✅ | 1587 ms ✅ | 1654 ms ✅ | 1712 ms ✅ | 1638 ms ✅ | 1654 ms ✅ | 1675 ms ✅ | 1629 ms ✅ | 1646 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4757 ms ✅ | 5766 ms ✅ | 4646 ms ✅ | 5822 ms ✅ | 5279 ms ✅ | 4657 ms ✅ | 4837 ms ✅ | 5865 ms ✅ | 5458 ms ✅ | 4883 ms ✅ | 5952 ms ✅ | 4854 ms ✅ | 5703 ms ✅ | 5613 ms ✅ | 4628 ms ✅ | 4590 ms ✅ | 4699 ms ✅ | 5288 ms ✅ | 5747 ms ✅ | 4669 ms ✅ | 5715 ms ✅ | 4648 ms ✅ | 5230 ms ✅ | 5645 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 56 s ✅ | 54 s ✅ | 53 s ✅ | 46 s ✅ | 52 s ✅ | 44 s ✅ | 198 s ⚠️ | 202 s ⚠️ | 210 s ⚠️ | 197 s ⚠️ | 212 s ⚠️ | 200 s ⚠️ | 151 s ✅ | 151 s ✅ | 98 s ✅ | 152 s ✅ | 135 s ✅ | 157 s ✅ | 70 s ✅ | 130 s ✅ | 84 s ✅ | 125 s ✅ | 129 s ✅ | 68 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.8 % core ✅ | 1.1 % core ⚠️ | 1.1 % core ⚠️ | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.9 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 480 MiB ⚠️ | 403 MiB ⚠️ | 472 MiB ⚠️ | 364 MiB ⚠️ | 448 MiB ⚠️ | 418 MiB ⚠️ | 679 MiB ❌ | 593 MiB ⚠️ | 654 MiB ❌ | 544 MiB ⚠️ | 649 MiB ❌ | 613 MiB ❌ | 380 MiB ⚠️ | 401 MiB ⚠️ | 433 MiB ⚠️ | 404 MiB ⚠️ | 388 MiB ⚠️ | 433 MiB ⚠️ | 389 MiB ⚠️ | 375 MiB ⚠️ | 437 MiB ⚠️ | 371 MiB ⚠️ | 358 MiB ⚠️ | 381 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1076 MiB ✅ | 1049 MiB ✅ | 1082 MiB ✅ | 1019 MiB ✅ | 1068 MiB ✅ | 1061 MiB ✅ | 1413 MiB ⚠️ | 1325 MiB ⚠️ | 1417 MiB ⚠️ | 1384 MiB ⚠️ | 1374 MiB ⚠️ | 1406 MiB ⚠️ | 730 MiB ✅ | 774 MiB ✅ | 678 MiB ✅ | 750 MiB ✅ | 709 MiB ✅ | 810 MiB ✅ | 1012 MiB ✅ | 1085 MiB ✅ | 1059 MiB ✅ | 1052 MiB ✅ | 1027 MiB ✅ | 1059 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.7 s | 1.6 s | 1.5 s | 1.5 s | 1.6 s | 1.3 s | 3.0 s | 3.1 s | 3.3 s | 3.2 s | 3.5 s | 3.1 s | 0.6 s | 0.5 s | 0.3 s | 0.5 s | 0.4 s | 0.6 s | 1.3 s | 1.3 s | 1.3 s | 1.2 s | 1.3 s | 1.3 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.3 s | 1.1 s | 1.1 s | 1.1 s | 1.2 s | 0.9 s | 3.8 s | 3.8 s | 4.1 s | 3.8 s | 4.6 s | 4.2 s | 2.8 s | 2.5 s | 2.0 s | 2.5 s | 2.7 s | 2.8 s | 1.0 s | 1.0 s | 0.9 s | 0.9 s | 0.9 s | 0.9 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 147 MiB | 154 MiB | 163 MiB | 144 MiB | 150 MiB | 156 MiB | 243 MiB | 227 MiB | 223 MiB | 238 MiB | 245 MiB | 244 MiB | 199 MiB | 203 MiB | 201 MiB | 205 MiB | 212 MiB | 203 MiB | 143 MiB | 141 MiB | 155 MiB | 149 MiB | 152 MiB | 155 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 2 ⚠️ | 1 ⚠️ | 1 ⚠️ | 0 ✅ | 1 ⚠️ | 0 ✅ | 15 ❌ | 15 ❌ | 15 ❌ | 16 ❌ | 17 ❌ | 17 ❌ | 5 ❌ | 6 ❌ | 5 ❌ | 6 ❌ | 6 ❌ | 8 ❌ | 1 ⚠️ | 0 ✅ | 1 ⚠️ | 0 ✅ | 2 ⚠️ | 1 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 18 MiB | 19 MiB | 18 MiB | 18 MiB | 18 MiB | 57 MiB | 56 MiB | 56 MiB | 56 MiB | 56 MiB | 56 MiB | 37 MiB | 39 MiB | 33 MiB | 39 MiB | 37 MiB | 36 MiB | 19 MiB | 18 MiB | 18 MiB | 20 MiB | 18 MiB | 18 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 13538 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 0 ms | 0 ms | 0 ms | 1 ms | 1 ms | 1 ms | 1 ms | 0 ms | 2 ms | 0 ms | 1 ms | 90 ms | 68 ms | 63 ms | 58 ms | 61 ms | 70 ms | 1 ms | 0 ms | 1 ms | 0 ms | 0 ms | 3 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.2 s | 2.1 s | 1.7 s | 2.1 s | 2.1 s | 1.7 s | 6.8 s | 6.9 s | 7.5 s | 6.8 s | 8.6 s | 8.1 s | 5.1 s | 4.6 s | 3.8 s | 4.0 s | 4.3 s | 4.7 s | 2.3 s | 2.2 s | 2.3 s | 2.1 s | 2.1 s | 2.2 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.4 s | 0.3 s | 0.4 s | 0.3 s | 0.4 s | 0.4 s | 0.8 s | 1.0 s | 1.0 s | 1.0 s | 1.1 s | 0.8 s | 0.3 s | 0.3 s | 0.3 s | 0.3 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 134 MiB | 137 MiB | 137 MiB | 119 MiB | 147 MiB | 145 MiB | 246 MiB | 234 MiB | 233 MiB | 234 MiB | 238 MiB | 225 MiB | 123 MiB | 136 MiB | 123 MiB | 133 MiB | 133 MiB | 134 MiB | 132 MiB | 127 MiB | 137 MiB | 130 MiB | 140 MiB | 150 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 301 ms | 311 ms | 297 ms | n/a | 275 ms | n/a | 2413 ms | 2360 ms | 2386 ms | 2071 ms | 2769 ms | 2244 ms | 376 ms | 515 ms | 422 ms | 403 ms | 348 ms | 405 ms | 257 ms | n/a | 252 ms | n/a | 270 ms | 269 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.6 s | 0.3 s | 0.3 s | 0 s | 0.3 s | 0 s | 7.4 s | 7.7 s | 7.8 s | 7.3 s | 9.2 s | 8.1 s | 1.7 s | 2.3 s | 1.5 s | 1.9 s | 1.9 s | 2.7 s | 0.3 s | 0 s | 0.3 s | 0 s | 0.5 s | 0.3 s |
