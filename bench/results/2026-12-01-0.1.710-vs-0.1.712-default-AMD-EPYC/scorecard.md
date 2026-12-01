# Squeal performance scorecard

Squeal 0.1.710 vs 0.1.712 · Node v24.22.1 · Vitest 5.0.3 · Vite 8.4.0 · coverage-v8 5.0.3 · AMD EPYC · 4 vCPU · 7.8 GiB · SHA-256 2375 MiB/s · 2026-12-01T11:35:15.156Z

**Correctness: PASS** (no wrong verdict, missed, false or misaddressed notice, hook over its 2 s timeout or failed session in any cell)

**Overall score: 81 / 100** (mean of the cell scores; a cell is the mean of its 5 areas, each the mean of its metrics: healthy 1, warn 0.5, fail 0)

| Area | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---:|
| All cells | 73 | 88 | 87 | 82 | 74 |

| Cell | Files | Worktrees | Load | Aged rounds | Correct | Score | Hooks | Commands | Verdicts | Resources | Store |
|---|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|
| ref@0.1.710-r1 | 500 | 1 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| ref@0.1.710-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.710-r3 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.712-r1 | 500 | 1 | 0% | 0 | ✅ | 97 | 100 | 100 | 100 | 83 | 100 |
| ref@0.1.712-r2 | 500 | 1 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| ref@0.1.712-r3 | 500 | 1 | 0% | 0 | ✅ | 92 | 88 | 88 | 100 | 83 | 100 |
| wt-3@0.1.710-r1 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.710-r2 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| wt-3@0.1.710-r3 | 500 | 3 | 0% | 0 | ✅ | 94 | 88 | 100 | 100 | 83 | 100 |
| wt-3@0.1.712-r1 | 500 | 3 | 0% | 0 | ✅ | 79 | 63 | 75 | 100 | 83 | 75 |
| wt-3@0.1.712-r2 | 500 | 3 | 0% | 0 | ✅ | 82 | 75 | 100 | 100 | 83 | 50 |
| wt-3@0.1.712-r3 | 500 | 3 | 0% | 0 | ✅ | 87 | 75 | 100 | 100 | 83 | 75 |
| stress@0.1.710-r1 | 500 | 6 | 100% | 0 | ✅ | 66 | 50 | 75 | 70 | 83 | 50 |
| stress@0.1.710-r2 | 500 | 6 | 100% | 0 | ✅ | 62 | 50 | 75 | 50 | 83 | 50 |
| stress@0.1.710-r3 | 500 | 6 | 100% | 0 | ✅ | 68 | 63 | 75 | 70 | 83 | 50 |
| stress@0.1.712-r1 | 500 | 6 | 100% | 0 | ✅ | 68 | 63 | 75 | 70 | 83 | 50 |
| stress@0.1.712-r2 | 500 | 6 | 100% | 0 | ✅ | 49 | 50 | 50 | 30 | 67 | 50 |
| stress@0.1.712-r3 | 500 | 6 | 100% | 0 | ✅ | 68 | 63 | 75 | 70 | 83 | 50 |

## 0.1.710 compared with 0.1.712 (same machine, cells alternated)

| Cell | Version | Runs | Correct | Score (range) | Δ | Hooks Δ | Commands Δ | Verdicts Δ | Resources Δ | Store Δ |
|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|
| ref | 0.1.710 | 3 | ✅ | 92 (87–94) |  |  |  |  |  |  |
| ref | 0.1.712 | 3 | ✅ | 94 (92–97) | +3 noise | +8 | -4 | +0 | +0 | +8 |
| wt-3 | 0.1.710 | 3 | ✅ | 89 (87–94) |  |  |  |  |  |  |
| wt-3 | 0.1.712 | 3 | ✅ | 83 (79–87) | -7 noise | -8 | -8 | +0 | +0 | -17 |
| stress | 0.1.710 | 3 | ✅ | 65 (62–68) |  |  |  |  |  |  |
| stress | 0.1.712 | 3 | ✅ | 62 (49–68) | -3 noise | +4 | -8 | -7 | -6 | +0 |

Raw numbers, mean per cell and version with the range across runs (min–max) when repeated. Δ% is against the first version; **noise** marks a change whose range overlaps the first version's.

