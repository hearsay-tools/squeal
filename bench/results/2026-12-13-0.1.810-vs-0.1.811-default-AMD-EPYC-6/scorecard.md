# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 1985 MiB/s · 2026-12-13T13:02:52.507Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 78 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 70 | 91 | 98 | 69 | 63 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| store-7g-wt3@0.1.810-r1 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.810-r2 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.810-r3 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-wt3@0.1.811-r1 | 500 | 3 | 0% | 326 | ✅ | 71 | 63 | 75 | 100 | 67 | 50 |
| store-7g-wt3@0.1.811-r2 | 500 | 3 | 0% | 326 | ✅ | 76 | 75 | 88 | 100 | 67 | 50 |
| store-7g-wt3@0.1.811-r3 | 500 | 3 | 0% | 326 | ✅ | 76 | 75 | 88 | 100 | 67 | 50 |
| store-7g-upgrade@0.1.810-r1 | 500 | 3 | 0% | 326 | ✅ | 74 | 63 | 100 | 90 | 67 | 50 |
| store-7g-upgrade@0.1.810-r2 | 500 | 3 | 0% | 326 | ✅ | 69 | 50 | 88 | 90 | 67 | 50 |
| store-7g-upgrade@0.1.810-r3 | 500 | 3 | 0% | 326 | ✅ | 70 | 50 | 75 | 90 | 83 | 50 |
| store-7g-upgrade@0.1.811-r1 | 500 | 3 | 0% | 326 | ✅ | 76 | 63 | 100 | 100 | 67 | 50 |
| store-7g-upgrade@0.1.811-r2 | 500 | 3 | 0% | 326 | ✅ | 78 | 75 | 100 | 100 | 67 | 50 |
| store-7g-upgrade@0.1.811-r3 | 500 | 3 | 0% | 326 | ✅ | 70 | 50 | 75 | 90 | 83 | 50 |
| ff-known@0.1.810-r1 | 500 | 1 | 0% | 0 | ✅ | 86 | 63 | 100 | 100 | 67 | 100 |
| ff-known@0.1.810-r2 | 500 | 1 | 0% | 0 | ✅ | 83 | 88 | 88 | 100 | 67 | 75 |
| ff-known@0.1.810-r3 | 500 | 1 | 0% | 0 | ✅ | 88 | 75 | 100 | 100 | 67 | 100 |
| ff-known@0.1.811-r1 | 500 | 1 | 0% | 0 | ✅ | 88 | 88 | 88 | 100 | 67 | 100 |
| ff-known@0.1.811-r2 | 500 | 1 | 0% | 0 | ✅ | 88 | 88 | 88 | 100 | 67 | 100 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| store-7g-wt3 | 0.1.810 | 3 | ✅ | 78 (78–78) |  |  |  |  |  |  |
| store-7g-wt3 | 0.1.811 | 3 | ✅ | 74 (71–76) | -4 | -4 | -17 | +0 | +0 | +0 |
| store-7g-upgrade | 0.1.810 | 3 | ✅ | 71 (69–74) |  |  |  |  |  |  |
| store-7g-upgrade | 0.1.811 | 3 | ✅ | 75 (70–78) | +4 noise | +8 | +4 | +7 | +0 | +0 |
| ff-known | 0.1.810 | 3 | ✅ | 86 (83–88) |  |  |  |  |  |  |
| ff-known | 0.1.811 | 2 | ✅ | 88 (88–88) | +3 noise | +13 | -8 | +0 | +0 | +8 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| store-7g-wt3 | Hook before each tool call (median) | 52 ms (50–54) | 66 ms (58–77) | +27% |
| store-7g-wt3 | Hook before each tool call (slowest 5%) | 102 ms (92–117) | 138 ms (112–165) | +36% noise |
| store-7g-wt3 | Hook after each batch of tool calls (median) | 72 ms (68–78) | 94 ms (78–116) | +31% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 5%) | 150 ms (121–193) | 216 ms (155–314) | +44% noise |
| store-7g-wt3 | Hook before each tool call (slowest 1%) | 147 ms (125–186) | 207 ms (177–242) | +40% noise |
| store-7g-wt3 | Hook after each batch of tool calls (slowest 1%) | 227 ms (158–347) | 396 ms (252–543) | +75% noise |
| store-7g-wt3 | Hook write wait for the daemon main thread (longest) | 136 ms (5–373) | 35 ms (31–37) | -74% noise |
| store-7g-wt3 | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0 | -100% noise |
| store-7g-wt3 | Hook at session start (slowest) | 127 ms (97–185) | 121 ms (89–150) | -4% noise |
| store-7g-wt3 | `squeal status` (slowest 5%) | 208 ms (188–239) | 359 ms (223–497) | +72% noise |
| store-7g-wt3 | Edit that breaks a test until the agent is told (median) | 1170 ms (1165–1178) | 1218 ms (1196–1239) | +4% |
| store-7g-wt3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g-wt3 | CPU with no edits: the busiest daemon, plus the store process | 1.8 % core (1.3–2.8) | 1.7 % core (1.2–2.2) | -6% noise |
| store-7g-wt3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.3) | 0.4 s (0.3–0.5) | +63% |
| store-7g-wt3 | Daemon memory, peak | 342 MiB (327–365) | 336 MiB (319–362) | -2% noise |
| store-7g-wt3 | Daemon with its test runs, memory per worktree, peak | 671 MiB (649–691) | 652 MiB (635–664) | -3% noise |
| store-7g-wt3 | Store process memory, peak | 190 MiB (188–192) | 172 MiB (140–199) | -10% noise |
| store-7g-wt3 | Store writes that held the lock over 250 ms | 7 (6–8) | 6.7 (6–8) | -5% noise |
| store-7g-wt3 | Longest logged lock hold (only holds over 250 ms are logged) | 662 ms (579–716) | 628 ms (571–694) | -5% noise |
| store-7g-wt3 | Logged lock holds, total | 3.6 s (3.3–4.1) | 3.6 s (3.2–4.1) | -1% noise |
| store-7g-wt3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.3 s (0.2–0.5) | +53% noise |
| store-7g-wt3 | `squeal impact` memory, peak | 124 MiB (101–139) | 161 MiB (127–222) | +30% noise |
| store-7g-upgrade | Hook before each tool call (median) | 83 ms (65–99) | 76 ms (57–114) | -9% noise |
| store-7g-upgrade | Hook before each tool call (slowest 5%) | 198 ms (128–254) | 207 ms (154–269) | +4% noise |
| store-7g-upgrade | Hook after each batch of tool calls (median) | 126 ms (94–157) | 102 ms (78–144) | -19% noise |
| store-7g-upgrade | Hook after each batch of tool calls (slowest 5%) | 336 ms (321–354) | 268 ms (179–355) | -20% noise |
| store-7g-upgrade | Hook before each tool call (slowest 1%) | 283 ms (175–431) | 617 ms (522–755) | +118% |
| store-7g-upgrade | Hook after each batch of tool calls (slowest 1%) | 562 ms (444–640) | 473 ms (371–594) | -16% noise |
| store-7g-upgrade | Hook write wait for the daemon main thread (longest) | 504 ms (102–769) | 706 ms (241–1293) | +40% noise |
| store-7g-upgrade | Hook writes that waited over 250 ms for the daemon main thread | 1 (0–2) | 1 (0–2) | +0% noise |
| store-7g-upgrade | Hook at session start (slowest) | 224 ms (185–285) | 256 ms (199–308) | +14% noise |
| store-7g-upgrade | `squeal status` (slowest 5%) | 359 ms (239–451) | 249 ms (174–337) | -30% noise |
| store-7g-upgrade | Edit that breaks a test until the agent is told (median) | 1647 ms (1214–2421) | 1472 ms (1201–2011) | -11% noise |
| store-7g-upgrade | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| store-7g-upgrade | CPU with no edits: the busiest daemon, plus the store process | 2.7 % core (0.7–4.1) | 2.5 % core (1.8–3.2) | -10% noise |
| store-7g-upgrade | CPU per edit: daemons with their test runs, plus the store process | 1.8 s (0.5–2.6) | 2.1 s (2.0–2.3) | +16% noise |
| store-7g-upgrade | Daemon memory, peak | 356 MiB (345–374) | 332 MiB (300–373) | -7% noise |
| store-7g-upgrade | Daemon with its test runs, memory per worktree, peak | 636 MiB (619–648) | 646 MiB (613–665) | +2% noise |
| store-7g-upgrade | Store process memory, peak | 186 MiB (182–189) | 194 MiB (192–196) | +4% |
| store-7g-upgrade | Store writes that held the lock over 250 ms | 15 (13–17) | 21 (16–30) | +45% noise |
| store-7g-upgrade | Longest logged lock hold (only holds over 250 ms are logged) | 2184 ms (1019–2878) | 2127 ms (1474–3280) | -3% noise |
| store-7g-upgrade | Logged lock holds, total | 12 s (10–15) | 15 s (11–18) | +25% noise |
| store-7g-upgrade | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.6 s (0.3–0.9) | 0.8 s (0.5–1.3) | +39% noise |
| store-7g-upgrade | `squeal impact` memory, peak | 200 MiB (142–252) | 226 MiB (208–243) | +13% noise |
| ff-known | Hook before each tool call (median) | 59 ms (55–62) | 53 ms (53–54) | -9% |
| ff-known | Hook before each tool call (slowest 5%) | 97 ms (73–127) | 68 ms (67–70) | -30% |
| ff-known | Hook after each batch of tool calls (median) | 82 ms (78–88) | 69 ms (67–72) | -16% |
| ff-known | Hook after each batch of tool calls (slowest 5%) | 205 ms (129–332) | 112 ms (107–117) | -45% |
| ff-known | Hook before each tool call (slowest 1%) | 116 ms (96–146) | 89 ms (84–93) | -23% |
| ff-known | Hook after each batch of tool calls (slowest 1%) | 318 ms (242–426) | 263 ms (248–278) | -17% noise |
| ff-known | Hook write wait for the daemon main thread (longest) | 6.3 ms (1–10) | 3 ms (2–4) | -53% noise |
| ff-known | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ff-known | Hook at session start (slowest) | 134 ms (102–177) | 127 ms (118–136) | -5% noise |
| ff-known | `squeal status` (slowest 5%) | 175 ms (141–215) | 158 ms (145–171) | -10% noise |
| ff-known | Fast-forward: test files queued 3 s after it | 0 | 0 |  |
| ff-known | Fast-forward: until no test file waits (polled before each later step) | 9.2 s (9.1–9.3) | 9.1 s | -0% noise |
| ff-known | Fast-forward: hook outputs after it that report its files as not run yet | 0 | 0 |  |
| ff-known | Fast-forward: the agent's own edits after it until their verdict (median) | 1519 ms (1489–1546) | 1480 ms (1476–1485) | -3% |
| ff-known | Edit that breaks a test until the agent is told (median) | 1197 ms (1179–1228) | 1179 ms (1174–1183) | -2% noise |
| ff-known | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ff-known | CPU with no edits: the busiest daemon, plus the store process | 0.6 % core (0.5–0.7) | 0.5 % core (0.4–0.6) | -7% noise |
| ff-known | CPU per edit: daemons with their test runs, plus the store process | 0.8 s (0.7–0.9) | 0.6 s | -21% |
| ff-known | Daemon memory, peak | 357 MiB (346–374) | 350 MiB (345–355) | -2% noise |
| ff-known | Daemon with its test runs, memory per worktree, peak | 1430 MiB (1388–1473) | 1379 MiB (1363–1395) | -4% noise |
| ff-known | Store process memory, peak | 159 MiB (151–167) | 164 MiB (163–164) | +3% noise |
| ff-known | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0 | -100% noise |
| ff-known | Longest logged lock hold (only holds over 250 ms are logged) | 289 ms | n/a |  |
| ff-known | Logged lock holds, total | 0.1 s (0–0.3) | 0 s | -100% noise |
| ff-known | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -6% noise |
| ff-known | `squeal impact` memory, peak | 122 MiB (98–142) | 119 MiB (99–139) | -2% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 14 of 17 cells: store-7g-wt3@0.1.810-r1 117 ms ⚠️, store-7g-wt3@0.1.810-r2 92 ms ⚠️, store-7g-wt3@0.1.810-r3 97 ms ⚠️, store-7g-wt3@0.1.811-r1 165 ms ⚠️, store-7g-wt3@0.1.811-r2 139 ms ⚠️, store-7g-wt3@0.1.811-r3 112 ms ⚠️, store-7g-upgrade@0.1.810-r1 128 ms ⚠️, store-7g-upgrade@0.1.810-r2 213 ms ❌, store-7g-upgrade@0.1.810-r3 254 ms ❌, store-7g-upgrade@0.1.811-r1 199 ms ⚠️, store-7g-upgrade@0.1.811-r2 154 ms ⚠️, store-7g-upgrade@0.1.811-r3 269 ms ❌, ff-known@0.1.810-r1 127 ms ⚠️, ff-known@0.1.810-r3 90 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 17 of 17 cells: store-7g-wt3@0.1.810-r1 193 ms ⚠️, store-7g-wt3@0.1.810-r2 121 ms ⚠️, store-7g-wt3@0.1.810-r3 137 ms ⚠️, store-7g-wt3@0.1.811-r1 314 ms ❌, store-7g-wt3@0.1.811-r2 180 ms ⚠️, store-7g-wt3@0.1.811-r3 155 ms ⚠️, store-7g-upgrade@0.1.810-r1 321 ms ❌, store-7g-upgrade@0.1.810-r2 333 ms ❌, store-7g-upgrade@0.1.810-r3 354 ms ❌, store-7g-upgrade@0.1.811-r1 270 ms ❌, store-7g-upgrade@0.1.811-r2 179 ms ⚠️, store-7g-upgrade@0.1.811-r3 355 ms ❌, ff-known@0.1.810-r1 332 ms ❌, ff-known@0.1.810-r2 154 ms ⚠️, ff-known@0.1.810-r3 129 ms ⚠️, ff-known@0.1.811-r1 117 ms ⚠️, ff-known@0.1.811-r2 107 ms ⚠️
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 5 of 17 cells: store-7g-wt3@0.1.811-r1 357 ms ⚠️, store-7g-wt3@0.1.811-r3 497 ms ⚠️, store-7g-upgrade@0.1.810-r2 386 ms ⚠️, store-7g-upgrade@0.1.810-r3 451 ms ⚠️, store-7g-upgrade@0.1.811-r3 337 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 4 of 17 cells: store-7g-wt3@0.1.811-r1 393 ms ⚠️, store-7g-wt3@0.1.811-r2 339 ms ⚠️, store-7g-upgrade@0.1.810-r3 548 ms ⚠️, store-7g-upgrade@0.1.811-r3 310 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 3 of 17 cells: ff-known@0.1.810-r2 1.59 x ⚠️, ff-known@0.1.811-r1 1.34 x ⚠️, ff-known@0.1.811-r2 1.38 x ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 4 of 17 cells: store-7g-upgrade@0.1.810-r1 181 s ⚠️, store-7g-upgrade@0.1.810-r2 192 s ⚠️, store-7g-upgrade@0.1.810-r3 237 s ⚠️, store-7g-upgrade@0.1.811-r3 222 s ⚠️
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 11 of 17 cells: store-7g-wt3@0.1.810-r1 2.8 % core ⚠️, store-7g-wt3@0.1.810-r2 1.3 % core ⚠️, store-7g-wt3@0.1.810-r3 1.3 % core ⚠️, store-7g-wt3@0.1.811-r1 2.2 % core ⚠️, store-7g-wt3@0.1.811-r2 1.7 % core ⚠️, store-7g-wt3@0.1.811-r3 1.2 % core ⚠️, store-7g-upgrade@0.1.810-r1 3.4 % core ⚠️, store-7g-upgrade@0.1.810-r2 4.1 % core ⚠️, store-7g-upgrade@0.1.811-r1 1.8 % core ⚠️, store-7g-upgrade@0.1.811-r2 2.4 % core ⚠️, store-7g-upgrade@0.1.811-r3 3.2 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 16 of 17 cells: store-7g-wt3@0.1.810-r1 333 MiB ⚠️, store-7g-wt3@0.1.810-r2 365 MiB ⚠️, store-7g-wt3@0.1.810-r3 327 MiB ⚠️, store-7g-wt3@0.1.811-r1 362 MiB ⚠️, store-7g-wt3@0.1.811-r2 328 MiB ⚠️, store-7g-wt3@0.1.811-r3 319 MiB ⚠️, store-7g-upgrade@0.1.810-r1 345 MiB ⚠️, store-7g-upgrade@0.1.810-r2 350 MiB ⚠️, store-7g-upgrade@0.1.810-r3 374 MiB ⚠️, store-7g-upgrade@0.1.811-r1 373 MiB ⚠️, store-7g-upgrade@0.1.811-r2 322 MiB ⚠️, ff-known@0.1.810-r1 374 MiB ⚠️, ff-known@0.1.810-r2 352 MiB ⚠️, ff-known@0.1.810-r3 346 MiB ⚠️, ff-known@0.1.811-r1 355 MiB ⚠️, ff-known@0.1.811-r2 345 MiB ⚠️
- **Resources · Daemon with its test runs, memory per worktree, peak** (healthy ≤ 1200 MiB): 5 of 17 cells: ff-known@0.1.810-r1 1473 MiB ⚠️, ff-known@0.1.810-r2 1430 MiB ⚠️, ff-known@0.1.810-r3 1388 MiB ⚠️, ff-known@0.1.811-r1 1395 MiB ⚠️, ff-known@0.1.811-r2 1363 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 13 of 17 cells: store-7g-wt3@0.1.810-r1 8 ❌, store-7g-wt3@0.1.810-r2 6 ❌, store-7g-wt3@0.1.810-r3 7 ❌, store-7g-wt3@0.1.811-r1 8 ❌, store-7g-wt3@0.1.811-r2 6 ❌, store-7g-wt3@0.1.811-r3 6 ❌, store-7g-upgrade@0.1.810-r1 17 ❌, store-7g-upgrade@0.1.810-r2 14 ❌, store-7g-upgrade@0.1.810-r3 13 ❌, store-7g-upgrade@0.1.811-r1 18 ❌, store-7g-upgrade@0.1.811-r2 16 ❌, store-7g-upgrade@0.1.811-r3 30 ❌, ff-known@0.1.810-r2 1 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- store-7g-wt3@0.1.810-r1: SHA-256 1989→1965 MiB/s, steal 0.1%
- store-7g-wt3@0.1.810-r2: SHA-256 2004→1990 MiB/s, steal 0.1%
- store-7g-wt3@0.1.810-r3: SHA-256 1980→2001 MiB/s, steal 0.1%
- store-7g-wt3@0.1.811-r1: SHA-256 2004→1990 MiB/s, steal 0.2%
- store-7g-wt3@0.1.811-r2: SHA-256 1996→1997 MiB/s, steal 0.1%
- store-7g-wt3@0.1.811-r3: SHA-256 2004→1993 MiB/s, steal 0.1%
- store-7g-upgrade@0.1.810-r1: SHA-256 1992→1994 MiB/s, steal 0.2%
- store-7g-upgrade@0.1.810-r2: SHA-256 1993→1997 MiB/s, steal 2.3%
- store-7g-upgrade@0.1.810-r3: SHA-256 1864→1958 MiB/s, steal 10.4%
- store-7g-upgrade@0.1.811-r1: SHA-256 1992→1986 MiB/s, steal 0.4%
- store-7g-upgrade@0.1.811-r2: SHA-256 1997→1968 MiB/s, steal 0.1%
- store-7g-upgrade@0.1.811-r3: SHA-256 1982→1373 MiB/s, steal 0.8%
- ff-known@0.1.810-r1: SHA-256 1988→1991 MiB/s, steal 0.5%
- ff-known@0.1.810-r2: SHA-256 2005→1941 MiB/s, steal 0.4%
- ff-known@0.1.810-r3: SHA-256 1986→1993 MiB/s, steal 0.1%
- ff-known@0.1.811-r1: SHA-256 1993→1990 MiB/s, steal 0.1%
- ff-known@0.1.811-r2: SHA-256 1993→1999 MiB/s, steal 0.1%

