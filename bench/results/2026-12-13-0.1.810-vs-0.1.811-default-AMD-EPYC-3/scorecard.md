# Squeal performance scorecard

Squeal 0.1.810 vs 0.1.811 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2396 MiB/s · 2026-12-13T13:02:33.305Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 81 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 70 | 93 | 80 | 89 | 72 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| wt-3@0.1.810-r1 | 500 | 3 | 0% | 0 | ✅ | 92 | 75 | 100 | 100 | 83 | 100 |
| wt-3@0.1.810-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.810-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.811-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.811-r2 | 500 | 3 | 0% | 0 | ✅ | 84 | 63 | 100 | 100 | 83 | 75 |
| wt-3@0.1.811-r3 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-6@0.1.810-r1 | 500 | 6 | 0% | 0 | ✅ | 90 | 75 | 100 | 90 | 83 | 100 |
| wt-6@0.1.810-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.810-r3 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.811-r1 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.811-r2 | 500 | 6 | 0% | 0 | ✅ | 80 | 75 | 100 | 90 | 83 | 50 |
| wt-6@0.1.811-r3 | 500 | 6 | 0% | 0 | ✅ | 83 | 75 | 100 | 90 | 100 | 50 |
| stress@0.1.810-r1 | 500 | 6 | 100% | 0 | ✅ | 84 | 75 | 88 | 60 | 100 | 100 |
| stress@0.1.810-r2 | 500 | 6 | 100% | 0 | ✅ | 67 | 50 | 75 | 50 | 83 | 75 |
| stress@0.1.810-r3 | 500 | 6 | 100% | 0 | ✅ | 61 | 50 | 75 | 30 | 100 | 50 |
| stress@0.1.811-r1 | 500 | 6 | 100% | 0 | ✅ | 68 | 50 | 75 | 40 | 100 | 75 |
| stress@0.1.811-r2 | 500 | 6 | 100% | 0 | ✅ | 82 | 75 | 100 | 60 | 100 | 75 |
| stress@0.1.811-r3 | 500 | 6 | 100% | 0 | ✅ | 72 | 63 | 63 | 60 | 100 | 75 |