| Cell | Metric | 0.1.710 | 0.1.712 | Δ% |
|---|---|---:|---:|---:|
| ref | Hook before each tool call (median) | 54 ms (46–67) | 48 ms (41–61) | -10% noise |
| ref | Hook before each tool call (slowest 5%) | 83 ms (76–98) | 67 ms (61–78) | -19% noise |
| ref | Hook after each batch of tool calls (median) | 72 ms (60–93) | 62 ms (53–79) | -13% noise |
| ref | Hook after each batch of tool calls (slowest 5%) | 113 ms (81–162) | 99 ms (79–129) | -13% noise |
| ref | Hook before each tool call (slowest 1%) | 92 ms (81–112) | 80 ms (67–98) | -13% noise |
| ref | Hook after each batch of tool calls (slowest 1%) | 120 ms (88–167) | 112 ms (82–158) | -6% noise |
| ref | Hook write wait for the daemon main thread (longest) | 2.7 ms (1–6) | 4.3 ms (4–5) | +63% noise |
| ref | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| ref | Hook at session start (slowest) | 95 ms (87–103) | 113 ms (92–150) | +19% noise |
| ref | `squeal status` (slowest 5%) | 148 ms (120–191) | 135 ms (114–174) | -9% noise |
| ref | Edit that breaks a test until the agent is told (median) | 1165 ms (1130–1224) | 1146 ms (1130–1178) | -2% noise |
| ref | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| ref | CPU with no edits: the busiest daemon, plus the store process | 0.3 % core (0.2–0.5) | 0.3 % core (0.1–0.6) | -2% noise |
| ref | CPU per edit: daemons with their test runs, plus the store process | 1.2 s (0.9–1.6) | 1.0 s (0.8–1.3) | -16% noise |
| ref | Daemon memory, peak | 407 MiB (377–429) | 416 MiB (376–469) | +2% noise |
| ref | Daemon with its test runs, memory per worktree, peak | 1060 MiB (1034–1078) | 1067 MiB (1053–1080) | +1% noise |
| ref | Store process memory, peak | 158 MiB (149–168) | 156 MiB (147–167) | -1% noise |
| ref | Store writes that held the lock over 250 ms | 0.3 (0–1) | 0 | -100% noise |
| ref | Longest logged lock hold (only holds over 250 ms are logged) | 291 ms | n/a |  |
| ref | Logged lock holds, total | 0.1 s (0–0.3) | 0 s | -100% noise |
| ref | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.3 s (0.2–0.4) | 0.2 s (0.2–0.3) | -23% noise |
| ref | `squeal impact` memory, peak | 139 MiB (131–150) | 128 MiB (116–137) | -8% noise |
| wt-3 | Hook before each tool call (median) | 49 ms (46–53) | 70 ms (46–90) | +42% noise |
| wt-3 | Hook before each tool call (slowest 5%) | 89 ms (76–102) | 127 ms (85–176) | +42% noise |
| wt-3 | Hook after each batch of tool calls (median) | 67 ms (62–75) | 100 ms (65–134) | +49% noise |
| wt-3 | Hook after each batch of tool calls (slowest 5%) | 105 ms (93–119) | 193 ms (102–289) | +84% noise |
| wt-3 | Hook before each tool call (slowest 1%) | 108 ms (90–133) | 141 ms (102–190) | +31% noise |
| wt-3 | Hook after each batch of tool calls (slowest 1%) | 133 ms (122–152) | 235 ms (120–371) | +77% noise |
| wt-3 | Hook write wait for the daemon main thread (longest) | 17 ms (8–25) | 28 ms (7–57) | +60% noise |
| wt-3 | Hook writes that waited over 250 ms for the daemon main thread | 0 | 0 |  |
| wt-3 | Hook at session start (slowest) | 95 ms (86–99) | 114 ms (88–142) | +20% noise |
| wt-3 | `squeal status` (slowest 5%) | 152 ms (134–187) | 227 ms (148–324) | +50% noise |
| wt-3 | Edit that breaks a test until the agent is told (median) | 1149 ms (1138–1159) | 1265 ms (1141–1398) | +10% noise |
| wt-3 | Edits with a verdict within the 60 s agents wait | 100 % | 100 % | +0% noise |
| wt-3 | CPU with no edits: the busiest daemon, plus the store process | 0.4 % core (0.4–0.5) | 0.6 % core (0.5–0.6) | +32% noise |
| wt-3 | CPU per edit: daemons with their test runs, plus the store process | 0.3 s (0.3–0.4) | 0.4 s (0.3–0.5) | +29% noise |
| wt-3 | Daemon memory, peak | 434 MiB (388–459) | 407 MiB (388–425) | -6% noise |
| wt-3 | Daemon with its test runs, memory per worktree, peak | 715 MiB (684–743) | 730 MiB (725–734) | +2% noise |
| wt-3 | Store process memory, peak | 202 MiB (192–210) | 201 MiB (194–206) | -0% noise |
| wt-3 | Store writes that held the lock over 250 ms | 1.3 (0–3) | 3 (2–4) | +125% noise |
| wt-3 | Longest logged lock hold (only holds over 250 ms are logged) | 301 ms (253–349) | 309 ms (256–388) | +3% noise |
| wt-3 | Logged lock holds, total | 0.4 s (0–0.9) | 0.8 s (0.6–1.2) | +112% noise |
| wt-3 | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.2 s (0.2–0.3) | 0.2 s | -7% noise |
| wt-3 | `squeal impact` memory, peak | 140 MiB (134–145) | 128 MiB (95–150) | -8% noise |
| stress | Hook before each tool call (median) | 127 ms (109–146) | 163 ms (96–296) | +28% noise |
| stress | Hook before each tool call (slowest 5%) | 227 ms (181–252) | 288 ms (161–539) | +27% noise |
| stress | Hook after each batch of tool calls (median) | 167 ms (146–193) | 223 ms (124–419) | +33% noise |
| stress | Hook after each batch of tool calls (slowest 5%) | 307 ms (258–369) | 384 ms (213–714) | +25% noise |
| stress | Hook before each tool call (slowest 1%) | 294 ms (206–352) | 356 ms (193–668) | +21% noise |
| stress | Hook after each batch of tool calls (slowest 1%) | 400 ms (300–498) | 526 ms (246–999) | +32% noise |
| stress | Hook write wait for the daemon main thread (longest) | 169 ms (26–430) | 372 ms (42–897) | +120% noise |
| stress | Hook writes that waited over 250 ms for the daemon main thread | 0.7 (0–2) | 2 (0–6) | +200% noise |
| stress | Hook at session start (slowest) | 269 ms (204–370) | 301 ms (192–477) | +12% noise |
| stress | `squeal status` (slowest 5%) | 423 ms (366–520) | 607 ms (323–1165) | +43% noise |
| stress | Edit that breaks a test until the agent is told (median) | 3092 ms (2604–4038) | 4627 ms (2431–9003) | +50% noise |
| stress | Edits with a verdict within the 60 s agents wait | 100 % | 97 % (90–100) | -3% noise |
| stress | CPU with no edits: the busiest daemon, plus the store process | 0.5 % core (0.4–0.5) | 0.6 % core (0.2–1.3) | +37% noise |
| stress | CPU per edit: daemons with their test runs, plus the store process | 1.1 s (0.9–1.2) | 2.2 s (0.5–5.1) | +100% noise |
| stress | Daemon memory, peak | 345 MiB (339–349) | 337 MiB (314–358) | -2% noise |
| stress | Daemon with its test runs, memory per worktree, peak | 741 MiB (719–761) | 702 MiB (681–721) | -5% noise |
| stress | Store process memory, peak | 217 MiB (214–219) | 242 MiB (230–264) | +11% |
| stress | Store writes that held the lock over 250 ms | 5 (4–6) | 8.3 (5–15) | +67% noise |
| stress | Longest logged lock hold (only holds over 250 ms are logged) | 387 ms (353–429) | 567 ms (359–965) | +46% noise |
| stress | Logged lock holds, total | 1.7 s (1.2–2.3) | 3.5 s (1.5–7.4) | +106% noise |
| stress | `squeal impact` (store history read, no daemon; read module lists before 0.1.591) | 0.4 s | 0.6 s (0.4–0.9) | +54% noise |
| stress | `squeal impact` memory, peak | 133 MiB (131–137) | 132 MiB (128–138) | -1% noise |

