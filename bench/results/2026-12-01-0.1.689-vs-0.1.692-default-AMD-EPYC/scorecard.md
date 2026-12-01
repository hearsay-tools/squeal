# Squeal performance scorecard

Squeal 0.1.689 vs 0.1.692 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1343 MiB/s · 2026-11-30T21:13:12.817Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 77 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 65 | 85 | 98 | 76 | 63 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.689-r1 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.689-r2 | 500 | 1 | 0% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| ref@0.1.689-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.692-r1 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.692-r2 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| ref@0.1.692-r3 | 500 | 1 | 0% | 0 | ✅ | 84 | 75 | 88 | 100 | 83 | 75 |
| size-l@0.1.689-r1 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| size-l@0.1.689-r2 | 2000 | 1 | 0% | 0 | ✅ | 66 | 63 | 63 | 90 | 67 | 50 |
| size-l@0.1.689-r3 | 2000 | 1 | 0% | 0 | ✅ | 68 | 63 | 88 | 90 | 50 | 50 |
| size-l@0.1.692-r1 | 2000 | 1 | 0% | 0 | ✅ | 69 | 63 | 75 | 90 | 67 | 50 |
| size-l@0.1.692-r2 | 2000 | 1 | 0% | 0 | ✅ | 66 | 63 | 75 | 90 | 50 | 50 |
| size-l@0.1.692-r3 | 2000 | 1 | 0% | 0 | ✅ | 63 | 63 | 63 | 90 | 50 | 50 |
| wt-3@0.1.689-r1 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |
| wt-3@0.1.689-r2 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.689-r3 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.692-r1 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| wt-3@0.1.692-r2 | 500 | 3 | 0% | 0 | ✅ | 77 | 63 | 88 | 100 | 83 | 50 |
| wt-3@0.1.692-r3 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 100 | 100 | 83 | 50 |
| load-50@0.1.689-r1 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.689-r2 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.689-r3 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.692-r1 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.692-r2 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |
| load-50@0.1.692-r3 | 500 | 1 | 50% | 0 | ✅ | 82 | 63 | 88 | 100 | 83 | 75 |