## 0.1.810 compared with 0.1.811 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| wt-3 | 0.1.810 | 3 | ✅ | 88 (87–92) |  |  |  |  |  |  |
| wt-3 | 0.1.811 | 3 | ✅ | 88 (84–94) | +0 noise | +0 | +0 | +0 | +0 | +0 |
| wt-6 | 0.1.810 | 3 | ✅ | 83 (80–90) |  |  |  |  |  |  |
| wt-6 | 0.1.811 | 3 | ✅ | 81 (80–83) | -2 noise | +0 | +0 | +0 | +6 | -17 |
| stress | 0.1.810 | 3 | ✅ | 71 (61–84) |  |  |  |  |  |  |
| stress | 0.1.811 | 3 | ✅ | 74 (68–82) | +3 noise | +4 | +0 | +7 | +6 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.810 | 0.1.811 | Δ% |
|---|---|---:|---:|---:|
| wt-3 | Hook before each tool call (median) | 56 ms (48–62) | 58 ms (42–78) | +3% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 99 ms (81–108) | 113 ms (74–143) | +15% noise |
| wt-3 | Hook after each batch of tool calls (median) | 74 ms (63–83) | 81 ms (56–104) | +9% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 146 ms (106–168) | 154 ms (90–212) | +6% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 129 ms (109–147) | 143 ms (82–178) | +11% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 183 ms (130–220) | 193 ms (115–260) | +6% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 21 ms (13–27) | 15 ms (3–30) | -30% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 121 ms (95–150) | 127 ms (81–200) | +5% noise |
| wt-3 | `squeal status` (slowest 5%) | 180 ms (156–200) | 197 ms (133–273) | +10% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1174 ms (1155–1186) | 1191 ms (1139–1263) | +1% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.4 % core (0.3–0.6) | -13% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.2–0.3) | 0.3 s (0.2–0.4) | +17% noise |
| wt-3 | Daemon memory, peak | 333 MiB (319–342) | 367 MiB (350–378) | +10% |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 645 MiB (612–688) | 671 MiB (651–708) | +4% noise |
| wt-3 | Store process memory, peak | 196 MiB (195–197) | 193 MiB (190–196) | -2% noise |
| wt-3 | Store writes that held the lock over 250 ms | 1.3 (0–2) | 2 (0–3) | +50% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 291 ms (277–305) | 276 ms (270–282) | -5% noise |
| wt-3 | Logged lock holds, total | 0.4 s (0–0.6) | 0.5 s (0–0.8) | +43% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s (0.2–0.4) | +26% noise |
| wt-3 | `squeal impact` memory, peak | 125 MiB (88–144) | 120 MiB (103–131) | -4% noise |
| wt-6 | Hook before each tool call (median) | 52 ms (49–57) | 51 ms (43–55) | -2% noise |
| wt-6 | Hook before each tool call (slowest 5%) | 99 ms (94–107) | 97 ms (85–110) | -2% noise |
| wt-6 | Hook after each batch of tool calls (median) | 71 ms (65–79) | 69 ms (58–75) | -2% noise |
| wt-6 | Hook after each batch of tool calls (slowest 5%) | 137 ms (120–159) | 120 ms (106–127) | -12% noise |
| wt-6 | Hook before each tool call (slowest 1%) | 135 ms (109–155) | 114 ms (92–135) | -15% noise |
| wt-6 | Hook after each batch of tool calls (slowest 1%) | 185 ms (152–237) | 151 ms (126–167) | -18% noise |
| wt-6 | Hook write wait for the daemon main thread (longest) | 14 ms (5–19) | 26 ms (5–64) | +83% noise |
| wt-6 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-6 | Hook at session start (slowest) | 140 ms (85–199) | 101 ms (90–124) | -28% noise |
| wt-6 | `squeal status` (slowest 5%) | 183 ms (160–226) | 171 ms (149–191) | -7% noise |
| wt-6 | Edit that breaks a test until the agent is told (median) | 1167 ms (1163–1173) | 1162 ms (1131–1184) | -0% noise |
| wt-6 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-6 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.3–0.4) | 0.4 % core (0.3–0.4) | +0% noise |
| wt-6 | CPU per edit: daemons with their test runs, plus the store process | 0.2 s (0.1–0.3) | 0.2 s (0.2–0.4) | +18% noise |
| wt-6 | Daemon memory, peak | 356 MiB (324–394) | 323 MiB (297–363) | -9% noise |
| wt-6 | Daemon with its test runs, memory per worktree, peak | 580 MiB (563–589) | 592 MiB (581–611) | +2% noise |
| wt-6 | Store process memory, peak | 231 MiB (216–248) | 278 MiB (259–293) | +21% |
| wt-6 | Store writes that held the lock over 250 ms | 5.3 (0–10) | 6 (4–7) | +13% noise |
| wt-6 | Longest logged lock hold (only holds over 250 ms are logged) | 313 ms (310–315) | 316 ms (279–385) | +1% noise |
| wt-6 | Logged lock holds, total | 1.5 s (0–2.8) | 1.8 s (1.1–2.3) | +19% noise |
| wt-6 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s | 0.3 s (0.2–0.4) | +61% noise |
| wt-6 | `squeal impact` memory, peak | 121 MiB (107–150) | 141 MiB (137–145) | +17% noise |
| stress | Hook before each tool call (median) | 121 ms (90–160) | 107 ms (93–129) | -11% noise |
| stress | Hook before each tool call (slowest 5%) | 223 ms (157–308) | 204 ms (163–269) | -8% noise |
| stress | Hook after each batch of tool calls (median) | 152 ms (114–199) | 133 ms (114–163) | -13% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 282 ms (187–420) | 243 ms (190–321) | -14% noise |
| stress | Hook before each tool call (slowest 1%) | 279 ms (172–407) | 242 ms (181–345) | -14% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 367 ms (249–556) | 326 ms (236–394) | -11% noise |
| stress | Hook write wait for the daemon main thread (longest) | 198 ms (77–305) | 93 ms (11–218) | -53% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 0.3 (0–1) | 0 | -100% noise |
| stress | Hook at session start (slowest) | 255 ms (162–350) | 220 ms (186–287) | -14% noise |
| stress | `squeal status` (slowest 5%) | 425 ms (319–600) | 373 ms (281–447) | -12% noise |
| stress | Edit that breaks a test until the agent is told (median) | 4958 ms (3507–7183) | 4009 ms (3521–4925) | -19% noise |
| stress | Edits with a verdict within the 60 s agents wait | 98 % (94–100) | 99 % (98–100) | +2% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.3–0.4) | 0.3 % core (0.2–0.5) | +9% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 1.0 s (0.5–1.8) | 1.3 s (0.7–2.0) | +38% noise |
| stress | Daemon memory, peak | 291 MiB (280–303) | 290 MiB (282–295) | -0% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 617 MiB (600–630) | 639 MiB (628–662) | +4% noise |
| stress | Store process memory, peak | 224 MiB (214–242) | 239 MiB (203–283) | +7% noise |
| stress | Store writes that held the lock over 250 ms | 2.7 (0–5) | 2 (1–3) | -25% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 425 ms (315–535) | 309 ms (266–361) | -27% noise |
| stress | Logged lock holds, total | 0.9 s (0–2.0) | 0.6 s (0.3–1.0) | -33% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s (0.3–0.5) | 0.5 s (0.4–0.5) | +8% noise |
| stress | `squeal impact` memory, peak | 147 MiB (144–149) | 138 MiB (133–144) | -6% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 17 of 18 cells: wt-3@0.1.810-r1 81 ms ⚠️, wt-3@0.1.810-r2 108 ms ⚠️, wt-3@0.1.810-r3 107 ms ⚠️, wt-3@0.1.811-r1 124 ms ⚠️, wt-3@0.1.811-r2 143 ms ⚠️, wt-6@0.1.810-r1 97 ms ⚠️, wt-6@0.1.810-r2 94 ms ⚠️, wt-6@0.1.810-r3 107 ms ⚠️, wt-6@0.1.811-r1 85 ms ⚠️, wt-6@0.1.811-r2 96 ms ⚠️, wt-6@0.1.811-r3 110 ms ⚠️, stress@0.1.810-r1 157 ms ⚠️, stress@0.1.810-r2 204 ms ❌, stress@0.1.810-r3 308 ms ❌, stress@0.1.811-r1 269 ms ❌, stress@0.1.811-r2 163 ms ⚠️, stress@0.1.811-r3 181 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 18 of 18 cells: wt-3@0.1.810-r1 106 ms ⚠️, wt-3@0.1.810-r2 168 ms ⚠️, wt-3@0.1.810-r3 164 ms ⚠️, wt-3@0.1.811-r1 160 ms ⚠️, wt-3@0.1.811-r2 212 ms ❌, wt-3@0.1.811-r3 90 ms ⚠️, wt-6@0.1.810-r1 131 ms ⚠️, wt-6@0.1.810-r2 120 ms ⚠️, wt-6@0.1.810-r3 159 ms ⚠️, wt-6@0.1.811-r1 106 ms ⚠️, wt-6@0.1.811-r2 127 ms ⚠️, wt-6@0.1.811-r3 127 ms ⚠️, stress@0.1.810-r1 187 ms ⚠️, stress@0.1.810-r2 239 ms ❌, stress@0.1.810-r3 420 ms ❌, stress@0.1.811-r1 321 ms ❌, stress@0.1.811-r2 190 ms ⚠️, stress@0.1.811-r3 217 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 5 of 18 cells: stress@0.1.810-r1 319 ms ⚠️, stress@0.1.810-r2 355 ms ⚠️, stress@0.1.810-r3 600 ms ⚠️, stress@0.1.811-r1 447 ms ⚠️, stress@0.1.811-r3 391 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 4 of 18 cells: stress@0.1.810-r2 352 ms ⚠️, stress@0.1.810-r3 504 ms ⚠️, stress@0.1.811-r1 411 ms ⚠️, stress@0.1.811-r3 366 ms ⚠️
- **Commands · `squeal start` in the main worktree** (healthy ≤ 2000 ms): 1 of 18 cells: stress@0.1.811-r3 2441 ms ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 6 of 18 cells: stress@0.1.810-r1 3507 ms ⚠️, stress@0.1.810-r2 4184 ms ⚠️, stress@0.1.810-r3 7183 ms ⚠️, stress@0.1.811-r1 4925 ms ⚠️, stress@0.1.811-r2 3521 ms ⚠️, stress@0.1.811-r3 3581 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 3 of 18 cells: stress@0.1.810-r2 3766 ms ⚠️, stress@0.1.810-r3 4986 ms ⚠️, stress@0.1.811-r1 3886 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 18 cells: stress@0.1.810-r1 19960 ms ⚠️, stress@0.1.810-r2 28025 ms ⚠️, stress@0.1.810-r3 late ❌, stress@0.1.811-r1 35213 ms ❌, stress@0.1.811-r2 22858 ms ⚠️, stress@0.1.811-r3 24870 ms ⚠️
- **Verdicts · Edits with a verdict within the 60 s agents wait** (healthy ≥ 95 %): 1 of 18 cells: stress@0.1.810-r3 94 % ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 12 of 18 cells: wt-6@0.1.810-r1 197 s ⚠️, wt-6@0.1.810-r2 214 s ⚠️, wt-6@0.1.810-r3 240 s ⚠️, wt-6@0.1.811-r1 217 s ⚠️, wt-6@0.1.811-r2 208 s ⚠️, wt-6@0.1.811-r3 245 s ⚠️, stress@0.1.810-r1 late ❌, stress@0.1.810-r2 late ❌, stress@0.1.810-r3 late ❌, stress@0.1.811-r1 late ❌, stress@0.1.811-r2 late ❌, stress@0.1.811-r3 late ❌
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 12 of 18 cells: wt-3@0.1.810-r1 337 MiB ⚠️, wt-3@0.1.810-r2 319 MiB ⚠️, wt-3@0.1.810-r3 342 MiB ⚠️, wt-3@0.1.811-r1 374 MiB ⚠️, wt-3@0.1.811-r2 350 MiB ⚠️, wt-3@0.1.811-r3 378 MiB ⚠️, wt-6@0.1.810-r1 394 MiB ⚠️, wt-6@0.1.810-r2 324 MiB ⚠️, wt-6@0.1.810-r3 351 MiB ⚠️, wt-6@0.1.811-r1 308 MiB ⚠️, wt-6@0.1.811-r2 363 MiB ⚠️, stress@0.1.810-r2 303 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 14 of 18 cells: wt-3@0.1.810-r2 2 ⚠️, wt-3@0.1.810-r3 2 ⚠️, wt-3@0.1.811-r1 3 ⚠️, wt-3@0.1.811-r2 3 ⚠️, wt-6@0.1.810-r2 6 ❌, wt-6@0.1.810-r3 10 ❌, wt-6@0.1.811-r1 7 ❌, wt-6@0.1.811-r2 4 ❌, wt-6@0.1.811-r3 7 ❌, stress@0.1.810-r2 3 ⚠️, stress@0.1.810-r3 5 ❌, stress@0.1.811-r1 1 ⚠️, stress@0.1.811-r2 2 ⚠️, stress@0.1.811-r3 3 ⚠️

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- wt-3@0.1.810-r1: SHA-256 2366→2338 MiB/s, steal 0.1%
- wt-3@0.1.810-r2: SHA-256 2202→2199 MiB/s, steal 1.4%
- wt-3@0.1.810-r3: SHA-256 2198→2368 MiB/s, steal 0.8%
- wt-3@0.1.811-r1: SHA-256 2351→2374 MiB/s, steal 0.8%
- wt-3@0.1.811-r2: SHA-256 2372→2208 MiB/s, steal 2.1%
- wt-3@0.1.811-r3: SHA-256 2371→2419 MiB/s, steal 0.1%
- wt-6@0.1.810-r1: SHA-256 2322→2442 MiB/s, steal 0.1%
- wt-6@0.1.810-r2: SHA-256 2448→2359 MiB/s, steal 0.2%
- wt-6@0.1.810-r3: SHA-256 2293→2342 MiB/s, steal 1.0%
- wt-6@0.1.811-r1: SHA-256 2475→2308 MiB/s, steal 0.1%
- wt-6@0.1.811-r2: SHA-256 2413→2343 MiB/s, steal 0.3%
- wt-6@0.1.811-r3: SHA-256 2341→2282 MiB/s, steal 1.2%
- stress@0.1.810-r1: SHA-256 2349→2383 MiB/s, steal 0.0%
- stress@0.1.810-r2: SHA-256 2377→2397 MiB/s, steal 0.4%
- stress@0.1.810-r3: SHA-256 2422→2264 MiB/s, steal 0.8%
- stress@0.1.811-r1: SHA-256 2396→2303 MiB/s, steal 0.1%
- stress@0.1.811-r2: SHA-256 2341→2400 MiB/s, steal 0.0%
- stress@0.1.811-r3: SHA-256 2359→2480 MiB/s, steal 0.3%