## What is not healthy

- **Hooks · Hook before each tool call (slowest 5%)** (healthy ≤ 80 ms): 12 of 18 cells: ref@0.1.710-r1 98 ms ⚠️, wt-3@0.1.710-r1 102 ms ⚠️, wt-3@0.1.710-r2 91 ms ⚠️, wt-3@0.1.712-r1 176 ms ⚠️, wt-3@0.1.712-r2 119 ms ⚠️, wt-3@0.1.712-r3 85 ms ⚠️, stress@0.1.710-r1 252 ms ❌, stress@0.1.710-r2 248 ms ❌, stress@0.1.710-r3 181 ms ⚠️, stress@0.1.712-r1 161 ms ⚠️, stress@0.1.712-r2 539 ms ❌, stress@0.1.712-r3 164 ms ⚠️
- **Hooks · Hook after each batch of tool calls (slowest 5%)** (healthy ≤ 80 ms): 17 of 18 cells: ref@0.1.710-r1 162 ms ⚠️, ref@0.1.710-r2 81 ms ⚠️, ref@0.1.710-r3 95 ms ⚠️, ref@0.1.712-r2 88 ms ⚠️, ref@0.1.712-r3 129 ms ⚠️, wt-3@0.1.710-r1 119 ms ⚠️, wt-3@0.1.710-r2 102 ms ⚠️, wt-3@0.1.710-r3 93 ms ⚠️, wt-3@0.1.712-r1 289 ms ❌, wt-3@0.1.712-r2 189 ms ⚠️, wt-3@0.1.712-r3 102 ms ⚠️, stress@0.1.710-r1 295 ms ❌, stress@0.1.710-r2 369 ms ❌, stress@0.1.710-r3 258 ms ❌, stress@0.1.712-r1 225 ms ❌, stress@0.1.712-r2 714 ms ❌, stress@0.1.712-r3 213 ms ❌
- **Commands · `squeal status` (slowest 5%)** (healthy ≤ 300 ms): 7 of 18 cells: wt-3@0.1.712-r1 324 ms ⚠️, stress@0.1.710-r1 385 ms ⚠️, stress@0.1.710-r2 520 ms ⚠️, stress@0.1.710-r3 366 ms ⚠️, stress@0.1.712-r1 323 ms ⚠️, stress@0.1.712-r2 1165 ms ❌, stress@0.1.712-r3 332 ms ⚠️
- **Commands · `squeal status --json` (slowest 5%)** (healthy ≤ 300 ms): 7 of 18 cells: wt-3@0.1.712-r1 307 ms ⚠️, stress@0.1.710-r1 440 ms ⚠️, stress@0.1.710-r2 622 ms ⚠️, stress@0.1.710-r3 331 ms ⚠️, stress@0.1.712-r1 304 ms ⚠️, stress@0.1.712-r2 1040 ms ❌, stress@0.1.712-r3 327 ms ⚠️
- **Commands · Full run with Squeal, as a multiple of plain Vitest** (healthy ≤ 1.3 x): 1 of 18 cells: ref@0.1.712-r3 1.31 x ⚠️
- **Verdicts · Edit that breaks a test until the agent is told (median)** (healthy ≤ 3000 ms): 2 of 18 cells: stress@0.1.710-r2 4038 ms ⚠️, stress@0.1.712-r2 9003 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (median)** (healthy ≤ 3000 ms): 2 of 18 cells: stress@0.1.710-r2 4013 ms ⚠️, stress@0.1.712-r2 7517 ms ⚠️
- **Verdicts · Edit until `status --wait` gives a verdict (slowest 5%)** (healthy ≤ 10000 ms): 6 of 18 cells: stress@0.1.710-r1 23097 ms ⚠️, stress@0.1.710-r2 25502 ms ⚠️, stress@0.1.710-r3 21016 ms ⚠️, stress@0.1.712-r1 14856 ms ⚠️, stress@0.1.712-r2 late ❌, stress@0.1.712-r3 17870 ms ⚠️
- **Verdicts · Edits with a verdict within the 60 s agents wait** (healthy ≥ 95 %): 1 of 18 cells: stress@0.1.712-r2 90 % ⚠️
- **Verdicts · Edit every test imports until the whole suite is current** (healthy ≤ 180 s): 6 of 18 cells: stress@0.1.710-r1 late ❌, stress@0.1.710-r2 late ❌, stress@0.1.710-r3 late ❌, stress@0.1.712-r1 late ❌, stress@0.1.712-r2 late ❌, stress@0.1.712-r3 late ❌
- **Resources · CPU with no edits: the busiest daemon, plus the store process** (healthy ≤ 1 % core): 1 of 18 cells: stress@0.1.712-r2 1.3 % core ⚠️
- **Resources · Daemon memory, peak** (healthy ≤ 300 MiB): 18 of 18 cells: ref@0.1.710-r1 414 MiB ⚠️, ref@0.1.710-r2 429 MiB ⚠️, ref@0.1.710-r3 377 MiB ⚠️, ref@0.1.712-r1 404 MiB ⚠️, ref@0.1.712-r2 376 MiB ⚠️, ref@0.1.712-r3 469 MiB ⚠️, wt-3@0.1.710-r1 388 MiB ⚠️, wt-3@0.1.710-r2 456 MiB ⚠️, wt-3@0.1.710-r3 459 MiB ⚠️, wt-3@0.1.712-r1 425 MiB ⚠️, wt-3@0.1.712-r2 388 MiB ⚠️, wt-3@0.1.712-r3 408 MiB ⚠️, stress@0.1.710-r1 347 MiB ⚠️, stress@0.1.710-r2 349 MiB ⚠️, stress@0.1.710-r3 339 MiB ⚠️, stress@0.1.712-r1 339 MiB ⚠️, stress@0.1.712-r2 314 MiB ⚠️, stress@0.1.712-r3 358 MiB ⚠️
- **Store · Store writes that held the lock over 250 ms** (healthy ≤ 0): 12 of 18 cells: ref@0.1.710-r1 1 ⚠️, wt-3@0.1.710-r1 3 ⚠️, wt-3@0.1.710-r2 1 ⚠️, wt-3@0.1.712-r1 3 ⚠️, wt-3@0.1.712-r2 4 ❌, wt-3@0.1.712-r3 2 ⚠️, stress@0.1.710-r1 6 ❌, stress@0.1.710-r2 5 ❌, stress@0.1.710-r3 4 ❌, stress@0.1.712-r1 5 ❌, stress@0.1.712-r2 15 ❌, stress@0.1.712-r3 5 ❌