## Every metric

| Metric | Healthy | Warn | store-7g-wt3@0.1.810-r1 | store-7g-wt3@0.1.810-r2 | store-7g-wt3@0.1.810-r3 | store-7g-wt3@0.1.811-r1 | store-7g-wt3@0.1.811-r2 | store-7g-wt3@0.1.811-r3 | store-7g-upgrade@0.1.810-r1 | store-7g-upgrade@0.1.810-r2 | store-7g-upgrade@0.1.810-r3 | store-7g-upgrade@0.1.811-r1 | store-7g-upgrade@0.1.811-r2 | store-7g-upgrade@0.1.811-r3 | ff-known@0.1.810-r1 | ff-known@0.1.810-r2 | ff-known@0.1.810-r3 | ff-known@0.1.811-r1 | ff-known@0.1.811-r2 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 54 ms | 50 ms | 51 ms | 77 ms | 62 ms | 58 ms | 65 ms | 87 ms | 99 ms | 57 ms | 57 ms | 114 ms | 62 ms | 55 ms | 59 ms | 54 ms | 53 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 117 ms ⚠️ | 92 ms ⚠️ | 97 ms ⚠️ | 165 ms ⚠️ | 139 ms ⚠️ | 112 ms ⚠️ | 128 ms ⚠️ | 213 ms ❌ | 254 ms ❌ | 199 ms ⚠️ | 154 ms ⚠️ | 269 ms ❌ | 127 ms ⚠️ | 73 ms ✅ | 90 ms ⚠️ | 70 ms ✅ | 67 ms ✅ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 78 ms | 69 ms | 68 ms | 116 ms | 89 ms | 78 ms | 94 ms | 128 ms | 157 ms | 78 ms | 84 ms | 144 ms | 88 ms | 78 ms | 81 ms | 72 ms | 67 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 193 ms ⚠️ | 121 ms ⚠️ | 137 ms ⚠️ | 314 ms ❌ | 180 ms ⚠️ | 155 ms ⚠️ | 321 ms ❌ | 333 ms ❌ | 354 ms ❌ | 270 ms ❌ | 179 ms ⚠️ | 355 ms ❌ | 332 ms ❌ | 154 ms ⚠️ | 129 ms ⚠️ | 117 ms ⚠️ | 107 ms ⚠️ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 186 ms | 125 ms | 132 ms | 242 ms | 177 ms | 200 ms | 175 ms | 244 ms | 431 ms | 522 ms | 572 ms | 755 ms | 146 ms | 96 ms | 104 ms | 84 ms | 93 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 217 ms | 131 ms | 134 ms | 271 ms | 208 ms | 281 ms | 203 ms | 272 ms | 440 ms | 610 ms | 1038 ms | 982 ms | 151 ms | 102 ms | 107 ms | 88 ms | 100 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 347 ms | 176 ms | 158 ms | 394 ms | 252 ms | 543 ms | 603 ms | 444 ms | 640 ms | 594 ms | 371 ms | 453 ms | 426 ms | 285 ms | 242 ms | 278 ms | 248 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 570 ms | 301 ms | 186 ms | 424 ms | 404 ms | 567 ms | 978 ms | 465 ms | 924 ms | 1025 ms | 858 ms | 454 ms | 448 ms | 333 ms | 283 ms | 336 ms | 300 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 373 ms | 5 ms | 29 ms | 37 ms | 37 ms | 31 ms | 769 ms | 102 ms | 642 ms | 241 ms | 1293 ms | 583 ms | 8 ms | 1 ms | 10 ms | 4 ms | 2 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 373 ms | 5 ms | 29 ms | 37 ms | 37 ms | 31 ms | 769 ms | 102 ms | 642 ms | 241 ms | 1293 ms | 583 ms | 8 ms | 1 ms | 10 ms | 4 ms | 2 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 1 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 2 | 0 | 2 | 1 | 0 | 0 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 185 ms ✅ | 99 ms ✅ | 97 ms ✅ | 150 ms ✅ | 126 ms ✅ | 89 ms ✅ | 185 ms ✅ | 202 ms ✅ | 285 ms ✅ | 199 ms ✅ | 259 ms ✅ | 308 ms ✅ | 102 ms ✅ | 177 ms ✅ | 121 ms ✅ | 118 ms ✅ | 136 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 214 ms ✅ | 133 ms ✅ | 259 ms ✅ | 186 ms ✅ | 162 ms ✅ | 140 ms ✅ | 411 ms ✅ | 258 ms ✅ | 411 ms ✅ | 250 ms ✅ | 256 ms ✅ | 871 ms ✅ | 117 ms ✅ | 121 ms ✅ | 107 ms ✅ | 104 ms ✅ | 101 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 188 ms ✅ | 239 ms ✅ | 198 ms ✅ | 357 ms ⚠️ | 223 ms ✅ | 497 ms ⚠️ | 239 ms ✅ | 386 ms ⚠️ | 451 ms ⚠️ | 174 ms ✅ | 238 ms ✅ | 337 ms ⚠️ | 215 ms ✅ | 141 ms ✅ | 168 ms ✅ | 145 ms ✅ | 171 ms ✅ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 197 ms ✅ | 195 ms ✅ | 176 ms ✅ | 393 ms ⚠️ | 339 ms ⚠️ | 288 ms ✅ | 202 ms ✅ | 285 ms ✅ | 548 ms ⚠️ | 227 ms ✅ | 196 ms ✅ | 310 ms ⚠️ | 185 ms ✅ | 170 ms ✅ | 178 ms ✅ | 157 ms ✅ | 146 ms ✅ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 295 ms ✅ | 289 ms ✅ | 239 ms ✅ | 331 ms ✅ | 328 ms ✅ | 307 ms ✅ | 545 ms ✅ | 488 ms ✅ | 609 ms ✅ | 348 ms ✅ | 392 ms ✅ | 491 ms ✅ | 386 ms ✅ | 483 ms ✅ | 397 ms ✅ | 482 ms ✅ | 390 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 289 ms ✅ | 291 ms ✅ | 272 ms ✅ | 308 ms ✅ | 310 ms ✅ | 286 ms ✅ | 464 ms ✅ | 426 ms ✅ | 493 ms ✅ | 353 ms ✅ | 440 ms ✅ | 415 ms ✅ | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 1.03 x ✅ | 1.59 x ⚠️ | 1.18 x ✅ | 1.34 x ⚠️ | 1.38 x ⚠️ |
| Full run with Squeal (`cmd.runAll`) | report |  | 43 s | 42 s | 43 s | 39 s | 44 s | 39 s | 42 s | 43 s | 63 s | 43 s | 39 s | 46 s | 42 s | 54 s | 46 s | 46 s | 46 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1168 ms ✅ | 1165 ms ✅ | 1178 ms ✅ | 1239 ms ✅ | 1220 ms ✅ | 1196 ms ✅ | 1214 ms ✅ | 1307 ms ✅ | 2421 ms ✅ | 1201 ms ✅ | 1204 ms ✅ | 2011 ms ✅ | 1228 ms ✅ | 1183 ms ✅ | 1179 ms ✅ | 1183 ms ✅ | 1174 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1470 ms ✅ | 1465 ms ✅ | 1476 ms ✅ | 1660 ms ✅ | 1549 ms ✅ | 1502 ms ✅ | 1582 ms ✅ | 1662 ms ✅ | 1901 ms ✅ | 1511 ms ✅ | 1514 ms ✅ | 1809 ms ✅ | 1533 ms ✅ | 1520 ms ✅ | 1505 ms ✅ | 1486 ms ✅ | 1475 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4776 ms ✅ | 4591 ms ✅ | 5674 ms ✅ | 7344 ms ✅ | 5576 ms ✅ | 4640 ms ✅ | 5570 ms ✅ | 8040 ms ✅ | 8453 ms ✅ | 6596 ms ✅ | 5099 ms ✅ | 8417 ms ✅ | 1702 ms ✅ | 2112 ms ✅ | 1629 ms ✅ | 1509 ms ✅ | 1496 ms ✅ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Verdicts that disagree with the truth (`session.verdict.wrong`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Hook calls over the 2 s timeout, which Claude Code kills and whose output it drops (`hook.overTimeout`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL notices when this session had broken nothing (`notice.falseAlarm`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Failure notices that name neither the edited file nor a test it broke (`notice.unnamed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for a test the session's break does not reach (`notice.wrongTest`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| FAIL lines for another worktree's break (`notice.wrongSession`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Code-store batches reported failed, by the store process or a daemon (lost writes) (`store.failedBatches`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Cell setup failed: plain Vitest, the full run or the store aging did not succeed, so the cell measured nothing (`cell.setupFailed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward or rebase that git refused, so the cell measured no fast-forward (`ff.gitFailed`) | 0 (gate) |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Scripted sessions that crashed (`session.failed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 124 s ✅ | 134 s ✅ | 112 s ✅ | 168 s ✅ | 125 s ✅ | 145 s ✅ | 181 s ⚠️ | 192 s ⚠️ | 237 s ⚠️ | 176 s ✅ | 175 s ✅ | 222 s ⚠️ | 44 s ✅ | 53 s ✅ | 40 s ✅ | 41 s ✅ | 39 s ✅ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 | 0 | 0 | 0 | 0 |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 9.3 s ✅ | 9.1 s ✅ | 9.1 s ✅ | 9.1 s ✅ | 9.1 s ✅ |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | 1546 ms ✅ | 1523 ms ✅ | 1489 ms ✅ | 1485 ms ✅ | 1476 ms ✅ |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 2.8 % core ⚠️ | 1.3 % core ⚠️ | 1.3 % core ⚠️ | 2.2 % core ⚠️ | 1.7 % core ⚠️ | 1.2 % core ⚠️ | 3.4 % core ⚠️ | 4.1 % core ⚠️ | 0.7 % core ✅ | 1.8 % core ⚠️ | 2.4 % core ⚠️ | 3.2 % core ⚠️ | 0.6 % core ✅ | 0.7 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 333 MiB ⚠️ | 365 MiB ⚠️ | 327 MiB ⚠️ | 362 MiB ⚠️ | 328 MiB ⚠️ | 319 MiB ⚠️ | 345 MiB ⚠️ | 350 MiB ⚠️ | 374 MiB ⚠️ | 373 MiB ⚠️ | 322 MiB ⚠️ | 300 MiB ✅ | 374 MiB ⚠️ | 352 MiB ⚠️ | 346 MiB ⚠️ | 355 MiB ⚠️ | 345 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 691 MiB ✅ | 674 MiB ✅ | 649 MiB ✅ | 664 MiB ✅ | 657 MiB ✅ | 635 MiB ✅ | 648 MiB ✅ | 641 MiB ✅ | 619 MiB ✅ | 660 MiB ✅ | 613 MiB ✅ | 665 MiB ✅ | 1473 MiB ⚠️ | 1430 MiB ⚠️ | 1388 MiB ⚠️ | 1395 MiB ⚠️ | 1363 MiB ⚠️ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.3 s | 0.3 s | 0.2 s | 0.5 s | 0.4 s | 0.3 s | 2.4 s | 2.6 s | 0.5 s | 2.0 s | 2.3 s | 2.1 s | 0.9 s | 0.8 s | 0.7 s | 0.6 s | 0.6 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.9 s | 1.9 s | 1.9 s | 2.9 s | 2.4 s | 2.4 s | 2.8 s | 3.4 s | 4.0 s | 2.4 s | 2.4 s | 4.1 s | 1.1 s | 0.9 s | 0.7 s | 0.7 s | 0.7 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 192 MiB | 192 MiB | 188 MiB | 199 MiB | 177 MiB | 140 MiB | 187 MiB | 182 MiB | 189 MiB | 193 MiB | 196 MiB | 192 MiB | 158 MiB | 151 MiB | 167 MiB | 164 MiB | 163 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 8 ❌ | 6 ❌ | 7 ❌ | 8 ❌ | 6 ❌ | 6 ❌ | 17 ❌ | 14 ❌ | 13 ❌ | 18 ❌ | 16 ❌ | 30 ❌ | 0 ✅ | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 2287 MiB | 2276 MiB | 2308 MiB | 2307 MiB | 2287 MiB | 2276 MiB | 10388 MiB | 10458 MiB | 10670 MiB | 10371 MiB | 10341 MiB | 10596 MiB | 23 MiB | 24 MiB | 24 MiB | 23 MiB | 24 MiB |
| Result rows in the store (`store.results`) | report |  | 1157870 | 1157702 | 1157926 | 1157870 | 1157814 | 1157534 | 1157590 | 1157030 | 1158038 | 1157338 | 1157422 | 1157310 | 9863 | 9863 | 9863 | 9863 | 9863 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 163000 | 163000 | 163000 | 163000 | 163000 | 163000 | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 163000 | 0 | 0 | 0 | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 45 ms | 39 ms | 13 ms | 60 ms | 57 ms | 5 ms | 54 ms | 50 ms | 81 ms | 88 ms | 59 ms | 237 ms | 0 ms | 0 ms | 1 ms | 0 ms | 0 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 3.2 s | 2.6 s | 4.0 s | 4.0 s | 3.6 s | 3.2 s | 5.4 s | 7.1 s | 8.6 s | 5.1 s | 4.5 s | 12 s | 1.7 s | 1.7 s | 1.2 s | 1.2 s | 1.4 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 26 | 2 | 71 | 3 | 3 | 91 | 2 | 2 | 10 | 2 | 2 | 2 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 2 | 1 | 1 | 1 | 1 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.3 s | 0.2 s | 0.5 s | 0.2 s | 0.3 s | 0.9 s | 0.5 s | 0.3 s | 0.5 s | 0.6 s | 1.3 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 139 MiB | 132 MiB | 101 MiB | 222 MiB | 135 MiB | 127 MiB | 252 MiB | 207 MiB | 142 MiB | 208 MiB | 227 MiB | 243 MiB | 142 MiB | 125 MiB | 98 MiB | 139 MiB | 99 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 716 ms | 690 ms | 579 ms | 619 ms | 571 ms | 694 ms | 1019 ms | 2878 ms | 2656 ms | 3280 ms | 1474 ms | 1627 ms | n/a | 289 ms | n/a | n/a | n/a |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 4.1 s | 3.3 s | 3.5 s | 4.1 s | 3.2 s | 3.5 s | 10 s | 15 s | 11 s | 15 s | 11 s | 18 s | 0 s | 0.3 s | 0 s | 0 s | 0 s |