## Every metric

| Metric | Healthy | Warn | wt-3@0.1.810-r1 | wt-3@0.1.810-r2 | wt-3@0.1.810-r3 | wt-3@0.1.811-r1 | wt-3@0.1.811-r2 | wt-3@0.1.811-r3 | wt-6@0.1.810-r1 | wt-6@0.1.810-r2 | wt-6@0.1.810-r3 | wt-6@0.1.811-r1 | wt-6@0.1.811-r2 | wt-6@0.1.811-r3 | stress@0.1.810-r1 | stress@0.1.810-r2 | stress@0.1.810-r3 | stress@0.1.811-r1 | stress@0.1.811-r2 | stress@0.1.811-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 48 ms | 62 ms | 57 ms | 53 ms | 78 ms | 42 ms | 51 ms | 49 ms | 57 ms | 43 ms | 55 ms | 55 ms | 90 ms | 111 ms | 160 ms | 129 ms | 93 ms | 99 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 81 ms ⚠️ | 108 ms ⚠️ | 107 ms ⚠️ | 124 ms ⚠️ | 143 ms ⚠️ | 74 ms ✅ | 97 ms ⚠️ | 94 ms ⚠️ | 107 ms ⚠️ | 85 ms ⚠️ | 96 ms ⚠️ | 110 ms ⚠️ | 157 ms ⚠️ | 204 ms ❌ | 308 ms ❌ | 269 ms ❌ | 163 ms ⚠️ | 181 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 63 ms | 83 ms | 77 ms | 82 ms | 104 ms | 56 ms | 68 ms | 65 ms | 79 ms | 58 ms | 75 ms | 75 ms | 114 ms | 144 ms | 199 ms | 163 ms | 114 ms | 121 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 106 ms ⚠️ | 168 ms ⚠️ | 164 ms ⚠️ | 160 ms ⚠️ | 212 ms ❌ | 90 ms ⚠️ | 131 ms ⚠️ | 120 ms ⚠️ | 159 ms ⚠️ | 106 ms ⚠️ | 127 ms ⚠️ | 127 ms ⚠️ | 187 ms ⚠️ | 239 ms ❌ | 420 ms ❌ | 321 ms ❌ | 190 ms ⚠️ | 217 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 109 ms | 130 ms | 147 ms | 169 ms | 178 ms | 82 ms | 140 ms | 109 ms | 155 ms | 92 ms | 116 ms | 135 ms | 172 ms | 259 ms | 407 ms | 345 ms | 181 ms | 199 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 114 ms | 132 ms | 165 ms | 183 ms | 180 ms | 87 ms | 148 ms | 185 ms | 174 ms | 99 ms | 117 ms | 157 ms | 240 ms | 357 ms | 437 ms | 413 ms | 218 ms | 226 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 130 ms | 220 ms | 198 ms | 204 ms | 260 ms | 115 ms | 166 ms | 152 ms | 237 ms | 126 ms | 160 ms | 167 ms | 249 ms | 296 ms | 556 ms | 394 ms | 236 ms | 348 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 144 ms | 262 ms | 216 ms | 274 ms | 284 ms | 116 ms | 178 ms | 185 ms | 274 ms | 138 ms | 183 ms | 189 ms | 396 ms | 374 ms | 681 ms | 563 ms | 324 ms | 475 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 13 ms | 23 ms | 13 ms | 11 ms | 30 ms | 2 ms | 18 ms | 5 ms | 19 ms | 8 ms | 5 ms | 64 ms | 27 ms | 213 ms | 305 ms | 218 ms | 11 ms | 50 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 27 ms | 23 ms | 13 ms | 11 ms | 30 ms | 3 ms | 18 ms | 5 ms | 19 ms | 8 ms | 5 ms | 64 ms | 77 ms | 213 ms | 305 ms | 218 ms | 11 ms | 50 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 0 | 0 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 95 ms ✅ | 120 ms ✅ | 150 ms ✅ | 101 ms ✅ | 200 ms ✅ | 81 ms ✅ | 137 ms ✅ | 85 ms ✅ | 199 ms ✅ | 90 ms ✅ | 91 ms ✅ | 124 ms ✅ | 162 ms ✅ | 253 ms ✅ | 350 ms ✅ | 287 ms ✅ | 186 ms ✅ | 186 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 127 ms ✅ | 172 ms ✅ | 233 ms ✅ | 180 ms ✅ | 183 ms ✅ | 111 ms ✅ | 109 ms ✅ | 110 ms ✅ | 152 ms ✅ | 188 ms ✅ | 104 ms ✅ | 223 ms ✅ | 256 ms ✅ | 325 ms ✅ | 326 ms ✅ | 246 ms ✅ | 266 ms ✅ | 278 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 156 ms ✅ | 200 ms ✅ | 183 ms ✅ | 186 ms ✅ | 273 ms ✅ | 133 ms ✅ | 162 ms ✅ | 160 ms ✅ | 226 ms ✅ | 149 ms ✅ | 191 ms ✅ | 172 ms ✅ | 319 ms ⚠️ | 355 ms ⚠️ | 600 ms ⚠️ | 447 ms ⚠️ | 281 ms ✅ | 391 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 153 ms ✅ | 209 ms ✅ | 189 ms ✅ | 205 ms ✅ | 254 ms ✅ | 132 ms ✅ | 173 ms ✅ | 137 ms ✅ | 206 ms ✅ | 137 ms ✅ | 185 ms ✅ | 197 ms ✅ | 281 ms ✅ | 352 ms ⚠️ | 504 ms ⚠️ | 411 ms ⚠️ | 267 ms ✅ | 366 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 362 ms ✅ | 673 ms ✅ | 500 ms ✅ | 364 ms ✅ | 367 ms ✅ | 371 ms ✅ | 394 ms ✅ | 372 ms ✅ | 674 ms ✅ | 298 ms ✅ | 369 ms ✅ | 296 ms ✅ | 813 ms ✅ | 1024 ms ✅ | 444 ms ✅ | 689 ms ✅ | 909 ms ✅ | 2441 ms ⚠️ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | 276 ms ✅ | 386 ms ✅ | 294 ms ✅ | 227 ms ✅ | 303 ms ✅ | 275 ms ✅ | 603 ms ✅ | 323 ms ✅ | 488 ms ✅ | 334 ms ✅ | 408 ms ✅ | 368 ms ✅ | 683 ms ✅ | 491 ms ✅ | 422 ms ✅ | 664 ms ✅ | 680 ms ✅ | 1242 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 40 s | 59 s | 52 s | 40 s | 43 s | 40 s | 43 s | 36 s | 55 s | 36 s | 39 s | 40 s | 288 s | 274 s | 313 s | 230 s | 262 s | 386 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1155 ms ✅ | 1186 ms ✅ | 1182 ms ✅ | 1170 ms ✅ | 1263 ms ✅ | 1139 ms ✅ | 1164 ms ✅ | 1163 ms ✅ | 1173 ms ✅ | 1131 ms ✅ | 1172 ms ✅ | 1184 ms ✅ | 3507 ms ⚠️ | 4184 ms ⚠️ | 7183 ms ⚠️ | 4925 ms ⚠️ | 3521 ms ⚠️ | 3581 ms ⚠️ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1446 ms ✅ | 1573 ms ✅ | 1543 ms ✅ | 1476 ms ✅ | 1632 ms ✅ | 1443 ms ✅ | 1494 ms ✅ | 1468 ms ✅ | 1512 ms ✅ | 1447 ms ✅ | 1487 ms ✅ | 1488 ms ✅ | 2706 ms ✅ | 3766 ms ⚠️ | 4986 ms ⚠️ | 3886 ms ⚠️ | 2685 ms ✅ | 2746 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 4042 ms ✅ | 4594 ms ✅ | 5179 ms ✅ | 5184 ms ✅ | 5679 ms ✅ | 3474 ms ✅ | 4558 ms ✅ | 4626 ms ✅ | 5509 ms ✅ | 4488 ms ✅ | 4546 ms ✅ | 5539 ms ✅ | 19960 ms ⚠️ | 28025 ms ⚠️ | late ❌ | 35213 ms ❌ | 22858 ms ⚠️ | 24870 ms ⚠️ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 94 % ⚠️ | 98 % ✅ | 100 % ✅ | 100 % ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 98 s ✅ | 124 s ✅ | 122 s ✅ | 140 s ✅ | 142 s ✅ | 102 s ✅ | 197 s ⚠️ | 214 s ⚠️ | 240 s ⚠️ | 217 s ⚠️ | 208 s ⚠️ | 245 s ⚠️ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.4 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.4 % core ✅ | 0.3 % core ✅ | 0.5 % core ✅ | 0.2 % core ✅ | 0.3 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 337 MiB ⚠️ | 319 MiB ⚠️ | 342 MiB ⚠️ | 374 MiB ⚠️ | 350 MiB ⚠️ | 378 MiB ⚠️ | 394 MiB ⚠️ | 324 MiB ⚠️ | 351 MiB ⚠️ | 308 MiB ⚠️ | 363 MiB ⚠️ | 297 MiB ✅ | 290 MiB ✅ | 303 MiB ⚠️ | 280 MiB ✅ | 294 MiB ✅ | 295 MiB ✅ | 282 MiB ✅ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 636 MiB ✅ | 688 MiB ✅ | 612 MiB ✅ | 708 MiB ✅ | 651 MiB ✅ | 654 MiB ✅ | 588 MiB ✅ | 589 MiB ✅ | 563 MiB ✅ | 581 MiB ✅ | 585 MiB ✅ | 611 MiB ✅ | 621 MiB ✅ | 600 MiB ✅ | 630 MiB ✅ | 662 MiB ✅ | 628 MiB ✅ | 628 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 0.2 s | 0.3 s | 0.3 s | 0.4 s | 0.4 s | 0.2 s | 0.3 s | 0.2 s | 0.1 s | 0.2 s | 0.4 s | 0.2 s | 0.5 s | 0.6 s | 1.8 s | 1.3 s | 0.7 s | 2.0 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.8 s | 2.2 s | 2.3 s | 2.2 s | 3.2 s | 1.4 s | 2.8 s | 2.7 s | 3.7 s | 2.7 s | 3.0 s | 3.6 s | 2.0 s | 2.8 s | 4.4 s | 3.4 s | 2.2 s | 2.2 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 195 MiB | 197 MiB | 197 MiB | 190 MiB | 193 MiB | 196 MiB | 228 MiB | 248 MiB | 216 MiB | 283 MiB | 259 MiB | 293 MiB | 242 MiB | 217 MiB | 214 MiB | 233 MiB | 283 MiB | 203 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 0 ✅ | 2 ⚠️ | 2 ⚠️ | 3 ⚠️ | 3 ⚠️ | 0 ✅ | 0 ✅ | 6 ❌ | 10 ❌ | 7 ❌ | 4 ❌ | 7 ❌ | 0 ✅ | 3 ⚠️ | 5 ❌ | 1 ⚠️ | 2 ⚠️ | 3 ⚠️ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 37 MiB | 39 MiB | 36 MiB | 38 MiB | 38 MiB | 37 MiB | 65 MiB | 64 MiB | 66 MiB | 67 MiB | 63 MiB | 65 MiB | 45 MiB | 44 MiB | 43 MiB | 44 MiB | 45 MiB | 44 MiB |
| Result rows in the store (`store.results`) | report |  | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 29414 | 29414 | 29414 | 29414 | 29414 | 29414 | 10696 | 9982 | 9814 | 10178 | 10017 | 9982 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 44 ms | 93 ms | 19 ms | 32 ms | 45 ms | 33 ms | 56 ms | 121 ms | 111 ms | 64 ms | 53 ms | 136 ms | 60 ms | 84 ms | 109 ms | 99 ms | 82 ms | 87 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 2.3 s | 3.7 s | 4.7 s | 2.9 s | 4.9 s | 2.2 s | 4.8 s | 4.3 s | 6.2 s | 4.1 s | 5.1 s | 12 s | 5.3 s | 6.9 s | 13 s | 8.9 s | 5.8 s | 7.5 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 1 | 0 | 0 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.2 s | 0.4 s | 0.5 s | 0.5 s | 0.3 s | 0.5 s | 0.5 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 143 MiB | 144 MiB | 88 MiB | 103 MiB | 131 MiB | 126 MiB | 107 MiB | 150 MiB | 107 MiB | 137 MiB | 145 MiB | 142 MiB | 147 MiB | 149 MiB | 144 MiB | 136 MiB | 144 MiB | 133 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | n/a | 277 ms | 305 ms | 270 ms | 282 ms | n/a | n/a | 310 ms | 315 ms | 279 ms | 285 ms | 385 ms | n/a | 315 ms | 535 ms | 266 ms | 300 ms | 361 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0 s | 0.5 s | 0.6 s | 0.8 s | 0.8 s | 0 s | 0 s | 1.6 s | 2.8 s | 1.9 s | 1.1 s | 2.3 s | 0 s | 0.8 s | 2.0 s | 0.3 s | 0.6 s | 1.0 s |