## Before the idle minute

Every cell's baselines and store process settled before its idle minute.

## Machine speed per cell

Single-thread SHA-256 before→after the cell, and the CPU time the hypervisor took (steal) during it.

- ref@0.1.710-r1: SHA-256 2280→2308 MiB/s, steal 0.4%
- ref@0.1.710-r2: SHA-256 2401→2440 MiB/s, steal 0.1%
- ref@0.1.710-r3: SHA-256 2433→2528 MiB/s, steal 0.0%
- ref@0.1.712-r1: SHA-256 2326→2607 MiB/s, steal 0.0%
- ref@0.1.712-r2: SHA-256 2598→2400 MiB/s, steal 0.0%
- ref@0.1.712-r3: SHA-256 2486→2425 MiB/s, steal 0.1%
- wt-3@0.1.710-r1: SHA-256 2346→2345 MiB/s, steal 0.1%
- wt-3@0.1.710-r2: SHA-256 2405→2354 MiB/s, steal 0.1%
- wt-3@0.1.710-r3: SHA-256 2396→2381 MiB/s, steal 0.1%
- wt-3@0.1.712-r1: SHA-256 2464→2335 MiB/s, steal 0.7%
- wt-3@0.1.712-r2: SHA-256 2335→2400 MiB/s, steal 0.4%
- wt-3@0.1.712-r3: SHA-256 2376→2418 MiB/s, steal 0.1%
- stress@0.1.710-r1: SHA-256 2426→2442 MiB/s, steal 0.0%
- stress@0.1.710-r2: SHA-256 2480→2459 MiB/s, steal 0.0%
- stress@0.1.710-r3: SHA-256 2457→2381 MiB/s, steal 0.0%
- stress@0.1.712-r1: SHA-256 2358→2193 MiB/s, steal 0.0%
- stress@0.1.712-r2: SHA-256 2284→2471 MiB/s, steal 0.4%
- stress@0.1.712-r3: SHA-256 2310→2474 MiB/s, steal 0.0%