## 0.1.689 compared with 0.1.692 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.689 | 3 | ✅ | 83 (82–84) |  |  |  |  |  |  |
| ref | 0.1.692 | 3 | ✅ | 84 (84–84) | +2 noise | +8 | +0 | +0 | +0 | +0 |
| size-l | 0.1.689 | 3 | ✅ | 66 (63–68) |  |  |  |  |  |  |
| size-l | 0.1.692 | 3 | ✅ | 66 (63–69) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| wt-3 | 0.1.689 | 3 | ✅ | 78 (77–79) |  |  |  |  |  |  |
| wt-3 | 0.1.692 | 3 | ✅ | 78 (77–79) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| load-50 | 0.1.689 | 3 | ✅ | 82 (82–82) |  |  |  |  |  |  |
| load-50 | 0.1.692 | 3 | ✅ | 82 (82–82) | +0 noise | +0 | +0 | +0 | +0 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.689 | 0.1.692 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 99 ms (98–101) | 103 ms (102–106) | +4% |
| ref | Hook before each tool call (slowest 5%) | 157 ms (150–163) | 167 ms (158–174) | +6% noise |
| ref | Hook after each batch of tool calls (median) | 132 ms (131–134) | 119 ms (111–124) | -10% |
| ref | Hook after each batch of tool calls (slowest 5%) | 207 ms (184–222) | 189 ms (183–193) | -9% noise |
| ref | Hook before each tool call (slowest 1%) | 167 ms (151–187) | 176 ms (162–184) | +5% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 225 ms (205–241) | 194 ms (190–200) | -14% |
| ref | Hook write wait for the daemon main thread (longest) | 27 ms (14–43) | 12 ms (4–16) | -56% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 198 ms (189–211) | 196 ms (172–227) | -1% noise |
| ref | `squeal status` (slowest 5%) | 256 ms (227–290) | 245 ms (240–249) | -4% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1302 ms (1288–1325) | 1284 ms (1258–1299) | -1% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.7 % core (0.6–0.9) | 0.7 % core | -0% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.8 s (1.8–1.9) | 1.8 s (1.7–1.8) | -3% noise |
| ref | Daemon memory, peak | 389 MiB (362–407) | 395 MiB (372–442) | +2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1051 MiB (1040–1069) | 1055 MiB (1037–1073) | +0% noise |
| ref | Store process memory, peak | 149 MiB (146–153) | 151 MiB (149–152) | +2% noise |
| ref | Store writes that held the lock over 250 ms | 2 | 1.7 (1–2) | -17% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 343 ms (338–349) | 321 ms (309–342) | -7% noise |
| ref | Logged lock holds, total | 0.6 s | 0.5 s (0.3–0.6) | -16% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.5 s (0.4–0.6) | 0.5 s (0.4–0.5) | -15% noise |
| ref | `squeal impact` memory, peak | 141 MiB (139–145) | 140 MiB (136–145) | -0% noise |
| size-l | Hook before each tool call (median) | 100 ms (93–105) | 101 ms (99–102) | +1% noise |
| size-l | Hook before each tool call (slowest 5%) | 139 ms (130–150) | 132 ms (130–134) | -5% noise |
| size-l | Hook after each batch of tool calls (median) | 151 ms (146–159) | 156 ms (144–164) | +3% noise |
| size-l | Hook after each batch of tool calls (slowest 5%) | 361 ms (349–376) | 351 ms (343–365) | -3% noise |
| size-l | Hook before each tool call (slowest 1%) | 266 ms (248–290) | 260 ms (251–268) | -2% noise |
| size-l | Hook after each batch of tool calls (slowest 1%) | 377 ms (372–382) | 367 ms (355–381) | -3% noise |
| size-l | Hook write wait for the daemon main thread (longest) | 42 ms (19–54) | 28 ms (19–42) | -35% noise |
| size-l | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| size-l | Hook at session start (slowest) | 336 ms (319–349) | 342 ms (332–358) | +2% noise |
| size-l | `squeal status` (slowest 5%) | 322 ms (295–348) | 320 ms (305–343) | -1% noise |
| size-l | Edit that breaks a test until the agent is told (median) | 1487 ms (1473–1502) | 1473 ms (1467–1477) | -1% noise |
| size-l | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| size-l | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core | 0.7 % core (0.6–0.7) | +14% |
| size-l | CPU per edit: daemons with their test runs, plus the store process | 3.9 s (3.8–4.2) | 3.8 s (3.8–3.9) | -2% noise |
| size-l | Daemon memory, peak | 597 MiB (562–614) | 635 MiB (595–681) | +6% noise |
| size-l | Daemon with its test runs, memory per worktree, peak | 1393 MiB (1363–1411) | 1377 MiB (1347–1414) | -1% noise |
| size-l | Store process memory, peak | 231 MiB (219–239) | 227 MiB (198–253) | -2% noise |
| size-l | Store writes that held the lock over 250 ms | 17 | 17 | +0% noise |
| size-l | Longest logged lock hold (only holds over 250 ms are logged) | 2989 ms (2894–3144) | 3030 ms (2851–3216) | +1% noise |
| size-l | Logged lock holds, total | 10 s | 10 s (9.9–10) | -1% noise |
| size-l | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 1.1 s (1.0–1.2) | 1.1 s (1.0–1.2) | +2% noise |
| size-l | `squeal impact` memory, peak | 235 MiB (230–240) | 241 MiB (234–246) | +3% noise |
| wt-3 | Hook before each tool call (median) | 100 ms (99–102) | 101 ms (99–102) | +1% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 172 ms (155–182) | 170 ms (167–172) | -1% noise |
| wt-3 | Hook after each batch of tool calls (median) | 130 ms (127–135) | 134 ms (126–152) | +3% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 220 ms (206–237) | 249 ms (210–299) | +13% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 201 ms (194–206) | 188 ms (181–197) | -7% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 241 ms (231–260) | 277 ms (220–334) | +15% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 25 ms (15–43) | 66 ms (26–109) | +164% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 213 ms (197–244) | 202 ms (199–206) | -5% noise |
| wt-3 | `squeal status` (slowest 5%) | 281 ms (250–305) | 284 ms (246–316) | +1% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1300 ms (1292–1308) | 1312 ms (1284–1339) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.8 % core (0.8–0.9) | 0.8 % core (0.6–1.0) | +1% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.6 s (0.5–0.6) | 0.5 s (0.5–0.6) | -6% noise |
| wt-3 | Daemon memory, peak | 380 MiB (363–389) | 415 MiB (389–432) | +9% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 703 MiB (689–713) | 743 MiB (724–778) | +6% |
| wt-3 | Store process memory, peak | 196 MiB (186–210) | 204 MiB (192–224) | +4% noise |
| wt-3 | Store writes that held the lock over 250 ms | 8.3 (7–9) | 7.7 (7–8) | -8% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 414 ms (393–427) | 458 ms (420–484) | +11% noise |
| wt-3 | Logged lock holds, total | 3.0 s (2.6–3.2) | 3.0 s (2.8–3.1) | -1% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s | 0.4 s (0.4–0.5) | +4% noise |
| wt-3 | `squeal impact` memory, peak | 148 MiB (146–151) | 137 MiB (131–145) | -8% |
| load-50 | Hook before each tool call (median) | 101 ms (97–102) | 103 ms (101–104) | +2% noise |
| load-50 | Hook before each tool call (slowest 5%) | 155 ms (147–167) | 150 ms (147–151) | -4% noise |
| load-50 | Hook after each batch of tool calls (median) | 134 ms (130–138) | 143 ms (137–152) | +6% noise |
| load-50 | Hook after each batch of tool calls (slowest 5%) | 222 ms (207–231) | 256 ms (214–285) | +15% noise |
| load-50 | Hook before each tool call (slowest 1%) | 180 ms (157–220) | 165 ms (152–185) | -8% noise |
| load-50 | Hook after each batch of tool calls (slowest 1%) | 246 ms (213–280) | 281 ms (261–308) | +14% noise |
| load-50 | Hook write wait for the daemon main thread (longest) | 14 ms (8–21) | 12 ms (11–14) | -14% noise |
| load-50 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| load-50 | Hook at session start (slowest) | 197 ms (186–216) | 204 ms (195–216) | +4% noise |
| load-50 | `squeal status` (slowest 5%) | 264 ms (249–290) | 265 ms (252–283) | +0% noise |
| load-50 | Edit that breaks a test until the agent is told (median) | 1314 ms (1311–1315) | 1332 ms (1291–1370) | +1% noise |
| load-50 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| load-50 | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.4–0.6) | 0.7 % core | +22% |
| load-50 | CPU per edit: daemons with their test runs, plus the store process | 1.7 s | 1.7 s (1.7–1.8) | +3% noise |
| load-50 | Daemon memory, peak | 364 MiB (345–386) | 378 MiB (358–415) | +4% noise |
| load-50 | Daemon with its test runs, memory per worktree, peak | 1062 MiB (1037–1082) | 1032 MiB (1005–1052) | -3% noise |
| load-50 | Store process memory, peak | 147 MiB (141–151) | 145 MiB (144–146) | -1% noise |
| load-50 | Store writes that held the lock over 250 ms | 2 | 2 | +0% noise |
| load-50 | Longest logged lock hold (only holds over 250 ms are logged) | 356 ms (344–376) | 355 ms (322–382) | -0% noise |
| load-50 | Logged lock holds, total | 0.7 s (0.6–0.7) | 0.6 s (0.6–0.7) | -4% noise |
| load-50 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s (0.5–0.6) | 0.5 s (0.4–0.5) | -19% |
| load-50 | `squeal impact` memory, peak | 147 MiB (146–149) | 146 MiB (144–151) | -1% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.689-r1 163 ms ⚠️, ref@0.1.689-r2 159 ms ⚠️, ref@0.1.689-r3 150 ms ⚠️, ref@0.1.692-r1 170 ms ⚠️, ref@0.1.692-r2 158 ms ⚠️, ref@0.1.692-r3 174 ms ⚠️, size-l@0.1.689-r1 150 ms ⚠️, size-l@0.1.689-r2 130 ms ⚠️, size-l@0.1.689-r3 138 ms ⚠️, size-l@0.1.692-r1 132 ms ⚠️, size-l@0.1.692-r2 130 ms ⚠️, size-l@0.1.692-r3 134 ms ⚠️, wt-3@0.1.689-r1 155 ms ⚠️, wt-3@0.1.689-r2 182 ms ⚠️, wt-3@0.1.689-r3 179 ms ⚠️, wt-3@0.1.692-r1 172 ms ⚠️, wt-3@0.1.692-r2 171 ms ⚠️, wt-3@0.1.692-r3 167 ms ⚠️, load-50@0.1.689-r1 152 ms ⚠️, load-50@0.1.689-r2 147 ms ⚠️, load-50@0.1.689-r3 167 ms ⚠️, load-50@0.1.692-r1 151 ms ⚠️, load-50@0.1.692-r2 147 ms ⚠️, load-50@0.1.692-r3 151 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 24 of 24 cells: ref@0.1.689-r1 216 ms ❌, ref@0.1.689-r2 222 ms ❌, ref@0.1.689-r3 184 ms ⚠️, ref@0.1.692-r1 193 ms ⚠️, ref@0.1.692-r2 183 ms ⚠️, ref@0.1.692-r3 191 ms ⚠️, size-l@0.1.689-r1 376 ms ❌, size-l@0.1.689-r2 359 ms ❌, size-l@0.1.689-r3 349 ms ❌, size-l@0.1.692-r1 365 ms ❌, size-l@0.1.692-r2 343 ms ❌, size-l@0.1.692-r3 346 ms ❌, wt-3@0.1.689-r1 237 ms ❌, wt-3@0.1.689-r2 206 ms ❌, wt-3@0.1.689-r3 218 ms ❌, wt-3@0.1.692-r1 210 ms ❌, wt-3@0.1.692-r2 238 ms ❌, wt-3@0.1.692-r3 299 ms ❌, load-50@0.1.689-r1 231 ms ❌, load-50@0.1.689-r2 207 ms ❌, load-50@0.1.689-r3 228 ms ❌, load-50@0.1.692-r1 214 ms ❌, load-50@0.1.692-r2 270 ms ❌, load-50@0.1.692-r3 285 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 7 of 24 cells: size-l@0.1.689-r1 348 ms ⚠️, size-l@0.1.689-r2 325 ms ⚠️, size-l@0.1.692-r1 343 ms ⚠️, size-l@0.1.692-r2 305 ms ⚠️, size-l@0.1.692-r3 312 ms ⚠️, wt-3@0.1.689-r1 305 ms ⚠️, wt-3@0.1.692-r2 316 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 3 of 24 cells: size-l@0.1.689-r1 308 ms ⚠️, size-l@0.1.689-r2 310 ms ⚠️, size-l@0.1.692-r3 300 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 18 of 24 cells: ref@0.1.689-r1 1.39 x ⚠️, ref@0.1.689-r2 1.39 x ⚠️, ref@0.1.689-r3 1.31 x ⚠️, ref@0.1.692-r1 1.35 x ⚠️, ref@0.1.692-r2 1.33 x ⚠️, ref@0.1.692-r3 1.39 x ⚠️, size-l@0.1.689-r1 1.38 x ⚠️, size-l@0.1.689-r2 1.41 x ⚠️, size-l@0.1.689-r3 1.43 x ⚠️, size-l@0.1.692-r1 1.42 x ⚠️, size-l@0.1.692-r2 1.35 x ⚠️, size-l@0.1.692-r3 1.43 x ⚠️, load-50@0.1.689-r1 1.40 x ⚠️, load-50@0.1.689-r2 1.54 x ⚠️, load-50@0.1.689-r3 1.46 x ⚠️, load-50@0.1.692-r1 1.57 x ⚠️, load-50@0.1.692-r2 1.50 x ⚠️, load-50@0.1.692-r3 1.51 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 24 cells: size-l@0.1.689-r1 218 s ⚠️, size-l@0.1.689-r2 234 s ⚠️, size-l@0.1.689-r3 218 s ⚠️, size-l@0.1.692-r1 223 s ⚠️, size-l@0.1.692-r2 221 s ⚠️, size-l@0.1.692-r3 229 s ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 24 of 24 cells: ref@0.1.689-r1 362 MiB ⚠️, ref@0.1.689-r2 397 MiB ⚠️, ref@0.1.689-r3 407 MiB ⚠️, ref@0.1.692-r1 373 MiB ⚠️, ref@0.1.692-r2 442 MiB ⚠️, ref@0.1.692-r3 372 MiB ⚠️, size-l@0.1.689-r1 614 MiB ❌, size-l@0.1.689-r2 562 MiB ⚠️, size-l@0.1.689-r3 614 MiB ❌, size-l@0.1.692-r1 595 MiB ⚠️, size-l@0.1.692-r2 681 MiB ❌, size-l@0.1.692-r3 629 MiB ❌, wt-3@0.1.689-r1 389 MiB ⚠️, wt-3@0.1.689-r2 386 MiB ⚠️, wt-3@0.1.689-r3 363 MiB ⚠️, wt-3@0.1.692-r1 432 MiB ⚠️, wt-3@0.1.692-r2 389 MiB ⚠️, wt-3@0.1.692-r3 424 MiB ⚠️, load-50@0.1.689-r1 361 MiB ⚠️, load-50@0.1.689-r2 386 MiB ⚠️, load-50@0.1.689-r3 345 MiB ⚠️, load-50@0.1.692-r1 362 MiB ⚠️, load-50@0.1.692-r2 415 MiB ⚠️, load-50@0.1.692-r3 358 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 6 of 24 cells: size-l@0.1.689-r1 1363 MiB ⚠️, size-l@0.1.689-r2 1411 MiB ⚠️, size-l@0.1.689-r3 1405 MiB ⚠️, size-l@0.1.692-r1 1347 MiB ⚠️, size-l@0.1.692-r2 1414 MiB ⚠️, size-l@0.1.692-r3 1370 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 24 of 24 cells: ref@0.1.689-r1 2 ⚠️, ref@0.1.689-r2 2 ⚠️, ref@0.1.689-r3 2 ⚠️, ref@0.1.692-r1 2 ⚠️, ref@0.1.692-r2 2 ⚠️, ref@0.1.692-r3 1 ⚠️, size-l@0.1.689-r1 17 ❌, size-l@0.1.689-r2 17 ❌, size-l@0.1.689-r3 17 ❌, size-l@0.1.692-r1 17 ❌, size-l@0.1.692-r2 17 ❌, size-l@0.1.692-r3 17 ❌, wt-3@0.1.689-r1 7 ❌, wt-3@0.1.689-r2 9 ❌, wt-3@0.1.689-r3 9 ❌, wt-3@0.1.692-r1 8 ❌, wt-3@0.1.692-r2 8 ❌, wt-3@0.1.692-r3 7 ❌, load-50@0.1.689-r1 2 ⚠️, load-50@0.1.689-r2 2 ⚠️, load-50@0.1.689-r3 2 ⚠️, load-50@0.1.692-r1 2 ⚠️, load-50@0.1.692-r2 2 ⚠️, load-50@0.1.692-r3 2 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.689-r1: SHA-256 1341→1379 MiB/s, steal 0.0%
- ref@0.1.689-r2: SHA-256 1375→1369 MiB/s, steal 0.0%
- ref@0.1.689-r3: SHA-256 1372→1381 MiB/s, steal 0.0%
- ref@0.1.692-r1: SHA-256 1371→1370 MiB/s, steal 0.0%
- ref@0.1.692-r2: SHA-256 1368→1382 MiB/s, steal 0.0%
- ref@0.1.692-r3: SHA-256 1376→1380 MiB/s, steal 0.0%
- size-l@0.1.689-r1: SHA-256 1367→1377 MiB/s, steal 0.0%
- size-l@0.1.689-r2: SHA-256 1357→1369 MiB/s, steal 0.0%
- size-l@0.1.689-r3: SHA-256 1376→1385 MiB/s, steal 0.0%
- size-l@0.1.692-r1: SHA-256 1373→1334 MiB/s, steal 0.0%
- size-l@0.1.692-r2: SHA-256 1361→1370 MiB/s, steal 0.0%
- size-l@0.1.692-r3: SHA-256 1371→1377 MiB/s, steal 0.0%
- wt-3@0.1.689-r1: SHA-256 1376→1382 MiB/s, steal 0.0%
- wt-3@0.1.689-r2: SHA-256 1367→1381 MiB/s, steal 0.0%
- wt-3@0.1.689-r3: SHA-256 1377→1383 MiB/s, steal 0.0%
- wt-3@0.1.692-r1: SHA-256 1378→1377 MiB/s, steal 0.0%
- wt-3@0.1.692-r2: SHA-256 1371→1376 MiB/s, steal 0.0%
- wt-3@0.1.692-r3: SHA-256 1379→1359 MiB/s, steal 0.0%
- load-50@0.1.689-r1: SHA-256 1373→1383 MiB/s, steal 0.0%
- load-50@0.1.689-r2: SHA-256 1372→1374 MiB/s, steal 0.0%
- load-50@0.1.689-r3: SHA-256 1368→1365 MiB/s, steal 0.0%
- load-50@0.1.692-r1: SHA-256 1373→1375 MiB/s, steal 0.0%
- load-50@0.1.692-r2: SHA-256 1372→1376 MiB/s, steal 0.0%
- load-50@0.1.692-r3: SHA-256 1371→1377 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.689-r1 | ref@0.1.689-r2 | ref@0.1.689-r3 | ref@0.1.692-r1 | ref@0.1.692-r2 | ref@0.1.692-r3 | size-l@0.1.689-r1 | size-l@0.1.689-r2 | size-l@0.1.689-r3 | size-l@0.1.692-r1 | size-l@0.1.692-r2 | size-l@0.1.692-r3 | wt-3@0.1.689-r1 | wt-3@0.1.689-r2 | wt-3@0.1.689-r3 | wt-3@0.1.692-r1 | wt-3@0.1.692-r2 | wt-3@0.1.692-r3 | load-50@0.1.689-r1 | load-50@0.1.689-r2 | load-50@0.1.689-r3 | load-50@0.1.692-r1 | load-50@0.1.692-r2 | load-50@0.1.692-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 99 ms | 101 ms | 98 ms | 103 ms | 106 ms | 102 ms | 105 ms | 93 ms | 102 ms | 99 ms | 102 ms | 102 ms | 99 ms | 100 ms | 102 ms | 99 ms | 101 ms | 102 ms | 97 ms | 102 ms | 102 ms | 101 ms | 104 ms | 104 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 163 ms ⚠️ | 159 ms ⚠️ | 150 ms ⚠️ | 170 ms ⚠️ | 158 ms ⚠️ | 174 ms ⚠️ | 150 ms ⚠️ | 130 ms ⚠️ | 138 ms ⚠️ | 132 ms ⚠️ | 130 ms ⚠️ | 134 ms ⚠️ | 155 ms ⚠️ | 182 ms ⚠️ | 179 ms ⚠️ | 172 ms ⚠️ | 171 ms ⚠️ | 167 ms ⚠️ | 152 ms ⚠️ | 147 ms ⚠️ | 167 ms ⚠️ | 151 ms ⚠️ | 147 ms ⚠️ | 151 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 131 ms | 134 ms | 133 ms | 124 ms | 123 ms | 111 ms | 146 ms | 159 ms | 147 ms | 159 ms | 144 ms | 164 ms | 135 ms | 128 ms | 127 ms | 126 ms | 126 ms | 152 ms | 130 ms | 134 ms | 138 ms | 139 ms | 152 ms | 137 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 216 ms ❌ | 222 ms ❌ | 184 ms ⚠️ | 193 ms ⚠️ | 183 ms ⚠️ | 191 ms ⚠️ | 376 ms ❌ | 359 ms ❌ | 349 ms ❌ | 365 ms ❌ | 343 ms ❌ | 346 ms ❌ | 237 ms ❌ | 206 ms ❌ | 218 ms ❌ | 210 ms ❌ | 238 ms ❌ | 299 ms ❌ | 231 ms ❌ | 207 ms ❌ | 228 ms ❌ | 214 ms ❌ | 270 ms ❌ | 285 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 164 ms | 187 ms | 151 ms | 184 ms | 162 ms | 181 ms | 290 ms | 261 ms | 248 ms | 251 ms | 262 ms | 268 ms | 206 ms | 203 ms | 194 ms | 181 ms | 197 ms | 185 ms | 164 ms | 157 ms | 220 ms | 152 ms | 185 ms | 160 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 164 ms | 194 ms | 151 ms | 187 ms | 163 ms | 183 ms | 325 ms | 294 ms | 276 ms | 281 ms | 295 ms | 301 ms | 242 ms | 206 ms | 208 ms | 184 ms | 213 ms | 192 ms | 167 ms | 159 ms | 234 ms | 152 ms | 194 ms | 162 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 228 ms | 241 ms | 205 ms | 200 ms | 190 ms | 193 ms | 382 ms | 377 ms | 372 ms | 381 ms | 364 ms | 355 ms | 260 ms | 231 ms | 232 ms | 220 ms | 276 ms | 334 ms | 244 ms | 213 ms | 280 ms | 261 ms | 272 ms | 308 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 230 ms | 248 ms | 212 ms | 201 ms | 190 ms | 194 ms | 383 ms | 380 ms | 380 ms | 382 ms | 368 ms | 358 ms | 299 ms | 241 ms | 233 ms | 229 ms | 278 ms | 425 ms | 247 ms | 213 ms | 299 ms | 275 ms | 273 ms | 310 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 14 ms | 43 ms | 24 ms | 16 ms | 16 ms | 4 ms | 54 ms | 19 ms | 54 ms | 19 ms | 42 ms | 22 ms | 17 ms | 43 ms | 15 ms | 63 ms | 26 ms | 109 ms | 21 ms | 13 ms | 8 ms | 11 ms | 14 ms | 11 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 14 ms | 43 ms | 24 ms | 16 ms | 16 ms | 4 ms | 54 ms | 19 ms | 54 ms | 19 ms | 42 ms | 22 ms | 17 ms | 43 ms | 15 ms | 63 ms | 26 ms | 109 ms | 21 ms | 13 ms | 8 ms | 11 ms | 14 ms | 11 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 211 ms ✅ | 189 ms ✅ | 193 ms ✅ | 188 ms ✅ | 172 ms ✅ | 227 ms ✅ | 339 ms ✅ | 349 ms ✅ | 319 ms ✅ | 335 ms ✅ | 358 ms ✅ | 332 ms ✅ | 197 ms ✅ | 198 ms ✅ | 244 ms ✅ | 206 ms ✅ | 199 ms ✅ | 200 ms ✅ | 216 ms ✅ | 186 ms ✅ | 190 ms ✅ | 195 ms ✅ | 202 ms ✅ | 216 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 200 ms ✅ | 199 ms ✅ | 211 ms ✅ | 197 ms ✅ | 178 ms ✅ | 203 ms ✅ | 356 ms ✅ | 385 ms ✅ | 428 ms ✅ | 359 ms ✅ | 430 ms ✅ | 338 ms ✅ | 160 ms ✅ | 234 ms ✅ | 176 ms ✅ | 279 ms ✅ | 212 ms ✅ | 261 ms ✅ | 218 ms ✅ | 251 ms ✅ | 186 ms ✅ | 243 ms ✅ | 204 ms ✅ | 212 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 290 ms ✅ | 251 ms ✅ | 227 ms ✅ | 246 ms ✅ | 249 ms ✅ | 240 ms ✅ | 348 ms ⚠️ | 325 ms ⚠️ | 295 ms ✅ | 343 ms ⚠️ | 305 ms ⚠️ | 312 ms ⚠️ | 305 ms ⚠️ | 287 ms ✅ | 250 ms ✅ | 246 ms ✅ | 316 ms ⚠️ | 290 ms ✅ | 249 ms ✅ | 251 ms ✅ | 290 ms ✅ | 252 ms ✅ | 283 ms ✅ | 259 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 285 ms ✅ | 275 ms ✅ | 240 ms ✅ | 216 ms ✅ | 224 ms ✅ | 219 ms ✅ | 308 ms ⚠️ | 310 ms ⚠️ | 288 ms ✅ | 299 ms ✅ | 293 ms ✅ | 300 ms ⚠️ | 280 ms ✅ | 275 ms ✅ | 259 ms ✅ | 265 ms ✅ | 263 ms ✅ | 284 ms ✅ | 254 ms ✅ | 237 ms ✅ | 221 ms ✅ | 269 ms ✅ | 244 ms ✅ | 266 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 768 ms ✅ | 652 ms ✅ | 678 ms ✅ | 661 ms ✅ | 651 ms ✅ | 623 ms ✅ | 742 ms ✅ | 610 ms ✅ | 607 ms ✅ | 607 ms ✅ | 709 ms ✅ | 681 ms ✅ | 676 ms ✅ | 671 ms ✅ | 691 ms ✅ | 608 ms ✅ | 688 ms ✅ | 1792 ms ✅ | 670 ms ✅ | 751 ms ✅ | 780 ms ✅ | 835 ms ✅ | 743 ms ✅ | 739 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 455 ms ✅ | 409 ms ✅ | 561 ms ✅ | 481 ms ✅ | 483 ms ✅ | 414 ms ✅ | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.39 x ⚠️ | 1.39 x ⚠️ | 1.31 x ⚠️ | 1.35 x ⚠️ | 1.33 x ⚠️ | 1.39 x ⚠️ | 1.38 x ⚠️ | 1.41 x ⚠️ | 1.43 x ⚠️ | 1.42 x ⚠️ | 1.35 x ⚠️ | 1.43 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | 1.40 x ⚠️ | 1.54 x ⚠️ | 1.46 x ⚠️ | 1.57 x ⚠️ | 1.50 x ⚠️ | 1.51 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 67 s | 59 s | 57 s | 58 s | 59 s | 58 s | 234 s | 234 s | 237 s | 236 s | 231 s | 242 s | 58 s | 59 s | 64 s | 59 s | 59 s | 56 s | 81 s | 86 s | 86 s | 89 s | 84 s | 85 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1293 ms ✅ | 1325 ms ✅ | 1288 ms ✅ | 1294 ms ✅ | 1299 ms ✅ | 1258 ms ✅ | 1502 ms ✅ | 1473 ms ✅ | 1485 ms ✅ | 1474 ms ✅ | 1467 ms ✅ | 1477 ms ✅ | 1308 ms ✅ | 1299 ms ✅ | 1292 ms ✅ | 1284 ms ✅ | 1314 ms ✅ | 1339 ms ✅ | 1314 ms ✅ | 1311 ms ✅ | 1315 ms ✅ | 1291 ms ✅ | 1370 ms ✅ | 1335 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1718 ms ✅ | 1671 ms ✅ | 1736 ms ✅ | 1678 ms ✅ | 1722 ms ✅ | 1709 ms ✅ | 2436 ms ✅ | 2473 ms ✅ | 2429 ms ✅ | 2467 ms ✅ | 2439 ms ✅ | 2485 ms ✅ | 1713 ms ✅ | 1668 ms ✅ | 1716 ms ✅ | 1702 ms ✅ | 1708 ms ✅ | 1774 ms ✅ | 1807 ms ✅ | 1764 ms ✅ | 2261 ms ✅ | 2316 ms ✅ | 2283 ms ✅ | 2277 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 5835 ms ✅ | 5803 ms ✅ | 4749 ms ✅ | 5309 ms ✅ | 5741 ms ✅ | 4769 ms ✅ | 6037 ms ✅ | 6073 ms ✅ | 6005 ms ✅ | 6064 ms ✅ | 6018 ms ✅ | 6023 ms ✅ | 5789 ms ✅ | 5774 ms ✅ | 5785 ms ✅ | 5775 ms ✅ | 5809 ms ✅ | 6466 ms ✅ | 6877 ms ✅ | 5844 ms ✅ | 6798 ms ✅ | 6405 ms ✅ | 6356 ms ✅ | 6868 ms ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 57 s ✅ | 54 s ✅ | 52 s ✅ | 55 s ✅ | 51 s ✅ | 52 s ✅ | 218 s ⚠️ | 234 s ⚠️ | 218 s ⚠️ | 223 s ⚠️ | 221 s ⚠️ | 229 s ⚠️ | 163 s ✅ | 167 s ✅ | 158 s ✅ | 169 s ✅ | 168 s ✅ | 173 s ✅ | 86 s ✅ | 98 s ✅ | 84 s ✅ | 83 s ✅ | 129 s ✅ | 162 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.6 % core ✅ | 0.9 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 0.8 % core ✅ | 0.9 % core ✅ | 0.8 % core ✅ | 1.0 % core ✅ | 0.9 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.6 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ | 0.7 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 362 MiB ⚠️ | 397 MiB ⚠️ | 407 MiB ⚠️ | 373 MiB ⚠️ | 442 MiB ⚠️ | 372 MiB ⚠️ | 614 MiB ❌ | 562 MiB ⚠️ | 614 MiB ❌ | 595 MiB ⚠️ | 681 MiB ❌ | 629 MiB ❌ | 389 MiB ⚠️ | 386 MiB ⚠️ | 363 MiB ⚠️ | 432 MiB ⚠️ | 389 MiB ⚠️ | 424 MiB ⚠️ | 361 MiB ⚠️ | 386 MiB ⚠️ | 345 MiB ⚠️ | 362 MiB ⚠️ | 415 MiB ⚠️ | 358 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1040 MiB ✅ | 1044 MiB ✅ | 1069 MiB ✅ | 1073 MiB ✅ | 1037 MiB ✅ | 1056 MiB ✅ | 1363 MiB ⚠️ | 1411 MiB ⚠️ | 1405 MiB ⚠️ | 1347 MiB ⚠️ | 1414 MiB ⚠️ | 1370 MiB ⚠️ | 713 MiB ✅ | 707 MiB ✅ | 689 MiB ✅ | 724 MiB ✅ | 778 MiB ✅ | 726 MiB ✅ | 1082 MiB ✅ | 1067 MiB ✅ | 1037 MiB ✅ | 1037 MiB ✅ | 1052 MiB ✅ | 1005 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.9 s | 1.8 s | 1.8 s | 1.8 s | 1.8 s | 1.7 s | 3.8 s | 4.2 s | 3.8 s | 3.9 s | 3.8 s | 3.8 s | 0.6 s | 0.6 s | 0.5 s | 0.5 s | 0.5 s | 0.6 s | 1.7 s | 1.7 s | 1.7 s | 1.7 s | 1.7 s | 1.8 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.5 s | 1.3 s | 1.3 s | 1.3 s | 1.2 s | 1.3 s | 5.0 s | 5.4 s | 5.0 s | 5.2 s | 5.0 s | 5.3 s | 3.4 s | 3.3 s | 3.2 s | 3.3 s | 3.4 s | 3.5 s | 1.3 s | 1.2 s | 1.4 s | 1.3 s | 1.3 s | 1.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 146 MiB | 147 MiB | 153 MiB | 152 MiB | 152 MiB | 149 MiB | 239 MiB | 233 MiB | 219 MiB | 229 MiB | 198 MiB | 253 MiB | 186 MiB | 192 MiB | 210 MiB | 195 MiB | 192 MiB | 224 MiB | 141 MiB | 151 MiB | 149 MiB | 144 MiB | 145 MiB | 146 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 1 ⚠️ | 17 ❌ | 17 ❌ | 17 ❌ | 17 ❌ | 17 ❌ | 17 ❌ | 7 ❌ | 9 ❌ | 9 ❌ | 8 ❌ | 8 ❌ | 7 ❌ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ | 2 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 18 MiB | 20 MiB | 20 MiB | 20 MiB | 19 MiB | 20 MiB | 56 MiB | 63 MiB | 56 MiB | 63 MiB | 62 MiB | 56 MiB | 39 MiB | 39 MiB | 36 MiB | 40 MiB | 39 MiB | 39 MiB | 18 MiB | 20 MiB | 20 MiB | 18 MiB | 19 MiB | 20 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 28994 | 28994 | 28994 | 28994 | 28994 | 28994 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 1 ms | 0 ms | 3 ms | 0 ms | 0 ms | 0 ms | 0 ms | 3 ms | 2 ms | 1 ms | 1 ms | 3 ms | 69 ms | 75 ms | 65 ms | 83 ms | 31 ms | 78 ms | 0 ms | 3 ms | 1 ms | 2 ms | 1 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.9 s | 2.9 s | 2.7 s | 2.7 s | 2.6 s | 2.6 s | 10 s | 11 s | 11 s | 11 s | 10 s | 10 s | 6.6 s | 6.6 s | 7.2 s | 6.7 s | 7.2 s | 7.4 s | 3.6 s | 3.5 s | 3.5 s | 3.4 s | 3.3 s | 3.4 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.6 s | 0.6 s | 0.4 s | 0.5 s | 0.5 s | 0.4 s | 1.1 s | 1.2 s | 1.0 s | 1.1 s | 1.2 s | 1.0 s | 0.4 s | 0.4 s | 0.4 s | 0.4 s | 0.5 s | 0.5 s | 0.5 s | 0.6 s | 0.6 s | 0.4 s | 0.5 s | 0.5 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 139 MiB | 139 MiB | 145 MiB | 139 MiB | 136 MiB | 145 MiB | 240 MiB | 237 MiB | 230 MiB | 234 MiB | 246 MiB | 244 MiB | 146 MiB | 151 MiB | 147 MiB | 131 MiB | 145 MiB | 134 MiB | 146 MiB | 147 MiB | 149 MiB | 151 MiB | 144 MiB | 144 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 338 ms | 343 ms | 349 ms | 312 ms | 309 ms | 342 ms | 2929 ms | 3144 ms | 2894 ms | 2851 ms | 3023 ms | 3216 ms | 393 ms | 427 ms | 421 ms | 484 ms | 420 ms | 471 ms | 344 ms | 348 ms | 376 ms | 322 ms | 362 ms | 382 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.6 s | 0.3 s | 10 s | 10 s | 10 s | 9.9 s | 10 s | 10 s | 2.6 s | 3.2 s | 3.2 s | 3.1 s | 3.0 s | 2.8 s | 0.6 s | 0.7 s | 0.7 s | 0.6 s | 0.6 s | 0.7 s |