## Every metric

| Metric | Healthy | Warn | ref@0.1.710-r1 | ref@0.1.710-r2 | ref@0.1.710-r3 | ref@0.1.712-r1 | ref@0.1.712-r2 | ref@0.1.712-r3 | wt-3@0.1.710-r1 | wt-3@0.1.710-r2 | wt-3@0.1.710-r3 | wt-3@0.1.712-r1 | wt-3@0.1.712-r2 | wt-3@0.1.712-r3 | stress@0.1.710-r1 | stress@0.1.710-r2 | stress@0.1.710-r3 | stress@0.1.712-r1 | stress@0.1.712-r2 | stress@0.1.712-r3 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Hooks** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Hook before each tool call (median) (`hook.preToolUse.p50`) | report |  | 67 ms | 48 ms | 46 ms | 42 ms | 41 ms | 61 ms | 53 ms | 48 ms | 46 ms | 90 ms | 73 ms | 46 ms | 126 ms | 146 ms | 109 ms | 97 ms | 296 ms | 96 ms |
| Hook before each tool call (slowest 5%) (`hook.preToolUse.p95`) | ≤ 80 | ≤ 200 | 98 ms ⚠️ | 76 ms ✅ | 76 ms ✅ | 61 ms ✅ | 62 ms ✅ | 78 ms ✅ | 102 ms ⚠️ | 91 ms ⚠️ | 76 ms ✅ | 176 ms ⚠️ | 119 ms ⚠️ | 85 ms ⚠️ | 252 ms ❌ | 248 ms ❌ | 181 ms ⚠️ | 161 ms ⚠️ | 539 ms ❌ | 164 ms ⚠️ |
| Hook after each batch of tool calls (median) (`hook.postToolBatch.p50`) | report |  | 93 ms | 61 ms | 60 ms | 53 ms | 55 ms | 79 ms | 75 ms | 65 ms | 62 ms | 134 ms | 102 ms | 65 ms | 164 ms | 193 ms | 146 ms | 124 ms | 419 ms | 126 ms |
| Hook after each batch of tool calls (slowest 5%) (`hook.postToolBatch.p95`) | ≤ 80 | ≤ 200 | 162 ms ⚠️ | 81 ms ⚠️ | 95 ms ⚠️ | 79 ms ✅ | 88 ms ⚠️ | 129 ms ⚠️ | 119 ms ⚠️ | 102 ms ⚠️ | 93 ms ⚠️ | 289 ms ❌ | 189 ms ⚠️ | 102 ms ⚠️ | 295 ms ❌ | 369 ms ❌ | 258 ms ❌ | 225 ms ❌ | 714 ms ❌ | 213 ms ❌ |
| Hook before each tool call (slowest 1%) (`hook.preToolUse.p99`) | report |  | 112 ms | 81 ms | 84 ms | 75 ms | 67 ms | 98 ms | 133 ms | 99 ms | 90 ms | 190 ms | 133 ms | 102 ms | 324 ms | 352 ms | 206 ms | 193 ms | 668 ms | 207 ms |
| Hook before each tool call (slowest) (`hook.preToolUse.max`) | report |  | 116 ms | 82 ms | 85 ms | 78 ms | 68 ms | 103 ms | 162 ms | 104 ms | 101 ms | 191 ms | 136 ms | 111 ms | 378 ms | 407 ms | 270 ms | 257 ms | 777 ms | 216 ms |
| Hook after each batch of tool calls (slowest 1%) (`hook.postToolBatch.p99`) | report |  | 167 ms | 88 ms | 103 ms | 82 ms | 95 ms | 158 ms | 152 ms | 124 ms | 122 ms | 371 ms | 215 ms | 120 ms | 401 ms | 498 ms | 300 ms | 333 ms | 999 ms | 246 ms |
| Hook after each batch of tool calls (slowest) (`hook.postToolBatch.max`) | report |  | 167 ms | 91 ms | 106 ms | 84 ms | 96 ms | 168 ms | 162 ms | 129 ms | 139 ms | 397 ms | 236 ms | 132 ms | 694 ms | 564 ms | 411 ms | 397 ms | 1404 ms | 256 ms |
| Hook write wait for the daemon main thread (highest per-minute p95) (`hook.writeWait.p95`) | report |  | 6 ms | 1 ms | 1 ms | 4 ms | 4 ms | 5 ms | 19 ms | 8 ms | 25 ms | 57 ms | 7 ms | 19 ms | 430 ms | 51 ms | 26 ms | 178 ms | 897 ms | 42 ms |
| Hook write wait for the daemon main thread (longest) (`hook.writeWait.max`) | report |  | 6 ms | 1 ms | 1 ms | 4 ms | 4 ms | 5 ms | 19 ms | 8 ms | 25 ms | 57 ms | 7 ms | 19 ms | 430 ms | 51 ms | 26 ms | 178 ms | 897 ms | 42 ms |
| Hook writes that waited over 250 ms for the daemon main thread (`hook.longWriteWaits`) | report |  | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 0 | 0 | 0 | 6 | 0 |
| Hook at session start (slowest) (`hook.sessionStart.max`) | ≤ 750 | ≤ 2000 | 96 ms ✅ | 103 ms ✅ | 87 ms ✅ | 98 ms ✅ | 92 ms ✅ | 150 ms ✅ | 99 ms ✅ | 99 ms ✅ | 86 ms ✅ | 142 ms ✅ | 88 ms ✅ | 111 ms ✅ | 233 ms ✅ | 370 ms ✅ | 204 ms ✅ | 233 ms ✅ | 477 ms ✅ | 192 ms ✅ |
| Hook when the agent stops (slowest) (`hook.stop.max`) | ≤ 1500 | ≤ 2000 | 161 ms ✅ | 106 ms ✅ | 112 ms ✅ | 71 ms ✅ | 121 ms ✅ | 112 ms ✅ | 211 ms ✅ | 144 ms ✅ | 146 ms ✅ | 160 ms ✅ | 104 ms ✅ | 446 ms ✅ | 250 ms ✅ | 271 ms ✅ | 237 ms ✅ | 403 ms ✅ | 424 ms ✅ | 205 ms ✅ |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal status` (slowest 5%) (`cmd.status.p95`) | ≤ 300 | ≤ 1000 | 191 ms ✅ | 133 ms ✅ | 120 ms ✅ | 117 ms ✅ | 114 ms ✅ | 174 ms ✅ | 187 ms ✅ | 134 ms ✅ | 134 ms ✅ | 324 ms ⚠️ | 210 ms ✅ | 148 ms ✅ | 385 ms ⚠️ | 520 ms ⚠️ | 366 ms ⚠️ | 323 ms ⚠️ | 1165 ms ❌ | 332 ms ⚠️ |
| `squeal status --json` (slowest 5%) (`cmd.statusJson.p95`) | ≤ 300 | ≤ 1000 | 198 ms ✅ | 122 ms ✅ | 120 ms ✅ | 115 ms ✅ | 112 ms ✅ | 164 ms ✅ | 219 ms ✅ | 132 ms ✅ | 138 ms ✅ | 307 ms ⚠️ | 211 ms ✅ | 138 ms ✅ | 440 ms ⚠️ | 622 ms ⚠️ | 331 ms ⚠️ | 304 ms ⚠️ | 1040 ms ❌ | 327 ms ⚠️ |
| `squeal start` in the main worktree (`cmd.start.main`) | ≤ 2000 | ≤ 5000 | 293 ms ✅ | 427 ms ✅ | 284 ms ✅ | 393 ms ✅ | 277 ms ✅ | 362 ms ✅ | 387 ms ✅ | 403 ms ✅ | 367 ms ✅ | 391 ms ✅ | 464 ms ✅ | 373 ms ✅ | 632 ms ✅ | 700 ms ✅ | 665 ms ✅ | 614 ms ✅ | 1002 ms ✅ | 563 ms ✅ |
| `squeal start` in another worktree on the shared store (`cmd.start.others.max`) | ≤ 2000 | ≤ 5000 | n/a | n/a | n/a | n/a | n/a | n/a | 289 ms ✅ | 307 ms ✅ | 287 ms ✅ | 342 ms ✅ | 303 ms ✅ | 279 ms ✅ | 497 ms ✅ | 784 ms ✅ | 582 ms ✅ | 539 ms ✅ | 1317 ms ✅ | 712 ms ✅ |
| Full run with Squeal, as a multiple of plain Vitest (`cmd.runAll.overhead`) | ≤ 1.3 | ≤ 2 | 1.28 x ✅ | 1.29 x ✅ | 1.22 x ✅ | 1.26 x ✅ | 1.21 x ✅ | 1.31 x ⚠️ | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Full run with Squeal (`cmd.runAll`) | report |  | 39 s | 44 s | 37 s | 43 s | 34 s | 44 s | 43 s | 45 s | 41 s | 43 s | 44 s | 40 s | 183 s | 227 s | 164 s | 189 s | 621 s | 217 s |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit that breaks a test until the agent is told (median) (`session.pushFail.p50`) | ≤ 3000 | ≤ 10000 | 1224 ms ✅ | 1130 ms ✅ | 1142 ms ✅ | 1130 ms ✅ | 1130 ms ✅ | 1178 ms ✅ | 1159 ms ✅ | 1149 ms ✅ | 1138 ms ✅ | 1398 ms ✅ | 1256 ms ✅ | 1141 ms ✅ | 2604 ms ✅ | 4038 ms ⚠️ | 2633 ms ✅ | 2431 ms ✅ | 9003 ms ⚠️ | 2448 ms ✅ |
| **Correctness** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Breaks the agent was never told about (`session.pushFail.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Fixes the agent was never told about (`session.pushRecovery.missed`) | 0 (gate) |  | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| **Verdicts** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Edit until `status --wait` gives a verdict (median) (`session.verdict.p50`) | ≤ 3000 | ≤ 10000 | 1653 ms ✅ | 1486 ms ✅ | 1483 ms ✅ | 1429 ms ✅ | 966 ms ✅ | 1597 ms ✅ | 1507 ms ✅ | 1453 ms ✅ | 1445 ms ✅ | 1732 ms ✅ | 1631 ms ✅ | 1475 ms ✅ | 2888 ms ✅ | 4013 ms ⚠️ | 2764 ms ✅ | 2280 ms ✅ | 7517 ms ⚠️ | 1795 ms ✅ |
| Edit until `status --wait` gives a verdict (slowest 5%) (`session.verdict.p95`) | ≤ 10000 | ≤ 30000 | 5725 ms ✅ | 3502 ms ✅ | 3514 ms ✅ | 3510 ms ✅ | 3452 ms ✅ | 4608 ms ✅ | 4535 ms ✅ | 4062 ms ✅ | 3516 ms ✅ | 6817 ms ✅ | 5670 ms ✅ | 3492 ms ✅ | 23097 ms ⚠️ | 25502 ms ⚠️ | 21016 ms ⚠️ | 14856 ms ⚠️ | late ❌ | 17870 ms ⚠️ |
| Edits with a verdict within the 60 s agents wait (`session.verdict.within60s`) | ≥ 95 | ≥ 80 | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 100 % ✅ | 90 % ⚠️ | 100 % ✅ |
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
| Edit every test imports until the whole suite is current (`session.broad.verdict`) | ≤ 180 | ≤ 300 | 55 s ✅ | 38 s ✅ | 40 s ✅ | 33 s ✅ | 40 s ✅ | 45 s ✅ | 138 s ✅ | 112 s ✅ | 96 s ✅ | 131 s ✅ | 143 s ✅ | 123 s ✅ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ | late ❌ |
| Fast-forward: test files queued 3 s after it (`ff.queued`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward from CI: `squeal import` of the export (`ff.import.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: until no test file waits (polled before each later step) (`ff.drainS`) | ≤ 120 | ≤ 600 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: hook outputs after it that report its files as not run yet (`ff.lateNotices`) | ≤ 0 | ≤ 3 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Fast-forward: the agent's own edits after it until their verdict (median) (`ff.editVerdict.p50`) | ≤ 3000 | ≤ 10000 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| CPU with no edits: the busiest daemon, plus the store process (`res.idleCpu.maxPct`) | ≤ 1 | ≤ 5 | 0.5 % core ✅ | 0.3 % core ✅ | 0.2 % core ✅ | 0.1 % core ✅ | 0.3 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.6 % core ✅ | 0.5 % core ✅ | 0.6 % core ✅ | 0.4 % core ✅ | 0.5 % core ✅ | 0.4 % core ✅ | 0.4 % core ✅ | 1.3 % core ⚠️ | 0.2 % core ✅ |
| Daemon memory, peak (`res.daemonRss.max`) | ≤ 300 | ≤ 600 | 414 MiB ⚠️ | 429 MiB ⚠️ | 377 MiB ⚠️ | 404 MiB ⚠️ | 376 MiB ⚠️ | 469 MiB ⚠️ | 388 MiB ⚠️ | 456 MiB ⚠️ | 459 MiB ⚠️ | 425 MiB ⚠️ | 388 MiB ⚠️ | 408 MiB ⚠️ | 347 MiB ⚠️ | 349 MiB ⚠️ | 339 MiB ⚠️ | 339 MiB ⚠️ | 314 MiB ⚠️ | 358 MiB ⚠️ |
| Daemon with its test runs, memory per worktree, peak (`res.treeRss.max`) | ≤ 1200 | ≤ 2400 | 1078 MiB ✅ | 1034 MiB ✅ | 1069 MiB ✅ | 1080 MiB ✅ | 1053 MiB ✅ | 1068 MiB ✅ | 684 MiB ✅ | 718 MiB ✅ | 743 MiB ✅ | 732 MiB ✅ | 725 MiB ✅ | 734 MiB ✅ | 761 MiB ✅ | 743 MiB ✅ | 719 MiB ✅ | 681 MiB ✅ | 706 MiB ✅ | 721 MiB ✅ |
| CPU per edit: daemons with their test runs, plus the store process (`res.cpuPerEdit`) | report |  | 1.6 s | 0.9 s | 1.0 s | 0.8 s | 0.8 s | 1.3 s | 0.4 s | 0.3 s | 0.3 s | 0.5 s | 0.4 s | 0.3 s | 1.1 s | 1.2 s | 0.9 s | 0.8 s | 5.1 s | 0.5 s |
| Store process CPU during the sessions (`res.storeProcess.cpuS`) | report |  | 1.3 s | 0.8 s | 0.9 s | 0.7 s | 0.6 s | 1.1 s | 2.4 s | 1.9 s | 1.8 s | 4.0 s | 2.9 s | 1.9 s | 3.3 s | 3.8 s | 2.8 s | 2.4 s | 9.0 s | 2.4 s |
| Store process memory, peak (`res.storeProcess.rss`) | report |  | 157 MiB | 168 MiB | 149 MiB | 167 MiB | 155 MiB | 147 MiB | 210 MiB | 192 MiB | 203 MiB | 194 MiB | 206 MiB | 202 MiB | 218 MiB | 214 MiB | 219 MiB | 230 MiB | 231 MiB | 264 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Store writes that held the lock over 250 ms (`store.longWrites`) | ≤ 0 | ≤ 3 | 1 ⚠️ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 3 ⚠️ | 1 ⚠️ | 0 ✅ | 3 ⚠️ | 4 ❌ | 2 ⚠️ | 6 ❌ | 5 ❌ | 4 ❌ | 5 ❌ | 15 ❌ | 5 ❌ |
| Store writes that failed on a held lock (`store.lockFailures`) | ≤ 0 | ≤ 3 | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ | 0 ✅ |
| Store files on disk (`store.size`) | report |  | 20 MiB | 20 MiB | 21 MiB | 20 MiB | 19 MiB | 19 MiB | 39 MiB | 40 MiB | 38 MiB | 39 MiB | 39 MiB | 36 MiB | 46 MiB | 46 MiB | 47 MiB | 47 MiB | 44 MiB | 47 MiB |
| Result rows in the store (`store.results`) | report |  | 8190 | 8190 | 8190 | 8190 | 8190 | 8190 | 17038 | 17038 | 17038 | 17038 | 17038 | 17038 | 10171 | 10087 | 10381 | 10199 | 9240 | 10850 |
| Restart until a day of expired history is pruned (`store.prune.doneMin`) | ≤ 12 | ≤ 20 | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Time the prune spent deleting (`store.prune.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists the aged store held (`store.lists.aged`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Module lists left at the cell's end (`store.lists.left`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Restart until the integrity check passed (`store.fullCheck.s`) | report |  | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |
| Store process: longest wait of a batch in its queue (`store.process.queueWaitMax`) | report |  | 0 ms | 1 ms | 0 ms | 0 ms | 0 ms | 1 ms | 45 ms | 56 ms | 32 ms | 74 ms | 25 ms | 51 ms | 130 ms | 122 ms | 354 ms | 113 ms | 168 ms | 161 ms |
| Store process: time spent writing (`store.process.busy`) | report |  | 5.2 s | 1.5 s | 1.5 s | 1.3 s | 1.2 s | 1.7 s | 4.0 s | 3.8 s | 3.5 s | 6.5 s | 5.6 s | 3.7 s | 9.8 s | 14 s | 9.5 s | 8.7 s | 30 s | 8.7 s |
| Code-store batches a daemon wrote itself because the store process was gone (`store.process.direct`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| Store process: times it stopped (`store.process.stops`) | report |  | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 1 |
| **Commands** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` (store history read, no daemon; read module lists before 0.1.591) (`cmd.impact.s`) | report |  | 0.4 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.3 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.2 s | 0.4 s | 0.4 s | 0.4 s | 0.9 s | 0.6 s | 0.4 s |
| **Resources** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| `squeal impact` memory, peak (`res.impact.rss`) | report |  | 136 MiB | 150 MiB | 131 MiB | 116 MiB | 130 MiB | 137 MiB | 134 MiB | 140 MiB | 145 MiB | 150 MiB | 139 MiB | 95 MiB | 137 MiB | 131 MiB | 131 MiB | 138 MiB | 130 MiB | 128 MiB |
| **Store** | | |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |
| Longest logged lock hold (only holds over 250 ms are logged) (`store.longWrite.maxMs`) | report |  | 291 ms | n/a | n/a | n/a | n/a | n/a | 349 ms | 253 ms | n/a | 256 ms | 388 ms | 282 ms | 429 ms | 380 ms | 353 ms | 377 ms | 965 ms | 359 ms |
| Logged lock holds, total (`store.longWrite.totalS`) | report |  | 0.3 s | 0 s | 0 s | 0 s | 0 s | 0 s | 0.9 s | 0.3 s | 0 s | 0.8 s | 1.2 s | 0.6 s | 2.3 s | 1.6 s | 1.2 s | 1.6 s | 7.4 s | 1.5 s |
